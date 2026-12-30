//! Noms anglais et effets des skills, à partir des numéros lus dans le jeu.
//!
//! La base vient de mhdb-wilds-data, voir `docs/base-de-donnees.md`.

use std::collections::{BTreeMap, HashMap};

use game_reader::{EquipSlot, Equipment, EquippedItem, Weapon};
use serde::{Deserialize, Serialize};

/// Niveau de chaque skill, par identifiant de la base.
type Skills = BTreeMap<String, u32>;

#[derive(Debug, Deserialize)]
pub struct Skill {
    pub id: i64,
    pub number: Option<i32>,
    pub name: String,
    pub kind: SkillKind,
    pub ranks: Vec<SkillRank>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillKind {
    Armor,
    Weapon,
    Set,
    Group,
}

#[derive(Debug, Deserialize)]
pub struct SkillRank {
    pub level: u32,
    /// Seuls les bonus de set et de groupe ont un nom par niveau.
    pub name: Option<String>,
    pub effect: String,
}

#[derive(Debug, Deserialize)]
struct Monster {
    number: Option<i32>,
    name: String,
    variants: Vec<Variant>,
}

#[derive(Debug, Deserialize)]
struct Variant {
    kind: String,
    name: String,
}

/// Ce que la barre de vie montre d'une espèce.
#[derive(Debug, Deserialize)]
pub struct MonsterTraits {
    number: i32,
    crowns: Option<CrownSizes>,
    pub capturable: bool,
    pub types: Vec<String>,
    pub weaknesses: Vec<String>,
    /// Nom de chaque partie, dans l'ordre du jeu. `None` : partie inconnue.
    pub parts: Vec<Option<String>>,
}

#[derive(Debug, Deserialize)]
struct CrownSizes {
    gold: i16,
    silver: i16,
    mini: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Crown {
    Gold,
    Silver,
    Mini,
}

impl MonsterTraits {
    /// Couronne pour cette taille, en pourcentage de la taille normale.
    pub fn crown(&self, size: i16) -> Option<Crown> {
        let sizes = self.crowns.as_ref()?;
        match size {
            _ if size >= sizes.gold => Some(Crown::Gold),
            _ if size >= sizes.silver => Some(Crown::Silver),
            _ if size <= sizes.mini => Some(Crown::Mini),
            _ => None,
        }
    }
}

/// Ce qui passe de chaque sorte de dégâts sur une ou plusieurs parties, en pour cent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hitzone {
    /// `None` : partie sans nom dans le jeu.
    pub name: Option<String>,
    pub slash: u8,
    pub blunt: u8,
    pub pierce: u8,
    pub fire: u8,
    pub water: u8,
    pub thunder: u8,
    pub ice: u8,
    pub dragon: u8,
}

impl Hitzone {
    pub fn elements(&self) -> [u8; 5] {
        [self.fire, self.water, self.thunder, self.ice, self.dragon]
    }
}

/// Le taux le plus bas et le plus haut, en pour cent.
type Rate = [u8; 2];

/// D'où vient un objet, et avec quel taux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drop {
    pub name: String,
    /// Récompenses de fin de quête.
    pub reward: Option<Rate>,
    pub carve: Option<Rate>,
    /// Sur la queue ou le membre coupé.
    pub severed: Option<Rate>,
    /// En détruisant une plaie.
    pub wound: Option<Rate>,
    /// Pareil, seulement sur un monstre alpha ou tempéré.
    pub tempered_wound: Option<Rate>,
    pub broken: Option<Broken>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Broken {
    /// Les parties à casser. `None` : sans nom dans le jeu.
    pub parts: Option<String>,
    pub chance: Rate,
}

impl Drop {
    fn rates(&self) -> impl Iterator<Item = Rate> {
        let all = [self.reward, self.carve, self.severed, self.wound];
        let broken = self.broken.as_ref().map(|broken| broken.chance);
        all.into_iter()
            .chain([self.tempered_wound, broken])
            .flatten()
    }

