//! Suivi d'une run, du départ à la fin de quête, et choix du PB.

use serde::{Deserialize, Serialize};

use crate::{
    Activity, Equipment, Monster, MonsterStatus, QuestSnapshot, QuestState, SplitTimes,
    TargetTracker, Weapon, activity::percent, quest::INVESTIGATION, splits::MAX_GAP_MS,
};

/// Version du format des journaux.
const FORMAT: u32 = 1;
/// Sans données de quête pendant ce délai, la run est considérée comme interrompue.
const LOST_AFTER_MS: u64 = 3_000;
/// Un chrono qui recule de plus que ça indique une nouvelle quête.
const TIMER_RESET_MS: u32 = 5_000;
/// Le programme a vu le départ si le chrono était encore sous cette valeur.
const START_WINDOW_MS: u32 = 2_000;
/// Un segment plus court ne donne pas de dégâts par seconde : le chiffre n'aurait pas de sens.
const SHORTEST_SEGMENT_MS: u32 = 1_000;

/// Tout ce qui est lu dans le jeu à un instant donné.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub quest: QuestSnapshot,
    pub targets: Vec<i32>,
    pub monsters: Vec<Monster>,
    pub weapon: Option<Weapon>,
    pub players: Option<u8>,
    pub equipment: Option<Equipment>,
    /// Dégâts du joueur local depuis le début de la quête. `None` si pas relus à cet instant.
    pub damage: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunResult {
    Cleared,
    Failed,
    Abandoned,
    /// Quête relancée depuis le menu.
    Retried,
    /// Jeu fermé, ou quête disparue sans résultat lisible.
    Interrupted,
}

