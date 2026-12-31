//! Records du groupe (l'utilisateur et ses amis) : la notification dans le logiciel et par-dessus le
//! jeu, et le message sur Discord, écrit par le serveur.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use game_data::Database;
use game_reader::{RunRecord, RunResult, SavedRun};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::time::sleep;

use crate::account::now_ms;
use crate::sync::{Failure, RemoteRecord, Server, SharedRun, SharedSplit};
use crate::view;
use crate::window::{self, Overlay};
use crate::{App, lock};

const HOUR_MS: u64 = 3_600_000;
/// Un record plus ancien n'est plus une nouvelle.
pub const FRIEND_NEWS_MS: u64 = 7 * 24 * HOUR_MS;
/// Première copie des runs d'un ami : ce sont ses anciennes chasses.
pub const NEW_FRIEND_NEWS_MS: u64 = HOUR_MS;
const OWN_NEWS_MS: u64 = 24 * HOUR_MS;
/// Dans la même chasse, chaque PC lit le même chrono, à une lecture près.
const SAME_END_MS: u32 = 2_000;
const MOST_NOTICES: usize = 5;
const SHOWN_IN_GAME: Duration = Duration::from_secs(8);

/// Une personne du groupe. L'utilisateur est toujours la première, sans `id`.
pub struct Hunter<'a> {
    pub id: Option<&'a str>,
    pub name: &'a str,
    pub runs: &'a [SavedRun],
}

/// Le temps battu, et à qui il était.
#[derive(Debug, PartialEq)]
struct Beaten {
    hunter: usize,
    time_ms: u32,
}

/// Ce que la notification affiche.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Notice {
    /// L'ami dont on peut ouvrir la run. Absent : c'est une run de l'utilisateur.
    pub friend: Option<String>,
    pub run: String,
    /// Plusieurs amis dans la même chasse : une seule notification.
    pub names: Vec<String>,
    pub quest: String,
    pub icon: Option<String>,
    pub final_ms: u32,
    pub gain_ms: u32,
    /// À qui était le record. Absent : à la même personne.
    pub previous: Option<String>,
}

#[derive(Default)]
pub struct Records {
    notices: Mutex<Vec<Notice>>,
    /// Une notification est posée sur le jeu.
    pub on_game: AtomicBool,
    pub game_open: AtomicBool,
    /// Une seule à la fois sur le jeu.
    turn: tokio::sync::Mutex<()>,
}

/// Deux joueurs du groupe dans la même quête ne se battent pas l'un l'autre.
pub fn is_same_hunt(one: &RunRecord, other: &RunRecord) -> bool {
    let (Some(a), Some(b)) = (one.final_ms, other.final_ms) else {
        return false;
    };
    one.players.is_some_and(|players| players > 1)
        && one.hunt_key() == other.hunt_key()
        && a.abs_diff(b) <= SAME_END_MS
        && one.started_at_ms.abs_diff(other.started_at_ms) < u64::from(a)
}

/// Le record battu par `run`, si elle est la plus rapide du groupe. Une première réussite ne bat rien.
fn beaten(people: &[Hunter], hunter: usize, run: &RunRecord) -> Option<Beaten> {
    let (key, final_ms) = (run.hunt_key()?, run.final_ms?);
    if run.result != RunResult::Cleared {
        return None;
    }
    let mut best: Option<(u32, u64, usize)> = None;
    for (index, person) in people.iter().enumerate() {
        for SavedRun { run: other, .. } in person.runs {
            let itself = index == hunter && other.started_at_ms == run.started_at_ms;
            let Some(time) = other.final_ms.filter(|_| !itself) else {
                continue;
            };
            if other.result != RunResult::Cleared
                || other.hunt_key().as_ref() != Some(&key)
                || is_same_hunt(run, other)
            {
                continue;
            }
            if time <= final_ms {
                return None;
            }
            if other.started_at_ms < run.started_at_ms {
                let found = (time, other.started_at_ms, index);
                best = Some(best.map_or(found, |best| best.min(found)));
            }
        }
    }
    best.map(|(time_ms, _, hunter)| Beaten { hunter, time_ms })
}

