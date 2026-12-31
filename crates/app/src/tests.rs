//! Calculs affichés dans la liste, la fiche et l'overlay, avec des données simulées.

use game_data::Database;
use game_reader::{
    EquipSlot, Equipment, EquippedItem, MonsterRecord, MonsterStatus, Phases, RunRecord, RunResult,
    SavedRun, SplitTimes, Weapon,
};

use crate::overlay::{Color, overlay_view};
use crate::records::Hunter;
use crate::view::{PbStatus, details, rivals, row};

fn splits(times: [u32; 4]) -> SplitTimes {
    let [hp75, hp50, hp25, end] = times.map(|time| (time > 0).then_some(time));
    SplitTimes {
        hp75,
        hp50,
        hp25,
        end,
    }
}

fn monster(id: i32, times: [u32; 4]) -> MonsterRecord {
    MonsterRecord {
        target_key: id,
        id,
        role_id: 0,
        legendary_id: 0,
        max_health: Some(7_000.0),
        outcome: (times[3] > 0).then_some(MonsterStatus::Dead),
        splits: splits(times),
        damage_at_splits: None,
        active_at_splits: None,
        phases: None,
    }
}

/// Une run de la quête 93 (Ajarakan). Un temps nul veut dire « pas atteint ».
pub fn run(times: [u32; 4]) -> RunRecord {
    let end = (times[3] > 0).then_some(times[3]);
    RunRecord {
        format: 1,
        game_version: "1.43.0.0".to_owned(),
        started_at_ms: 0,
        quest_id: 93,
        quest_origin: Some(2),
        quest_level: Some(2),
        quest_strength: None,
        result: if end.is_some() {
            RunResult::Cleared
        } else {
            RunResult::Abandoned
        },
        final_ms: end,
        kill_ms: end,
        official_ms: end,
        seen_from_start: true,
        weapon: Some(Weapon::DualBlades),
        weapons_used: vec![Weapon::DualBlades],
        players: Some(1),
        equipment: None,
        damage: None,
        dps: None,
        first_hit_ms: None,
        uptime: None,
        monsters: vec![monster(26, times)],
        rejected_health_readings: 0,
    }
}

pub fn save(runs: impl IntoIterator<Item = RunRecord>) -> Vec<SavedRun> {
    let name = |(index, run)| SavedRun {
        id: format!("run-{index}"),
        run,
    };
    runs.into_iter().enumerate().map(name).collect()
}

pub const PB: [u32; 4] = [40_000, 80_000, 120_000, 180_000];

#[test]
fn the_list_shows_the_current_pb_and_the_beaten_one() {
    let database = Database::load().unwrap();
    let mut bow = run([10, 20, 30, 40]);
    bow.weapon = Some(Weapon::Bow);
    let runs = save([
        run([50_000, 90_000, 140_000, 200_000]),
        bow,
        run([50_000, 0, 0, 0]),
        run(PB),
        run([50_000, 90_000, 140_000, 190_000]),
    ]);
    let rows: Vec<_> = (0..runs.len())
        .map(|index| row(&database, &runs, index, false))
        .collect();
    let status: Vec<_> = rows.iter().map(|row| row.pb).collect();
    use PbStatus::{Beaten, Current, No};
    assert_eq!(status, [Beaten, Current, No, Current, No]);
    // L'arc est une autre catégorie : il ne compte pas dans la numérotation.
    let numbers: Vec<_> = rows.iter().map(|row| (row.number, row.attempts)).collect();
    assert_eq!(
        numbers,
        [(1, 4), (1, 1), (2, 4), (3, 4), (4, 4)].map(|(number, all)| (Some(number), all))
    );
    assert_eq!(rows[0].quest, "Scorching Simian");
    assert_eq!(rows[0].quest_kind, "Optional");
    assert_eq!(rows[0].monsters[0].name, "Ajarakan");
}

#[test]
fn an_event_quest_is_named_from_its_monster_and_stars() {
    let database = Database::load().unwrap();
    // 9999 : numéro inventé pour le test.
    let event = |quest_id, level, monster| {
        let mut event = run(PB);
        event.quest_id = quest_id;
        event.quest_level = Some(level);
        let record = &mut event.monsters[0];
        (record.id, record.role_id, record.legendary_id) = monster;
        event
    };
    let mut without_monster = event(9999, 8, (23, 0, 2));
    without_monster.monsters.clear();
    let runs = save([
        event(558, 10, (27, 0, 2)),
        event(9999, 8, (23, 0, 2)),
        without_monster,
        event(9998, 6, (31, 0, 1)),
    ]);
    let names: Vec<_> = (0..runs.len())
        .map(|index| row(&database, &runs, index, false))
        .map(|row| (row.quest, row.quest_kind))
        .collect();
    let expected = [
        ("Freedom from Solitude", "Event"),
        ("A Silent Flash", "Event"),
        ("A Silent Flash", "Event"),
        ("Unknown #9998", "Quest"),
    ];
    assert_eq!(names, expected.map(|(a, b)| (a.to_owned(), b.to_owned())));
}