/// Identifiant de Gogmazios : ses segments sont ses trois phases.
const GOGMAZIOS: i32 = 12;
/// « Proof of a Hero » : ses monstres arrivent l'un après l'autre, le suivant avant la mort du
/// précédent. Chaque mort est un palier de la quête.
const PROOF_OF_A_HERO: i32 = 579;
/// Rey Dau, Uth Duna, Nu Udra et Arkveld, dans l'ordre de la quête.
const HERO_MONSTERS: [i32; 4] = [23, 24, 25, 27];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phases {
    /// Début des phases 2 et 3.
    pub times: [Option<u32>; 2],
    /// Dégâts du joueur local depuis le début de la quête, à ces instants.
    pub damage: Option<[Option<u32>; 2]>,
    /// Temps qu'il a passé à taper, à ces instants. Absent des journaux d'avant la 1.3.0.
    pub active: Option<[Option<u32>; 2]>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterRecord {
    pub target_key: i32,
    pub id: i32,
    pub role_id: i32,
    pub legendary_id: i32,
    pub max_health: Option<f32>,
    pub outcome: Option<MonsterStatus>,
    pub splits: SplitTimes,
    /// Dégâts du joueur local depuis le début de la quête, à 75 %, 50 %, 25 % et à la fin.
    /// Absents des journaux les plus anciens.
    pub damage_at_splits: Option<[Option<u32>; 4]>,
    /// Temps qu'il a passé à taper, aux mêmes instants. Absent des journaux d'avant la 1.3.0.
    pub active_at_splits: Option<[Option<u32>; 4]>,
    /// Seulement pour un monstre à phases. Absent des journaux d'avant la 0.9.0, qui gardent
    /// les PV : `SavedRun::parse` les retrouve.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phases: Option<Phases>,
}

impl MonsterRecord {
    pub fn is_gogmazios(&self) -> bool {
        self.id == GOGMAZIOS
    }

    pub fn has_phases(&self) -> bool {
        self.is_gogmazios()
    }

    /// Noms des paliers affichés, dans l'ordre de la chasse.
    pub fn split_names(&self) -> &'static [&'static str] {
        if self.has_phases() {
            &["87%", "46.5%", "End"]
        } else {
            &["75%", "50%", "25%", "End"]
        }
    }

    /// Temps des paliers affichés, un par nom. Le dernier est la mort ou la capture.
    pub fn times(&self) -> Vec<Option<u32>> {
        if self.has_phases() {
            let [phase2, phase3] = self.phases.unwrap_or_default().times;
            vec![phase2, phase3, self.splits.end]
        } else {
            self.splits.all().to_vec()
        }
    }

    /// Dégâts du joueur local à chaque palier affiché.
    fn damages(&self) -> Vec<Option<u32>> {
        let at_splits = self.damage_at_splits.unwrap_or_default();
        if !self.has_phases() {
            return at_splits.to_vec();
        }
        let phases = self.phases.unwrap_or_default();
        let [phase2, phase3] = phases.damage.unwrap_or_else(|| {
            // Journal d'avant : connus seulement si un ancien palier est tombé au même instant.
            phases.times.map(|time| {
                let same = |split: &Option<u32>| split.is_some() && *split == time;
                at_splits[self.splits.all().iter().position(same)?]
            })
        });
        vec![phase2, phase3, at_splits[3]]
    }

    /// Temps passé à taper jusqu'à chaque palier affiché.
    fn actives(&self) -> Vec<Option<u32>> {
        let at_splits = self.active_at_splits.unwrap_or_default();
        if !self.has_phases() {
            return at_splits.to_vec();
        }
        let phases = self.phases.unwrap_or_default().active;
        let [phase2, phase3] = phases.unwrap_or_default();
        vec![phase2, phase3, at_splits[3]]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    pub format: u32,
    pub game_version: String,
    /// Millisecondes depuis 1970 (heure du PC).
    pub started_at_ms: u64,
    pub quest_id: i32,
    pub quest_origin: Option<i32>,
    pub quest_level: Option<u8>,
    /// Agressivité d'une enquête. Absente des journaux les plus anciens.
    pub quest_strength: Option<u8>,
    pub result: RunResult,
    /// Temps retenu pour le PB : la mort ou la capture, sinon le temps officiel.
    pub final_ms: Option<u32>,
    /// Mort ou capture du dernier monstre à chasser.
    pub kill_ms: Option<u32>,
    /// Chrono du jeu quand la quête se termine.
    pub official_ms: Option<u32>,
    /// Faux si le programme a été lancé en cours de quête.
    pub seen_from_start: bool,
    /// Arme en main au départ : c'est elle qui compte pour le PB.
    pub weapon: Option<Weapon>,
    pub weapons_used: Vec<Weapon>,
    /// Plus grand nombre de joueurs vu pendant la run.
    pub players: Option<u8>,
    /// Équipement au départ. Absent des journaux les plus anciens.
    pub equipment: Option<Equipment>,
    /// Dégâts du joueur local, jamais ceux des autres. Absents des journaux les plus anciens.
    pub damage: Option<u32>,
    /// Dégâts par seconde, du premier coup à la mort ou la capture du dernier monstre.
    pub dps: Option<u32>,
    /// Chrono du premier coup du joueur local. Zéro s'il n'a pas été vu.
    pub first_hit_ms: Option<u32>,
    /// Pourcentage du temps passé à taper, sur la même durée que `dps`. Absent si le premier coup
    /// n'a pas été vu, et des journaux d'avant la 1.3.0.
    pub uptime: Option<u8>,
    pub monsters: Vec<MonsterRecord>,
    /// Lectures de PV refusées car illisibles ou absurdes.
    pub rejected_health_readings: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum QuestKey {
    Quest(i32),
    /// Toutes les enquêtes partagent le même identifiant : la difficulté le remplace.
    Investigation {
        level: u8,
        strength: u8,
    },
}

/// Une chasse, quelle que soit l'arme.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HuntKey {
    quest: QuestKey,
    /// Identifiant, rôle et niveau de chaque monstre, triés.
    monsters: Vec<(i32, i32, i32)>,
    players: u8,
}

/// Ce qui rend deux runs comparables.
#[derive(PartialEq)]
struct PbKey {
    hunt: HuntKey,
    weapon: Weapon,
}

impl RunRecord {
    /// Vrai si les paliers de la run sont les morts de ses monstres, et non les PV de chacun.
    pub fn is_by_monster(&self) -> bool {
        self.quest_id == PROOF_OF_A_HERO
    }

    /// Identifiant de chaque monstre de la quête, et ce qui en a été vu. Dans l'ordre de la quête,
    /// sauf si deux monstres sont morts dans l'autre sens : leurs temps doivent se suivre.
    pub fn hero_monsters(&self) -> [(i32, Option<&MonsterRecord>); HERO_MONSTERS.len()] {
        let mut rows =
            HERO_MONSTERS.map(|id| (id, self.monsters.iter().find(|monster| monster.id == id)));
        let end = |row: &(i32, Option<&MonsterRecord>)| row.1.and_then(|it| it.splits.end);
        let mut dead: Vec<_> = rows.into_iter().filter(|row| end(row).is_some()).collect();
        dead.sort_by_key(end);
        let places = rows.iter_mut().filter(|row| end(row).is_some());
        for (place, row) in places.zip(dead) {
            *place = row;
        }
        rows
    }

    /// Paliers affichés de la run, sur le chrono de la quête. `None` avec plusieurs monstres :
    /// chacun garde les siens, sauf si leurs morts sont les paliers.
    pub fn times(&self) -> Option<Vec<Option<u32>>> {
        if self.is_by_monster() {
            let end = |(_, monster): (i32, Option<&MonsterRecord>)| monster?.splits.end;
            return Some(self.hero_monsters().map(end).to_vec());
        }
        match self.monsters.as_slice() {
            [monster] => Some(monster.times()),
            _ => None,
        }
    }

    /// Même quête, mêmes monstres, même type d'arme et même nombre de joueurs.
    /// Faux si une donnée manque.
    pub fn is_comparable_to(&self, other: &Self) -> bool {
        self.pb_key().is_some_and(|key| Some(key) == other.pb_key())
    }

    /// Dégâts par seconde de chaque segment d'un monstre de la run. Le premier part du premier coup.
    pub fn segment_dps(&self, monster: &MonsterRecord) -> Vec<Option<u32>> {
        self.dps_between(monster.times().into_iter().zip(monster.damages()))
    }

    /// Pourcentage de chaque segment passé à taper.
    pub fn segment_uptime(&self, monster: &MonsterRecord) -> Vec<Option<u8>> {
        self.uptime_between(monster.times().into_iter().zip(monster.actives()))
    }

    /// Dégâts par seconde d'une mort à la suivante, dans l'ordre de `hero_monsters`.
    pub fn hero_dps(&self) -> Vec<Option<u32>> {
        self.dps_between(
            self.at_deaths(|monster| monster.damage_at_splits)
                .into_iter(),
        )
    }

    /// Pourcentage du temps passé à taper d'une mort à la suivante.
    pub fn hero_uptime(&self) -> Vec<Option<u8>> {
        self.uptime_between(
            self.at_deaths(|monster| monster.active_at_splits)
                .into_iter(),
        )
    }

    /// Temps de chaque mort, et le total du joueur local à cet instant.
    fn at_deaths(
        &self,
        totals: impl Fn(&MonsterRecord) -> Option<[Option<u32>; 4]>,
    ) -> [(Option<u32>, Option<u32>); HERO_MONSTERS.len()] {
        self.hero_monsters().map(|(_, monster)| {
            let total = monster.and_then(|it| totals(it)?[3]);
            (monster.and_then(|it| it.splits.end), total)
        })
    }

    fn dps_between(
        &self,
        splits: impl Iterator<Item = (Option<u32>, Option<u32>)>,
    ) -> Vec<Option<u32>> {
        let segments = self.segments(splits).into_iter();
        segments
            .map(|it| it.map(|(damage, time)| per_second(damage, time)))
            .collect()
    }

    fn uptime_between(
        &self,
        splits: impl Iterator<Item = (Option<u32>, Option<u32>)>,
    ) -> Vec<Option<u8>> {
        let segments = self.segments(splits).into_iter();
        segments
            .map(|it| it.and_then(|(active, time)| percent(active, time)))
            .collect()
    }

    /// `splits` : temps et total du joueur local à chaque palier. Renvoie ce que chaque segment a
    /// ajouté au total, et sa durée.
    fn segments(
        &self,
        splits: impl Iterator<Item = (Option<u32>, Option<u32>)>,
    ) -> Vec<Option<(u32, u32)>> {
        let mut start = self.first_hit_ms.map(|time| (time, 0));
        let mut segment = |(time, total): (Option<u32>, Option<u32>)| {
            let end = time.zip(total);
            let ((from, before), (to, after)) = std::mem::replace(&mut start, end).zip(end)?;
            let time = to
                .checked_sub(from)
                .filter(|time| *time >= SHORTEST_SEGMENT_MS)?;
            Some((after.checked_sub(before)?, time))
        };
        splits.map(&mut segment).collect()
    }

    pub fn is_investigation(&self) -> bool {
        self.quest_origin == Some(INVESTIGATION)
    }

    /// Deux runs se comparent si leurs clés sont égales. `None` si une donnée manque.
    fn pb_key(&self) -> Option<PbKey> {
        Some(PbKey {
            hunt: self.hunt_key()?,
            weapon: self.weapon?,
        })
    }

    /// Même quête, mêmes monstres et même nombre de joueurs. `None` si une donnée manque.
    pub fn hunt_key(&self) -> Option<HuntKey> {
        let mut monsters: Vec<_> = self
            .monsters
            .iter()
            .map(|monster| (monster.id, monster.role_id, monster.legendary_id))
            .collect();
        if monsters.is_empty() {
            return None;
        }
        monsters.sort_unstable();
        if self.is_by_monster() {
            // Toujours les mêmes, mais pas encore tous vus en début de quête.
            monsters.clear();
        }
        let quest = if self.is_investigation() {
            QuestKey::Investigation {
                level: self.quest_level?,
                strength: self.quest_strength?,
            }
        } else {
            QuestKey::Quest(self.quest_id)
        };
        Some(HuntKey {
            quest,
            monsters,
            players: self.players?,
        })
    }
}

/// La run réussie la plus rapide parmi celles comparables à `like`.
pub fn best_run<'a>(
    runs: impl IntoIterator<Item = &'a RunRecord>,
    like: &RunRecord,
) -> Option<&'a RunRecord> {
    let key = like.pb_key()?;
    runs.into_iter()
        .filter(|run| run.result == RunResult::Cleared && run.final_ms.is_some())
        .filter(|run| run.pb_key().as_ref() == Some(&key))
        .min_by_key(|run| run.final_ms)
}

