//! Les amis : leur liste, une copie de leurs runs sur cet appareil, et le classement commun.
//! Rien n'est demandé au serveur sans compte.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;

use game_data::Database;
use game_reader::{HuntKey, MonsterRecord, RunRecord, RunResult, SavedRun, Weapon};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::account::now_ms;
use crate::records;
use crate::sync::{AskedFriend, Failure, FriendList, Person, RemoteRun, Server, User, is_run_id};
use crate::view::{self, RunDetails, RunRow};
use crate::{App, lock, store};

const LIST: &str = "friends.json";
const FOLDER: &str = "friends";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Une journée. Aucune quête ne dure aussi longtemps.
const LONGEST_MS: u32 = 86_400_000;
/// 1er janvier 2100.
const LATEST_MS: u64 = 4_102_444_800_000;

/// Les runs d'un ami, gardées ici pour ne recevoir que les nouvelles.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Copy {
    seq: u64,
    /// Triées par date.
    runs: Vec<SavedRun>,
    /// Version du logiciel qui n'a pas su lire une run : la suivante redemandera tout.
    unreadable_with: Option<String>,
}

impl Copy {
    /// Renvoie la date de la run si elle est nouvelle et lisible.
    fn add(&mut self, remote: &RemoteRun) -> Option<u64> {
        if self.runs.iter().any(|saved| saved.id == remote.id) {
            return None;
        }
        match read_run(remote) {
            Some(saved) => {
                let started = saved.run.started_at_ms;
                let place = self
                    .runs
                    .partition_point(|other| other.run.started_at_ms <= started);
                self.runs.insert(place, saved);
                Some(started)
            }
            None => {
                self.unreadable_with = Some(VERSION.to_owned());
                None
            }
        }
    }
}

#[derive(Default)]
pub struct Friends {
    list: Option<FriendList>,
    copies: BTreeMap<String, Copy>,
    error: Option<String>,
}

impl Friends {
    /// Un fichier abîmé est seulement redemandé au serveur.
    pub fn load(folder: &Path) -> Self {
        let list: Option<FriendList> = store::load(&folder.join(LIST)).unwrap_or_default();
        let ids = list.iter().flat_map(|list| &list.friends);
        let copies = ids
            .filter(|friend| is_run_id(&friend.person.id))
            .map(|friend| {
                let id = friend.person.id.clone();
                let copy: Copy = store::load(&copy_path(folder, &id)).unwrap_or_default();
                let outdated = copy
                    .unreadable_with
                    .as_ref()
                    .is_some_and(|version| version != VERSION);
                (id, if outdated { Copy::default() } else { copy })
            })
            .collect();
        Self {
            list,
            copies,
            error: None,
        }
    }

    /// Oublie tout, aussi sur le disque : la personne s'est déconnectée.
    pub fn clear(&mut self, folder: &Path) {
        *self = Self::default();
        let _ = fs::remove_file(folder.join(LIST));
        let _ = fs::remove_dir_all(folder.join(FOLDER));
    }

    /// Vrai si quelque chose a changé. Les runs d'un ami retiré sont effacées d'ici.
    fn set_list(&mut self, folder: &Path, mut list: FriendList) -> io::Result<bool> {
        list.friends.retain(|friend| is_run_id(&friend.person.id));
        if self.list.as_ref() == Some(&list) {
            return Ok(false);
        }
        let current: HashSet<_> = list.friends.iter().map(|it| &it.person.id).collect();
        self.copies.retain(|id, _| {
            let kept = current.contains(id);
            if !kept {
                let _ = fs::remove_file(copy_path(folder, id));
            }
            kept
        });
        store::save(&folder.join(LIST), &list)?;
        self.list = Some(list);
        Ok(true)
    }

    fn friend(&self, id: &str) -> Option<&Person> {
        let friends = self.list.iter().flat_map(|list| &list.friends);
        friends.map(|friend| &friend.person).find(|it| it.id == id)
    }