/// Le nom de la quête. Sans nom, ou pour une investigation, celui des monstres.
fn hunt_name(row: &view::RunRow) -> String {
    let monsters: Vec<_> = row.monsters.iter().map(|it| it.name.as_str()).collect();
    if row.quest == "Investigation" || row.quest.starts_with("Unknown") {
        monsters.join(", ")
    } else {
        row.quest.clone()
    }
}

/// `fresh` : la personne et le nom de chaque run qui vient d'arriver.
fn notices(database: &Database, people: &[Hunter], fresh: &[(usize, String)]) -> Vec<Notice> {
    let mut found: Vec<(Notice, &RunRecord)> = Vec::new();
    for (hunter, id) in fresh {
        let person = &people[*hunter];
        let Some(index) = person.runs.iter().position(|saved| saved.id == *id) else {
            continue;
        };
        let run = &person.runs[index].run;
        let Some(record) = beaten(people, *hunter, run) else {
            continue;
        };
        // L'utilisateur y était : son propre record le dit déjà.
        let mine = people[0].runs.iter();
        if *hunter != 0 && mine.clone().any(|saved| is_same_hunt(run, &saved.run)) {
            continue;
        }
        if let Some((notice, _)) = found
            .iter_mut()
            .find(|(notice, other)| notice.friend.is_some() && is_same_hunt(run, other))
        {
            notice.names.push(person.name.to_owned());
            continue;
        }
        let row = view::row(database, person.runs, index, false);
        let final_ms = run.final_ms.unwrap_or_default();
        found.push((
            Notice {
                friend: person.id.map(str::to_owned),
                run: id.clone(),
                names: vec![person.name.to_owned()],
                quest: hunt_name(&row),
                icon: row.monsters.first().map(|monster| monster.icon.clone()),
                final_ms,
                gain_ms: record.time_ms - final_ms,
                previous: (record.hunter != *hunter).then(|| people[record.hunter].name.to_owned()),
            },
            run,
        ));
    }
    found.into_iter().map(|(notice, _)| notice).collect()
}

/// `fresh` : l'ami et le nom de chaque run reçue.
pub fn from_friends(handle: &AppHandle, fresh: &[(String, String)]) {
    let app = handle.state::<App>();
    let found = {
        let mine = lock(&app.runs);
        app.account.with_group(&mine, |people| {
            let place = |id: &str| people.iter().position(|it| it.id == Some(id));
            let fresh: Vec<_> = fresh
                .iter()
                .filter_map(|(friend, run)| Some((place(friend)?, run.clone())))
                .collect();
            notices(&app.database, people, &fresh)
        })
    };
    publish(handle, found);
}

/// Après un échange complet : les runs envoyées par cet appareil sont-elles des records ?
pub async fn from_this_device(
    handle: &AppHandle,
    server: &Server,
    token: &str,
) -> Result<(), Failure> {
    let app = handle.state::<App>();
    let account = &app.account;
    // Pendant une quête, les runs des amis ne sont pas à jour.
    if lock(&app.status).recording {
        return Ok(());
    }
    let sent = account.update(token, |known| std::mem::take(&mut known.sent_runs))?;
    if !sent.is_empty() {
        let post = lock(&app.settings).discord;
        let found = {
            let mine = lock(&app.runs);
            let recent = |id: &String| {
                let run = mine.iter().find(|saved| saved.id == *id);
                run.is_some_and(|it| it.run.started_at_ms + OWN_NEWS_MS >= now_ms())
            };
            let fresh: Vec<_> = sent.into_iter().filter(recent).map(|id| (0, id)).collect();
            account.with_group(&mine, |people| {
                // Seul, un record n'est qu'un PB : l'overlay le dit déjà.
                if people.len() < 2 {
                    return Vec::new();
                }
                notices(&app.database, people, &fresh)
            })
        };
        if post {
            let ids = found.iter().map(|notice| notice.run.clone());
            account.update(token, |known| known.unposted.extend(ids))?;
        }
        account.remember(token)?;
        publish(handle, found);
    }
    loop {
        let next = account.update(token, |known| known.unposted.first().cloned())?;
        let Some(id) = next else {
            return Ok(());
        };
        // Battu entre-temps, ou trop vieux après une longue panne : rien à écrire.
        let record = {
            let mine = lock(&app.runs);
            account.with_group(&mine, |people| remote_record(&app.database, people, &id))
        };
        if let Some(record) = record {
            match server.send_record(token, &id, &record).await {
                // Refusé : pas de salon réglé, ou serveur plus ancien. Réessayer ne servirait à rien.
                Ok(()) | Err(Failure::Refused(_)) => {}
                Err(failure) => return Err(failure),
            }
        }
        account.update(token, |known| known.unposted.retain(|other| *other != id))?;
        account.remember(token)?;
    }
}