/// Une ligne du journal.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunEvent {
    RunStarted {
        quest_id: i32,
        seen_from_start: bool,
    },
    State {
        state: QuestState,
        codes: Option<(i32, i32)>,
    },
    Weapon {
        weapon: Weapon,
    },
    Players {
        players: u8,
    },
    Equipment {
        equipment: Equipment,
    },
    TargetFound {
        target_key: i32,
        id: i32,
        role_id: i32,
        legendary_id: i32,
    },
    Health {
        target_key: i32,
        current: f32,
        max: f32,
    },
    Split {
        target_key: i32,
        name: &'static str,
        time_ms: u32,
    },
    RunFinished(RunRecord),
}

struct Target {
    address: u64,
    record: MonsterRecord,
    tracker: TargetTracker,
    last_health: Option<(f32, f32)>,
}

/// Dégâts du joueur local. Les temps sont ceux du chrono de la quête.
struct Damage {
    total: f32,
    first_hit: u32,
    last_read: u32,
    /// Temps et total de chaque lecture réussie.
    readings: Vec<(u32, u32)>,
    /// `None` si le premier coup n'a pas été vu.
    activity: Option<Activity>,
}

impl Damage {
    fn total(&self) -> u32 {
        self.total.round() as u32
    }

    /// Jusqu'à `end` s'il est connu, sinon jusqu'à la dernière lecture. Une seconde au moins.
    fn average(&self, end: Option<u32>) -> u32 {
        let time = end
            .unwrap_or(self.last_read)
            .saturating_sub(self.first_hit)
            .max(1_000);
        per_second(self.total(), time)
    }

    /// Total à cet instant : la lecture qui suit, pour compter le coup qui franchit le palier.
    /// `None` si rien n'a été lu autour.
    fn at(&self, time: u32) -> Option<u32> {
        let next = self.readings.partition_point(|(at, _)| *at < time);
        let near = |(at, _): &&(u32, u32)| at.abs_diff(time) <= MAX_GAP_MS;
        let after = self.readings.get(next).filter(near);
        let before = || self.readings[..next].last().filter(near);
        after.or_else(before).map(|(_, total)| *total)
    }
}

fn per_second(damage: u32, time_ms: u32) -> u32 {
    (f64::from(damage) * 1_000.0 / f64::from(time_ms)).round() as u32
}

struct ActiveRun {
    record: RunRecord,
    /// `None` avant la première lecture réussie.
    damage: Option<Damage>,
    targets: Vec<Target>,
    state: QuestState,
    last_weapon: Option<Weapon>,
    last_equipment: Option<Equipment>,
    last_elapsed: u32,
    lost_since: Option<u64>,
}

pub struct RunTracker {
    game_version: String,
    run: Option<ActiveRun>,
}

impl RunTracker {
    pub fn new(game_version: String) -> Self {
        Self {
            game_version,
            run: None,
        }
    }

    /// À appeler à chaque lecture. `now_ms` : heure du PC en millisecondes depuis 1970.
    pub fn update(&mut self, seen: &Observation, now_ms: u64) -> Vec<RunEvent> {
        let mut events = Vec::new();
        let quest = &seen.quest;
        match quest.state {
            QuestState::Invalid => return events,
            QuestState::NoQuest | QuestState::NotReady => {
                if let Some(run) = &mut self.run {
                    let since = *run.lost_since.get_or_insert(now_ms);
                    if now_ms.saturating_sub(since) >= LOST_AFTER_MS {
                        self.finish(RunResult::Interrupted, None, &mut events);
                    }
                }
                return events;
            }
            _ => {}
        }
        let (Some(quest_id), Some(elapsed)) = (quest.quest_id, quest.elapsed_ms) else {
            return events;
        };
        let elapsed = elapsed as u32;

        if quest.state == QuestState::InQuest {
            let is_another_quest = self.run.as_ref().is_some_and(|run| {
                run.record.quest_id != quest_id
                    || elapsed.saturating_add(TIMER_RESET_MS) < run.last_elapsed
            });
            if is_another_quest {
                self.finish(RunResult::Interrupted, None, &mut events);
            }
            if self.run.is_none() {
                self.start(quest, quest_id, elapsed, now_ms, &mut events);
            }
        }
        let Some(run) = &mut self.run else {
            return events;
        };
        run.lost_since = None;
        run.last_elapsed = elapsed;
        if run.state != quest.state {
            run.state = quest.state;
            events.push(RunEvent::State {
                state: quest.state,
                codes: quest.raw_codes,
            });
        }
        let result = match quest.state {
            QuestState::Cleared => Some(RunResult::Cleared),
            QuestState::Failed => Some(RunResult::Failed),
            QuestState::Abandoned => Some(RunResult::Abandoned),
            QuestState::Retrying => Some(RunResult::Retried),
            _ => None,
        };
        if !matches!(result, Some(RunResult::Abandoned | RunResult::Retried)) {
            run.track(seen, elapsed, &mut events);
        }
        if let Some(result) = result {
            self.finish(result, Some(elapsed), &mut events);
        }
        events
    }

    /// Le jeu s'est fermé.
    pub fn interrupt(&mut self) -> Vec<RunEvent> {
        let mut events = Vec::new();
        self.finish(RunResult::Interrupted, None, &mut events);
        events
    }

