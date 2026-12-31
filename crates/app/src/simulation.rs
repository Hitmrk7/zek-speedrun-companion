//! Fausse chasse pour vérifier l'overlay sans le jeu. Seulement dans la version d'essai,
//! avec `ZEK_SIMULATE=1` et un dossier `ZEK_LOGS` à part. `ZEK_SIMULATE=repeat` enchaîne des
//! chasses courtes, avec assez d'attente pour que l'overlay se cache entre deux.
//! `ZEK_SIMULATE=gogmazios` montre un monstre à phases, et `hero` quatre monstres, parfois deux à
//! la fois.

use std::thread;
use std::time::{Duration, Instant};

use game_reader::{
    Ailment, Clock, Gauge, Health, MemberName, Monster, MonsterDetails, MonsterStatus, Observation,
    Part, PartKind, Party, PartyMember, QuestSnapshot, QuestState, RunTracker, Weapon,
};

use crate::recorder::Recorder;

/// Durée de la chasse, en secondes du faux chrono.
const GAME: f32 = 200.0;

pub fn run(mut recorder: Recorder) {
    let mut tracker = RunTracker::new("simulation".to_owned());
    recorder.set_game_open(true);
    let repeat = std::env::var_os("ZEK_SIMULATE").is_some_and(|value| value == "repeat");
    let gogmazios = std::env::var_os("ZEK_SIMULATE").is_some_and(|value| value == "gogmazios");
    let hero = std::env::var_os("ZEK_SIMULATE").is_some_and(|value| value == "hero");
    // Quête, monstre et PV.
    let (quest_id, id, max) = if gogmazios {
        (584, 12, 410_000.0)
    } else if hero {
        (579, 23, 98_550.0)
    } else {
        (93, 26, 7_389.2)
    };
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
        let current = (max * (1.0 - progress)).max(0.0);
        let seen = Observation {
            quest: QuestSnapshot {
                state,
                quest_id: in_quest.then_some(quest_id),
                elapsed_ms: in_quest.then_some(progress.min(1.0) * GAME * 1_000.0),
                origin: in_quest.then_some(2),
                level: in_quest.then_some(2),
                strength: None,
                raw_codes: None,
            },
            targets: vec![1, 23, 24, 25, 27],
            monsters: if hero {
                heroes(progress)
            } else {
                vec![
                    Monster {
                        address: 1,
                        id,
                        role_id: 0,
                        legendary_id: 0,
                        target_key: Some(1),
                        health: Some(Health { current, max }),
                        status: Some(if progress < 1.0 {
                            MonsterStatus::Alive
                        } else {
                            MonsterStatus::Dead
                        }),
                    },
                    Monster {
                        address: 2,
                        id: 5,
                        role_id: 0,
                        legendary_id: 1,
                        target_key: Some(2),
                        health: Some(Health {
                            current: 9_500.0,
                            max: 10_000.0,
                        }),
                        status: Some(MonsterStatus::Alive),
                    },
                ]
            },
            weapon: Some(Weapon::DualBlades),
            players: Some(1),
            equipment: None,
            damage: in_quest.then_some(own_damage(progress)),
        };
        recorder.tick(&mut tracker, &seen, Clock::now());
        recorder.draw_bar(&seen, |_| {
            vec![
                details(progress),
                MonsterDetails {
                    size: Some(120),
                    ..MonsterDetails::default()
                },
            ]
        });
        recorder.draw_meter(&seen, || Ok(party(progress)));
        thread::sleep(Duration::from_millis(20));
    }
}

/// Arrivée et mort de chaque monstre. Deux fois deux à la fois, et un trou entre deux.
fn heroes(progress: f32) -> Vec<Monster> {
    let fights = [
        (23, 0.0, 0.3),
        (24, 0.05, 0.4),
        (25, 0.45, 0.75),
        (27, 0.6, 1.0),
    ];
    let present = fights.into_iter().filter(|(_, from, _)| progress >= *from);
    present
        .map(|(id, from, to)| {
            // Le premier coup arrive un peu après le monstre.
            let done = ((progress - from - 0.03) / (to - from - 0.03)).clamp(0.0, 1.0);
            Monster {
                address: id as u64,
                id,
                role_id: 0,
                legendary_id: 2,
                target_key: Some(id),
                health: Some(Health {
                    current: 100_000.0 * (1.0 - done),
                    max: 100_000.0,
                }),
                status: Some(if done < 1.0 {
                    MonsterStatus::Alive
                } else {
                    MonsterStatus::Dead
                }),
            }
        })
        .collect()
}