    pub fn has_source(&self) -> bool {
        self.rates().next().is_some()
    }

    /// Le meilleur taux sans viser une partie. Un objet qu'on n'a qu'en la cassant vient en dernier.
    pub fn best_rate(&self) -> u8 {
        let all = [self.reward, self.carve, self.wound, self.tempered_wound];
        let best = all.into_iter().flatten().map(|[_, most]| most).max();
        best.or(self.severed.map(|[_, most]| most)).unwrap_or(100)
    }
}

/// Hitzones et objets d'un grand monstre.
#[derive(Debug, Deserialize)]
pub struct MonsterGuide {
    number: i32,
    pub hitzones: Vec<Hitzone>,
    low: Vec<Drop>,
    high: Vec<Drop>,
}

impl MonsterGuide {
    /// Les objets de ce rang et son nom. Certains monstres n'existent que dans l'autre.
    pub fn drops(&self, high: bool) -> (Vec<Drop>, &'static str) {
        if self.low.is_empty() || (high && !self.high.is_empty()) {
            (self.high.clone(), "High rank")
        } else {
            (self.low.clone(), "Low rank")
        }
    }
}

/// Chasseur de soutien.
#[derive(Debug, Deserialize)]
struct Npc {
    number: i32,
    name: String,
}

#[derive(Debug, Deserialize)]
struct AilmentData {
    number: i32,
    name: String,
    color: String,
}

#[derive(Debug, Deserialize)]
struct Quest {
    number: Option<i32>,
    name: String,
    kind: String,
}

/// Quête événement ou défi : absente de la base, tirée de la page officielle de Capcom.
#[derive(Debug, Deserialize)]
pub struct EventQuest {
    pub name: String,
    pub kind: String,
    level: u8,
    /// Connu seulement si l'utilisateur a confirmé le nom en jeu.
    number: Option<i32>,
    /// Nom complet de chaque monstre. À plusieurs, la variante n'est pas toujours connue.
    targets: Vec<String>,
}

/// Défis libres : même monstre et mêmes étoiles qu'une quête événement, donc jamais devinés.
/// Supposé d'après leurs codes de mission (602000, 622000, 632000, 642000 et 652000).
const FREE_CHALLENGES: [i32; 5] = [462, 536, 547, 557, 559];

#[derive(Debug, Deserialize)]
struct WeaponData {
    number: Option<i32>,
    kind: String,
    name: String,
    rarity: u8,
    skills: Skills,
}

#[derive(Debug, Deserialize)]
struct Armor {
    number: Option<i32>,
    rarity: u8,
    pieces: Vec<ArmorPiece>,
}

#[derive(Debug, Deserialize)]
struct ArmorPiece {
    kind: String,
    name: String,
    skills: Skills,
}

#[derive(Debug, Deserialize)]
struct Charm {
    number: Option<i32>,
    random: bool,
    ranks: Vec<CharmRank>,
}

#[derive(Debug, Deserialize)]
struct CharmRank {
    level: i32,
    name: String,
    rarity: u8,
    skills: Skills,
}

#[derive(Debug, Deserialize)]
struct Jewel {
    number: Option<i32>,
    name: String,
    level: u8,
    color: String,
    skills: Skills,
}

/// Bonus de set et de groupe d'une arme Artian.
#[derive(Debug, Deserialize)]
struct ArtianSkills {
    number: i32,
    skills: Vec<i64>,
}

pub struct Database {
    artian_skills: Vec<ArtianSkills>,
    skills: Vec<Skill>,
    monsters: Vec<Monster>,
    traits: Vec<MonsterTraits>,
    guides: Vec<MonsterGuide>,
    ailments: Vec<AilmentData>,
    npcs: Vec<Npc>,
    quests: Vec<Quest>,
    event_quests: Vec<EventQuest>,
    weapons: Vec<WeaponData>,
    armors: Vec<Armor>,
    charms: Vec<Charm>,
    jewels: Vec<Jewel>,
}

/// Un skill donné par une pièce ou un jewel, avec son niveau.
#[derive(Debug, Clone, Copy)]
pub struct SkillGrant<'a> {
    pub skill: &'a Skill,
    pub level: u32,
}

