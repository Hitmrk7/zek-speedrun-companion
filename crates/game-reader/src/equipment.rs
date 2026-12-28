//! Équipement porté par le joueur local, lu dans sa sauvegarde chargée en mémoire.
//!
//! Le chemin vers la sauvegarde vient de HunterPie, le nom et le sens des champs de projets
//! publics (voir `THIRD_PARTY.md`). La place des champs en mémoire a été relevée en direct.

use serde::{Deserialize, Serialize};

use crate::{AddressMap, Memory, ReadError, Weapon};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EquipSlot {
    Weapon1,
    Head,
    Chest,
    Arms,
    Waist,
    Legs,
    Charm,
    Weapon2,
}

/// Une pièce portée, avec les valeurs brutes du jeu. Les noms viennent de `game-data`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquippedItem {
    pub slot: EquipSlot,
    /// Arme : type, identifiant, variante Artian. Armure : série, partie, 0. Charm : type, 1 ou 2, 0.
    pub values: [i32; 3],
    /// Bonus de fabrication des armes Artian, sinon 0.
    pub creation_bonus: i32,
    /// Cinq renforcements d'une arme Artian, sur trois chiffres chacun. Leurs noms sont inconnus.
    /// Absent des journaux les plus anciens.
    pub grinding_bonus: Option<u64>,
    /// Sens inconnu, gardé pour l'étudier.
    pub unknown: i32,
    pub flags: [u8; 4],
    /// Un élément par emplacement. `None` : vide ou absent.
    pub jewels: Vec<Option<i16>>,
    /// Charm aléatoire : trois talents, puis les emplacements. -1 partout ailleurs.
    pub charm_values: Vec<i16>,
}

impl EquippedItem {
    /// Code des bonus de set et de groupe d'une arme Artian, réparti dans le bonus de fabrication.
    ///
    /// Codage trouvé dans ree-save-editor (voir `THIRD_PARTY.md`).
    pub fn artian_skills(&self) -> Option<i32> {
        self.weapon()?;
        let digit = |power: u32| self.creation_bonus / 10_i32.pow(power) % 10;
        let code = digit(7) * 100 + digit(4) * 10 + digit(1);
        (code > 0).then_some(code)
    }

    /// Talents d'un charm aléatoire : (identifiant, niveau).
    pub fn random_charm_skills(&self) -> Vec<(i16, i16)> {
        if self.slot != EquipSlot::Charm || self.values[1] != 1 {
            return Vec::new();
        }
        self.charm_values
            .iter()
            .take(3)
            .filter(|value| **value > 0)
            .map(|value| (value % 1_000, value / 1_000))
            .collect()
    }

    fn is_consistent(&self) -> bool {
        let category = self.flags[1];
        let armor_part = |part| category <= 1 && self.values[1] == part;
        match self.slot {
            EquipSlot::Weapon1 | EquipSlot::Weapon2 => {
                category == CATEGORY_WEAPON && self.weapon().is_some()
            }
            EquipSlot::Head => armor_part(0),
            EquipSlot::Chest => armor_part(1),
            EquipSlot::Arms => armor_part(2),
            EquipSlot::Waist => armor_part(3),
            EquipSlot::Legs => armor_part(4),
            EquipSlot::Charm => category == CATEGORY_CHARM,
        }
    }

    pub fn weapon(&self) -> Option<Weapon> {
        matches!(self.slot, EquipSlot::Weapon1 | EquipSlot::Weapon2)
            .then(|| u8::try_from(self.values[0]).ok())
            .flatten()
            .and_then(Weapon::from_code)
    }
}

/// Seulement les emplacements occupés, dans l'ordre du jeu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Equipment(pub Vec<EquippedItem>);

impl Equipment {
    pub fn has_weapon(&self, weapon: Weapon) -> bool {
        self.0.iter().any(|item| item.weapon() == Some(weapon))
    }
}

/// Ordre des emplacements dans la liste d'index du jeu.
const SLOTS: [EquipSlot; 8] = [
    EquipSlot::Weapon1,
    EquipSlot::Head,
    EquipSlot::Chest,
    EquipSlot::Arms,
    EquipSlot::Waist,
    EquipSlot::Legs,
    EquipSlot::Charm,
    EquipSlot::Weapon2,
];
const SAVE_SLOTS: i32 = 3;
const CATEGORY_WEAPON: u8 = 0x0D;
const CATEGORY_CHARM: u8 = 0x15;

const ARRAY_COUNT: u64 = 0x1C;
const ARRAY_ELEMENTS: u64 = 0x20;
const GRINDING_BONUS: u64 = 0x10;
const CHARM_VALUES: u64 = 0x18;
const JEWELS: u64 = 0x20;
const UNKNOWN: u64 = 0x28;
const DATA_SIZE: usize = 0x18;