    /// La run en cours, décrite comme si elle s'interrompait maintenant.
    pub fn current(&self) -> Option<RunRecord> {
        self.run
            .as_ref()
            .map(|run| run.to_record(RunResult::Interrupted, None))
    }

    fn start(
        &mut self,
        quest: &QuestSnapshot,
        quest_id: i32,
        elapsed: u32,
        now_ms: u64,
        events: &mut Vec<RunEvent>,
    ) {
        let seen_from_start = elapsed <= START_WINDOW_MS;
        events.push(RunEvent::RunStarted {
            quest_id,
            seen_from_start,
        });
        self.run = Some(ActiveRun {
            record: RunRecord {
                format: FORMAT,
                game_version: self.game_version.clone(),
                started_at_ms: now_ms,
                quest_id,
                quest_origin: quest.origin,
                quest_level: quest.level,
                quest_strength: quest.strength,
                result: RunResult::Interrupted,
                final_ms: None,
                kill_ms: None,
                official_ms: None,
                seen_from_start,
                weapon: None,
                weapons_used: Vec::new(),
                players: None,
                equipment: None,
                damage: None,
                dps: None,
                first_hit_ms: None,
                uptime: None,
                monsters: Vec::new(),
                rejected_health_readings: 0,
            },
            damage: None,
            targets: Vec::new(),
            state: quest.state,
            last_weapon: None,
            last_equipment: None,
            last_elapsed: elapsed,
            lost_since: None,
        });
    }

    fn finish(&mut self, result: RunResult, official_ms: Option<u32>, events: &mut Vec<RunEvent>) {
        let Some(mut run) = self.run.take() else {
            return;
        };
        if result == RunResult::Cleared {
            for target in &mut run.targets {
                target.change(events, TargetTracker::confirm_success);
            }
        }
        events.push(RunEvent::RunFinished(run.to_record(result, official_ms)));
    }
}

impl ActiveRun {
    fn track(&mut self, seen: &Observation, elapsed: u32, events: &mut Vec<RunEvent>) {
        if let Some(weapon) = seen.weapon
            && self.last_weapon != Some(weapon)
        {
            self.last_weapon = Some(weapon);
            self.record.weapon.get_or_insert(weapon);
            if !self.record.weapons_used.contains(&weapon) {
                self.record.weapons_used.push(weapon);
            }
            events.push(RunEvent::Weapon { weapon });
        }
        if let Some(players) = seen.players
            && self.record.players.is_none_or(|most| players > most)
        {
            self.record.players = Some(players);
            events.push(RunEvent::Players { players });
        }
        // L'arme en main doit faire partie de l'équipement lu, sinon il n'est pas le bon
        // (équipement prêté par une quête d'arène, par exemple).
        if let (Some(equipment), Some(weapon)) = (&seen.equipment, seen.weapon)
            && equipment.has_weapon(weapon)
            && self.last_equipment.as_ref() != Some(equipment)
        {
            self.last_equipment = Some(equipment.clone());
            self.record
                .equipment
                .get_or_insert_with(|| equipment.clone());
            events.push(RunEvent::Equipment {
                equipment: equipment.clone(),
            });
        }
        if let Some(total) = seen.damage {
            self.track_damage(total, elapsed);
        }
        for monster in &seen.monsters {
            self.track_monster(monster, seen, elapsed, events);
        }
    }

    /// Mêmes règles que le DPS meter.
    fn track_damage(&mut self, total: f32, elapsed: u32) {
        let damage = self.damage.get_or_insert_with(|| Damage {
            total,
            // Déjà des dégâts : premier coup inconnu, on compte depuis le début.
            first_hit: if total > 0.0 { 0 } else { elapsed },
            last_read: elapsed,
            readings: Vec::new(),
            activity: if total <= 0.0 {
                Some(Activity::default())
            } else {
                // Une quête de terrain part d'un coup donné au monstre : c'est le premier.
                (elapsed <= START_WINDOW_MS).then(|| {
                    let mut activity = Activity::default();
                    activity.hit(elapsed);
                    activity
                })
            },
        });
        damage.last_read = elapsed;
        // Une lecture ratée ne doit pas faire retomber les dégâts à zéro.
        if total > 0.0 {
            if damage.total <= 0.0 {
                damage.first_hit = elapsed;
            }
            if total > damage.total
                && let Some(activity) = &mut damage.activity
            {
                activity.hit(elapsed);
            }
            damage.total = total;
        }
        if total > 0.0 || damage.total <= 0.0 {
            damage.readings.push((elapsed, damage.total()));
        }
    }

    fn track_monster(
        &mut self,
        monster: &Monster,
        seen: &Observation,
        elapsed: u32,
        events: &mut Vec<RunEvent>,
    ) {
        let Some(key) = monster.target_key else {
            return;
        };
        let known = self
            .targets
            .iter()
            .position(|target| target.record.target_key == key);
        let index = match known {
            Some(index) => index,
            None if seen.targets.contains(&key) => {
                events.push(RunEvent::TargetFound {
                    target_key: key,
                    id: monster.id,
                    role_id: monster.role_id,
                    legendary_id: monster.legendary_id,
                });
                self.targets.push(Target::new(key, monster));
                self.targets.len() - 1
            }
            None => return,
        };
        let target = &mut self.targets[index];
        if target.address != monster.address {
            // Même clé à une autre adresse : le monstre a été rechargé, sauf si l'ancien est là.
            let old_is_present = seen
                .monsters
                .iter()
                .any(|other| other.address == target.address && other.target_key == Some(key));
            if old_is_present {
                return;
            }
            target.address = monster.address;
        }
        match monster.health.filter(|health| health.is_plausible()) {
            Some(health) if target.last_health != Some((health.current, health.max)) => {
                target.last_health = Some((health.current, health.max));
                events.push(RunEvent::Health {
                    target_key: key,
                    current: health.current,
                    max: health.max,
                });
            }
            Some(_) => {}
            None => self.record.rejected_health_readings += 1,
        }
        target.change(events, |tracker| tracker.update(elapsed, monster));
    }

