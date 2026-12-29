//! Calcul des paliers d'un monstre. Tous les temps sont ceux du chrono du jeu, en millisecondes.

use serde::{Deserialize, Serialize};

use crate::{Monster, MonsterStatus};

const SPLIT_PERCENTS: [f64; 3] = [75.0, 50.0, 25.0];
/// Gogmazios (410 000 PV) change de phase à 356 700 puis 190 650 PV.
const PHASE_PERCENTS: [f64; 2] = [87.0, 46.5];

/// En dessous, le monstre a reçu son premier coup.
const FULL_PERCENT: f64 = 99.9;

/// Au-delà de ce trou sans lecture, l'instant exact d'un passage est inconnu.
pub const MAX_GAP_MS: u32 = 1_000;

/// `None` : palier pas encore atteint, ou manqué.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitTimes {
    pub hp75: Option<u32>,
    pub hp50: Option<u32>,
    pub hp25: Option<u32>,
    pub end: Option<u32>,
}

impl SplitTimes {
    /// Dans l'ordre de la chasse.
    pub fn all(self) -> [Option<u32>; 4] {
        [self.hp75, self.hp50, self.hp25, self.end]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Threshold {
    Waiting,
    /// Vu une seule fois sous le seuil : attend une seconde lecture.
    Pending(u32),
    Reached(u32),
    /// Franchi sans être observé : jamais remplacé par un temps approximatif.
    Missed,
}

impl Threshold {
    fn time(self) -> Option<u32> {
        match self {
            Self::Reached(at) => Some(at),
            _ => None,
        }
    }
}

fn is_below(current: f32, max: f32, percent: f64) -> bool {
    f64::from(current) * 100.0 <= f64::from(max) * percent
}

/// Début des phases 2 et 3, retrouvé dans les PV d'un journal : (temps, PV, PV max).
/// Un journal ne garde que les changements de PV, d'où un écart permis plus grand qu'en direct.
pub fn phases_from_log(readings: &[(u32, f32, f32)]) -> [Option<u32>; 2] {
    const MAX_LOG_GAP_MS: u32 = 30_000;
    PHASE_PERCENTS.map(|percent| {
        let below = |index: usize| {
            readings
                .get(index)
                .is_none_or(|(_, current, max)| is_below(*current, *max, percent))
        };
        // Comme en direct, une seule lecture sous le seuil ne suffit pas.
        let index = (0..readings.len()).find(|index| below(*index) && below(index + 1))?;
        let (at, ..) = readings[index];
        let (before, ..) = *readings.get(index.checked_sub(1)?)?;
        (at.checked_sub(before)? <= MAX_LOG_GAP_MS).then_some(at)
    })
}

/// Premier coup reçu, retrouvé dans les PV d'un journal. `None` si le monstre était déjà blessé
/// à la première lecture.
pub fn first_hit_from_log(readings: &[(u32, f32, f32)]) -> Option<u32> {
    let hurt = |(_, current, max): &&(u32, f32, f32)| is_below(*current, *max, FULL_PERCENT);
    let first = readings.iter().find(hurt)?;
    (!std::ptr::eq(first, readings.first()?)).then_some(first.0)
}

#[derive(Debug, Clone, Copy)]
struct Ending {
    status: MonsterStatus,
    at: u32,
    confirmed: bool,
}

/// Suit un monstre pendant toute une chasse.
#[derive(Debug, Clone)]
pub struct TargetTracker {
    thresholds: [Threshold; 3],
    /// Suivis pour tous les monstres, utiles seulement à ceux qui ont des phases.
    phases: [Threshold; 2],
    first_hit: Threshold,
    last_health_at: Option<u32>,
    last_health: Option<f32>,
    max_health: Option<f32>,
    ending: Option<Ending>,
}

impl Default for TargetTracker {
    fn default() -> Self {
        Self {
            thresholds: [Threshold::Waiting; 3],
            phases: [Threshold::Waiting; 2],
            first_hit: Threshold::Waiting,
            last_health_at: None,
            last_health: None,
            max_health: None,
            ending: None,
        }
    }
}

impl TargetTracker {
    pub fn update(&mut self, now: u32, monster: &Monster) {
        if let Some(health) = monster.health.filter(|health| health.is_plausible()) {
            let observed = self.observed_until(now);
            let thresholds = self.thresholds.iter_mut().zip(SPLIT_PERCENTS);
            let phases = self.phases.iter_mut().zip(PHASE_PERCENTS);
            let first_hit = std::iter::once((&mut self.first_hit, FULL_PERCENT));
            for (threshold, percent) in thresholds.chain(phases).chain(first_hit) {
                let below = is_below(health.current, health.max, percent);
                *threshold = match *threshold {
                    Threshold::Waiting if below && !observed => Threshold::Missed,
                    Threshold::Waiting if below => Threshold::Pending(now),
                    Threshold::Pending(at) if below => Threshold::Reached(at),
                    Threshold::Pending(_) => Threshold::Waiting,
                    unchanged => unchanged,
                };
            }
            self.last_health_at = Some(now);
            self.last_health = Some(health.current);
            self.max_health = Some(health.max);
        }
        match monster.status {
            Some(MonsterStatus::Alive) => self.ending = None,
            Some(status) => match &mut self.ending {
                Some(ending) if ending.status == status => ending.confirmed = true,
                ending => {
                    *ending = Some(Ending {
                        status,
                        at: now,
                        confirmed: false,
                    });
                }
            },
            None => {}
        }
    }

    /// Vrai si les PV étaient encore lus juste avant cet instant.
    fn observed_until(&self, now: u32) -> bool {
        self.last_health_at
            .is_some_and(|last| now.saturating_sub(last) <= MAX_GAP_MS)
    }

    /// La quête est réussie : une fin ou un palier vu une seule fois est confirmé.
    pub fn confirm_success(&mut self) {
        // Le jeu peut finir la quête avant de signaler la mort : les PV à zéro suffisent alors.
        if self.ending.is_none() && self.last_health == Some(0.0) {
            self.ending = self.last_health_at.map(|at| Ending {
                status: MonsterStatus::Dead,
                at,
                confirmed: true,
            });
        }
        let Some(ending) = &mut self.ending else {
            self.confirm_pending();
            return;
        };
        ending.confirmed = true;
        let Ending { status, at, .. } = *ending;
        self.confirm_pending();
        if status == MonsterStatus::Dead {
            // Mort : les PV sont à zéro, donc les seuils restants sont franchis à cet instant.
            let missing = if self.observed_until(at) {
                Threshold::Reached(at)
            } else {
                Threshold::Missed
            };
            for threshold in self.thresholds.iter_mut().chain(&mut self.phases) {
                if *threshold == Threshold::Waiting {
                    *threshold = missing;
                }
            }
        }
    }

    fn confirm_pending(&mut self) {
        for threshold in self.thresholds.iter_mut().chain(&mut self.phases) {
            if let Threshold::Pending(at) = *threshold {
                *threshold = Threshold::Reached(at);
            }
        }
    }

    pub fn splits(&self) -> SplitTimes {
        let [hp75, hp50, hp25] = self.thresholds.map(Threshold::time);
        SplitTimes {
            hp75,
            hp50,
            hp25,
            end: self.ending.filter(|end| end.confirmed).map(|end| end.at),
        }
    }

    /// Début des phases 2 et 3.
    pub fn phases(&self) -> [Option<u32>; 2] {
        self.phases.map(Threshold::time)
    }

    /// Premier coup reçu. `None` si le monstre était déjà blessé quand il a été vu.
    pub fn first_hit(&self) -> Option<u32> {
        self.first_hit.time()
    }

    /// Mort ou capture confirmée.
    pub fn outcome(&self) -> Option<MonsterStatus> {
        self.ending
            .filter(|end| end.confirmed)
            .map(|end| end.status)
    }

    pub fn max_health(&self) -> Option<f32> {
        self.max_health
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::Health;

    pub fn monster(percent: f32, status: MonsterStatus) -> Monster {
        Monster {
            address: 1,
            id: 19,
            role_id: 0,
            legendary_id: 0,
            target_key: Some(7),
            status: Some(status),
            health: Some(Health {
                current: percent * 10.0,
                max: 1_000.0,
            }),
        }
    }

    /// Joue une suite de (temps, % de PV), monstre vivant.
    fn play(steps: &[(u32, f32)]) -> TargetTracker {
        let mut tracker = TargetTracker::default();
        for (now, percent) in steps {
            tracker.update(*now, &monster(*percent, MonsterStatus::Alive));
        }
        tracker
    }

    #[test]
    fn a_split_is_the_first_instant_at_or_below_the_threshold() {
        let splits = play(&[(0, 100.0), (500, 75.1), (520, 75.0), (540, 70.0)]).splits();
        assert_eq!(splits.hp75, Some(520));
        assert_eq!(splits.hp50, None);
    }

    #[test]
    fn one_big_hit_gives_the_same_time_to_two_splits() {
        let splits = play(&[(0, 100.0), (20, 80.0), (40, 45.0), (60, 45.0)]).splits();
        assert_eq!((splits.hp75, splits.hp50), (Some(40), Some(40)));
        assert_eq!(splits.hp25, None);
    }

    #[test]
    fn healing_does_not_move_a_split() {
        let splits = play(&[
            (0, 100.0),
            (20, 74.0),
            (40, 74.0),
            (60, 78.0),
            (80, 70.0),
            (100, 70.0),
        ])
        .splits();
        assert_eq!(splits.hp75, Some(20));
    }

    #[test]
    fn a_single_odd_reading_is_not_a_split() {
        let splits = play(&[(0, 100.0), (20, 3.0), (40, 99.0), (60, 98.0)]).splits();
        assert_eq!(splits, SplitTimes::default());
    }

    #[test]
    fn null_or_absurd_health_is_ignored() {
        let mut tracker = play(&[(0, 100.0)]);
        for health in [
            None,
            Some((0.0, 0.0)),
            Some((f32::NAN, 1_000.0)),
            Some((-5.0, 1_000.0)),
        ] {
            let mut odd = monster(100.0, MonsterStatus::Alive);
            odd.health = health.map(|(current, max)| Health { current, max });
            tracker.update(20, &odd);
            tracker.update(40, &odd);
        }
        assert_eq!(tracker.splits(), SplitTimes::default());
        assert_eq!(tracker.max_health(), Some(1_000.0));
    }

    #[test]
    fn starting_mid_hunt_does_not_invent_splits() {
        let splits = play(&[(90_000, 60.0), (90_020, 49.0), (90_040, 49.0)]).splits();
        assert_eq!(splits.hp75, None);
        assert_eq!(splits.hp50, Some(90_020));
    }

    #[test]
    fn a_threshold_crossed_while_unreadable_is_missed() {
        let splits = play(&[(0, 100.0), (20, 80.0), (30_000, 60.0), (30_020, 60.0)]).splits();
        assert_eq!(splits.hp75, None);
        // Un changement de zone sans franchissement ne gêne pas la suite.
        let splits = play(&[(0, 90.0), (30_000, 90.0), (30_020, 74.0), (30_040, 74.0)]).splits();
        assert_eq!(splits.hp75, Some(30_020));
    }

    #[test]
    fn death_seen_once_is_confirmed_by_the_quest() {
        let mut tracker = play(&[(0, 100.0), (20, 60.0), (40, 60.0)]);
        tracker.update(60, &monster(0.0, MonsterStatus::Dead));
        assert_eq!(tracker.splits().end, None);
        tracker.confirm_success();
        assert_eq!(
            tracker.splits(),
            SplitTimes {
                hp75: Some(20),
                hp50: Some(60),
                hp25: Some(60),
                end: Some(60),
            }
        );
        assert_eq!(tracker.outcome(), Some(MonsterStatus::Dead));
    }

    #[test]
    fn phases_start_at_their_own_health() {
        let mut tracker = play(&[
            (0, 100.0),
            (20, 87.1),
            (40, 87.0),
            (60, 60.0),
            (80, 46.6),
            (100, 43.1),
            (120, 43.1),
        ]);
        assert_eq!(tracker.phases(), [Some(40), Some(100)]);
        // Quête réussie, PV à zéro, mais mort pas encore signalée par le jeu.
        tracker.update(140, &monster(0.0, MonsterStatus::Alive));
        assert_eq!(tracker.splits().end, None);
        tracker.confirm_success();
        assert_eq!(tracker.splits().end, Some(140));
        assert_eq!(tracker.outcome(), Some(MonsterStatus::Dead));
        // Des PV restants ne sont pas une mort.
        let mut alive = play(&[(0, 100.0), (20, 1.0), (40, 1.0)]);
        alive.confirm_success();
        assert_eq!(alive.splits().end, None);
    }

    #[test]
    fn capture_ends_without_inventing_the_missing_splits() {
        let mut tracker = play(&[(0, 100.0), (20, 60.0), (40, 60.0), (60, 30.0), (80, 30.0)]);
        tracker.update(100, &monster(30.0, MonsterStatus::Captured));
        tracker.update(120, &monster(30.0, MonsterStatus::Captured));
        tracker.confirm_success();
        let splits = tracker.splits();
        assert_eq!((splits.hp50, splits.hp25), (Some(60), None));
        assert_eq!(splits.end, Some(100));
        assert_eq!(tracker.outcome(), Some(MonsterStatus::Captured));
    }

    #[test]
    fn a_false_death_is_cancelled_when_the_monster_moves_again() {
        let mut tracker = play(&[(0, 100.0)]);
        tracker.update(20, &monster(100.0, MonsterStatus::Dead));
        tracker.update(40, &monster(100.0, MonsterStatus::Dead));
        tracker.update(60, &monster(100.0, MonsterStatus::Alive));
        assert_eq!(tracker.splits().end, None);
        assert_eq!(tracker.outcome(), None);
    }
}