    /// Les amis acceptés, avec leurs runs.
    pub fn people(&self) -> impl Iterator<Item = (&Person, &[SavedRun])> {
        let friends = self.list.iter().flat_map(|list| &list.friends);
        friends.map(|friend| (&friend.person, self.runs(&friend.person.id)))
    }

    fn runs(&self, id: &str) -> &[SavedRun] {
        self.copies.get(id).map_or(&[], |copy| &copy.runs)
    }
}

/// `id` est toujours vérifié avant : il vient du serveur.
fn copy_path(folder: &Path, id: &str) -> std::path::PathBuf {
    folder.join(FOLDER).join(format!("{id}.json"))
}

/// Le fichier vient de quelqu'un d'autre : illisible ou absurde, il est ignoré.
fn read_run(remote: &RemoteRun) -> Option<SavedRun> {
    if !is_run_id(&remote.id) {
        return None;
    }
    let saved = SavedRun::parse(remote.id.clone(), &remote.text().ok()?)?.ok()?;
    is_plausible(&saved.run).then_some(saved)
}

fn is_plausible(run: &RunRecord) -> bool {
    let splits = run
        .monsters
        .iter()
        .flat_map(|monster| [monster.times(), monster.splits.all().to_vec()].concat());
    run.started_at_ms < LATEST_MS
        && run.monsters.len() <= 20
        && run.game_version.len() <= 40
        && [run.final_ms, run.kill_ms, run.official_ms]
            .into_iter()
            .chain(splits)
            .flatten()
            .all(|time| time <= LONGEST_MS)
}

/// Demande la liste, puis les nouvelles runs de chaque ami.
pub async fn refresh(handle: &AppHandle, server: &Server, token: &str) -> Result<(), Failure> {
    let app = handle.state::<App>();
    // Un seul échange à la fois : la page ouverte et l'échange régulier peuvent tomber ensemble.
    let _turn = app.account.friends_turn.lock().await;
    let mut changed = false;
    let mut fresh = Vec::new();
    let result = receive(&app, server, token, &mut changed, &mut fresh).await;
    if !fresh.is_empty() {
        records::from_friends(handle, &fresh);
    }
    let error = result.as_ref().err().map(ToString::to_string);
    let error_changed = app.account.change_friends(token, |friends, _| {
        std::mem::replace(&mut friends.error, error.clone()) != error
    });
    if changed || error_changed.unwrap_or(true) {
        let _ = handle.emit("friends", ());
    }
    result
}

async fn receive(
    app: &App,
    server: &Server,
    token: &str,
    changed: &mut bool,
    // L'ami et le nom de chaque run récente.
    fresh: &mut Vec<(String, String)>,
) -> Result<(), Failure> {
    let account = &app.account;
    let list = server.friends(token).await?;
    *changed |= account.change_friends(token, |friends, folder| {
        friends.set_list(folder, list.clone())
    })??;
    for friend in list.friends {
        let id = friend.person.id;
        if !is_run_id(&id) {
            continue;
        }
        let mut news_ms = None;
        loop {
            // Rien pendant une quête, comme pour ses propres runs.
            if lock(&app.status).recording {
                return Ok(());
            }
            let since = account.change_friends(token, |friends, _| {
                friends.copies.get(&id).map_or(0, |copy| copy.seq)
            })?;
            if since >= friend.seq {
                break;
            }
            let news_ms = *news_ms.get_or_insert(if since == 0 {
                records::NEW_FRIEND_NEWS_MS
            } else {
                records::FRIEND_NEWS_MS
            });
            let page = match server.friend_runs(token, &id, since).await {
                Ok(page) => page,
                // Retiré entre-temps : la liste suivante le dira.
                Err(Failure::Refused(_)) => break,
                Err(failure) => return Err(failure),
            };
            account.change_friends(token, |friends, folder| {
                let copy = friends.copies.entry(id.clone()).or_default();
                for run in &page.runs {
                    let started = copy.add(run);
                    if started.is_some_and(|started| started + news_ms >= now_ms()) {
                        fresh.push((id.clone(), run.id.clone()));
                    }
                }
                copy.seq = page.seq;
                store::save(&copy_path(folder, &id), copy)
            })??;
            *changed = true;
            if !page.more || page.seq <= since {
                break;
            }
        }
    }
    Ok(())
}

