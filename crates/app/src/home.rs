//! Page d'accueil : dernière run, PB à battre et progression, calculés avec les runs enregistrées.

use game_reader::{RunRecord, SavedRun};
use serde::Serialize;

use crate::view::{PbStatus, best_possible, pb_status, segments};

/// PB proposés.
const TARGETS: usize = 3;
/// En dessous, le « meilleur possible » est presque le PB : rien à conseiller.
const WORTH_IT_MS: u32 = 1_000;
/// Au-delà, les points de la courbe se touchent.
const POINTS: usize = 40;

/// Un PB qu'on pourrait battre rien qu'en refaisant ses meilleurs segments.
#[derive(Debug, PartialEq, Serialize)]
pub struct Target {
    /// La run du PB.
    pub id: String,
    pub best_possible_ms: u32,
    /// Le segment où il y a le plus à gagner : 0 pour 100 à 75 %, 3 pour 25 à 0 %.
    pub segment: usize,
    pub segment_gain_ms: u32,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Point {
    pub id: String,
    pub final_ms: u32,
    /// Elle a battu toutes les runs d'avant.
    pub was_pb: bool,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Home {
    pub targets: Vec<Target>,
    /// Runs réussies de la catégorie la plus jouée, par date. Vide s'il y en a moins de deux.
    pub progress: Vec<Point>,
}

/// Runs groupées par catégorie de PB, dans l'ordre des dates.
fn categories(runs: &[SavedRun]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (index, saved) in runs.iter().enumerate() {
        if !saved.run.is_comparable_to(&saved.run) {
            continue;
        }
        let same = |group: &&mut Vec<usize>| runs[group[0]].run.is_comparable_to(&saved.run);
        match groups.iter_mut().find(same) {
            Some(group) => group.push(index),
            None => groups.push(vec![index]),
        }
    }
    groups
}

fn target(runs: &[SavedRun], group: &[usize]) -> Option<Target> {
    let is_pb = |index: &&usize| pb_status(runs, **index) == PbStatus::Current;
    let pb = &runs[*group.iter().find(is_pb)?];
    let records: Vec<&RunRecord> = group.iter().map(|index| &runs[*index].run).collect();
    let best_possible_ms = best_possible(&records)?;
    let gain = pb.run.final_ms?.checked_sub(best_possible_ms)?;
    let mine = segments(&pb.run.splits()?);
    let all: Vec<_> = records
        .iter()
        .filter_map(|run| run.splits())
        .map(|splits| segments(&splits))
        .collect();
    let gains = (0..4).filter_map(|index| {
        let best = all.iter().filter_map(|segments| segments[index]).min()?;
        Some((index, mine[index]? - best))
    });
    let (segment, segment_gain_ms) = gains.max_by_key(|(_, gain)| *gain)?;
    (gain >= WORTH_IT_MS).then(|| Target {
        id: pb.id.clone(),
        best_possible_ms,
        segment,
        segment_gain_ms,
    })
}

fn progress(runs: &[SavedRun], group: &[usize]) -> Vec<Point> {
    let points: Vec<_> = group
        .iter()
        .filter_map(|index| {
            let status = pb_status(runs, *index);
            let run = &runs[*index].run;
            let cleared = run.result == game_reader::RunResult::Cleared;
            Some(Point {
                id: runs[*index].id.clone(),
                final_ms: run.final_ms.filter(|_| cleared)?,
                was_pb: status != PbStatus::No,
            })
        })
        .collect();
    if points.len() < 2 {
        return Vec::new();
    }
    let skipped = points.len().saturating_sub(POINTS);
    points.into_iter().skip(skipped).collect()
}

/// `runs` est trié par date.
pub fn home(runs: &[SavedRun]) -> Home {
    let groups = categories(runs);
    let mut targets: Vec<_> = groups
        .iter()
        .filter_map(|group| target(runs, group))
        .collect();
    let gain = |target: &Target| {
        let pb = runs.iter().find(|saved| saved.id == target.id);
        pb.and_then(|saved| saved.run.final_ms)
            .map_or(0, |final_ms| final_ms - target.best_possible_ms)
    };
    targets.sort_by_key(|target| std::cmp::Reverse(gain(target)));
    targets.truncate(TARGETS);
    // À égalité, la catégorie jouée le plus récemment.
    let progress = groups
        .iter()
        .map(|group| (progress(runs, group), group.last()))
        .max_by_key(|(points, last)| (points.len(), *last))
        .map(|(points, _)| points)
        .unwrap_or_default();
    Home { targets, progress }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{PB, run, save};
    use game_reader::Weapon;

    #[test]
    fn the_home_page_shows_where_a_pb_can_be_beaten() {
        let mut bow = run([10_000, 20_000, 30_000, 40_000]);
        bow.weapon = Some(Weapon::Bow);
        let runs = save([
            run([50_000, 95_000, 150_000, 210_000]),
            // Une seule run à l'arc : rien à comparer.
            bow,
            run(PB),
            // Abandonnée, mais son premier segment est le meilleur.
            run([31_000, 0, 0, 0]),
            run([45_000, 80_000, 125_000, 190_000]),
        ]);
        let home = home(&runs);
        // PB : 40 + 40 + 40 + 60. Meilleurs segments : 31 + 35 + 40 + 60.
        let expected = Target {
            id: "run-2".to_owned(),
            best_possible_ms: 166_000,
            segment: 0,
            segment_gain_ms: 9_000,
        };
        assert_eq!(home.targets, [expected]);
        let points: Vec<_> = home
            .progress
            .iter()
            .map(|point| (point.id.as_str(), point.was_pb))
            .collect();
        assert_eq!(points, [("run-0", true), ("run-2", true), ("run-4", false)]);
    }

    #[test]
    fn nothing_is_invented_without_enough_runs() {
        assert_eq!(home(&[]), Home::default());
        assert_eq!(home(&save([run(PB)])), Home::default());
        assert_eq!(home(&save([run([5_000, 0, 0, 0])])), Home::default());
    }
}