fn remote_record(database: &Database, people: &[Hunter], id: &str) -> Option<RemoteRecord> {
    let me = people.first()?;
    let index = me.runs.iter().position(|saved| saved.id == id)?;
    let run = &me.runs[index].run;
    if run.started_at_ms + OWN_NEWS_MS < now_ms() {
        return None;
    }
    let record = beaten(people, 0, run)?;
    let row = view::row(database, me.runs, index, false);
    Some(RemoteRecord {
        quest: hunt_name(&row),
        weapon: row.weapon.map(str::to_owned),
        players: run.players?,
        final_ms: run.final_ms?,
        previous_ms: record.time_ms,
        holder: people[record.hunter].id.map(str::to_owned),
    })
}

fn publish(handle: &AppHandle, found: Vec<Notice>) {
    let app = handle.state::<App>();
    if found.is_empty() || !lock(&app.settings).notices {
        return;
    }
    {
        let mut notices = lock(&app.records.notices);
        notices.extend(found.iter().cloned());
        let extra = notices.len().saturating_sub(MOST_NOTICES);
        notices.drain(..extra);
    }
    let _ = handle.emit_to("main", "notices", ());
    tauri::async_runtime::spawn(show_on_game(handle.clone(), found));
}

/// Dans la fenêtre du chrono, quand il n'est pas affiché : jamais pendant une quête.
async fn show_on_game(handle: AppHandle, found: Vec<Notice>) {
    let app = handle.state::<App>();
    let _turn = app.records.turn.lock().await;
    for notice in found {
        while lock(&app.status).recording || window::is_active(&app, Overlay::Timer) {
            sleep(Duration::from_secs(1)).await;
        }
        // Jeu fermé : la notification du logiciel suffit.
        if !app.records.game_open.load(Ordering::Relaxed) || !lock(&app.settings).notices {
            return;
        }
        let _ = handle.emit_to("overlay", "notice", &notice);
        window::set_notice(&handle, true);
        sleep(SHOWN_IN_GAME).await;
        window::set_notice(&handle, false);
        let _ = handle.emit_to("overlay", "notice", None::<Notice>);
        sleep(Duration::from_millis(500)).await;
    }
}

/// Le message d'une run, quel que soit son résultat.
fn shared_run(database: &Database, runs: &[SavedRun], id: &str) -> Option<SharedRun> {
    let index = runs.iter().position(|saved| saved.id == id)?;
    let row = view::row(database, runs, index, false);
    let monsters: Vec<_> = row.monsters.iter().map(|it| it.name.as_str()).collect();
    // Avec plusieurs tableaux, un par monstre, le message serait illisible.
    let splits = match row.tables.as_slice() {
        [table] => {
            let times = table.names.iter().zip(&table.times);
            times
                .filter_map(|(name, time)| {
                    Some(SharedSplit {
                        name: name.clone(),
                        time_ms: (*time)?,
                    })
                })
                .collect()
        }
        _ => Vec::new(),
    };
    Some(SharedRun {
        quest: hunt_name(&row),
        monsters: monsters.join(", "),
        weapon: row.weapon.map(str::to_owned),
        players: row.players,
        result: row.result,
        time_ms: row.final_ms.or(row.official_ms),
        is_pb: row.pb == view::PbStatus::Current,
        dps: row.dps,
        splits,
    })
}

/// Poste une run de l'utilisateur sur le salon Discord du groupe, à sa demande.
#[tauri::command]
pub async fn share_run(app: State<'_, App>, id: &str) -> Result<(), String> {
    let run =
        shared_run(&app.database, &lock(&app.runs), id).ok_or("This run no longer exists.")?;
    let (server, token) = app
        .account
        .connected()
        .ok_or("Sign in with Discord first, from your account page.")?;
    let shared = server.share_run(&token, id, &run).await;
    shared.map_err(|failure| match failure {
        Failure::Offline => "The server could not be reached. Try again later.".to_owned(),
        other => other.to_string(),
    })
}