impl SkillGrant<'_> {
    /// Effet de ce niveau. `None` pour un bonus de set ou de groupe : il dépend des autres pièces.
    pub fn effect(&self) -> Option<&str> {
        match self.skill.kind {
            SkillKind::Set | SkillKind::Group => None,
            SkillKind::Armor | SkillKind::Weapon => {
                let ranks = &self.skill.ranks;
                let rank = ranks.iter().find(|rank| rank.level == self.level)?;
                Some(&rank.effect)
            }
        }
    }
}

#[derive(Debug)]
pub struct ItemInfo<'a> {
    pub name: &'a str,
    pub rarity: u8,
    /// Skills propres à la pièce, sans ses jewels. Ceux d'un charm aléatoire compris.
    pub skills: Vec<SkillGrant<'a>>,
}

#[derive(Debug)]
pub struct JewelInfo<'a> {
    pub name: &'a str,
    /// Taille du jewel, de 1 à 3.
    pub level: u8,
    pub color: &'a str,
    pub skills: Vec<SkillGrant<'a>>,
}

struct FoundItem<'a> {
    name: &'a str,
    rarity: u8,
    skills: &'a Skills,
}

/// Total d'un skill sur tout l'équipement.
#[derive(Debug)]
pub struct SkillTotal<'a> {
    pub skill: &'a Skill,
    /// Somme des niveaux. Pour un bonus de set ou de groupe : nombre de pièces.
    pub points: u32,
}

impl SkillTotal<'_> {
    /// Niveau atteint et son effet. `None` si le bonus de set ou de groupe n'est pas actif.
    ///
    /// Seuils vus en jeu : 2 et 4 pièces pour un set, 3 pour un groupe.
    pub fn rank(&self) -> Option<&SkillRank> {
        let level = match self.skill.kind {
            SkillKind::Set => self.points / 2,
            SkillKind::Group => self.points / 3,
            SkillKind::Armor | SkillKind::Weapon => self.points,
        };
        self.skill
            .ranks
            .iter()
            .filter(|rank| rank.level <= level)
            .max_by_key(|rank| rank.level)
    }
}

macro_rules! table {
    ($name:literal) => {
        serde_json::from_str(include_str!(concat!(
            "../../../data/database/",
            $name,
            ".json"
        )))
    };
}

impl Database {
    pub fn load() -> serde_json::Result<Self> {
        Ok(Self {
            artian_skills: table!("artian_skills")?,
            skills: table!("skills")?,
            monsters: table!("monsters")?,
            traits: table!("monster_traits")?,
            guides: table!("monster_guides")?,
            ailments: table!("ailments")?,
            npcs: table!("npcs")?,
            quests: table!("quests")?,
            event_quests: table!("event_quests")?,
            weapons: table!("weapons")?,
            armors: table!("armors")?,
            charms: table!("charms")?,
            jewels: table!("jewels")?,
        })
    }

    pub fn quest(&self, number: i32) -> Option<&str> {
        let quest = self.quests.iter().find(|it| it.number == Some(number))?;
        Some(&quest.name)
    }

    /// Type de la quête dans la base (« optional », « event »...).
    pub fn quest_kind(&self, number: i32) -> Option<&str> {
        let quest = self.quests.iter().find(|it| it.number == Some(number))?;
        Some(&quest.kind)
    }