/// `None` si une pièce est incohérente : mieux vaut aucun équipement qu'un faux.
pub fn read_equipment(
    memory: &impl Memory,
    base: u64,
    map: &AddressMap,
) -> Result<Option<Equipment>, ReadError> {
    let manager = base + map.address("Game::SaveManager");
    let save_index = memory.read_i32(memory.follow(manager, map.offsets("Save::Index"))?)?;
    if !(0..SAVE_SLOTS).contains(&save_index) {
        return Ok(None);
    }
    let saves = memory.follow(manager, map.offsets("Save::Data"))?;
    let save = memory.read_pointer(saves + save_index as u64 * 8)?;
    let index = memory.follow_pointers(save, map.offsets("Equip::Index"))?;
    let equip_box = memory.follow_pointers(save, map.offsets("Equip::Box"))?;
    let box_size = memory.read_i32(equip_box + ARRAY_COUNT)?;
    if memory.read_i32(index + ARRAY_COUNT)? < SLOTS.len() as i32 {
        return Ok(None);
    }

    let mut items = Vec::new();
    for (position, slot) in (0..).zip(SLOTS) {
        let place = memory.read_i32(index + ARRAY_ELEMENTS + position * 4)?;
        if place == -1 {
            continue;
        }
        if !(0..box_size).contains(&place) {
            return Ok(None);
        }
        let address = memory.read_pointer(equip_box + ARRAY_ELEMENTS + place as u64 * 8)?;
        let item = read_item(memory, address, slot)?;
        if !item.is_consistent() {
            return Ok(None);
        }
        items.push(item);
    }
    Ok((!items.is_empty()).then_some(Equipment(items)))
}

fn read_item(
    memory: &impl Memory,
    address: u64,
    slot: EquipSlot,
) -> Result<EquippedItem, ReadError> {
    let mut data = [0; DATA_SIZE];
    memory.read(address + UNKNOWN, &mut data)?;
    let number =
        |index: usize| i32::from_le_bytes(std::array::from_fn(|byte| data[index * 4 + byte]));
    let mut grinding = [0; 8];
    memory.read(address + GRINDING_BONUS, &mut grinding)?;
    Ok(EquippedItem {
        slot,
        unknown: number(0),
        creation_bonus: number(1),
        grinding_bonus: Some(u64::from_le_bytes(grinding)).filter(|bonus| *bonus > 0),
        values: [number(2), number(3), number(4)],
        flags: number(5).to_le_bytes(),
        jewels: read_shorts(memory, address + JEWELS)?
            .into_iter()
            .map(|id| (id >= 0).then_some(id))
            .collect(),
        charm_values: read_shorts(memory, address + CHARM_VALUES)?,
    })
}