#[tauri::command]
pub fn current_notices(app: State<App>) -> Vec<Notice> {
    lock(&app.records.notices).clone()
}

#[tauri::command]
pub fn dismiss_notice(app: State<App>, run: &str) {
    lock(&app.records.notices).retain(|notice| notice.run != run);
}

/// La personne s'est déconnectée : ses amis ne sont plus visibles ici.
pub fn clear(handle: &AppHandle) {
    lock(&handle.state::<App>().records.notices).clear();
    let _ = handle.emit_to("main", "notices", ());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{run, save};

    fn hunt(started_at_ms: u64, players: u8, end: u32) -> RunRecord {
        RunRecord {
            started_at_ms,
            players: Some(players),
            ..run([1, 2, 3, end])
        }
    }

    fn group<'a>(runs: &[&'a [SavedRun]]) -> Vec<Hunter<'a>> {
        let people = [(None, "you"), (Some("ann"), "Ann"), (Some("ben"), "Ben")];
        let with_runs = people.into_iter().zip(runs);
        with_runs
            .map(|((id, name), runs)| Hunter { id, name, runs })
            .collect()
    }

    #[test]
    fn a_record_beats_the_best_time_of_the_whole_group() {
        let failed = RunRecord {
            result: RunResult::Failed,
            ..hunt(9_000_000, 1, 10)
        };
        let mine = save([
            hunt(1_000_000, 1, 200_000),
            hunt(2_000_000, 1, 180_000),
            failed,
        ]);
        let ann = save([hunt(3_000_000, 1, 190_000), hunt(4_000_000, 1, 170_000)]);
        // Un autre nombre de joueurs est une autre chasse.
        let ben = save([hunt(1, 4, 100_000), hunt(5_000_000, 1, 170_000)]);
        let people = group(&[&mine, &ann, &ben]);
        let of = |hunter: usize, index: usize| {
            beaten(&people, hunter, &people[hunter].runs[index].run)
                .map(|record| (record.hunter, record.time_ms))
        };
        // Déjà battu depuis, plus lent que le groupe, raté, première fois, à égalité.
        assert_eq!([of(0, 1), of(1, 0), of(0, 2)], [None; 3]);
        assert_eq!([of(2, 0), of(2, 1), of(1, 1)], [None; 3]);

        let people = group(&[&mine, &ann]);
        let record = beaten(&people, 1, &ann[1].run);
        let expected = Beaten {
            hunter: 0,
            time_ms: 180_000,
        };
        assert_eq!(record, Some(expected));
        // Une vieille run plus lente, reçue en retard, ne change rien.
        let late = save([hunt(8_000_000, 1, 175_000)]);
        let people = group(&[&mine, &ann, &late]);
        assert!(beaten(&people, 1, &ann[1].run).is_some());
    }

    #[test]
    fn friends_in_the_same_hunt_share_one_notice() {
        let database = Database::load().unwrap();
        let old = hunt(1_000, 4, 300_000);
        let ann = save([old, hunt(9_000_000, 4, 250_000)]);
        // Entré en cours de quête : son enregistrement commence plus tard.
        let ben = save([hunt(9_100_000, 4, 250_300)]);
        let fresh = [(1, "run-1".to_owned()), (2, "run-0".to_owned())];
        let found = notices(&database, &group(&[&[], &ann, &ben]), &fresh);
        let [notice] = found.as_slice() else {
            panic!("une seule notification attendue : {found:?}")
        };
        assert_eq!(notice.names, ["Ann", "Ben"]);
        assert_eq!((notice.final_ms, notice.gain_ms), (250_000, 50_000));
        assert_eq!(notice.quest, "Scorching Simian");
        assert_eq!(notice.previous, None);

        // L'utilisateur y était aussi : seulement sa propre notification.
        let mine = save([hunt(9_000_500, 4, 250_100)]);
        let people = group(&[&mine, &ann, &ben]);
        assert!(notices(&database, &people, &fresh).is_empty());
        let own = notices(&database, &people, &[(0, "run-0".to_owned())]);
        assert_eq!(own[0].previous.as_deref(), Some("Ann"));
        assert_eq!(own[0].friend, None);
    }
}