    /// Quête événement de ce numéro, ou la seule qui a ces étoiles et ces monstres.
    ///
    /// `targets` : numéro, rôle et légende de chaque monstre. `None` si deux quêtes conviennent.
    pub fn event_quest(
        &self,
        number: i32,
        level: Option<u8>,
        targets: &[(i32, i32, i32)],
    ) -> Option<&EventQuest> {
        let mut quests = self.event_quests.iter();
        if let Some(quest) = quests.find(|quest| quest.number == Some(number)) {
            return Some(quest);
        }
        if FREE_CHALLENGES.contains(&number) {
            return None;
        }
        let names = |exact: bool| -> Option<Vec<&str>> {
            let name = |&(id, role, legendary)| match exact {
                true => self.monster(id, role, legendary),
                false => self.monster(id, 0, 0),
            };
            let mut names: Vec<_> = targets.iter().map(name).collect::<Option<_>>()?;
            names.sort_unstable();
            Some(names)
        };
        let (exact, species) = (names(true)?, names(false)?);
        let mut found = self.event_quests.iter().filter(|quest| {
            let mut wanted: Vec<_> = quest.targets.iter().map(String::as_str).collect();
            wanted.sort_unstable();
            quest.number.is_none()
                && Some(quest.level) == level
                && (wanted == exact || wanted.len() > 1 && wanted == species)
        });
        found.next().filter(|_| found.next().is_none())
    }

    /// Nom du monstre, avec sa variante comme dans le jeu (« Tempered Doshaguma »).
    pub fn monster(&self, number: i32, role_id: i32, legendary_id: i32) -> Option<&str> {
        let monster = self.monsters.iter().find(|it| it.number == Some(number))?;
        let kind = match (legendary_id, role_id) {
            (2, _) => "arch-tempered",
            (1, _) => "tempered",
            (_, 3) => "frenzied",
            (_, 1) => "alpha",
            _ => return Some(&monster.name),
        };
        let variant = monster.variants.iter().find(|variant| variant.kind == kind);
        Some(variant.map_or(&monster.name, |variant| &variant.name))
    }

    pub fn monster_traits(&self, number: i32) -> Option<&MonsterTraits> {
        self.traits.iter().find(|it| it.number == number)
    }

    /// `None` pour un petit monstre.
    pub fn monster_guide(&self, number: i32) -> Option<&MonsterGuide> {
        self.guides.iter().find(|it| it.number == number)
    }

    /// Nom et couleur d'une altération.
    pub fn ailment(&self, number: i32) -> Option<(&str, &str)> {
        let ailment = self.ailments.iter().find(|it| it.number == number)?;
        Some((&ailment.name, &ailment.color))
    }

    /// Nom d'un chasseur de soutien.
    pub fn npc(&self, number: i32) -> Option<&str> {
        let npc = self.npcs.iter().find(|it| it.number == number)?;
        Some(&npc.name)
    }

    pub fn jewel(&self, number: i16) -> Option<&str> {
        self.find_jewel(number).map(|jewel| jewel.name.as_str())
    }

    pub fn item(&self, item: &EquippedItem) -> Option<&str> {
        self.find_item(item).map(|found| found.name)
    }