/// Le joueur tape de plus en plus fort : chaque segment a un DPS différent. Il s'arrête 30 secondes
/// en milieu de chasse, pour l'uptime.
fn own_damage(progress: f32) -> f32 {
    let resting = (0.4..0.55).contains(&progress);
    let done = if resting { 0.4 } else { progress };
    40_000.0 * done.clamp(0.0, 1.0).powf(1.5)
}

/// Deux joueurs et un chasseur de soutien. Le premier change en cours de chasse.
fn party(progress: f32) -> Party {
    let done = progress.clamp(0.0, 1.0);
    let member = |key: u64, name, weapon, rank: Option<i32>, damage| PartyMember {
        key,
        name,
        is_self: key == 1,
        slot: rank.map(|_| key as i32 - 1),
        weapon: Some(weapon),
        rank,
        damage,
        attack: rank.map(|_| 210.0 + key as f32 * 10.0),
        element: rank.map(|_| (key - 1) as f32 * 300.0),
        affinity: rank.map(|_| 15.0),
    };
    let player = |name: &str| MemberName::Player(name.to_owned());
    Party {
        members: vec![
            member(
                1,
                player("Zek"),
                Weapon::LongSword,
                Some(95),
                own_damage(progress),
            ),
            member(
                2,
                player("Example Hunter"),
                Weapon::Bow,
                Some(212),
                26_000.0 * done.sqrt(),
            ),
            member(
                3,
                MemberName::Support(9),
                Weapon::Hammer,
                None,
                9_000.0 * done,
            ),
        ],
        stage: Some(3),
        deaths: Some((1, 3)),
    }
}

/// Le joueur verrouille le monstre au bout d'un moment, puis le monstre s'énerve.
fn details(progress: f32) -> MonsterDetails {
    let gauge = |current, max| Some(Gauge { current, max });
    let rage = 60.0 * (0.75 - progress) / 0.35;
    let enraged = (0.0..60.0).contains(&rage);
    let ailment = |id, buildup| Ailment {
        id,
        active: false,
        buildup: gauge(buildup, 100.0),
        timer: None,
    };
    MonsterDetails {
        targeted: progress > 0.1,
        stamina: gauge(100.0 - 60.0 * progress.clamp(0.0, 1.0), 100.0),
        enrage: Some(Ailment {
            id: 0,
            active: enraged,
            buildup: None,
            timer: enraged.then_some(Gauge {
                current: rage,
                max: 60.0,
            }),
        }),
        capture: Some(0.2),
        size: Some(125),
        ailments: vec![
            ailment(3, (150.0 * progress).clamp(0.0, 100.0)),
            ailment(5, if progress > 0.3 { 33.0 } else { 0.0 }),
        ],
        parts: Some(parts(progress)),
    }
}

/// Une partie sur trois se casse, l'avant-dernière se tranche.
fn parts(progress: f32) -> Vec<Part> {
    (0..12)
        .map(|index| {
            let left = (1.0 - progress * (1.0 + index as f32 / 6.0)).clamp(0.0, 1.0);
            let gauge = |max: f32| {
                Some(Gauge {
                    current: max * left,
                    max,
                })
            };
            let kind = match index {
                11 => PartKind::Severable,
                _ if index % 3 == 0 => PartKind::Breakable,
                _ => PartKind::Flinch,
            };
            let done = kind != PartKind::Flinch && left <= 0.0;
            Part {
                kind,
                count: i32::from(done),
                flinch: gauge(300.0),
                damage: (kind != PartKind::Flinch).then(|| gauge(1_800.0)).flatten(),
                done,
            }
        })
        .collect()
}
