//! Type d'arme du joueur local et nombre de joueurs.
//!
//! La disposition des données vient de HunterPie (Apache-2.0, voir `THIRD_PARTY.md`).

use serde::{Deserialize, Serialize};

use crate::{AddressMap, Memory, ReadError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Weapon {
    GreatSword,
    SwordAndShield,
    DualBlades,
    LongSword,
    Hammer,
    HuntingHorn,
    Lance,
    Gunlance,
    SwitchAxe,
    ChargeBlade,
    InsectGlaive,
    Bow,
    HeavyBowgun,
    LightBowgun,
}

impl Weapon {
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::GreatSword,
            1 => Self::SwordAndShield,
            2 => Self::DualBlades,
            3 => Self::LongSword,
            4 => Self::Hammer,
            5 => Self::HuntingHorn,
            6 => Self::Lance,
            7 => Self::Gunlance,
            8 => Self::SwitchAxe,
            9 => Self::ChargeBlade,
            10 => Self::InsectGlaive,
            11 => Self::Bow,
            12 => Self::HeavyBowgun,
            13 => Self::LightBowgun,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::GreatSword => "Great Sword",
            Self::SwordAndShield => "Sword & Shield",
            Self::DualBlades => "Dual Blades",
            Self::LongSword => "Long Sword",
            Self::Hammer => "Hammer",
            Self::HuntingHorn => "Hunting Horn",
            Self::Lance => "Lance",
            Self::Gunlance => "Gunlance",
            Self::SwitchAxe => "Switch Axe",
            Self::ChargeBlade => "Charge Blade",
            Self::InsectGlaive => "Insect Glaive",
            Self::Bow => "Bow",
            Self::HeavyBowgun => "Heavy Bowgun",
            Self::LightBowgun => "Light Bowgun",
        }
    }
}

const WEAPON_CODE: u64 = 0xC8;
const PARTY_ELEMENTS: u64 = 0x10;
const PARTY_LENGTH: u64 = 0x18;
const ARRAY_CAPACITY: u64 = 0x1C;
const MAX_PLAYERS: i32 = 4;

/// Arme en main du joueur local. `None` si le code est inconnu.
pub fn read_weapon(
    memory: &impl Memory,
    base: u64,
    map: &AddressMap,
) -> Result<Option<Weapon>, ReadError> {
    let manager = base + map.address("Game::PlayerManager");
    let player = memory.read_pointer(memory.follow(manager, map.offsets("Player::Local"))?)?;
    let gear = memory.follow_pointers(player, map.offsets("Player::Gear"))?;
    let mut code = [0];
    memory.read(gear + WEAPON_CODE, &mut code)?;
    Ok(Weapon::from_code(code[0]))
}

/// Seulement la longueur de la liste du groupe. Le reste est lu dans `party.rs`, pour le DPS meter.
/// `None` si la liste n'a pas la forme attendue.
pub fn read_player_count(
    memory: &impl Memory,
    base: u64,
    map: &AddressMap,
) -> Result<Option<u8>, ReadError> {
    let manager = base + map.address("Game::PlayerManager");
    let party = memory.read_pointer(memory.follow(manager, map.offsets("Player::Party"))?)?;
    let elements = memory.read_pointer(party + PARTY_ELEMENTS)?;
    if memory.read_i32(elements + ARRAY_CAPACITY)? != MAX_PLAYERS {
        return Ok(None);
    }
    Ok(match memory.read_i32(party + PARTY_LENGTH)? {
        // Seul, la liste peut être vide.
        0 => Some(1),
        count @ 1..=MAX_PLAYERS => Some(count as u8),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::fake::FakeMemory;

    const BASE: u64 = 0x1_4000_0000;
    const MANAGER: u64 = 0x1000;
    const GEAR: u64 = 0x7000;
    const PARTY: u64 = 0x8000;
    const ELEMENTS: u64 = 0x9000;

    fn map() -> AddressMap {
        AddressMap::for_version("1.43.0.0").unwrap()
    }

    fn solo_with_bow() -> FakeMemory {
        let mut memory = FakeMemory::default();
        for (at, to) in [
            (BASE + map().address("Game::PlayerManager"), MANAGER),
            (MANAGER + 0x50, 0x2000),
            (0x2000 + 0x20, 0x3000),
            (0x3000 + 0x10, 0x4000),
            (0x4000 + 0x30, 0x5000),
            (0x5000 + 0x40, 0x6000),
            (0x6000 + 0x10, GEAR),
            (MANAGER + 0x60, PARTY),
            (PARTY + 0x10, ELEMENTS),
        ] {
            memory.put(at, &u64::to_le_bytes(to));
        }
        memory.put(GEAR + 0xC8, &[11]);
        memory.put(PARTY + 0x18, &1_i32.to_le_bytes());
        memory.put(ELEMENTS + 0x1C, &4_i32.to_le_bytes());
        memory
    }

    #[test]
    fn reads_the_weapon_type() {
        let mut memory = solo_with_bow();
        assert_eq!(read_weapon(&memory, BASE, &map()), Ok(Some(Weapon::Bow)));
        memory.put(GEAR + 0xC8, &[255]);
        assert_eq!(read_weapon(&memory, BASE, &map()), Ok(None));
    }

    #[test]
    fn reads_the_player_count() {
        let mut memory = solo_with_bow();
        for (length, expected) in [
            (0, Some(1)),
            (1, Some(1)),
            (4, Some(4)),
            (5, None),
            (-1, None),
        ] {
            memory.put(PARTY + 0x18, &i32::to_le_bytes(length));
            assert_eq!(read_player_count(&memory, BASE, &map()), Ok(expected));
        }
        memory.put(ELEMENTS + 0x1C, &9_i32.to_le_bytes());
        assert_eq!(read_player_count(&memory, BASE, &map()), Ok(None));
    }
}