#[derive(Serialize)]
pub struct FriendRow {
    #[serde(flatten)]
    person: Person,
    runs: usize,
    last_run_ms: Option<u64>,
}

/// Ce que la page des amis affiche.
#[derive(Serialize)]
pub struct FriendsView {
    signed_in: bool,
    /// Absent tant que le serveur n'a jamais répondu.
    code: Option<String>,
    friends: Vec<FriendRow>,
    received: Vec<Person>,
    sent: Vec<Person>,
    error: Option<String>,
}

#[tauri::command]
pub fn friends(app: State<App>) -> FriendsView {
    app.account.with_friends(|user, friends| {
        let list = friends.list.clone().unwrap_or_default();
        let row = |person: Person| {
            let runs = friends.runs(&person.id);
            FriendRow {
                runs: runs.len(),
                last_run_ms: runs.last().map(|saved| saved.run.started_at_ms),
                person,
            }
        };
        FriendsView {
            signed_in: user.is_some(),
            code: friends.list.as_ref().map(|list| list.code.clone()),
            friends: list.friends.into_iter().map(|it| row(it.person)).collect(),
            received: list.received,
            sent: list.sent,
            error: friends.error.clone(),
        }
    })
}

const SIGNED_OUT: &str = "You are signed out.";

fn connected(app: &App) -> Result<(Server, String), String> {
    app.account.connected().ok_or_else(|| SIGNED_OUT.to_owned())
}