    fn to_record(&self, result: RunResult, official_ms: Option<u32>) -> RunRecord {
        let mut monsters: Vec<_> = self.targets.iter().map(Target::to_record).collect();
        let cleared = result == RunResult::Cleared;
        // Entre deux monstres, tous ceux déjà vus sont morts mais la chasse continue.
        let more_to_come =
            self.record.is_by_monster() && !cleared && monsters.len() < HERO_MONSTERS.len();
        // Temps du dernier monstre, seulement si tous ont une fin confirmée.
        let kill_ms = monsters
            .iter()
            .map(|monster| monster.splits.end)
            .collect::<Option<Vec<_>>>()
            .and_then(|ends| ends.into_iter().max())
            .filter(|_| !more_to_come);
        // Sans aucun dégât, on ne sait pas si la lecture a marché.
        let damage = self.damage.as_ref().filter(|damage| damage.total > 0.0);
        let kill = kill_ms.filter(|_| cleared);
        if let Some(damage) = damage {
            for monster in &mut monsters {
                let at = |split: Option<u32>| {
                    // Le jeu peut compter le dernier coup un peu après la mort.
                    if split.is_some() && split == kill {
                        Some(damage.total())
                    } else {
                        damage.at(split?)
                    }
                };
                // Sans lecture autour du palier, des coups ont pu manquer.
                let active_at = |split: Option<u32>| {
                    at(split)?;
                    Some(damage.activity.as_ref()?.active_until(split?))
                };
                monster.damage_at_splits = Some(monster.splits.all().map(at));
                monster.active_at_splits = Some(monster.splits.all().map(active_at));
                if let Some(phases) = &mut monster.phases {
                    phases.damage = Some(phases.times.map(at));
                    phases.active = Some(phases.times.map(active_at));
                }
            }
        }
        RunRecord {
            result,
            damage: damage.map(Damage::total),
            dps: damage.map(|damage| damage.average(kill)),
            first_hit_ms: damage.map(|damage| damage.first_hit),
            uptime: damage.and_then(|damage| {
                let activity = damage.activity.as_ref()?;
                activity.uptime(kill.unwrap_or(damage.last_read))
            }),
            final_ms: cleared.then_some(kill_ms.or(official_ms)).flatten(),
            kill_ms,
            official_ms,
            monsters,
            ..self.record.clone()
        }
    }
}

impl Target {
    fn new(target_key: i32, monster: &Monster) -> Self {
        Self {
            address: monster.address,
            record: MonsterRecord {
                target_key,
                id: monster.id,
                role_id: monster.role_id,
                legendary_id: monster.legendary_id,
                max_health: None,
                outcome: None,
                splits: SplitTimes::default(),
                damage_at_splits: None,
                active_at_splits: None,
                phases: None,
            },
            tracker: TargetTracker::default(),
            last_health: None,
        }
    }

    /// Modifie le suivi et signale les paliers qui viennent d'apparaître.
    fn change(&mut self, events: &mut Vec<RunEvent>, action: impl FnOnce(&mut TargetTracker)) {
        let before = self.to_record().times();
        action(&mut self.tracker);
        let after = self.to_record().times();
        let names = self.record.split_names();
        for ((name, before), after) in names.iter().zip(before).zip(after) {
            if let Some(time_ms) = after
                && before != after
            {
                events.push(RunEvent::Split {
                    target_key: self.record.target_key,
                    name,
                    time_ms,
                });
            }
        }
    }