#[test]
fn an_investigation_without_stars_is_not_numbered() {
    let mut old = run(PB);
    old.quest_id = 391;
    old.quest_origin = Some(4);
    old.quest_level = None;
    let row = row(&Database::load().unwrap(), &save([old]), 0, false);
    assert_eq!((row.number, row.attempts, row.pb), (None, 0, PbStatus::No));
    assert_eq!(row.quest, "Investigation");
}

#[test]
fn a_run_page_compares_with_the_pb_and_adds_the_best_segments() {
    let database = Database::load().unwrap();
    let mut runs = save([
        run(PB),
        run([30_000, 90_000, 125_000, 190_000]),
        run([0, 0, 0, 0]),
    ]);
    (runs[1].run.damage, runs[1].run.dps) = (Some(36_000), Some(200));
    let page = details(&database, &runs, 1, "note".to_owned());
    assert_eq!((page.run.damage, page.run.dps), (Some(36_000), Some(200)));
    // La run arrêtée avant 75 % n'est pas proposée.
    assert_eq!(page.comparisons.len(), 1);
    assert_eq!(page.compare_to.as_deref(), Some("run-0"));
    assert!(page.run.has_note);
    // 30 + 40 + 35 + 60 secondes : le meilleur de chaque segment.
    assert_eq!(page.best_possible_ms, Some(165_000));
    assert_eq!(page.average_ms, Some(185_000));
    // Le PB se compare à la meilleure des autres.
    let page = details(&database, &runs, 0, String::new());
    assert_eq!(page.compare_to.as_deref(), Some("run-1"));
    // Sans run terminée, pas de temps inventé.
    let page = details(&database, &save([run([5_000, 0, 0, 0])]), 0, String::new());
    assert_eq!((page.best_possible_ms, page.average_ms), (None, None));
}

#[test]
fn equipment_shows_weapons_first_with_icons_and_effects() {
    let item = |slot, values, jewels: &[i16]| EquippedItem {
        slot,
        values,
        creation_bonus: 0,
        grinding_bonus: None,
        unknown: 0,
        flags: [0; 4],
        jewels: jewels.iter().map(|id| Some(*id)).collect(),
        charm_values: vec![-1; 4],
    };
    let mut worn = run(PB);
    worn.equipment = Some(Equipment(vec![
        item(EquipSlot::Weapon1, [2, 91, 0], &[8]),
        item(EquipSlot::Head, [100, 0, 0], &[126, 9_999]),
        item(EquipSlot::Weapon2, [11, 98, 0], &[]),
    ]));
    let page = details(&Database::load().unwrap(), &save([worn]), 0, String::new());
    let labels: Vec<_> = page
        .equipment
        .iter()
        .map(|it| (it.label.as_str(), it.name.as_str(), it.icon.as_str()))
        .collect();
    assert_eq!(
        labels,
        [
            ("Dual Blades", "Eternal Cusp", "weapon-dual-blades-r8"),
            ("Bow (secondary)", "Calamitous Angel", "weapon-bow-r8"),
            ("Head", "G. Ebony Helm β", "armor-head-r6"),
        ]
    );
    let jewels = &page.equipment[2].jewels;
    assert_eq!(jewels[0].icon.as_deref(), Some("jewel-3-dark-purple"));
    assert_eq!(jewels[0].skills[0].name, "Weakness Exploit");
    assert!(jewels[0].skills[0].effect.is_some());
    assert_eq!(jewels[1].name, "Unknown #9999");
    assert_eq!(page.unknown_items, 1);
}

/// La run en cours, comme le suivi la décrit avant la fin.
fn current(times: [u32; 4]) -> RunRecord {
    RunRecord {
        result: RunResult::Interrupted,
        final_ms: None,
        kill_ms: None,
        official_ms: None,
        ..run(times)
    }
}

#[test]
fn the_overlay_is_green_ahead_red_behind_and_white_without_pb() {
    let database = Database::load().unwrap();
    let saved = save([run(PB)]);
    let show = |saved: &[SavedRun], times, now| {
        overlay_view(&database, saved, &current(times), now, false)
    };

    let first = show(&[], [41_000, 0, 0, 0], 50_000);
    assert_eq!((first.color, first.diff), (Color::White, None));
    assert_eq!(first.status, "Attempt 1");
    assert_eq!(first.title, "Dual Blades, Solo");

    let ahead = show(&saved, [38_000, 0, 0, 0], 50_000);
    assert_eq!((ahead.color, ahead.diff), (Color::Ahead, Some(-2_000)));
    assert_eq!(ahead.status, "Attempt 2");
    let current_rows: Vec<_> = ahead.rows.iter().map(|row| row.current).collect();
    assert_eq!(current_rows, [false, true, false, false]);

    let behind = show(&saved, [41_000, 0, 0, 0], 50_000);
    assert_eq!((behind.color, behind.diff), (Color::Behind, Some(1_000)));

    // En avance à 75 %, mais le PB aurait déjà franchi 50 % : le retard s'affiche tout de suite.
    let losing = show(&saved, [38_000, 0, 0, 0], 85_000);
    assert_eq!((losing.color, losing.diff), (Color::Behind, Some(5_000)));
}