/// Petit tableau de nombres sur 2 octets (3 ou 4 éléments attendus).
fn read_shorts(memory: &impl Memory, pointer: u64) -> Result<Vec<i16>, ReadError> {
    let array = memory.read_pointer(pointer)?;
    let count = memory.read_i32(array + ARRAY_COUNT)?;
    if !(0..=8).contains(&count) {
        return Err(ReadError::Unreadable);
    }
    let mut bytes = vec![0; count as usize * 2];
    memory.read(array + ARRAY_ELEMENTS, &mut bytes)?;
    Ok(bytes
        .as_chunks()
        .0
        .iter()
        .map(|short| i16::from_le_bytes(*short))
        .collect())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::memory::fake::FakeMemory;

    const BASE: u64 = 0x1_4000_0000;
    const INDEX: u64 = 0x5000;
    const BOX: u64 = 0x6000;
    const ITEMS: u64 = 0x10_0000;

    fn map() -> AddressMap {
        AddressMap::for_version("1.43.0.0").unwrap()
    }

    fn pointer(memory: &mut FakeMemory, at: u64, to: u64) {
        memory.put(at, &to.to_le_bytes());
    }

    fn numbers(memory: &mut FakeMemory, at: u64, values: &[i32]) {
        for (index, value) in (0..).zip(values) {
            memory.put(at + index * 4, &value.to_le_bytes());
        }
    }

    fn shorts(memory: &mut FakeMemory, at: u64, values: &[i16]) {
        memory.put(at + 0x1C, &(values.len() as i32).to_le_bytes());
        for (index, value) in (0..).zip(values) {
            memory.put(at + 0x20 + index * 2, &value.to_le_bytes());
        }
    }

    /// Valeurs relevées en jeu le 28 décembre 2026.
    fn real_equipment() -> FakeMemory {
        let m = &mut FakeMemory::default();
        let (manager, holder, save, equip) = (0x1000, 0x2000, 0x3000, 0x4000);
        pointer(m, BASE + map().address("Game::SaveManager"), manager);
        m.put(manager + 0xE0, &0_i32.to_le_bytes());
        pointer(m, manager + 0x80, holder);
        pointer(m, holder + 0x10, holder + 0x100);
        pointer(m, holder + 0x100 + 0x20, save);
        pointer(m, save + 0x90, equip);
        pointer(m, equip + 0x10, equip + 0x100);
        pointer(m, equip + 0x110, INDEX);
        pointer(m, equip + 0x18, BOX);
        numbers(m, INDEX + 0x1C, &[15, 0, 1, 2, 3, 4, 5, 6, 7]);
        numbers(m, BOX + 0x1C, &[8]);
        let none = [-1; 4];
        let pieces: [([i32; 6], [i16; 3], [i16; 4]); 8] = [
            ([22611, 12071001, 2, 91, 0, 0x0100_0D05], [8, 302, 12], none),
            ([82200, 0, 100, 0, 0, 0x0100_0000], [126, 190, -1], none),
            ([75000, 0, 169, 1, 0, 0x0000_0100], [126, 167, -1], none),
            ([82200, 0, 96, 2, 0, 0x0100_0100], [126, 167, 190], none),
            ([25620, 0, 168, 3, 0, 0x0000_0100], [167, 190, 68], none),
            ([0, 0, 227, 4, 0, 0], [126, 169, -1], none),
            (
                [0, 0, 191, 1, 0, 0x0001_1500],
                [68, 68, -1],
                [3002, 3069, 0, 1100],
            ),
            (
                [18812, 21081011, 11, 98, 0, 0x0100_0D05],
                [390, -1, 101],
                none,
            ),
        ];
        for (position, (data, jewels, charm)) in (0..).zip(pieces) {
            let item = ITEMS + position * 0x1000;
            pointer(m, BOX + 0x20 + position * 8, item);
            numbers(m, item + 0x28, &data);
            // Seul le renforcement de l'arc a été relevé.
            let grinding = if position == 7 { 16_009_016_015_012 } else { 0 };
            pointer(m, item + 0x10, grinding);
            pointer(m, item + 0x18, item + 0x100);
            shorts(m, item + 0x100, &charm);
            pointer(m, item + 0x20, item + 0x200);
            shorts(m, item + 0x200, &jewels);
        }
        std::mem::take(m)
    }

    fn read(memory: &FakeMemory) -> Option<Equipment> {
        read_equipment(memory, BASE, &map()).unwrap()
    }

    pub fn sample() -> Equipment {
        read(&real_equipment()).unwrap()
    }

    #[test]
    fn reads_the_eight_slots() {
        let equipment = sample();
        let slots: Vec<_> = equipment.0.iter().map(|item| item.slot).collect();
        assert_eq!(slots, SLOTS);
        assert_eq!(equipment.0[0].weapon(), Some(Weapon::DualBlades));
        assert_eq!(equipment.0[0].values[1], 91);
        assert_eq!(equipment.0[0].creation_bonus, 12_071_001);
        assert_eq!(equipment.0[1].values, [100, 0, 0]);
        assert_eq!(equipment.0[1].jewels, [Some(126), Some(190), None]);
        assert!(equipment.has_weapon(Weapon::Bow));
        assert!(!equipment.has_weapon(Weapon::Hammer));
    }

    #[test]
    fn reads_the_artian_bonuses() {
        let equipment = sample();
        assert_eq!(equipment.0[0].artian_skills(), Some(170));
        assert_eq!(equipment.0[7].artian_skills(), Some(281));
        assert_eq!(equipment.0[7].grinding_bonus, Some(16_009_016_015_012));
        assert_eq!(equipment.0[1].artian_skills(), None);
    }

    #[test]
    fn an_empty_slot_keeps_the_position_of_the_next_jewel() {
        assert_eq!(sample().0[7].jewels, [Some(390), None, Some(101)]);
    }

    #[test]
    fn reads_random_charm_skills() {
        let equipment = sample();
        assert_eq!(equipment.0[6].random_charm_skills(), [(2, 3), (69, 3)]);
        assert!(equipment.0[1].random_charm_skills().is_empty());
    }

    #[test]
    fn a_missing_piece_is_skipped() {
        let mut memory = real_equipment();
        numbers(&mut memory, INDEX + 0x20 + 4, &[-1]);
        let equipment = read(&memory).unwrap();
        assert_eq!(equipment.0.len(), 7);
        assert_eq!(equipment.0[1].slot, EquipSlot::Chest);
    }

    #[test]
    fn inconsistent_data_gives_no_equipment() {
        // Des jambes à la place de la tête.
        let mut memory = real_equipment();
        numbers(&mut memory, INDEX + 0x20 + 4, &[5]);
        assert_eq!(read(&memory), None);
        // Un index hors du coffre.
        let mut memory = real_equipment();
        numbers(&mut memory, INDEX + 0x20, &[9_999]);
        assert_eq!(read(&memory), None);
        // Un type d'arme inexistant.
        let mut memory = real_equipment();
        numbers(&mut memory, ITEMS + 0x30, &[40]);
        assert_eq!(read(&memory), None);
    }
}