    fn to_record(&self) -> MonsterRecord {
        MonsterRecord {
            max_health: self.tracker.max_health(),
            outcome: self.tracker.outcome(),
            splits: self.tracker.splits(),
            phases: self.record.has_phases().then(|| Phases {
                times: self.tracker.phases(),
                damage: None,
                active: None,
            }),
            ..self.record.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equipment::tests::sample;
    use crate::splits::tests::monster;

    const ALIVE: MonsterStatus = MonsterStatus::Alive;
    const DEAD: MonsterStatus = MonsterStatus::Dead;

    fn seen(state: QuestState, elapsed: u32, monsters: Vec<Monster>) -> Observation {
        Observation {
            quest: QuestSnapshot {
                state,
                quest_id: Some(76),
                origin: Some(0),
                level: Some(4),
                strength: None,
                elapsed_ms: Some(elapsed as f32),
                raw_codes: Some((0, 0)),
            },
            targets: vec![7, 8],
            monsters,
            weapon: Some(Weapon::GreatSword),
            players: Some(1),
            equipment: None,
            damage: None,
        }
    }

    fn hunting(elapsed: u32, percent: f32) -> Observation {
        seen(QuestState::InQuest, elapsed, vec![monster(percent, ALIVE)])
    }

    /// Joue des observations toutes les 20 ms et renvoie les runs terminées.
    fn play(tracker: &mut RunTracker, steps: &[Observation]) -> Vec<RunRecord> {
        let mut runs = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            for event in tracker.update(step, 1_000 + index as u64 * 20) {
                if let RunEvent::RunFinished(run) = event {
                    runs.push(run);
                }
            }
        }
        runs
    }

    fn tracker() -> RunTracker {
        RunTracker::new("1.43.0.0".to_owned())
    }

    fn full_hunt() -> Vec<Observation> {
        vec![
            hunting(100, 100.0),
            hunting(1_000, 74.0),
            hunting(1_020, 74.0),
            hunting(1_900, 50.0),
            hunting(1_920, 50.0),
            hunting(2_800, 20.0),
            hunting(2_820, 20.0),
            seen(QuestState::Cleared, 3_000, vec![monster(0.0, DEAD)]),
        ]
    }

    #[test]
    fn a_full_hunt_has_four_times() {
        let runs = play(&mut tracker(), &full_hunt());
        let [run] = runs.as_slice() else {
            panic!("une seule run attendue : {runs:?}")
        };
        assert_eq!(run.result, RunResult::Cleared);
        assert_eq!(
            run.times(),
            Some([1_000, 1_900, 2_800, 3_000].map(Some).to_vec())
        );
        assert_eq!(run.final_ms, Some(3_000));
        assert_eq!(run.official_ms, Some(3_000));
        assert_eq!(run.monsters[0].max_health, Some(1_000.0));
        assert_eq!(run.weapon, Some(Weapon::GreatSword));
        assert_eq!(run.players, Some(1));
        assert!(run.seen_from_start);
    }

    #[test]
    fn investigations_are_compared_by_difficulty() {
        let mut pb = play(&mut tracker(), &full_hunt()).remove(0);
        pb.quest_origin = Some(INVESTIGATION);
        pb.quest_level = Some(6);
        pb.quest_strength = Some(5);

        let mut same = pb.clone();
        same.quest_id += 1;
        assert!(best_run(std::slice::from_ref(&pb), &same).is_some());

        for (level, strength) in [
            (Some(5), Some(5)),
            (None, Some(5)),
            (Some(6), Some(4)),
            (Some(6), None),
        ] {
            let other = RunRecord {
                quest_level: level,
                quest_strength: strength,
                ..pb.clone()
            };
            assert_eq!(best_run(std::slice::from_ref(&pb), &other), None);
        }

        let mut other = pb.clone();
        other.monsters[0].legendary_id += 1;
        assert_eq!(best_run(std::slice::from_ref(&pb), &other), None);
    }

    #[test]
    fn the_end_screen_does_not_count() {
        let mut steps = full_hunt();
        let end = steps.len() - 1;
        steps[end] = seen(QuestState::InQuest, 3_000, vec![monster(0.0, DEAD)]);
        steps.push(seen(QuestState::Cleared, 23_000, vec![monster(0.0, DEAD)]));
        let runs = play(&mut tracker(), &steps);
        assert_eq!(runs[0].kill_ms, Some(3_000));
        assert_eq!(runs[0].final_ms, Some(3_000));
        assert_eq!(runs[0].official_ms, Some(23_000));
    }

    #[test]
    fn dps_counts_from_the_first_hit_to_the_kill() {
        let hit = |elapsed, percent, damage| Observation {
            damage,
            ..hunting(elapsed, percent)
        };
        let mut steps = vec![
            hit(100, 100.0, Some(0.0)),
            hit(2_000, 90.0, Some(50.0)),
            hit(8_000, 10.0, Some(9_000.0)),
            // Lectures ratées ou absentes : on garde la dernière bonne.
            hit(8_100, 10.0, Some(0.0)),
            hit(8_120, 10.0, None),
        ];
        let stopped = seen(QuestState::Abandoned, 8_200, vec![]);
        let abandoned = play(&mut tracker(), &[&steps[..], &[stopped]].concat()).remove(0);
        assert_eq!(
            (abandoned.damage, abandoned.dps),
            (Some(9_000), Some(1_475))
        );

        // L'écran de fin de 20 secondes ne fait pas baisser le chiffre.
        let dead = |state| Observation {
            damage: Some(10_000.0),
            ..seen(state, 12_000, vec![monster(0.0, DEAD)])
        };
        steps.push(dead(QuestState::InQuest));
        let mut end = dead(QuestState::InQuest);
        end.quest.elapsed_ms = Some(32_000.0);
        steps.push(end.clone());
        end.quest.state = QuestState::Cleared;
        end.damage = None;
        steps.push(end);
        let run = play(&mut tracker(), &steps).remove(0);
        assert_eq!((run.damage, run.dps), (Some(10_000), Some(1_000)));
        // Jamais lus : rien d'inventé.
        let run = play(&mut tracker(), &full_hunt()).remove(0);
        assert_eq!((run.damage, run.dps), (None, None));
    }

    #[test]
    fn each_segment_has_its_own_dps() {
        let hit = |elapsed, percent, damage| Observation {
            damage,
            ..hunting(elapsed, percent)
        };
        let mut steps = vec![
            hit(100, 100.0, Some(0.0)),
            hit(1_000, 95.0, Some(50.0)),
            hit(4_980, 80.0, Some(1_900.0)),
            // Le palier est vu avant la lecture des dégâts qui suit.
            hit(5_000, 75.0, None),
            hit(5_060, 75.0, Some(2_000.0)),
            hit(5_500, 70.0, Some(2_100.0)),
            hit(6_400, 60.0, None),
        ];
        // Deux paliers d'un coup : pas de chiffre pour un segment sans durée.
        for elapsed in [7_000, 7_020] {
            steps.push(hit(elapsed, 20.0, Some(6_000.0)));
        }
        steps.push(hit(8_900, 5.0, Some(9_000.0)));
        let dead = |elapsed, damage| Observation {
            damage,
            ..seen(QuestState::InQuest, elapsed, vec![monster(0.0, DEAD)])
        };
        // Dernier coup compté par le jeu après la mort.
        steps.push(dead(9_000, Some(9_000.0)));
        steps.push(dead(9_100, Some(10_000.0)));
        steps.push(seen(QuestState::Cleared, 9_200, vec![monster(0.0, DEAD)]));
        let mut run = play(&mut tracker(), &steps).remove(0);
        let monster = &run.monsters[0];
        assert_eq!(
            monster.damage_at_splits,
            Some([2_000, 6_000, 6_000, 10_000].map(Some))
        );
        assert_eq!(
            run.segment_dps(monster),
            [Some(500), Some(2_000), None, Some(2_000)]
        );
        // La moyenne reste celle de toute la quête.
        assert_eq!((run.first_hit_ms, run.dps), (Some(1_000), Some(1_250)));

        // Rien de lu autour du palier : aucun chiffre inventé.
        for step in &mut steps[5..9] {
            step.damage = None;
        }
        for step in &mut steps[3..5] {
            step.damage = None;
        }
        steps[2].damage = None;
        let blind = play(&mut tracker(), &steps).remove(0);
        assert_eq!(blind.segment_dps(&blind.monsters[0]), [None; 4]);
        // Journal d'avant, ou données absurdes venues d'un ami.
        run.monsters[0].damage_at_splits = Some([Some(9), Some(5), None, Some(u32::MAX)]);
        assert_eq!(
            run.segment_dps(&run.monsters[0]),
            [Some(2), None, None, None]
        );
        run.monsters[0].damage_at_splits = None;
        assert_eq!(run.segment_dps(&run.monsters[0]), [None; 4]);
    }

    #[test]
    fn the_uptime_stops_three_seconds_after_a_hit() {
        let hit = |elapsed, percent, damage: f32| Observation {
            damage: Some(damage),
            ..hunting(elapsed, percent)
        };
        let dead = Observation {
            damage: Some(900.0),
            ..seen(QuestState::InQuest, 21_000, vec![monster(0.0, DEAD)])
        };
        let mut steps = vec![
            hit(100, 100.0, 0.0),
            hit(1_000, 90.0, 100.0),
            hit(4_000, 80.0, 200.0),
            // Une lecture sans nouveau dégât n'est pas un coup.
            hit(6_000, 76.0, 200.0),
            hit(10_980, 76.0, 200.0),
            hit(11_000, 74.0, 300.0),
            hit(11_020, 74.0, 300.0),
            hit(14_000, 60.0, 400.0),
            hit(17_000, 60.0, 500.0),
            hit(20_000, 60.0, 600.0),
            dead.clone(),
        ];
        // L'écran de fin ne fait pas baisser le chiffre.
        let mut end = dead;
        end.quest.elapsed_ms = Some(60_000.0);
        end.quest.state = QuestState::Cleared;
        steps.push(end.clone());
        let mut run = play(&mut tracker(), &steps).remove(0);
        // Actif de 1 à 7 s puis de 11 à 21 s, sur 20 s.
        assert_eq!(run.uptime, Some(80));
        let uptime = |run: &RunRecord| run.segment_uptime(&run.monsters[0]);
        assert_eq!(uptime(&run)[0], Some(60));
        assert_eq!(run.monsters[0].active_at_splits.unwrap()[3], Some(16_000));
        // Journal d'avant, ou données absurdes.
        run.monsters[0].active_at_splits = Some([Some(u32::MAX), Some(1), None, Some(5)]);
        assert_eq!(uptime(&run), [Some(100), None, None, None]);
        run.monsters[0].active_at_splits = None;
        assert_eq!(uptime(&run), [None; 4]);

        // Quête de terrain : elle commence par un coup.
        let mut field = steps.clone();
        field[0].damage = Some(50.0);
        let field = play(&mut tracker(), &field).remove(0);
        assert_eq!((field.first_hit_ms, field.uptime), (Some(0), Some(81)));
        assert_eq!(uptime(&field)[0], Some(63));

        // Lancé en cours de chasse : le début manque, donc pas de chiffre.
        let late = play(&mut tracker(), &steps[2..]).remove(0);
        assert!(late.dps.is_some());
        assert_eq!((late.uptime, uptime(&late)), (None, vec![None; 4]));
    }

    #[test]
    fn gogmazios_is_split_by_phase() {
        let step = |elapsed, percent, damage| {
            let mut step = hunting(elapsed, percent);
            step.monsters[0].id = GOGMAZIOS;
            step.damage = Some(damage);
            step
        };
        let mut steps = vec![step(900, 100.0, 0.0), step(1_000, 99.0, 10.0)];
        for (elapsed, percent, damage) in [
            (3_000, 86.9, 2_000.0),
            (5_000, 74.0, 3_000.0),
            (7_000, 43.1, 6_000.0),
            (9_000, 20.0, 9_000.0),
        ] {
            // Une lecture juste avant : le passage est observé.
            let (before, total) = steps.last().map_or((100.0, 0.0), |last| {
                let health = last.monsters[0].health.unwrap();
                (health.current * 100.0 / health.max, last.damage.unwrap())
            });
            steps.push(step(elapsed - 20, before, total));
            steps.push(step(elapsed, percent, damage));
            steps.push(step(elapsed + 20, percent, damage));
        }
        let mut dead = monster(0.0, DEAD);
        dead.id = GOGMAZIOS;
        steps.push(Observation {
            damage: Some(10_000.0),
            ..seen(QuestState::Cleared, 9_500, vec![dead])
        });
        let mut run = play(&mut tracker(), &steps).remove(0);
        assert_eq!(run.times(), Some([3_000, 7_000, 9_500].map(Some).to_vec()));
        assert_eq!(
            run.segment_dps(&run.monsters[0]),
            [Some(1_000), Some(1_000), Some(1_600)]
        );
        assert_eq!(run.segment_uptime(&run.monsters[0]), [Some(100); 3]);
        // Les anciens paliers restent dans le fichier, pour les versions d'avant.
        assert_eq!(run.monsters[0].splits.hp75, Some(5_000));

        // Journal d'avant : 46,5 % est tombé en même temps que 50 %, 87 % n'a pas de dégâts.
        run.monsters[0].phases.as_mut().unwrap().damage = None;
        assert_eq!(run.segment_dps(&run.monsters[0]), [None, None, Some(1_600)]);
    }

    #[test]
    fn a_result_screen_that_stays_open_saves_only_one_run() {
        let mut steps = full_hunt();
        steps.push(steps[steps.len() - 1].clone());
        steps.push(steps[steps.len() - 1].clone());
        assert_eq!(play(&mut tracker(), &steps).len(), 1);
    }

    #[test]
    fn failed_and_abandoned_runs_have_no_final_time() {
        for (state, result) in [
            (QuestState::Failed, RunResult::Failed),
            (QuestState::Abandoned, RunResult::Abandoned),
            (QuestState::Retrying, RunResult::Retried),
        ] {
            let steps = [hunting(100, 100.0), seen(state, 500, vec![])];
            let runs = play(&mut tracker(), &steps);
            assert_eq!(runs[0].result, result);
            assert_eq!(runs[0].final_ms, None);
            assert_eq!(best_run(&runs, &runs[0]), None);
        }
    }

    #[test]
    fn a_short_loading_does_not_stop_the_run() {
        let mut steps = full_hunt();
        let mut loading = seen(QuestState::NotReady, 0, vec![]);
        loading.quest.quest_id = None;
        loading.quest.elapsed_ms = None;
        steps.insert(3, loading.clone());
        steps.insert(3, seen(QuestState::Invalid, 0, vec![monster(0.0, DEAD)]));
        let runs = play(&mut tracker(), &steps);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].monsters[0].splits.hp50, Some(1_900));

