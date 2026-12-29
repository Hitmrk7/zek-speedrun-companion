//! Contenu de l'overlay, calculé à partir de la run en cours et du PB.

use game_data::Database;
use game_reader::{RunRecord, RunResult, SavedRun, best_run};
use serde::Serialize;

use crate::view::{aligned_splits, fight_times, hero_names, monster_name};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Color {
    /// Pas de PB, ou aucun palier encore franchi.
    White,
    Ahead,
    Behind,
    Pb,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub name: String,
    pub pb: Option<u32>,
    pub time: Option<u32>,
    pub diff: Option<i32>,
    pub color: Color,
    /// Le prochain palier à atteindre.
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverlayView {
    pub title: String,
    pub status: String,
    /// Une ligne par monstre, avec la durée de son combat, au lieu des PV d'un seul.
    pub by_monster: bool,
    pub rows: Vec<Row>,
    pub timer_ms: u32,
    pub diff: Option<i32>,
    pub color: Color,
}

fn difference(time: u32, pb: u32) -> i32 {
    i32::try_from(i64::from(time) - i64::from(pb)).unwrap_or(i32::MAX)
}

fn sign_color(diff: i32) -> Color {
    if diff <= 0 {
        Color::Ahead
    } else {
        Color::Behind
    }
}

/// `saved` ne contient pas encore `run`. `finished` : la quête est terminée.
pub fn overlay_view(
    database: &Database,
    saved: &[SavedRun],
    run: &RunRecord,
    elapsed_ms: u32,
    finished: bool,
) -> OverlayView {
    let runs = || saved.iter().map(|saved| &saved.run);
    let best = best_run(runs(), run);
    let is_pb = finished
        && run.final_ms.is_some_and(|time| {
            best.and_then(|best| best.final_ms)
                .is_none_or(|old| time < old)
        });

    let by_monster = run.is_by_monster();
    // Plusieurs monstres : on montre le premier encore vivant, sinon le dernier.
    let shown = run
        .monsters
        .iter()
        .position(|monster| monster.splits.end.is_none())
        .or(run.monsters.len().checked_sub(1))
        .filter(|_| !by_monster);
    let names = if by_monster {
        hero_names(database)
    } else {
        // Avant d'avoir vu un monstre, les paliers habituels.
        let names = shown.map_or(&["75%", "50%", "25%", "End"][..], |index| {
            run.monsters[index].split_names()
        });
        names.iter().map(|&name| name.to_owned()).collect()
    };
    let nothing = || vec![None; names.len()];
    let mine = match shown {
        Some(index) => run.monsters[index].times(),
        None if by_monster => fight_times(run),
        None => nothing(),
    };
    let theirs = best
        .zip(shown.or(by_monster.then_some(0)))
        .and_then(|(best, index)| aligned_splits(run, best).into_iter().nth(index).flatten())
        .unwrap_or_else(nothing);

    // Un palier manqué reste vide : le palier en cours est celui après le dernier franchi.
    let next = mine
        .iter()
        .rposition(Option::is_some)
        .map_or(0, |last| last + 1);
    let is_last_monster = shown.is_none_or(|index| index + 1 == run.monsters.len());
    let rows: Vec<_> = (0..names.len())
        .map(|index| {
            let diff = mine[index]
                .zip(theirs[index])
                .map(|(time, pb)| difference(time, pb));
            Row {
                name: names[index].clone(),
                pb: theirs[index],
                time: mine[index],
                diff,
                color: match diff {
                    Some(_)
                        if is_pb && !by_monster && index + 1 == names.len() && is_last_monster =>
                    {
                        Color::Pb
                    }
                    Some(diff) => sign_color(diff),
                    None => Color::White,
                },
                current: !finished
                    && if by_monster {
                        // Tous ceux qui sont là : ils peuvent être plusieurs.
                        run.hero_monsters()[index].is_some_and(|it| it.splits.end.is_none())
                    } else {
                        index == next
                    },
            }
        })
        .collect();

    // L'écart affiché est celui du dernier palier, sauf si le PB aurait déjà franchi le suivant
    // et que le retard dépasse cet écart : on est alors en train de perdre du temps.
    let timer_ms = run.kill_ms.or(run.official_ms).unwrap_or(elapsed_ms);
    // Des combats indépendants ne disent pas où en est la quête : seul le temps final compte.
    let last_diff = rows.iter().rev().find_map(|row| row.diff);
    let last_diff = last_diff.filter(|_| !by_monster);
    let next_pb = if by_monster {
        best.and_then(|best| best.final_ms)
    } else {
        theirs.get(next).copied().flatten()
    };
    let live_diff = next_pb
        .filter(|_| !finished)
        .map(|pb| difference(timer_ms, pb))
        .filter(|live| *live > 0 && last_diff.is_none_or(|last| *live > last));
    let final_diff = run
        .final_ms
        .zip(best.and_then(|best| best.final_ms))
        .map(|(time, pb)| difference(time, pb));
    let diff = final_diff.or(live_diff).or(last_diff);

    let title = match (run.weapon, run.players) {
        (Some(weapon), Some(1)) => format!("{}, Solo", weapon.name()),
        (Some(weapon), Some(players)) => format!("{}, {players} players", weapon.name()),
        (Some(weapon), None) => weapon.name().to_owned(),
        (None, _) => "Waiting for data".to_owned(),
    };
    let status = match (finished, run.result) {
        (true, RunResult::Cleared) if is_pb => "New PB".to_owned(),
        (true, RunResult::Cleared) => "Cleared".to_owned(),
        (true, RunResult::Failed) => "Failed".to_owned(),
        (true, RunResult::Abandoned) => "Abandoned".to_owned(),
        (true, RunResult::Retried) => "Retried".to_owned(),
        (true, RunResult::Interrupted) => "Interrupted".to_owned(),
        (false, _) => match (run.monsters.len(), shown) {
            (2.., Some(index)) => monster_name(database, &run.monsters[index]),
            // Sans monstre, la catégorie n'est pas encore connue.
            _ if !run.is_comparable_to(run) => String::new(),
            _ => {
                let before = runs().filter(|other| other.is_comparable_to(run)).count();
                format!("Attempt {}", before + 1)
            }
        },
    };
    OverlayView {
        title,
        status,
        color: match diff {
            _ if is_pb => Color::Pb,
            Some(diff) => sign_color(diff),
            None => Color::White,
        },
        by_monster,
        rows,
        timer_ms,
        diff,
    }
}
