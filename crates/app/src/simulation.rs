//! Fausse chasse pour vérifier l'overlay sans le jeu. Seulement dans la version d'essai,
//! avec `ZEK_SIMULATE=1` et un dossier `ZEK_LOGS` à part. `ZEK_SIMULATE=repeat` enchaîne des
//! chasses courtes, avec assez d'attente pour que l'overlay se cache entre deux.

use std::thread;
use std::time::{Duration, Instant};

use game_reader::{
    Clock, Health, Monster, MonsterStatus, Observation, QuestSnapshot, QuestState, RunTracker,
    Weapon,
};

use crate::recorder::Recorder;

/// Durée de la chasse, en secondes du faux chrono.
const GAME: f32 = 200.0;

pub fn run(mut recorder: Recorder) {
    let mut tracker = RunTracker::new("simulation".to_owned());
    let repeat = std::env::var_os("ZEK_SIMULATE").is_some_and(|value| value == "repeat");
    // Durée réelle de la chasse et délai entre deux, en secondes.
    let (real, period) = if repeat {
        (4.0, 40.0)
    } else {
        (20.0, f32::MAX)
    };
    let start = Instant::now();
    loop {
        let seconds = start.elapsed().as_secs_f32() % period - 3.0;
        let progress = seconds / real;
        let state = match progress {
            ..0.0 => QuestState::NoQuest,
            ..1.0 => QuestState::InQuest,
            ..1.1 => QuestState::Cleared,
            _ => QuestState::NoQuest,
        };
        let in_quest = state != QuestState::NoQuest;
        let current = (7_389.2 * (1.0 - progress)).max(0.0);
        let seen = Observation {
            quest: QuestSnapshot {
                state,
                quest_id: in_quest.then_some(93),
                elapsed_ms: in_quest.then_some(progress.min(1.0) * GAME * 1_000.0),
                origin: in_quest.then_some(2),
                level: in_quest.then_some(2),
                strength: None,
                raw_codes: None,
            },
            targets: vec![1],
            monsters: vec![Monster {
                address: 1,
                id: 26,
                role_id: 0,
                legendary_id: 0,
                target_key: Some(1),
                health: Some(Health {
                    current,
                    max: 7_389.2,
                }),
                status: Some(if progress < 1.0 {
                    MonsterStatus::Alive
                } else {
                    MonsterStatus::Dead
                }),
            }],
            weapon: Some(Weapon::DualBlades),
            players: Some(1),
            equipment: None,
        };
        recorder.tick(&mut tracker, &seen, Clock::now());
        thread::sleep(Duration::from_millis(20));
    }
}