        let mut tracker = tracker();
        tracker.update(&hunting(100, 100.0), 0);
        assert!(tracker.update(&loading, 1_000).is_empty());
        let events = tracker.update(&loading, 4_000);
        assert!(matches!(
            &events[..],
            [RunEvent::RunFinished(run)] if run.result == RunResult::Interrupted
        ));
    }

    #[test]
    fn closing_the_game_saves_an_interrupted_run() {
        let mut tracker = tracker();
        assert!(tracker.interrupt().is_empty());
        tracker.update(&hunting(100, 100.0), 0);
        assert_eq!(tracker.interrupt().len(), 1);
        assert_eq!(tracker.current(), None);
    }

    #[test]
    fn a_new_quest_without_a_result_starts_a_new_run() {
        let steps = [hunting(60_000, 40.0), hunting(100, 100.0)];
        let mut tracker = tracker();
        let runs = play(&mut tracker, &steps);
        assert_eq!(runs[0].result, RunResult::Interrupted);
        assert!(!runs[0].seen_from_start);
        assert!(tracker.current().unwrap().seen_from_start);
    }

    #[test]
    fn changing_weapon_keeps_the_starting_one() {
        let mut steps = full_hunt();
        steps[3].weapon = Some(Weapon::Bow);
        steps[4].weapon = None;
        let run = &play(&mut tracker(), &steps)[0];
        assert_eq!(run.weapon, Some(Weapon::GreatSword));
        assert_eq!(run.weapons_used, [Weapon::GreatSword, Weapon::Bow]);
    }

    #[test]
    fn the_starting_equipment_is_saved() {
        let mut changed = sample();
        changed.0[1].jewels[0] = None;
        let mut steps = full_hunt();
        for step in &mut steps {
            step.weapon = Some(Weapon::DualBlades);
            step.equipment = Some(sample());
        }
        steps[4].equipment = Some(changed);
        let run = &play(&mut tracker(), &steps)[0];
        assert_eq!(run.equipment, Some(sample()));

        // L'arme en main n'est pas dans cet équipement : il n'est pas enregistré.
        for step in &mut steps {
            step.weapon = Some(Weapon::Hammer);
        }
        assert_eq!(play(&mut tracker(), &steps)[0].equipment, None);
    }

    #[test]
    fn several_monsters_keep_their_own_splits() {
        let second = |percent, status| Monster {
            address: 2,
            id: 3,
            target_key: Some(8),
            ..monster(percent, status)
        };
        let steps = [
            seen(
                QuestState::InQuest,
                100,
                vec![monster(100.0, ALIVE), second(100.0, ALIVE)],
            ),
            seen(
                QuestState::InQuest,
                500,
                vec![monster(0.0, DEAD), second(100.0, ALIVE)],
            ),
            seen(
                QuestState::InQuest,
                520,
                vec![monster(0.0, DEAD), second(100.0, ALIVE)],
            ),
            // Le premier monstre a disparu quand le second meurt.
            seen(QuestState::Cleared, 900, vec![second(0.0, DEAD)]),
        ];
        let run = &play(&mut tracker(), &steps)[0];
        assert_eq!(run.times(), None);
        assert_eq!(run.monsters[0].splits.end, Some(500));
        assert_eq!(run.monsters[1].splits.end, Some(900));
        assert_eq!(run.final_ms, Some(900));
    }

    #[test]
    fn other_monsters_on_the_map_are_ignored() {
        let mut wild = monster(10.0, DEAD);
        wild.address = 3;
        wild.target_key = Some(99);
        let mut steps = full_hunt();
        for step in &mut steps {
            step.monsters.insert(0, wild);
        }
        let run = &play(&mut tracker(), &steps)[0];
        assert_eq!(run.monsters.len(), 1);
        assert_eq!(run.final_ms, Some(3_000));
    }

    #[test]
    fn a_reloaded_monster_keeps_its_splits() {
        let mut steps = full_hunt();
        for step in &mut steps[4..] {
            step.monsters[0].address = 0xBEEF;
        }
        let run = &play(&mut tracker(), &steps)[0];
        assert_eq!(run.monsters.len(), 1);
        assert_eq!(run.monsters[0].splits.hp50, Some(1_900));
    }

    fn run_with(final_ms: u32, hp75: u32) -> RunRecord {
        let mut run = play(&mut tracker(), &full_hunt()).remove(0);
        run.final_ms = Some(final_ms);
        run.monsters[0].splits.hp75 = Some(hp75);
        run
    }

    #[test]
    fn the_pb_is_the_best_final_time_not_the_best_splits() {
        let runs = [
            run_with(3_000, 500),
            run_with(2_500, 900),
            run_with(2_800, 100),
        ];
        let best = best_run(&runs, &runs[0]).unwrap();
        assert_eq!(best.final_ms, Some(2_500));
        assert_eq!(best.monsters[0].splits.hp75, Some(900));
    }

    #[test]
    fn only_comparable_successful_runs_count() {
        let like = run_with(3_000, 500);
        let changes: [fn(&mut RunRecord); 9] = [
            |run| run.quest_id = 77,
            |run| run.monsters[0].id = 20,
            |run| run.monsters[0].role_id = 3,
            |run| run.monsters[0].legendary_id = 1,
            |run| run.weapon = Some(Weapon::Bow),
            |run| run.weapon = None,
            |run| run.players = Some(2),
            |run| run.result = RunResult::Failed,
            |run| run.monsters.clear(),
        ];
        for (index, change) in changes.iter().enumerate() {
            let mut other = run_with(1, 1);
            change(&mut other);
            assert_eq!(best_run(&[other], &like), None, "changement {index}");
        }
        assert!(best_run(&[run_with(1, 1)], &like).is_some());
    }

    /// « Proof of a Hero » : (monstre, % de PV) pour chaque monstre présent.
    fn heroes(state: QuestState, elapsed: u32, present: &[(i32, f32)]) -> Observation {
        let monsters = present.iter().map(|&(id, percent)| Monster {
            address: id as u64,
            id,
            target_key: Some(id),
            ..monster(percent, if percent > 0.0 { ALIVE } else { DEAD })
        });
        let mut seen = seen(state, elapsed, monsters.collect());
        seen.quest.quest_id = Some(PROOF_OF_A_HERO);
        seen.targets = HERO_MONSTERS.to_vec();
        seen.damage = Some(elapsed as f32);
        seen
    }

    #[test]
    fn each_hero_death_is_a_split_on_the_quest_timer() {
        const IN: QuestState = QuestState::InQuest;
        let mut tracker = tracker();
        let first = [
            heroes(IN, 100, &[(23, 100.0)]),
            heroes(IN, 2_000, &[(23, 20.0), (24, 100.0)]),
            // Uth Duna prend un coup perdu avant la mort de Rey Dau : sans effet sur les temps.
            heroes(IN, 2_500, &[(23, 10.0), (24, 99.0)]),
            heroes(IN, 3_000, &[(23, 0.0), (24, 98.0)]),
            heroes(IN, 3_020, &[(23, 0.0), (24, 98.0)]),
            heroes(IN, 5_000, &[(24, 0.0)]),
            heroes(IN, 5_020, &[(24, 0.0)]),
        ];
        assert!(play(&mut tracker, &first).is_empty());
        let now = tracker.current().unwrap();
        assert_eq!(
            now.times(),
            Some(vec![Some(3_000), Some(5_000), None, None])
        );
        // Tous les monstres déjà vus sont morts, mais la chasse continue.
        assert_eq!(now.kill_ms, None);

        let last = [
            heroes(IN, 6_000, &[(25, 60.0), (27, 100.0)]),
            // Arkveld meurt avant Nu Udra : les temps se suivent quand même.
            heroes(IN, 8_000, &[(25, 10.0), (27, 0.0)]),
            heroes(IN, 8_020, &[(25, 10.0), (27, 0.0)]),
            heroes(QuestState::Cleared, 9_500, &[(25, 0.0)]),
        ];
        let run = play(&mut tracker, &last).remove(0);
        let ends = [3_000, 5_000, 8_000, 9_500].map(Some).to_vec();
        assert_eq!(run.times(), Some(ends));
        assert_eq!(run.hero_monsters().map(|(id, _)| id), [23, 24, 27, 25]);
        assert_eq!((run.kill_ms, run.final_ms), (Some(9_500), Some(9_500)));
        // Les dégâts du test valent le chrono : 1 000 par seconde partout.
        assert_eq!(run.hero_dps(), [Some(1_000); 4]);

        // Un seul monstre vu suffit pour comparer. Quête rejointe après la mort de Rey Dau : sa
        // place reste vide.
        let mut late = run.clone();
        late.monsters.remove(0);
        assert!(late.is_comparable_to(&run));
        assert_eq!(late.times().unwrap()[..2], [None, Some(5_000)]);
    }
}