    pub fn item_info(&self, item: &EquippedItem) -> Option<ItemInfo<'_>> {
        let found = self.find_item(item)?;
        let mut skills = self.grants(found.skills);
        for (number, level) in item.random_charm_skills() {
            let number = Some(i32::from(number));
            if let Some(skill) = self.skills.iter().find(|it| it.number == number) {
                let level = u32::try_from(level).unwrap_or(0);
                skills.push(SkillGrant { skill, level });
            }
        }
        if let Some(code) = item.artian_skills()
            && let Some(artian) = self.artian_skills.iter().find(|it| it.number == code)
        {
            let given = |skill: &&Skill| artian.skills.contains(&skill.id);
            let bonuses = self.skills.iter().filter(given);
            skills.extend(bonuses.map(|skill| SkillGrant { skill, level: 1 }));
        }
        Some(ItemInfo {
            name: found.name,
            rarity: found.rarity,
            skills,
        })
    }

    pub fn jewel_info(&self, number: i16) -> Option<JewelInfo<'_>> {
        let jewel = self.find_jewel(number)?;
        Some(JewelInfo {
            name: &jewel.name,
            level: jewel.level,
            color: &jewel.color,
            skills: self.grants(&jewel.skills),
        })
    }

    /// Le niveau le plus haut d'abord, puis par nom. Les bonus de set et de groupe à la fin.
    fn grants(&self, skills: &Skills) -> Vec<SkillGrant<'_>> {
        let mut grants: Vec<_> = skills
            .iter()
            .filter_map(|(id, level)| {
                let id: i64 = id.parse().ok()?;
                let skill = self.skills.iter().find(|skill| skill.id == id)?;
                Some(SkillGrant {
                    skill,
                    level: *level,
                })
            })
            .collect();
        grants.sort_by_key(|grant| {
            let is_bonus = matches!(grant.skill.kind, SkillKind::Set | SkillKind::Group);
            (is_bonus, u32::MAX - grant.level, &grant.skill.name)
        });
        grants
    }

    /// Total des skills donnés par l'arme en main, l'armure, le charm et leurs jewels.
    ///
    /// Le second résultat est le nombre d'éléments inconnus de la base : s'il n'est pas nul,
    /// le total est incomplet.
    pub fn skills(&self, equipment: &Equipment) -> (Vec<SkillTotal<'_>>, usize) {
        let by_id: HashMap<String, usize> = self
            .skills
            .iter()
            .enumerate()
            .map(|(index, skill)| (skill.id.to_string(), index))
            .collect();
        let mut points = vec![0; self.skills.len()];
        let mut unknown = 0;
        let mut add = |index: Option<usize>, level: u32| match index {
            Some(index) => points[index] += level,
            None => unknown += 1,
        };
        for item in &equipment.0 {
            // La seconde arme ne donne rien tant qu'elle n'est pas en main.
            if item.slot == EquipSlot::Weapon2 {
                continue;
            }
            for (number, level) in item.random_charm_skills() {
                let number = Some(i32::from(number));
                let index = self.skills.iter().position(|it| it.number == number);
                add(index, u32::try_from(level).unwrap_or(0));
            }
            if let Some(code) = item.artian_skills() {
                match self.artian_skills.iter().find(|it| it.number == code) {
                    Some(artian) => {
                        for id in &artian.skills {
                            add(by_id.get(&id.to_string()).copied(), 1);
                        }
                    }
                    None => add(None, 0),
                }
            }
            let jewels = item
                .jewels
                .iter()
                .flatten()
                .map(|number| self.find_jewel(*number).map(|jewel| &jewel.skills));
            let own = self.find_item(item).map(|found| found.skills);
            for skills in jewels.chain([own]) {
                match skills {
                    Some(skills) => {
                        for (id, level) in skills {
                            add(by_id.get(id).copied(), *level);
                        }
                    }
                    None => add(None, 0),
                }
            }
        }
        let mut totals: Vec<_> = self
            .skills
            .iter()
            .zip(points)
            .filter(|(_, points)| *points > 0)
            .map(|(skill, points)| SkillTotal { skill, points })
            .collect();
        totals.sort_by(|a, b| {
            let is_bonus = |kind| matches!(kind, SkillKind::Set | SkillKind::Group);
            let order = |total: &SkillTotal| {
                (
                    is_bonus(total.skill.kind),
                    total.rank().is_none(),
                    u32::MAX - total.points,
                )
            };
            order(a)
                .cmp(&order(b))
                .then_with(|| a.skill.name.cmp(&b.skill.name))
        });
        (totals, unknown)
    }

    fn find_jewel(&self, number: i16) -> Option<&Jewel> {
        let number = Some(i32::from(number));
        self.jewels.iter().find(|jewel| jewel.number == number)
    }

    fn find_item(&self, item: &EquippedItem) -> Option<FoundItem<'_>> {
        let [first, second, _] = item.values;
        let part = match item.slot {
            EquipSlot::Weapon1 | EquipSlot::Weapon2 => {
                let kind = weapon_kind(item.weapon()?);
                let weapon = self
                    .weapons
                    .iter()
                    .find(|weapon| weapon.number == Some(second) && weapon.kind == kind)?;
                return Some(FoundItem {
                    name: &weapon.name,
                    rarity: weapon.rarity,
                    skills: &weapon.skills,
                });
            }
            EquipSlot::Charm => {
                let charm = self.charms.iter().find(|it| it.number == Some(first))?;
                let rank = if charm.random {
                    charm.ranks.first()
                } else {
                    charm.ranks.iter().find(|rank| rank.level == second)
                }?;
                return Some(FoundItem {
                    name: &rank.name,
                    rarity: rank.rarity,
                    skills: &rank.skills,
                });
            }
            EquipSlot::Head => "head",
            EquipSlot::Chest => "chest",
            EquipSlot::Arms => "arms",
            EquipSlot::Waist => "waist",
            EquipSlot::Legs => "legs",
        };
        let armor = self.armors.iter().find(|it| it.number == Some(first))?;
        let piece = armor.pieces.iter().find(|piece| piece.kind == part)?;
        Some(FoundItem {
            name: &piece.name,
            rarity: armor.rarity,
            skills: &piece.skills,
        })
    }
}