#[test]
fn the_overlay_is_gold_only_for_a_finished_pb() {
    let database = Database::load().unwrap();
    let saved = save([run(PB)]);
    let show = |run: &RunRecord| overlay_view(&database, &saved, run, 999_999, true);

    let better = show(&run([41_000, 81_000, 119_000, 170_000]));
    assert_eq!((better.color, better.diff), (Color::Pb, Some(-10_000)));
    assert_eq!(
        (better.status.as_str(), better.timer_ms),
        ("New PB", 170_000)
    );
    let colors: Vec<_> = better.rows.iter().map(|row| row.color).collect();
    assert_eq!(
        colors,
        [Color::Behind, Color::Behind, Color::Ahead, Color::Pb]
    );

    let slower = show(&run([30_000, 60_000, 90_000, 181_000]));
    assert_eq!((slower.color, slower.diff), (Color::Behind, Some(1_000)));
    assert_eq!(slower.status, "Cleared");

    let abandoned = show(&run([30_000, 0, 0, 0]));
    assert_eq!(
        (abandoned.color, abandoned.status.as_str()),
        (Color::Ahead, "Abandoned")
    );

    let first = overlay_view(&database, &[], &run(PB), 0, true);
    assert_eq!((first.color, first.diff), (Color::Pb, None));
}

#[test]
fn gogmazios_is_shown_and_compared_by_phase() {
    let database = Database::load().unwrap();
    let hunt = |phases: [u32; 2], end: u32| {
        let mut hunt = run([1, 2, 3, end]);
        hunt.monsters[0].id = 12;
        hunt.monsters[0].phases = Some(Phases {
            times: phases.map(|time| (time > 0).then_some(time)),
            damage: None,
            active: None,
        });
        hunt
    };
    let runs = save([
        hunt([300_000, 500_000], 1_000_000),
        hunt([280_000, 510_000], 1_100_000),
    ]);
    let page = details(&database, &runs, 0, String::new());
    let monster = &page.run.monsters[0];
    assert_eq!(monster.name, "Gogmazios");
    assert_eq!(page.run.tables[0].names, ["87%", "46.5%", "End"]);
    assert_eq!(
        page.run.tables[0].times,
        [300_000, 500_000, 1_000_000].map(Some).to_vec()
    );
    // 280 + 200 + 500 secondes.
    assert_eq!(page.best_possible_ms, Some(980_000));

    let mut now = hunt([290_000, 0], 0);
    now.result = RunResult::Interrupted;
    let view = overlay_view(&database, &runs, &now, 400_000, false);
    let rows: Vec<_> = view
        .rows
        .iter()
        .map(|row| (row.name.as_str(), row.pb))
        .collect();
    assert_eq!(
        rows,
        [
            ("87%", Some(300_000)),
            ("46.5%", Some(500_000)),
            ("End", Some(1_000_000))
        ]
    );
    assert_eq!((view.diff, view.rows[1].current), (Some(-10_000), true));
}

#[test]
fn with_two_monsters_the_overlay_follows_the_one_still_alive() {
    let database = Database::load().unwrap();
    let hunt = |first, second| RunRecord {
        monsters: vec![monster(26, first), monster(5, second)],
        ..run([0, 0, 0, 200_000])
    };
    let saved = save([hunt(
        [10, 20, 30, 40_000],
        [50_000, 60_000, 70_000, 200_000],
    )]);
    let now = RunRecord {
        result: RunResult::Interrupted,
        final_ms: None,
        kill_ms: None,
        official_ms: None,
        ..hunt([10, 20, 30, 35_000], [49_000, 0, 0, 0])
    };
    let view = overlay_view(&database, &saved, &now, 55_000, false);
    assert_eq!(view.status, "Gypceros");
    assert_eq!(view.rows[0].pb, Some(50_000));
    assert_eq!((view.diff, view.color), (Some(-1_000), Color::Ahead));
}

