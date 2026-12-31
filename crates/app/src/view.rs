//! Prépare les runs pour l'affichage : noms, PB, comparaisons, équipement.

use game_data::{Database, SkillGrant, SkillKind, weapon_kind};
use game_reader::{
    EquipSlot, EquippedItem, MonsterRecord, RunRecord, RunResult, SavedRun, Weapon, best_run,
};
use serde::Serialize;

use crate::records::{Hunter, is_same_hunt};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MonsterView {
    pub number: i32,
    pub name: String,
    pub icon: String,
    pub max_health: Option<f32>,
    pub captured: bool,
}

/// Un tableau de paliers : un par monstre, ou un seul pour toute la quête si chaque mort est un
/// palier.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SplitTable {
    /// Seulement s'il y a plusieurs tableaux.
    pub title: Option<String>,
    pub by_monster: bool,
    /// Noms et temps des paliers. Leur nombre dépend du monstre.
    pub names: Vec<String>,
    pub times: Vec<Option<u32>>,
    /// Dégâts par seconde de l'auteur de la run, pour chaque segment.
    pub dps: Vec<Option<u32>>,
    /// Pourcentage de chaque segment qu'il a passé à taper.
    pub uptime: Vec<Option<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PbStatus {
    /// Le PB actuel.
    Current,
    /// PB le jour où elle a été faite, battu depuis.
    Beaten,
    No,
}

/// Une ligne de la liste.
#[derive(Debug, Clone, Serialize)]
pub struct RunRow {
    pub id: String,
    /// Rang parmi les runs comparables, dans l'ordre des dates. `None` si rien n'est comparable.
    pub number: Option<usize>,
    pub attempts: usize,
    pub quest: String,
    pub quest_kind: String,
    pub stars: Option<u8>,
    pub strength: Option<u8>,
    pub monsters: Vec<MonsterView>,
    pub tables: Vec<SplitTable>,
    pub weapon: Option<&'static str>,
    pub weapon_icon: Option<String>,
    pub players: Option<u8>,
    pub started_at_ms: u64,
    pub game_version: String,
    pub result: RunResult,
    pub final_ms: Option<u32>,
    pub official_ms: Option<u32>,
    /// Dégâts de l'auteur de la run. `None` pour les runs d'avant cet ajout.
    pub damage: Option<u32>,
    pub dps: Option<u32>,
    pub uptime: Option<u8>,
    pub pb: PbStatus,
    pub has_note: bool,
    /// Seulement si elle vient d'un autre appareil du même compte.
    pub device: Option<String>,
}

/// Une run avec laquelle comparer.
#[derive(Debug, Serialize)]
pub struct Comparison {
    pub id: String,
    pub number: usize,
    pub result: RunResult,
    pub pb: PbStatus,
    pub final_ms: Option<u32>,
    /// Paliers dans le même ordre que les tableaux de la run affichée.
    pub splits: Vec<Option<Vec<Option<u32>>>>,
}

/// La meilleure run d'une autre personne du groupe, avec une arme, sur la même chasse.
#[derive(Debug, Serialize)]
pub struct Rival {
    /// Absent : l'utilisateur, sur la page d'un ami.
    pub friend: Option<String>,
    pub name: String,
    pub id: String,
    pub weapon: &'static str,
    pub final_ms: u32,
    /// Comme dans `Comparison`.
    pub splits: Vec<Option<Vec<Option<u32>>>>,
}