/// Nom d'un type d'arme dans la base et les icônes. « Sword & Shield » devient « sword-shield », comme dans la base.
pub fn weapon_kind(weapon: Weapon) -> String {
    weapon
        .name()
        .to_lowercase()
        .replace(" & ", "-")
        .replace(' ', "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(slot: EquipSlot, values: [i32; 3], jewels: &[i16], charm: &[i16]) -> EquippedItem {
        EquippedItem {
            slot,
            values,
            creation_bonus: 0,
            grinding_bonus: None,
            unknown: 0,
            flags: [0; 4],
            jewels: jewels.iter().map(|id| Some(*id)).collect(),
            charm_values: charm.to_vec(),
        }
    }

    /// Équipement lu en jeu le 28 décembre 2026, comparé à des captures d'écran.
    fn seen_in_game() -> Equipment {
        Equipment(vec![
            item(EquipSlot::Weapon1, [2, 91, 0], &[8, 302, 12], &[]),
            item(EquipSlot::Head, [100, 0, 0], &[126, 190], &[]),
            item(EquipSlot::Chest, [169, 1, 0], &[126, 167], &[]),
            item(EquipSlot::Arms, [96, 2, 0], &[126, 167, 190], &[]),
            item(EquipSlot::Waist, [168, 3, 0], &[167, 190, 68], &[]),
            item(EquipSlot::Legs, [227, 4, 0], &[126, 169], &[]),
            item(
                EquipSlot::Charm,
                [191, 1, 0],
                &[68, 68],
                &[3002, 3069, 0, 1100],
            ),
            item(EquipSlot::Weapon2, [11, 98, 0], &[390, 101], &[]),
        ])
    }

    #[test]
    fn names_match_the_screenshots() {
        let database = Database::load().unwrap();
        let equipment = seen_in_game();
        let names: Vec<_> = equipment.0.iter().map(|it| database.item(it)).collect();
        assert_eq!(
            names,
            [
                "Eternal Cusp",
                "G. Ebony Helm β",
                "Gogmazios Mail β",
                "G. Rathalos Vambraces β",
                "Gogmazios Coil α",
                "Sororal Boots α",
                "Secret Charm",
                "Calamitous Angel",
            ]
            .map(Some)
        );
        for (number, name) in [
            (8, "Critical Jewel III [3]"),
            (12, "Mastery Jewel [3]"),
            (68, "Physique Jewel [1]"),
            (101, "Spread Jewel [3]"),
            (126, "Tenderizer Jewel [3]"),
            (167, "Counter Jewel [2]"),
            (169, "Phoenix Jewel [2]"),
            (190, "Sane Jewel [1]"),
            (302, "Blaze/Handicraft Jwl [3]"),
            (390, "Dragon/Bandolier Jwl [3]"),
        ] {
            assert_eq!(database.jewel(number), Some(name));
        }
    }

    #[test]
    fn quests_and_monsters_match_the_game() {
        let database = Database::load().unwrap();
        assert_eq!(database.quest(93), Some("Scorching Simian"));
        assert_eq!(database.quest(391), None);
        assert_eq!(database.monster(26, 0, 0), Some("Ajarakan"));
        assert_eq!(database.monster(5, 0, 0), Some("Gypceros"));
        assert_eq!(database.monster(16, 1, 1), Some("Tempered Doshaguma"));
        assert_eq!(database.monster(16, 1, 0), Some("Alpha Doshaguma"));
        assert_eq!(database.monster(9_999, 0, 0), None);
    }

    #[test]
    fn event_quests_are_found_by_stars_and_monsters() {
        let database = Database::load().unwrap();
        let name = |number, level, targets: &[_]| {
            let quest = database.event_quest(number, Some(level), targets)?;
            Some(quest.name.as_str())
        };
        let (rey_dau, arkveld) = ((23, 0, 2), (27, 0, 2));
        // Confirmées en jeu : le numéro suffit.
        assert_eq!(name(558, 10, &[]), Some("Freedom from Solitude"));
        assert_eq!(name(584, 9, &[]), Some("Specter of Their Sins"));
        // 9999 : numéro inventé pour le test.
        assert_eq!(name(9999, 8, &[rey_dau]), Some("A Silent Flash"));
        let ten_stars = name(9999, 10, &[rey_dau]);
        assert_eq!(ten_stars, Some("Ruler of the Desert Kingdom"));
        assert_eq!(name(9999, 10, &[arkveld]), Some("Event: Unchained Arkveld"));
        // L'ordre des monstres ne compte pas.
        for targets in [[(8, 0, 1), (1, 0, 1)], [(1, 0, 1), (8, 0, 1)]] {
            assert_eq!(name(9999, 7, &targets), Some("Endless Sky, Endless Sea"));
        }
        let four = [(25, 0, 2), (23, 0, 2), arkveld, (24, 0, 2)];
        assert_eq!(name(579, 10, &four[..2]), Some("Proof of a Hero"));
        // Rien de sûr : variante différente, deux quêtes possibles, défi libre, monstre manquant.
        assert_eq!(name(9999, 8, &[(23, 0, 1)]), None);
        assert_eq!(name(9999, 6, &[(31, 0, 1)]), None);
        assert_eq!(name(462, 8, &[rey_dau]), None);
        assert_eq!(name(9999, 7, &[(8, 0, 1)]), None);
        assert_eq!(name(9999, 8, &[]), None);
    }

    #[test]
    fn event_quests_use_known_monsters() {
        let database = Database::load().unwrap();
        let known = |target: &String| {
            database.monsters.iter().any(|monster| {
                monster.name == *target || monster.variants.iter().any(|it| it.name == *target)
            })
        };
        for quest in &database.event_quests {
            assert!(quest.targets.iter().all(known), "{}", quest.name);
            assert!((1..=10).contains(&quest.level));
            assert!(quest.number.is_none_or(|it| database.quest(it).is_none()));
        }
    }

    #[test]
    fn the_hp_bar_data_is_complete() {
        let database = Database::load().unwrap();
        for traits in &database.traits {
            assert!(!traits.weaknesses.is_empty(), "{}", traits.number);
        }
        let ajarakan = database.monster_traits(26).unwrap();
        assert!(ajarakan.capturable);
        assert_eq!(ajarakan.crown(100), None);
        assert_eq!(ajarakan.crown(130), Some(Crown::Gold));
        assert_eq!(ajarakan.crown(50), Some(Crown::Mini));
        assert_eq!(database.ailment(3), Some(("Poison", "poison")));
        assert_eq!(database.ailment(2), None);
        assert_eq!(database.npc(9), Some("Olivia"));
        assert_eq!(database.npc(5), None);
    }

    #[test]
    fn skills_are_added_up_and_capped() {
        let database = Database::load().unwrap();
        let total = |equipment: &Equipment, name: &str| {
            let (totals, unknown) = database.skills(equipment);
            assert_eq!(unknown, 0);
            let total = totals.iter().find(|total| total.skill.name == name)?;
            Some((
                total.points,
                total
                    .rank()
                    .map(|rank| (rank.level, rank.effect.to_owned())),
            ))
        };
        let charm = Equipment(vec![item(
            EquipSlot::Charm,
            [191, 1, 0],
            &[],
            &[3002, 3069, 0, 1100],
        )]);
        assert_eq!(
            total(&charm, "Critical Eye"),
            Some((3, Some((3, "Affinity +12%".to_owned()))))
        );

        // Trois fois le même charm : le niveau s'arrête au maximum du skill.
        let many = Equipment(vec![charm.0[0].clone(); 3]);
        assert_eq!(
            total(&many, "Critical Eye"),
            Some((9, Some((5, "Affinity +20%".to_owned()))))
        );
    }

    /// Second équipement du 28 décembre 2026, comparé à l'écran « Active Skills » du jeu.
    #[test]
    fn totals_match_the_active_skills_screen() {
        let database = Database::load().unwrap();
        let mut bow = item(EquipSlot::Weapon1, [11, 98, 0], &[390, 8, 101], &[]);
        bow.creation_bonus = 21_081_011;
        let equipment = Equipment(vec![
            bow,
            item(EquipSlot::Head, [96, 0, 0], &[126, 126], &[]),
            item(EquipSlot::Chest, [169, 1, 0], &[126, 129], &[]),
            item(EquipSlot::Arms, [100, 2, 0], &[126, 124], &[]),
            item(EquipSlot::Waist, [168, 3, 0], &[129, 68, 68], &[]),
            item(EquipSlot::Legs, [169, 4, 0], &[123, 124, 68], &[]),
            item(EquipSlot::Charm, [11, 3, 0], &[], &[]),
        ]);
        let (totals, unknown) = database.skills(&equipment);
        assert_eq!(unknown, 0);
        let mut seen: Vec<_> = totals
            .iter()
            .map(|total| {
                let level = total.rank().map_or(0, |rank| rank.level);
                (total.skill.name.as_str(), level)
            })
            .collect();
        seen.sort_unstable();
        assert_eq!(
            seen,
            [
                ("Adrenaline Rush", 2),
                ("Agitator", 5),
                ("Aquatic/Oilsilt Mobility", 1),
                ("Burst", 3),
                ("Constitution", 3),
                ("Critical Boost", 3),
                ("Divine Blessing", 1),
                ("Dragon Attack", 3),
                ("Ebony Odogaron's Power", 1),
                ("Gogmapocalypse", 2),
                ("Gravios's Protection", 0),
                ("Guardian's Protection", 0),
                ("Lord's Fury", 0),
                ("Peak Performance", 5),
                ("Rathalos's Flare", 1),
                ("Speed Eating", 2),
                ("Spread/Power Shots", 1),
                ("Stamina Surge", 2),
                ("Tetrad Shot", 1),
                ("Weakness Exploit", 5),
            ]
        );
    }

    #[test]
    fn unknown_items_are_counted_and_the_second_weapon_is_ignored() {
        let database = Database::load().unwrap();
        let equipment = Equipment(vec![
            item(EquipSlot::Head, [9_999, 0, 0], &[9_999], &[]),
            item(EquipSlot::Weapon2, [11, 98, 0], &[390], &[]),
        ]);
        let (totals, unknown) = database.skills(&equipment);
        assert!(totals.is_empty());
        assert_eq!(unknown, 2);
    }

    #[test]
    fn every_weapon_type_is_in_the_database() {
        let database = Database::load().unwrap();
        for code in 0..14 {
            let weapon = item(EquipSlot::Weapon1, [code, 0, 0], &[], &[]);
            let kind = weapon_kind(weapon.weapon().unwrap());
            assert!(database.weapons.iter().any(|it| it.kind == kind), "{kind}");
        }
    }
}
