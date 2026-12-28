//! Contenu de la barre de vie des monstres, avec les règles d'affichage de HunterPie
//! (Apache-2.0, voir `THIRD_PARTY.md`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use game_data::{Crown, Database};
use game_reader::{Ailment, Gauge, Health, Monster, MonsterDetails, MonsterStatus, Part, PartKind};
use serde::Serialize;

use crate::view::or_number;

/// Une altération ou une partie qui ne bouge plus disparaît après ce délai.
const HIDE_AFTER: Duration = Duration::from_secs(15);
/// Le jeu range la rage à part : elle n'a pas de numéro d'altération.
const ENRAGE: i32 = -1;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BarView {
    /// Le monstre verrouillé par le joueur s'affiche seul et en grand.
    pub target: Option<BarMonster>,
    /// Sans cible : une petite carte par monstre vivant.
    pub cards: Vec<BarMonster>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BarMonster {
    pub icon: String,
    pub name: String,
    pub tempered: bool,
    pub arch_tempered: bool,
    pub frenzied: bool,
    pub crown: Option<Crown>,
    pub types: Vec<String>,
    pub weaknesses: Vec<String>,
    pub enraged: bool,
    pub health: f32,
    pub max_health: f32,
    /// Entre 0 et 1.
    pub stamina: Option<f32>,
    /// Part des PV sous laquelle le monstre est capturable. `None` s'il ne l'est jamais.
    pub capture: Option<f32>,
    pub capturable: bool,
    pub ailments: Vec<BarAilment>,
    pub parts: Vec<BarPart>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BarAilment {
    pub name: String,
    pub color: String,
    /// Nombre de déclenchements vus.
    pub count: u32,
    /// Remplissage de la petite barre, entre 0 et 1.
    pub share: f32,
    /// Secondes restantes quand l'altération est active.
    pub seconds: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BarPart {
    pub name: String,
    pub kind: &'static str,
    pub count: i32,
    pub done: bool,
    /// Valeur affichée : vie avant la casse, ou avant le vacillement.
    pub current: f32,
    pub max: f32,
    /// Remplissage de la barre bleue, puis de la barre de casse.
    pub flinch: f32,
    pub damage: Option<f32>,
}

/// Dernière lecture complète d'une partie.
struct SeenPart {
    part: Part,
    changed: Instant,
}

impl SeenPart {
    fn view(&self, now: Instant, name: Option<&Option<String>>) -> Option<BarPart> {
        // HunterPie ne connaît pas le nom de certaines parties : elles ne sont pas montrées.
        let name = name?.clone()?;
        if now - self.changed >= HIDE_AFTER {
            return None;
        }
        let shown = self.part.damage.or(self.part.flinch)?;
        Some(BarPart {
            name,
            kind: match self.part.kind {
                PartKind::Flinch => "flinch",
                PartKind::Breakable => "breakable",
                PartKind::Severable => "severable",
            },
            count: self.part.count,
            done: self.part.done,
            current: shown.current,
            max: shown.max,
            flinch: share(self.part.flinch),
            damage: self.part.damage.map(|damage| share(Some(damage))),
        })
    }
}

/// Garde la dernière valeur d'une partie illisible un court instant.
fn update_parts(seen: &mut Vec<Option<SeenPart>>, now: Instant, parts: &[Part]) {
    seen.resize_with(parts.len(), || None);
    for (seen, part) in seen.iter_mut().zip(parts) {
        if part.flinch.is_some() && seen.as_ref().is_none_or(|seen| seen.part != *part) {
            *seen = Some(SeenPart {
                part: *part,
                changed: now,
            });
        }
    }
}

/// Ce qu'il faut retenir d'une altération d'une lecture à l'autre.
#[derive(Default)]
struct Seen {
    active: bool,
    count: u32,
    buildup: f32,
    timer: f32,
    changed: Option<Instant>,
}

impl Seen {
    fn update(&mut self, now: Instant, ailment: &Ailment) {
        let current = |gauge: Option<Gauge>| gauge.map_or(0.0, |gauge| gauge.current);
        let (buildup, timer) = (current(ailment.buildup), current(ailment.timer));
        if ailment.active && !self.active {
            self.count += 1;
        }
        if (buildup, timer, ailment.active) != (self.buildup, self.timer, self.active) {
            self.changed = Some(now);
        }
        (self.buildup, self.timer, self.active) = (buildup, timer, ailment.active);
    }

    fn is_visible(&self, now: Instant) -> bool {
        self.changed
            .is_some_and(|changed| now - changed < HIDE_AFTER)
    }
}

#[derive(Default)]
struct SeenMonster {
    ailments: HashMap<i32, Seen>,
    parts: Vec<Option<SeenPart>>,
    /// Pendant une rafale de coups, les PV sont parfois illisibles un court instant.
    health: Option<Health>,
}

/// Ce qui a été vu de chaque monstre, reconnu par son adresse et son espèce.
#[derive(Default)]
pub struct BarTracker(HashMap<(u64, i32), SeenMonster>);

impl BarTracker {
    /// `None` s'il n'y a aucun monstre à montrer. `details` suit l'ordre de `monsters`.
    pub fn update(
        &mut self,
        now: Instant,
        database: &Database,
        monsters: &[Monster],
        details: &[MonsterDetails],
    ) -> Option<BarView> {
        // Une liste vide peut être une lecture ratée : on n'oublie rien pour si peu.
        if !monsters.is_empty() {
            self.0
                .retain(|key, _| monsters.iter().any(|it| (it.address, it.id) == *key));
        }
        let mut targets = Vec::new();
        let mut cards = Vec::new();
        for (monster, details) in monsters.iter().zip(details) {
            let Some(shown) = self.monster(now, database, monster, details) else {
                continue;
            };
            if details.targeted {
                targets.push(shown);
            } else {
                cards.push(shown);
            }
        }
        let target = targets.pop();
        if target.is_some() {
            cards.clear();
        }
        (target.is_some() || !cards.is_empty()).then_some(BarView { target, cards })
    }

    fn monster(
        &mut self,
        now: Instant,
        database: &Database,
        monster: &Monster,
        details: &MonsterDetails,
    ) -> Option<BarMonster> {
        let seen = self.0.entry((monster.address, monster.id)).or_default();
        let ailments = details
            .enrage
            .iter()
            .map(|enrage| Ailment {
                id: ENRAGE,
                ..*enrage
            })
            .chain(details.ailments.iter().copied())
            .filter_map(|ailment| {
                let seen = seen.ailments.entry(ailment.id).or_default();
                seen.update(now, &ailment);
                if !seen.is_visible(now) {
                    return None;
                }
                // Le nom de certaines altérations du jeu est inconnu : elles ne sont pas montrées.
                let (name, color) = if ailment.id == ENRAGE {
                    ("Enrage", "enrage")
                } else {
                    database.ailment(ailment.id)?
                };
                Some(BarAilment {
                    name: name.to_owned(),
                    color: color.to_owned(),
                    count: seen.count,
                    share: share(ailment.timer.or(ailment.buildup)),
                    seconds: ailment.timer.map(|timer| timer.current as u32),
                })
            })
            .collect();

        if let Some(parts) = &details.parts {
            update_parts(&mut seen.parts, now, parts);
        }
        if let Some(health) = monster.health.filter(|health| health.is_plausible()) {
            seen.health = Some(health);
        }
        let health = seen.health?;
        let is_alive = !matches!(
            monster.status,
            Some(MonsterStatus::Dead | MonsterStatus::Captured)
        );
        if health.current <= 0.0 || !is_alive {
            return None;
        }
        let traits = database.monster_traits(monster.id);
        let capture = details
            .capture
            .filter(|share| *share > 0.0 && traits.is_none_or(|traits| traits.capturable));
        // L'alpha Doshaguma garde sa taille normale en mémoire, HunterPie corrige pareil.
        let size = if (monster.id, monster.role_id) == (16, 1) {
            Some(130)
        } else {
            details.size
        };
        let name = database.monster(monster.id, monster.role_id, monster.legendary_id);
        Some(BarMonster {
            icon: format!("monster-{}", monster.id),
            name: or_number(name, monster.id),
            tempered: monster.legendary_id == 1,
            arch_tempered: monster.legendary_id == 2,
            frenzied: monster.role_id == 3,
            crown: traits
                .zip(size)
                .and_then(|(traits, size)| traits.crown(size)),
            types: traits.map_or(Vec::new(), |traits| traits.types.clone()),
            weaknesses: traits.map_or(Vec::new(), |traits| traits.weaknesses.clone()),
            enraged: details.enrage.is_some_and(|enrage| enrage.active),
            health: health.current,
            max_health: health.max,
            stamina: details.stamina.map(|stamina| share(Some(stamina))),
            capture,
            capturable: capture.is_some_and(|share| health.current / health.max <= share),
            ailments,
            parts: seen
                .parts
                .iter()
                .enumerate()
                .filter_map(|(index, part)| {
                    let name = traits.and_then(|traits| traits.parts.get(index));
                    part.as_ref()?.view(now, name)
                })
                .collect(),
        })
    }
}

fn share(gauge: Option<Gauge>) -> f32 {
    gauge.map_or(0.0, |gauge| (gauge.current / gauge.max).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monster(address: u64, id: i32, current: f32) -> Monster {
        Monster {
            address,
            id,
            role_id: 0,
            legendary_id: 0,
            target_key: None,
            status: Some(MonsterStatus::Alive),
            health: Some(Health {
                current,
                max: 1_000.0,
            }),
        }
    }

    fn poison(buildup: f32, left: Option<f32>) -> Ailment {
        Ailment {
            id: 3,
            active: left.is_some(),
            buildup: Some(Gauge {
                current: buildup,
                max: 100.0,
            }),
            timer: left.map(|current| Gauge { current, max: 30.0 }),
        }
    }

    fn details(targeted: bool, ailments: Vec<Ailment>) -> MonsterDetails {
        MonsterDetails {
            targeted,
            capture: Some(0.2),
            size: Some(100),
            ailments,
            ..MonsterDetails::default()
        }
    }

    #[test]
    fn the_locked_monster_is_shown_alone() {
        let database = Database::load().unwrap();
        let mut bar = BarTracker::default();
        let monsters = [monster(1, 26, 900.0), monster(2, 5, 500.0)];
        let mut show = |first, second| {
            let details = [details(first, vec![]), details(second, vec![])];
            bar.update(Instant::now(), &database, &monsters, &details)
                .unwrap()
        };
        let none = show(false, false);
        assert_eq!((none.target, none.cards.len()), (None, 2));
        let second = show(false, true);
        assert_eq!(second.target.unwrap().name, "Gypceros");
        assert!(second.cards.is_empty());
    }

    #[test]
    fn capture_is_shown_before_and_after_the_threshold() {
        let database = Database::load().unwrap();
        let mut bar = BarTracker::default();
        let mut show = |id, current| {
            let details = [details(true, vec![])];
            bar.update(
                Instant::now(),
                &database,
                &[monster(1, id, current)],
                &details,
            )
            .map(|view| view.target.unwrap())
        };
        let before = show(26, 201.0).unwrap();
        assert_eq!((before.capture, before.capturable), (Some(0.2), false));
        let after = show(26, 200.0).unwrap();
        assert_eq!((after.capture, after.capturable), (Some(0.2), true));
        // Zoh Shia ne se capture jamais. Un monstre à terre n'a plus de barre.
        let never = show(32, 100.0).unwrap();
        assert_eq!((never.capture, never.capturable), (None, false));
        assert!(show(26, 0.0).is_none());
    }

    #[test]
    fn an_unreadable_health_keeps_the_last_one() {
        let database = Database::load().unwrap();
        let mut bar = BarTracker::default();
        let mut show = |health| {
            let monster = Monster {
                health,
                ..monster(1, 26, 0.0)
            };
            let details = [details(true, vec![])];
            bar.update(Instant::now(), &database, &[monster], &details)
                .map(|view| view.target.unwrap().health)
        };
        assert_eq!(show(None), None);
        let (current, max) = (640.0, 1_000.0);
        assert_eq!(show(Some(Health { current, max })), Some(640.0));
        assert_eq!(show(None), Some(640.0));
    }

    #[test]
    fn parts_appear_when_hit_and_keep_their_last_value() {
        let database = Database::load().unwrap();
        let mut bar = BarTracker::default();
        let start = Instant::now();
        let gauge = |current, max| Some(Gauge { current, max });
        let head = |current| Part {
            kind: PartKind::Breakable,
            count: 0,
            flinch: gauge(current, 400.0),
            damage: gauge(current + 400.0, 800.0),
            done: false,
        };
        let mut show = |seconds, parts: Option<Vec<Part>>| {
            let now = start + Duration::from_secs(seconds);
            let details = [MonsterDetails {
                parts,
                ..details(true, vec![])
            }];
            let view = bar.update(now, &database, &[monster(1, 0, 900.0)], &details);
            view.unwrap().target.unwrap().parts
        };
        let first = show(0, Some(vec![head(400.0)]));
        assert_eq!(
            (first[0].name.as_str(), first[0].kind),
            ("Head", "breakable")
        );
        assert!(show(15, Some(vec![head(400.0)])).is_empty());
        let hit = &show(20, Some(vec![head(200.0)]))[0];
        assert_eq!((hit.current, hit.max), (600.0, 800.0));
        assert_eq!((hit.flinch, hit.damage), (0.5, Some(0.75)));
        // Une partie, puis toutes les parties illisibles un court instant.
        let unreadable = Part {
            flinch: None,
            damage: None,
            ..head(0.0)
        };
        assert_eq!(show(21, Some(vec![unreadable]))[0].current, 600.0);
        assert_eq!(show(22, None)[0].current, 600.0);
        // Rathian a 8 parties : celles en trop n'ont pas de nom connu.
        assert_eq!(show(23, Some(vec![head(200.0); 40])).len(), 8);
    }

    #[test]
    fn ailments_appear_when_they_change_and_leave_after_a_while() {
        let database = Database::load().unwrap();
        let mut bar = BarTracker::default();
        let start = Instant::now();
        let mut show = |seconds, ailment| {
            let now = start + Duration::from_secs(seconds);
            let details = [details(true, vec![ailment])];
            let view = bar.update(now, &database, &[monster(1, 26, 900.0)], &details);
            view.unwrap().target.unwrap().ailments.pop()
        };
        assert_eq!(show(0, poison(0.0, None)), None);
        let rising = show(1, poison(70.0, None)).unwrap();
        assert_eq!((rising.count, rising.seconds), (0, None));
        assert!((rising.share - 0.7).abs() < 0.001);
        assert!(show(15, poison(70.0, None)).is_some());
        assert_eq!(show(16, poison(70.0, None)), None);
        let active = show(20, poison(0.0, Some(15.9))).unwrap();
        assert_eq!((active.count, active.seconds), (1, Some(15)));
        assert_eq!(show(21, poison(0.0, Some(14.9))).unwrap().count, 1);
        assert_eq!(show(50, poison(0.0, None)).unwrap().count, 1);
        assert_eq!(show(60, poison(0.0, Some(30.0))).unwrap().count, 2);
    }
}