#[derive(Debug, Serialize)]
pub struct SkillLine {
    pub name: String,
    pub level: u32,
    pub effect: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct JewelView {
    pub name: String,
    pub icon: Option<String>,
    pub skills: Vec<SkillLine>,
}

#[derive(Debug, Serialize)]
pub struct PieceView {
    pub slot: EquipSlot,
    pub label: String,
    pub name: String,
    pub icon: String,
    pub skills: Vec<SkillLine>,
    pub jewels: Vec<JewelView>,
}

#[derive(Debug, Serialize)]
pub struct ActiveSkill {
    pub name: String,
    pub kind: &'static str,
    /// Niveau atteint. Pour un bonus de set ou de groupe : 0 s'il n'est pas actif.
    pub level: u32,
    pub max_level: u32,
    /// Seulement pour les bonus de set et de groupe.
    pub pieces: Option<u32>,
    pub rank_name: Option<String>,
    pub effect: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RunDetails {
    pub run: RunRow,
    pub comparisons: Vec<Comparison>,
    /// Comparaison proposée : le PB, ou l'ancien PB si cette run est le PB.
    pub compare_to: Option<String>,
    /// Les autres personnes du groupe, la plus rapide d'abord.
    pub rivals: Vec<Rival>,
    /// Somme des meilleurs segments de toutes les runs comparables.
    pub best_possible_ms: Option<u32>,
    pub average_ms: Option<u32>,
    pub equipment: Vec<PieceView>,
    pub skills: Vec<ActiveSkill>,
    /// Éléments absents de la base : le total des skills est alors incomplet.
    pub unknown_items: usize,
    pub note: String,
}

pub fn or_number(name: Option<&str>, number: i32) -> String {
    name.map_or_else(|| format!("Unknown #{number}"), str::to_owned)
}

pub fn weapon_icon(weapon: Weapon) -> String {
    format!("weapon-{}", weapon_kind(weapon))
}

pub fn monster_name(database: &Database, monster: &MonsterRecord) -> String {
    let name = database.monster(monster.id, monster.role_id, monster.legendary_id);
    or_number(name, monster.id)
}

/// Un nom par monstre, sans « Arch-tempered » : la place manque dans l'overlay.
pub fn hero_names(database: &Database, run: &RunRecord) -> Vec<String> {
    let name = |(id, _)| or_number(database.monster(id, 0, 0), id);
    run.hero_monsters().map(name).to_vec()
}

fn tables(database: &Database, run: &RunRecord) -> Vec<SplitTable> {
    if run.is_by_monster() {
        return vec![SplitTable {
            title: None,
            by_monster: true,
            names: hero_names(database, run),
            times: run.times().unwrap_or_default(),
            dps: run.hero_dps(),
            uptime: run.hero_uptime(),
        }];
    }
    let several = run.monsters.len() > 1;
    let table = |monster: &MonsterRecord| SplitTable {
        title: several.then(|| monster_name(database, monster)),
        by_monster: false,
        names: monster.split_names().iter().map(|&it| it.into()).collect(),
        times: monster.times(),
        dps: run.segment_dps(monster),
        uptime: run.segment_uptime(monster),
    };
    run.monsters.iter().map(table).collect()
}

pub fn pb_status(runs: &[SavedRun], index: usize) -> PbStatus {
    let run = &runs[index].run;
    if run.result != RunResult::Cleared || run.final_ms.is_none() {
        return PbStatus::No;
    }
    match best_run(runs.iter().map(|saved| &saved.run), run) {
        Some(best) if std::ptr::eq(best, run) => PbStatus::Current,
        Some(_) => {
            let before = best_run(runs[..index].iter().map(|saved| &saved.run), run);
            let was_best = before.is_none_or(|best| run.final_ms < best.final_ms);
            if was_best {
                PbStatus::Beaten
            } else {
                PbStatus::No
            }
        }
        None => PbStatus::No,
    }
}

/// Nom et type de la quête, sauf pour une enquête.
fn quest_name(database: &Database, runs: &[SavedRun], quest_id: i32) -> (String, String) {
    if let (Some(name), Some(kind)) = (database.quest(quest_id), database.quest_kind(quest_id)) {
        return (name.to_owned(), kind.to_owned());
    }
    // Une run abandonnée peut manquer de monstres : toutes celles de la quête servent.
    let mut found = runs
        .iter()
        .map(|saved| &saved.run)
        .filter(|run| run.quest_id == quest_id && !run.is_investigation())
        .filter_map(|run| {
            let monsters = run.monsters.iter();
            let targets: Vec<_> = monsters
                .map(|it| (it.id, it.role_id, it.legendary_id))
                .collect();
            database.event_quest(quest_id, run.quest_level, &targets)
        });
    match found.next() {
        Some(quest) if found.all(|other| other.name == quest.name) => {
            (quest.name.clone(), quest.kind.clone())
        }
        _ => (or_number(None, quest_id), "quest".to_owned()),
    }
}

/// `runs` est trié par date.
pub fn row(database: &Database, runs: &[SavedRun], index: usize, has_note: bool) -> RunRow {
    let SavedRun { id, run } = &runs[index];
    let comparable = |saved: &&SavedRun| saved.run.is_comparable_to(run);
    let (quest, quest_kind) = if run.is_investigation() {
        ("Investigation".to_owned(), "Investigation".to_owned())
    } else {
        let (quest, kind) = quest_name(database, runs, run.quest_id);
        (quest, kind[..1].to_uppercase() + &kind[1..])
    };
    RunRow {
        id: id.clone(),
        number: run
            .is_comparable_to(run)
            .then(|| runs[..=index].iter().filter(comparable).count()),
        attempts: runs.iter().filter(comparable).count(),
        quest,
        quest_kind,
        stars: run.quest_level,
        strength: run.quest_strength,
        monsters: run
            .monsters
            .iter()
            .map(|monster| MonsterView {
                number: monster.id,
                name: monster_name(database, monster),
                icon: format!("monster-{}", monster.id),
                max_health: monster.max_health,
                captured: monster.outcome == Some(game_reader::MonsterStatus::Captured),
            })
            .collect(),
        tables: tables(database, run),
        weapon: run.weapon.map(|weapon| weapon.name()),
        weapon_icon: run.weapon.map(weapon_icon),
        players: run.players,
        started_at_ms: run.started_at_ms,
        game_version: run.game_version.clone(),
        result: run.result,
        final_ms: run.final_ms,
        official_ms: run.official_ms,
        damage: run.damage,
        dps: run.dps,
        uptime: run.uptime,
        pb: pb_status(runs, index),
        has_note,
        device: None,
    }
}

/// Les paliers de `other`, dans l'ordre des tableaux de `run`. Deux monstres identiques sont
/// associés dans leur ordre d'apparition. Si les morts sont les paliers, la deuxième se compare à
/// la deuxième.
pub fn aligned_splits(run: &RunRecord, other: &RunRecord) -> Vec<Option<Vec<Option<u32>>>> {
    if run.is_by_monster() {
        return vec![other.times()];
    }
    let identity = |monster: &MonsterRecord| (monster.id, monster.role_id, monster.legendary_id);
    let mut left: Vec<_> = other.monsters.iter().collect();
    run.monsters
        .iter()
        .map(|monster| {
            let found = left
                .iter()
                .position(|other| identity(other) == identity(monster))?;
            Some(left.remove(found).times())
        })
        .collect()
}

/// Durée de chaque segment. `None` pour un segment dont une borne manque.
pub fn segments(times: &[Option<u32>]) -> Vec<Option<u32>> {
    let starts = std::iter::once(&Some(0)).chain(times);
    let length = |(start, end): (&Option<u32>, &Option<u32>)| (*end)?.checked_sub((*start)?);
    starts.zip(times).map(length).collect()
}

pub fn best_possible(runs: &[&RunRecord]) -> Option<u32> {
    let all: Vec<_> = runs
        .iter()
        .filter_map(|run| run.times())
        .map(|times| segments(&times))
        .collect();
    // Des runs comparables ont le même monstre, donc les mêmes segments.
    (0..all.first()?.len())
        .map(|index| all.iter().filter_map(|segments| segments[index]).min())
        .sum()
}

fn average(runs: &[&RunRecord]) -> Option<u32> {
    let times: Vec<u64> = runs
        .iter()
        .filter_map(|run| run.final_ms.map(u64::from))
        .collect();
    let sum: u64 = times.iter().sum();
    u32::try_from(sum.checked_div(times.len() as u64)?).ok()
}

fn skill_line(grant: &SkillGrant) -> SkillLine {
    SkillLine {
        name: grant.skill.name.clone(),
        level: grant.level,
        effect: grant.effect().map(str::to_owned),
    }
}

fn piece(database: &Database, item: &EquippedItem) -> PieceView {
    let info = database.item_info(item);
    let (mut label, icon) = match item.slot {
        EquipSlot::Weapon1 | EquipSlot::Weapon2 => match item.weapon() {
            Some(weapon) => (weapon.name().to_owned(), weapon_icon(weapon)),
            None => ("Weapon".to_owned(), String::new()),
        },
        EquipSlot::Charm => ("Charm".to_owned(), "charm".to_owned()),
        slot => {
            let name = format!("{slot:?}");
            let icon = format!("armor-{}", name.to_lowercase());
            (name, icon)
        }
    };
    if item.slot == EquipSlot::Weapon2 {
        label += " (secondary)";
    }
    PieceView {
        slot: item.slot,
        label,
        name: info.as_ref().map_or_else(
            || format!("Unknown {:?}", item.values),
            |info| info.name.to_owned(),
        ),
        icon: info
            .as_ref()
            .map_or(icon.clone(), |info| format!("{icon}-r{}", info.rarity)),
        skills: info
            .iter()
            .flat_map(|info| info.skills.iter().map(skill_line))
            .collect(),
        jewels: item
            .jewels
            .iter()
            .flatten()
            .map(|number| match database.jewel_info(*number) {
                Some(jewel) => JewelView {
                    name: jewel.name.to_owned(),
                    icon: Some(format!("jewel-{}-{}", jewel.level, jewel.color)),
                    skills: jewel.skills.iter().map(skill_line).collect(),
                },
                None => JewelView {
                    name: format!("Unknown #{number}"),
                    icon: None,
                    skills: Vec::new(),
                },
            })
            .collect(),
    }
}

/// Les deux armes d'abord, comme sur la maquette.
fn slot_order(slot: EquipSlot) -> usize {
    match slot {
        EquipSlot::Weapon1 => 0,
        EquipSlot::Weapon2 => 1,
        EquipSlot::Head => 2,
        EquipSlot::Chest => 3,
        EquipSlot::Arms => 4,
        EquipSlot::Waist => 5,
        EquipSlot::Legs => 6,
        EquipSlot::Charm => 7,
    }
}

/// Les meilleures runs du groupe sur la même chasse que `run`, une par personne et par arme.
/// `owner` : la place dans `people` de la personne qui a fait `run`.
pub fn rivals(people: &[Hunter], owner: usize, run: &RunRecord) -> Vec<Rival> {
    let Some(key) = run.hunt_key() else {
        return Vec::new();
    };
    let mut found: Vec<(Rival, Weapon)> = Vec::new();
    for (index, person) in people.iter().enumerate() {
        if index == owner {
            continue;
        }
        let first = found.len();
        for SavedRun { id, run: other } in person.runs {
            let (Some(final_ms), Some(weapon)) = (other.final_ms, other.weapon) else {
                continue;
            };
            // Ensemble dans la même chasse, les temps sont les mêmes : rien à comparer.
            if other.result != RunResult::Cleared
                || other.hunt_key().as_ref() != Some(&key)
                || is_same_hunt(run, other)
            {
                continue;
            }
            let rival = Rival {
                friend: person.id.map(str::to_owned),
                name: person.name.to_owned(),
                id: id.clone(),
                weapon: weapon.name(),
                final_ms,
                splits: aligned_splits(run, other),
            };
            match found[first..].iter_mut().find(|(_, used)| *used == weapon) {
                Some((best, _)) if final_ms < best.final_ms => *best = rival,
                Some(_) => {}
                None => found.push((rival, weapon)),
            }
        }
    }
    let mut rivals: Vec<_> = found.into_iter().map(|(rival, _)| rival).collect();
    rivals.sort_by_key(|rival| rival.final_ms);
    rivals
}

pub fn details(database: &Database, runs: &[SavedRun], index: usize, note: String) -> RunDetails {
    let run = &runs[index].run;
    let category: Vec<usize> = (0..runs.len())
        .filter(|other| runs[*other].run.is_comparable_to(run))
        .collect();
    let comparisons: Vec<_> = category
        .iter()
        .enumerate()
        .filter(|(_, other)| **other != index)
        .map(|(position, other)| {
            let SavedRun { id, run: other_run } = &runs[*other];
            Comparison {
                id: id.clone(),
                number: position + 1,
                result: other_run.result,
                pb: pb_status(runs, *other),
                final_ms: other_run.final_ms,
                splits: aligned_splits(run, other_run),
            }
        })
        // Une run arrêtée avant le premier palier n'a rien à comparer.
        .filter(|other| {
            let reached = |times: &Vec<Option<u32>>| {
                [times.first(), times.last()]
                    .into_iter()
                    .flatten()
                    .any(Option::is_some)
            };
            other.final_ms.is_some() || other.splits.iter().flatten().any(reached)
        })
        .collect();
    let compare_to = comparisons
        .iter()
        .filter(|other| other.final_ms.is_some())
        .min_by_key(|other| other.final_ms)
        .map(|other| other.id.clone());
    let category: Vec<_> = category.iter().map(|other| &runs[*other].run).collect();

    let mut equipment = Vec::new();
    let mut skills = Vec::new();
    let mut unknown_items = 0;
    if let Some(worn) = &run.equipment {
        let mut items: Vec<_> = worn.0.iter().collect();
        items.sort_by_key(|item| slot_order(item.slot));
        equipment.extend(items.into_iter().map(|item| piece(database, item)));
        let (totals, unknown) = database.skills(worn);
        unknown_items = unknown;
        skills.extend(totals.iter().map(|total| {
            let rank = total.rank();
            let is_bonus = matches!(total.skill.kind, SkillKind::Set | SkillKind::Group);
            ActiveSkill {
                name: total.skill.name.clone(),
                kind: match total.skill.kind {
                    SkillKind::Armor => "armor",
                    SkillKind::Weapon => "weapon",
                    SkillKind::Set => "set",
                    SkillKind::Group => "group",
                },
                level: rank.map_or(0, |rank| rank.level),
                max_level: total
                    .skill
                    .ranks
                    .iter()
                    .map(|rank| rank.level)
                    .max()
                    .unwrap_or(0),
                pieces: is_bonus.then_some(total.points),
                rank_name: rank.and_then(|rank| rank.name.clone()),
                effect: rank.map(|rank| rank.effect.clone()),
            }
        }));
    }
    RunDetails {
        run: row(database, runs, index, !note.is_empty()),
        comparisons,
        compare_to,
        rivals: Vec::new(),
        best_possible_ms: best_possible(&category),
        average_ms: average(&category),
        equipment,
        skills,
        unknown_items,
        note,
    }
}