#[test]
fn proof_of_a_hero_shows_the_quest_timer_at_each_death() {
    let database = Database::load().unwrap();
    // Mort de chaque monstre et dégâts du joueur à cet instant. Zéro : encore en vie.
    let hunt = |deaths: &[(i32, u32, u32)]| RunRecord {
        quest_id: 579,
        quest_level: Some(10),
        first_hit_ms: Some(0),
        monsters: deaths
            .iter()
            .map(|&(id, end, damage)| MonsterRecord {
                damage_at_splits: (end > 0).then_some([None, None, None, Some(damage)]),
                ..monster(id, [0, 0, 0, end])
            })
            .collect(),
        ..run([0, 0, 0, 900_000])
    };
    let runs = save([hunt(&[
        (23, 200_000, 20_000),
        (24, 400_000, 30_000),
        (25, 600_000, 50_000),
        (27, 900_000, 80_000),
    ])]);
    let page = details(&database, &runs, 0, String::new());
    assert_eq!(page.run.quest, "Proof of a Hero");
    let [table] = page.run.tables.as_slice() else {
        panic!("un seul tableau attendu")
    };
    assert_eq!(table.names, ["Rey Dau", "Uth Duna", "Nu Udra", "Arkveld"]);
    let ends = [200_000, 400_000, 600_000, 900_000].map(Some).to_vec();
    assert_eq!(table.times, ends);
    assert_eq!(table.dps, [100, 50, 100, 100].map(Some).to_vec());
    assert_eq!(page.best_possible_ms, Some(900_000));

    let now = RunRecord {
        result: RunResult::Interrupted,
        final_ms: None,
        kill_ms: None,
        official_ms: None,
        ..hunt(&[(23, 180_000, 9_000), (24, 0, 0)])
    };
    let view = overlay_view(&database, &runs, &now, 320_000, false);
    let rows: Vec<_> = view
        .rows
        .iter()
        .map(|row| (row.time, row.pb, row.diff, row.dps, row.current))
        .collect();
    assert_eq!(
        rows,
        [
            (Some(180_000), ends[0], Some(-20_000), Some(50), false),
            (None, ends[1], None, None, true),
            (None, ends[2], None, None, false),
            (None, ends[3], None, None, false),
        ]
    );
    assert_eq!(
        (view.timer_ms, view.diff, view.color),
        (320_000, Some(-20_000), Color::Ahead)
    );
    // Uth Duna était déjà mort à ce moment dans le PB.
    let late = overlay_view(&database, &runs, &now, 410_000, false);
    assert_eq!((late.diff, late.color), (Some(10_000), Color::Behind));
}

#[test]
fn a_run_is_compared_with_the_best_of_each_friend_on_the_same_hunt() {
    let with = |weapon, players, started_at_ms, times| RunRecord {
        weapon: Some(weapon),
        players: Some(players),
        started_at_ms,
        ..run(times)
    };
    let blades = Weapon::DualBlades;
    let mine = save([
        with(blades, 1, 0, PB),
        with(blades, 2, 5_000_000, [10_000, 20_000, 30_000, 40_000]),
    ]);
    let ann = save([
        with(blades, 1, 0, [40_000, 80_000, 120_000, 170_000]),
        with(blades, 1, 0, [30_000, 70_000, 110_000, 150_000]),
        with(Weapon::Bow, 1, 0, [50_000, 90_000, 130_000, 160_000]),
        // Abandonnée, puis un autre nombre de joueurs.
        with(blades, 1, 0, [1_000, 2_000, 0, 0]),
        with(blades, 3, 0, [1_000, 2_000, 3_000, 4_000]),
    ]);
    // La même chasse à deux, vue de l'autre PC.
    let ben = save([with(blades, 2, 5_001_000, [10_000, 20_000, 30_000, 40_100])]);
    let people = [
        (None, "you", &mine),
        (Some("a"), "Ann", &ann),
        (Some("b"), "Ben", &ben),
    ]
    .map(|(id, name, runs)| Hunter { id, name, runs });
    let found = |owner: usize, index: usize| -> Vec<_> {
        let run = &people[owner].runs[index].run;
        let rivals = rivals(&people, owner, run).into_iter();
        rivals
            .map(|it| (it.name, it.id, it.weapon, it.final_ms, it.splits))
            .collect()
    };
    let row = |name: &str, id: &str, weapon: Weapon, times: [u32; 4]| {
        let splits = vec![Some(times.map(Some).to_vec())];
        (
            name.to_owned(),
            id.to_owned(),
            weapon.name(),
            times[3],
            splits,
        )
    };
    assert_eq!(
        found(0, 0),
        [
            row("Ann", "run-1", blades, [30_000, 70_000, 110_000, 150_000]),
            row(
                "Ann",
                "run-2",
                Weapon::Bow,
                [50_000, 90_000, 130_000, 160_000]
            ),
        ]
    );
    assert_eq!(found(0, 1), []);
    // Sur la page d'un ami, l'utilisateur est dans la liste.
    assert_eq!(found(1, 0), [row("you", "run-0", blades, PB)]);
}