#[tauri::command]
pub async fn refresh_friends(handle: AppHandle, app: State<'_, App>) -> Result<(), String> {
    // L'erreur éventuelle est gardée et affichée par la page.
    if let Some((server, token)) = app.account.connected() {
        let _ = refresh(&handle, &server, &token).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn add_friend(
    handle: AppHandle,
    app: State<'_, App>,
    code: String,
) -> Result<AskedFriend, String> {
    let (server, token) = connected(&app)?;
    let asked = server.ask_friend(&token, &code).await;
    let asked = asked.map_err(|failure| failure.to_string())?;
    let _ = refresh(&handle, &server, &token).await;
    Ok(asked)
}

#[tauri::command]
pub async fn accept_friend(
    handle: AppHandle,
    app: State<'_, App>,
    id: String,
) -> Result<(), String> {
    let (server, token) = connected(&app)?;
    let done = server.accept_friend(&token, &id).await;
    let _ = refresh(&handle, &server, &token).await;
    done.map_err(|failure| failure.to_string())
}

/// Retire un ami, refuse sa demande ou annule la nôtre.
#[tauri::command]
pub async fn remove_friend(
    handle: AppHandle,
    app: State<'_, App>,
    id: String,
) -> Result<(), String> {
    let (server, token) = connected(&app)?;
    let done = server.remove_friend(&token, &id).await;
    let _ = refresh(&handle, &server, &token).await;
    done.map_err(|failure| failure.to_string())
}

#[derive(Serialize)]
pub struct FriendProfile {
    person: Person,
    runs: Vec<RunRow>,
}

const NOT_A_FRIEND: &str = "You are not friends any more.";

#[tauri::command]
pub fn friend_profile(app: State<App>, id: &str) -> Result<FriendProfile, String> {
    app.account.with_friends(|_, friends| {
        let person = friends.friend(id).ok_or(NOT_A_FRIEND)?.clone();
        let runs = friends.runs(id);
        let row = |index| view::row(&app.database, runs, index, false);
        Ok(FriendProfile {
            person,
            runs: (0..runs.len()).map(row).collect(),
        })
    })
}

#[tauri::command]
pub fn friend_run_details(app: State<App>, friend: &str, id: &str) -> Result<RunDetails, String> {
    let mine = lock(&app.runs);
    app.account.with_group(&mine, |people| {
        let owner = people.iter().position(|person| person.id == Some(friend));
        let owner = owner.ok_or(NOT_A_FRIEND)?;
        let runs = people[owner].runs;
        let index = runs
            .iter()
            .position(|saved| saved.id == id)
            .ok_or("This run no longer exists.")?;
        let mut details = view::details(&app.database, runs, index, String::new());
        details.rivals = view::rivals(people, owner, &runs[index].run);
        Ok(details)
    })
}

/// Une personne du classement. `id` vide : l'utilisateur lui-même.
#[derive(Serialize)]
pub struct Hunter {
    id: Option<String>,
    name: String,
    avatar: Option<String>,
}

/// Le meilleur temps d'une personne avec une arme.
#[derive(Debug, PartialEq, Serialize)]
pub struct Entry {
    /// Sa place dans `hunters`.
    pub hunter: usize,
    pub run: String,
    pub weapon: &'static str,
    pub weapon_icon: String,
    pub final_ms: u32,
    pub started_at_ms: u64,
}

/// Une chasse : même quête, mêmes monstres et même nombre de joueurs.
#[derive(Debug, Serialize)]
pub struct Board {
    /// La run la plus récente, pour les noms à afficher.
    pub hunt: RunRow,
    /// Du plus rapide au plus lent.
    pub entries: Vec<Entry>,
}

/// Une marche d'un podium : la meilleure run d'une personne, avec n'importe quelle arme.
#[derive(Debug, PartialEq, Serialize)]
pub struct Place {
    /// Sa place dans `hunters`.
    pub hunter: usize,
    pub run: String,
    pub quest: String,
    pub weapon: Option<&'static str>,
    pub weapon_icon: Option<String>,
    pub players: Option<u8>,
    pub final_ms: u32,
    /// Absent des runs d'avant cet ajout.
    pub dps: Option<u32>,
    #[serde(skip)]
    started_at_ms: u64,
}

/// Les trois meilleurs d'une chasse importante, quel que soit le nombre de joueurs.
#[derive(Debug, PartialEq, Serialize)]
pub struct Podium {
    pub name: &'static str,
    pub about: &'static str,
    pub icons: &'static [&'static str],
    /// Du plus rapide au plus lent, trois au plus.
    pub places: Vec<Place>,
}

#[derive(Serialize)]
pub struct Leaderboard {
    signed_in: bool,
    hunters: Vec<Hunter>,
    podiums: Vec<Podium>,
    boards: Vec<Board>,
    error: Option<String>,
}

#[tauri::command]
pub fn leaderboard(app: State<App>) -> Leaderboard {
    let mine = lock(&app.runs);
    app.account.with_friends(|user, friends| {
        let me = user.map(|User { name, avatar, .. }| Hunter {
            id: None,
            name: name.clone(),
            avatar: avatar.clone(),
        });
        let Some(me) = me else {
            return Leaderboard {
                signed_in: false,
                hunters: Vec::new(),
                podiums: Vec::new(),
                boards: Vec::new(),
                error: None,
            };
        };
        let people: Vec<_> = friends.list.iter().flat_map(|list| &list.friends).collect();
        let others = people.iter().map(|friend| Hunter {
            id: Some(friend.person.id.clone()),
            name: friend.person.name.clone(),
            avatar: friend.person.avatar.clone(),
        });
        let mut runs = vec![mine.as_slice()];
        runs.extend(people.iter().map(|friend| friends.runs(&friend.person.id)));
        Leaderboard {
            signed_in: true,
            hunters: [me].into_iter().chain(others).collect(),
            podiums: podiums(&app.database, &runs).into(),
            boards: boards(&app.database, &runs),
            error: friends.error.clone(),
        }
    })
}

const PROOF_OF_A_HERO: &str = "Proof of a Hero";
const FREEDOM_FROM_SOLITUDE: &str = "Freedom from Solitude";

/// Les podiums, dans l'ordre d'affichage : le plus important au milieu.
/// `runs` : celles de chaque personne.
pub fn podiums(database: &Database, runs: &[&[SavedRun]]) -> [Podium; 3] {
    let is_quest = |run: &RunRecord, name: &str| {
        let targets: Vec<_> = run
            .monsters
            .iter()
            .map(|it| (it.id, it.role_id, it.legendary_id))
            .collect();
        !run.is_investigation()
            && database
                .event_quest(run.quest_id, run.quest_level, &targets)
                .is_some_and(|quest| quest.name == name)
    };
    let gogmazios = |run: &RunRecord| {
        !run.monsters.is_empty() && run.monsters.iter().all(MonsterRecord::is_gogmazios)
    };
    [
        Podium {
            name: FREEDOM_FROM_SOLITUDE,
            about: "Arch-tempered Arkveld",
            icons: &["monster-27"],
            places: places(database, runs, |run| is_quest(run, FREEDOM_FROM_SOLITUDE)),
        },
        Podium {
            name: PROOF_OF_A_HERO,
            about: "Four arch-tempered monsters in a row",
            icons: &["monster-23", "monster-24", "monster-25", "monster-27"],
            places: places(database, runs, |run| is_quest(run, PROOF_OF_A_HERO)),
        },
        Podium {
            name: "Gogmazios",
            about: "Any quest",
            icons: &["monster-12"],
            places: places(database, runs, gogmazios),
        },
    ]
}

fn places(
    database: &Database,
    runs: &[&[SavedRun]],
    counts: impl Fn(&RunRecord) -> bool,
) -> Vec<Place> {
    let mut places: Vec<_> = runs
        .iter()
        .enumerate()
        .filter_map(|(hunter, theirs)| {
            let (final_ms, index) = theirs
                .iter()
                .enumerate()
                .filter(|(_, saved)| saved.run.result == RunResult::Cleared && counts(&saved.run))
                .filter_map(|(index, saved)| Some((saved.run.final_ms?, index)))
                // À temps égal, la première reste.
                .min()?;
            let SavedRun { id, run } = &theirs[index];
            Some(Place {
                hunter,
                run: id.clone(),
                quest: view::row(database, theirs, index, false).quest,
                weapon: run.weapon.map(|weapon| weapon.name()),
                weapon_icon: run.weapon.map(view::weapon_icon),
                players: run.players,
                final_ms,
                dps: run.dps,
                started_at_ms: run.started_at_ms,
            })
        })
        .collect();
    places.sort_by_key(|place| (place.final_ms, place.started_at_ms, place.hunter));
    places.truncate(3);
    places
}

/// `runs` : celles de chaque personne, triées par date. Les chasses faites par le plus de monde
/// d'abord, puis les plus récentes.
pub fn boards(database: &Database, runs: &[&[SavedRun]]) -> Vec<Board> {
    #[derive(Default)]
    struct Found {
        /// Personne et place de la run la plus récente.
        newest: (usize, usize),
        best: HashMap<(usize, Weapon), usize>,
    }
    let mut found: HashMap<HuntKey, Found> = HashMap::new();
    for (hunter, theirs) in runs.iter().enumerate() {
        for (index, SavedRun { run, .. }) in theirs.iter().enumerate() {
            let (Some(time), Some(weapon)) = (run.final_ms, run.weapon) else {
                continue;
            };
            if run.result != RunResult::Cleared {
                continue;
            }
            let Some(key) = run.hunt_key() else {
                continue;
            };
            let hunt = found.entry(key).or_insert_with(|| Found {
                newest: (hunter, index),
                ..Found::default()
            });
            let (owner, newest) = hunt.newest;
            if run.started_at_ms > runs[owner][newest].run.started_at_ms {
                hunt.newest = (hunter, index);
            }
            let best = hunt.best.entry((hunter, weapon)).or_insert(index);
            // À temps égal, la première reste.
            if theirs[*best].run.final_ms.is_none_or(|best| time < best) {
                *best = index;
            }
        }
    }
    let mut boards: Vec<_> = found
        .into_values()
        .map(|hunt| {
            let (owner, newest) = hunt.newest;
            let mut entries: Vec<_> = hunt
                .best
                .into_iter()
                .filter_map(|((hunter, weapon), index)| {
                    let SavedRun { id, run } = &runs[hunter][index];
                    Some(Entry {
                        hunter,
                        run: id.clone(),
                        weapon: weapon.name(),
                        weapon_icon: view::weapon_icon(weapon),
                        final_ms: run.final_ms?,
                        started_at_ms: run.started_at_ms,
                    })
                })
                .collect();
            entries.sort_by_key(|entry| (entry.final_ms, entry.started_at_ms, entry.hunter));
            Board {
                hunt: view::row(database, runs[owner], newest, false),
                entries,
            }
        })
        .collect();
    boards.sort_by_cached_key(|board| {
        let hunters: HashSet<_> = board.entries.iter().map(|entry| entry.hunter).collect();
        (Reverse(hunters.len()), Reverse(board.hunt.started_at_ms))
    });
    boards
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::{RemoteFriend, pack};
    use crate::tests::{PB, run, save};

    fn remote(id: &str, record: &RunRecord) -> RemoteRun {
        let mut line = serde_json::to_value(record).unwrap();
        line["type"] = "run_finished".into();
        RemoteRun::new(id, pack(&line.to_string()).unwrap())
    }

    fn list(ids: &[&str]) -> FriendList {
        let person = |id: &str| Person {
            id: id.to_owned(),
            name: id.to_uppercase(),
            avatar: None,
        };
        FriendList {
            code: "ABCDEFGH".to_owned(),
            friends: ids
                .iter()
                .map(|id| RemoteFriend {
                    person: person(id),
                    seq: 1,
                })
                .collect(),
            ..FriendList::default()
        }
    }

    #[test]
    fn runs_of_a_friend_are_sorted_kept_once_and_checked() {
        let mut copy = Copy::default();
        let at = |started_at_ms| RunRecord {
            started_at_ms,
            ..run(PB)
        };
        copy.add(&remote("b", &at(20)));
        copy.add(&remote("a", &at(10)));
        copy.add(&remote("b", &at(30)));
        let ids: Vec<_> = copy.runs.iter().map(|saved| saved.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(copy.unreadable_with, None);

        copy.add(&remote("../x", &at(40)));
        copy.add(&remote("c", &at(u64::MAX)));
        copy.add(&remote("d", &run([1, 2, 3, u32::MAX])));
        copy.add(&RemoteRun::new("e", "AAAA".to_owned()));
        assert_eq!(copy.runs.len(), 2);
        // Peut-être un format plus récent : la prochaine version redemandera tout.
        assert_eq!(copy.unreadable_with.as_deref(), Some(VERSION));
    }

    #[test]
    fn a_removed_friend_leaves_nothing_on_this_device() {
        let folder = std::env::temp_dir().join(format!("zek-friends-{}", std::process::id()));
        let mut friends = Friends::default();
        assert!(friends.set_list(&folder, list(&["ann", "ben"])).unwrap());
        assert!(!friends.set_list(&folder, list(&["ann", "ben"])).unwrap());
        for id in ["ann", "ben"] {
            let mut copy = Copy::default();
            copy.add(&remote("run", &run(PB)));
            store::save(&copy_path(&folder, id), &copy).unwrap();
            friends.copies.insert(id.to_owned(), copy);
        }
        // Tout revient au prochain démarrage.
        assert_eq!(Friends::load(&folder).copies, friends.copies);

        assert!(friends.set_list(&folder, list(&["ben"])).unwrap());
        assert!(friends.friend("ann").is_none() && friends.runs("ann").is_empty());
        assert!(!copy_path(&folder, "ann").exists());
        assert_eq!(friends.runs("ben").len(), 1);

        friends.clear(&folder);
        assert!(friends.list.is_none());
        assert!(!folder.join(LIST).exists() && !folder.join(FOLDER).exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn podiums_keep_the_best_run_of_the_three_fastest_hunters() {
        let database = Database::load().unwrap();
        let hunt = |quest_id, monsters: &[(i32, i32)], end| {
            let mut hunt = run([1, 2, 3, end]);
            (hunt.quest_id, hunt.quest_level) = (quest_id, Some(10));
            let model = hunt.monsters.remove(0);
            hunt.monsters = monsters
                .iter()
                .map(|&(id, legendary_id)| MonsterRecord {
                    id,
                    legendary_id,
                    ..model.clone()
                })
                .collect();
            hunt
        };
        let arkveld = |end| hunt(558, &[(27, 2)], end);
        // 9999 : numéro inventé pour le test.
        let hero = |end| hunt(579, &[(23, 2), (24, 2), (25, 2), (27, 2)], end);
        let gogmazios = |quest_id, players, end| RunRecord {
            players: Some(players),
            dps: Some(74),
            ..hunt(quest_id, &[(12, 0)], end)
        };
        let failed = RunRecord {
            result: RunResult::Failed,
            ..arkveld(5)
        };
        let mine = save([arkveld(900), arkveld(800), failed, gogmazios(584, 4, 700)]);
        let ann = save([arkveld(700), gogmazios(686, 1, 600), hero(3_000)]);
        let ben = save([arkveld(850)]);
        // Quatrième : pas de place. Le même monstre dans une autre quête ne compte pas.
        let cat = save([arkveld(950), hunt(9999, &[(27, 2)], 10)]);
        let podiums = podiums(&database, &[&mine, &ann, &ben, &cat]);
        let order = |index: usize| -> Vec<_> {
            let places = podiums[index].places.iter();
            places.map(|it| (it.hunter, it.final_ms)).collect()
        };
        assert_eq!(podiums[1].name, "Proof of a Hero");
        assert_eq!(order(0), [(1, 700), (0, 800), (2, 850)]);
        assert_eq!(order(1), [(1, 3_000)]);
        // Toutes les quêtes de Gogmazios ensemble, seul ou à plusieurs.
        assert_eq!(order(2), [(1, 600), (0, 700)]);
        let second = &podiums[2].places[1];
        assert_eq!((second.dps, second.players), (Some(74), Some(4)));
        assert_eq!(second.quest, "Specter of Their Sins");
        assert_eq!(second.run, "run-3");
    }

    #[test]
    fn each_hunter_has_one_time_per_weapon_the_fastest_first() {
        let database = Database::load().unwrap();
        let bow = |times| RunRecord {
            weapon: Some(Weapon::Bow),
            ..run(times)
        };
        let duo = RunRecord {
            players: Some(2),
            started_at_ms: 9,
            ..run(PB)
        };
        let mine = save([
            run([10, 20, 30, 200_000]),
            run(PB),
            bow([10, 20, 30, 170_000]),
            run([10, 0, 0, 0]),
            duo,
        ]);
        let friend = save([run([10, 20, 30, 175_000])]);
        let boards = boards(&database, &[&mine, &friend, &[]]);
        // La chasse partagée d'abord, même si celle à deux joueurs est plus récente.
        assert_eq!(boards.len(), 2);
        assert_eq!(boards[0].hunt.quest, "Scorching Simian");
        let order: Vec<_> = boards[0]
            .entries
            .iter()
            .map(|entry| (entry.hunter, entry.weapon, entry.final_ms))
            .collect();
        assert_eq!(
            order,
            [
                (0, "Bow", 170_000),
                (1, "Dual Blades", 175_000),
                (0, "Dual Blades", 180_000),
            ]
        );
        assert_eq!(boards[1].hunt.players, Some(2));
        assert_eq!(boards[1].entries.len(), 1);
    }
}
