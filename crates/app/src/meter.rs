//! Ce que le DPS meter affiche, avec les règles du HunterPie de l'utilisateur.
//!
//! Le calcul des dégâts par seconde (depuis le premier coup), le rythme d'une demi-seconde et les
//! couleurs viennent de HunterPie (Apache-2.0, voir `THIRD_PARTY.md`).

use std::cmp::Reverse;
use std::time::{Duration, Instant};

use game_data::Database;
use game_reader::{Activity, MemberName, Party, PartyMember, QuestState};
use serde::Serialize;

use crate::view::weapon_icon;

/// Un membre illisible un court instant garde sa ligne.
const KEEP_MEMBER: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeterView {
    pub seconds: u32,
    /// Morts et maximum.
    pub deaths: Option<(i64, i64)>,
    /// Pourcentage du temps que l'utilisateur a passé à taper. Jamais celui des autres.
    pub uptime: Option<u8>,
    pub rows: Vec<MeterRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeterRow {
    pub name: String,
    pub rank: Option<i32>,
    pub is_self: bool,
    pub weapon: Option<String>,
    pub color: &'static str,
    pub attack: Option<i32>,
    pub element: Option<i32>,
    pub affinity: Option<i32>,
    pub damage: u32,
    pub dps: u32,
    pub increasing: bool,
    pub percent: u32,
    /// Longueur de la barre, comparée au premier.
    pub share: f32,
}

struct Seen {
    member: PartyMember,
    seen_at: Instant,
    first_hit: Option<f64>,
    dps: f64,
    increasing: bool,
    percent: f64,
}

/// À garder d'une lecture à l'autre.
pub struct MeterTracker {
    in_quest: bool,
    /// Quête finie : le résultat reste affiché jusqu'au changement de zone.
    frozen: bool,
    stage: Option<i32>,
    /// Hors quête, le temps repart de la fin de la dernière quête.
    since: Instant,
    seconds: f64,
    deaths: Option<(i64, i64)>,
    /// Coups de l'utilisateur, depuis le premier vu.
    activity: Activity,
    uptime: Option<u8>,
    members: Vec<Seen>,
}

impl MeterTracker {
    pub fn new(now: Instant) -> Self {
        Self {
            in_quest: false,
            frozen: false,
            stage: None,
            since: now,
            seconds: 0.0,
            deaths: None,
            activity: Activity::default(),
            uptime: None,
            members: Vec::new(),
        }
    }

    /// `None` s'il n'y a rien à montrer.
    pub fn update(
        &mut self,
        now: Instant,
        database: &Database,
        state: QuestState,
        elapsed_ms: Option<f32>,
        party: Party,
    ) -> Option<MeterView> {
        // Chargement : on ne sait pas si la quête continue.
        if matches!(state, QuestState::Invalid | QuestState::NotReady) {
            return None;
        }
        let in_quest = state == QuestState::InQuest;
        let elapsed = f64::from(elapsed_ms.unwrap_or(0.0)) / 1_000.0;
        // Un chrono qui recule : la quête a été recommencée.
        if in_quest && (!self.in_quest || elapsed + 1.0 < self.seconds) {
            self.restart();
        } else if !in_quest && self.in_quest {
            self.frozen = true;
            self.since = now;
        } else if !in_quest && party.stage != self.stage {
            self.restart();
        }
        self.in_quest = in_quest;
        self.stage = party.stage;
        if !in_quest && party.stage.is_none() {
            return None;
        }
        if !self.frozen {
            let before = self.seconds;
            self.seconds = if in_quest {
                elapsed
            } else {
                (now - self.since).as_secs_f64()
            };
            if party.deaths.is_some() {
                self.deaths = party.deaths;
            }
            self.follow(now, party.members);
            if (before * 2.0).floor() != (self.seconds * 2.0).floor() {
                self.compute();
            }
        }
        (!self.members.is_empty()).then(|| self.view(database))
    }

    fn restart(&mut self) {
        self.frozen = false;
        self.seconds = 0.0;
        self.deaths = None;
        self.activity = Activity::default();
        self.uptime = None;
        self.members.clear();
    }

    fn follow(&mut self, now: Instant, members: Vec<PartyMember>) {
        for member in members {
            let index = self
                .members
                .iter()
                .position(|seen| seen.member.key == member.key);
            let index = index.unwrap_or_else(|| {
                self.members.push(Seen {
                    member: member.clone(),
                    seen_at: now,
                    // Déjà des dégâts : premier coup inconnu, on compte depuis le début.
                    first_hit: (member.damage > 0.0).then_some(0.0),
                    dps: 0.0,
                    increasing: false,
                    percent: 0.0,
                });
                self.members.len() - 1
            });
            let seen = &mut self.members[index];
            if member.is_self && member.damage > seen.member.damage {
                self.activity.hit((self.seconds * 1_000.0) as u32);
            }
            if seen.first_hit.is_none() && member.damage > 0.0 {
                seen.first_hit = Some(self.seconds);
            }
            // Une lecture ratée ne doit pas faire retomber les dégâts à zéro.
            let damage = if member.damage > 0.0 {
                member.damage
            } else {
                seen.member.damage
            };
            seen.member = PartyMember { damage, ..member };
            seen.seen_at = now;
        }
        self.members.retain(|seen| now - seen.seen_at < KEEP_MEMBER);
    }

    /// Toutes les demi-secondes, comme HunterPie : sinon les chiffres défilent trop vite.
    fn compute(&mut self) {
        self.uptime = self.activity.uptime((self.seconds * 1_000.0) as u32);
        let total: f64 = self
            .members
            .iter()
            .map(|seen| f64::from(seen.member.damage))
            .sum();
        for seen in &mut self.members {
            let damage = f64::from(seen.member.damage);
            let seconds = self.seconds - seen.first_hit.unwrap_or(0.0).min(self.seconds);
            let dps = damage / seconds.max(1.0);
            seen.increasing = dps > seen.dps;
            seen.dps = dps;
            seen.percent = if total > 0.0 {
                damage / total * 100.0
            } else {
                0.0
            };
        }
        self.members
            .sort_by_key(|seen| Reverse(seen.member.damage as u32));
    }

    fn view(&self, database: &Database) -> MeterView {
        let first = self.members.first().map_or(1.0, |seen| {
            // Entre deux tris, un autre peut déjà avoir dépassé le premier.
            seen.member.damage.max(1.0)
        });
        let whole = |value: Option<f32>| value.map(|value| value.round() as i32);
        MeterView {
            seconds: self.seconds as u32,
            deaths: self.deaths,
            uptime: self.uptime,
            rows: self
                .members
                .iter()
                .map(|seen| {
                    let member = &seen.member;
                    MeterRow {
                        name: match &member.name {
                            MemberName::Player(name) => name.clone(),
                            MemberName::Support(number) => database
                                .npc(*number)
                                .map_or_else(|| format!("Unknown {number}"), str::to_owned),
                        },
                        rank: member.rank,
                        is_self: member.is_self,
                        weapon: member.weapon.map(weapon_icon),
                        color: match (member.is_self, member.slot) {
                            (true, _) => "self",
                            (_, Some(0)) => "first",
                            (_, Some(1)) => "second",
                            (_, Some(2)) => "third",
                            (_, Some(3)) => "fourth",
                            _ => "support",
                        },
                        attack: whole(member.attack),
                        element: whole(member.element),
                        affinity: whole(member.affinity),
                        damage: member.damage as u32,
                        dps: seen.dps.round() as u32,
                        increasing: seen.increasing,
                        percent: seen.percent.round() as u32,
                        share: (member.damage / first).min(1.0),
                    }
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_reader::Weapon;

    fn member(key: u64, damage: f32) -> PartyMember {
        PartyMember {
            key,
            name: MemberName::Player(format!("Hunter {key}")),
            is_self: key == 1,
            slot: Some(key as i32 - 1),
            weapon: Some(Weapon::Bow),
            rank: Some(50),
            damage,
            attack: Some(229.6),
            element: Some(0.0),
            affinity: Some(15.0),
        }
    }

    struct Hunt {
        database: Database,
        start: Instant,
        meter: MeterTracker,
    }

    impl Hunt {
        fn new() -> Self {
            let start = Instant::now();
            Self {
                database: Database::load().unwrap(),
                start,
                meter: MeterTracker::new(start),
            }
        }

        fn at(
            &mut self,
            seconds: f32,
            state: QuestState,
            stage: Option<i32>,
            members: Vec<PartyMember>,
        ) -> Option<MeterView> {
            let party = Party {
                members,
                stage,
                deaths: (state == QuestState::InQuest).then_some((0, 3)),
            };
            self.meter.update(
                self.start + Duration::from_secs_f32(seconds),
                &self.database,
                state,
                Some(seconds * 1_000.0),
                party,
            )
        }
    }

    #[test]
    fn dps_counts_from_the_first_hit_and_the_best_is_first() {
        use QuestState::InQuest;
        let mut hunt = Hunt::new();
        hunt.at(1.0, InQuest, Some(3), vec![member(1, 0.0), member(2, 0.0)]);
        hunt.at(
            10.0,
            InQuest,
            Some(3),
            vec![member(1, 100.0), member(2, 0.0)],
        );
        let members = vec![member(1, 1_000.0), member(2, 3_000.0)];
        let view = hunt.at(20.0, InQuest, Some(3), members).unwrap();
        assert_eq!((view.seconds, view.deaths), (20, Some((0, 3))));
        let [first, me] = &view.rows[..] else {
            panic!("deux lignes attendues");
        };
        assert_eq!((first.name.as_str(), first.color), ("Hunter 2", "second"));
        assert_eq!((first.percent, first.share), (75, 1.0));
        assert_eq!((me.color, me.dps, me.percent), ("self", 100, 25));
        assert_eq!(
            (me.attack, me.element, me.affinity),
            (Some(230), Some(0), Some(15))
        );
        assert_eq!(me.weapon.as_deref(), Some("weapon-bow"));
        // 100 dégâts par seconde avant et après : la flèche ne monte pas.
        assert!(first.increasing && !me.increasing);
        // Quête recommencée : le chrono recule et tout repart de zéro.
        let view = hunt.at(2.0, InQuest, Some(3), vec![member(1, 0.0)]);
        assert_eq!(view.unwrap().rows[0].dps, 0);
    }

    #[test]
    fn the_uptime_is_only_about_the_user() {
        use QuestState::{Cleared, InQuest};
        let mut hunt = Hunt::new();
        let mut at = |seconds, state, mine, theirs| {
            let members = vec![member(1, mine), member(2, theirs)];
            let view = hunt.at(seconds, state, Some(3), members);
            view.unwrap().uptime
        };
        assert_eq!(at(1.0, InQuest, 0.0, 0.0), None);
        // Un autre tape : rien.
        assert_eq!(at(5.0, InQuest, 0.0, 50.0), None);
        at(10.0, InQuest, 100.0, 100.0);
        assert_eq!(at(12.0, InQuest, 200.0, 200.0), Some(100));
        assert_eq!(at(20.0, InQuest, 200.0, 900.0), Some(50));
        assert_eq!(at(40.0, Cleared, 0.0, 0.0), Some(50));
        // Nouvelle quête : tout repart de zéro.
        assert_eq!(at(1.0, InQuest, 0.0, 0.0), None);
    }

    #[test]
    fn the_result_stays_until_the_zone_changes() {
        use QuestState::{Cleared, InQuest, NoQuest};
        let mut hunt = Hunt::new();
        hunt.at(1.0, InQuest, Some(3), vec![member(1, 10.0)]);
        hunt.at(60.0, InQuest, Some(3), vec![member(1, 6_000.0)]);
        let result = hunt.at(61.0, Cleared, Some(3), vec![member(1, 0.0)]);
        let result = result.unwrap();
        assert_eq!((result.seconds, result.rows[0].damage), (60, 6_000));
        assert_eq!(hunt.at(90.0, NoQuest, Some(3), vec![]), Some(result));
        // Chargement, puis une autre zone : on repart de zéro, avec un temps à part.
        assert_eq!(hunt.at(95.0, NoQuest, None, vec![]), None);
        let next = hunt.at(100.0, NoQuest, Some(5), vec![member(1, 20.0)]);
        let next = next.unwrap();
        assert_eq!((next.seconds, next.rows[0].damage), (39, 20));
        // Une nouvelle quête efface tout.
        let quest = hunt.at(1.0, InQuest, Some(5), vec![member(1, 0.0)]);
        assert_eq!(quest.unwrap().rows[0].damage, 0);
    }

    #[test]
    fn a_short_read_failure_does_not_lose_a_member() {
        use QuestState::InQuest;
        let mut hunt = Hunt::new();
        hunt.at(
            10.0,
            InQuest,
            Some(3),
            vec![member(1, 500.0), member(2, 900.0)],
        );
        let view = hunt.at(11.0, InQuest, Some(3), vec![member(1, 0.0)]);
        let rows = view.unwrap().rows;
        assert_eq!((rows.len(), rows[0].damage, rows[1].damage), (2, 900, 500));
        // Parti pour de bon.
        let view = hunt.at(14.0, InQuest, Some(3), vec![member(1, 600.0)]);
        assert_eq!(view.unwrap().rows.len(), 1);
    }
}
