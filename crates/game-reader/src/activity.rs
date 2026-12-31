//! Uptime du joueur local : la part du temps passée à taper, d'après la hausse de ses dégâts.

/// Après un coup, le joueur reste actif pendant ce délai. Assez long pour charger une grande épée.
const ACTIVE_FOR_MS: u32 = 3_000;
/// Avant une seconde, un pourcentage n'aurait pas de sens.
const SHORTEST_MS: u32 = 1_000;

#[derive(Debug, Clone, Default)]
pub struct Activity {
    /// Instant de chaque coup, et temps actif accumulé jusque-là.
    hits: Vec<(u32, u32)>,
}

impl Activity {
    pub fn hit(&mut self, time_ms: u32) {
        if self.hits.last().is_none_or(|(last, _)| *last < time_ms) {
            self.hits.push((time_ms, self.active_until(time_ms)));
        }
    }

    /// Temps actif entre le premier coup et cet instant.
    pub fn active_until(&self, time_ms: u32) -> u32 {
        let next = self.hits.partition_point(|(hit, _)| *hit <= time_ms);
        self.hits[..next].last().map_or(0, |(hit, active)| {
            active + (time_ms - hit).min(ACTIVE_FOR_MS)
        })
    }

    /// Pourcentage depuis le premier coup. `None` avant une seconde.
    pub fn uptime(&self, end_ms: u32) -> Option<u8> {
        let (first, _) = self.hits.first()?;
        percent(self.active_until(end_ms), end_ms.checked_sub(*first)?)
    }
}

pub(crate) fn percent(active_ms: u32, time_ms: u32) -> Option<u8> {
    let share = f64::from(active_ms) * 100.0 / f64::from(time_ms);
    (time_ms >= SHORTEST_MS).then(|| share.round().min(100.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_seconds_without_a_hit_stop_the_uptime() {
        let mut activity = Activity::default();
        assert_eq!(activity.uptime(5_000), None);
        for time in [10_000, 12_000, 15_000] {
            activity.hit(time);
        }
        // Le temps d'avant le premier coup ne compte pas.
        assert_eq!(activity.active_until(9_000), 0);
        assert_eq!(activity.uptime(10_500), None);
        assert_eq!(activity.uptime(15_000), Some(100));
        // Encore actif 3 secondes, puis plus rien jusqu'au coup suivant.
        assert_eq!(activity.active_until(17_000), 7_000);
        activity.hit(25_000);
        assert_eq!(activity.active_until(24_000), 8_000);
        assert_eq!(activity.active_until(26_000), 9_000);
        assert_eq!(activity.uptime(30_000), Some(55));
    }
}
