//! Lecture des grands monstres présents.
//!
//! La disposition des données et le sens des codes viennent de HunterPie
//! (Apache-2.0, voir `THIRD_PARTY.md`).

use serde::{Deserialize, Serialize};

use crate::crypto::HealthKeys;
use crate::{AddressMap, Memory, ReadError};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    /// Faux pour des PV absurdes, à ne jamais utiliser pour un palier.
    pub fn is_plausible(self) -> bool {
        self.max.is_finite() && self.max > 0.0 && (0.0..=self.max).contains(&self.current)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonsterStatus {
    Alive,
    Dead,
    Captured,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monster {
    /// Adresse en mémoire : distingue deux monstres de la même espèce.
    pub address: u64,
    pub id: i32,
    /// Codes bruts de variante.
    pub role_id: i32,
    pub legendary_id: i32,
    pub target_key: Option<i32>,
    pub status: Option<MonsterStatus>,
    pub health: Option<Health>,
}

const MAX_MONSTERS: i32 = 700;
/// « Em » en UTF-16 : le nom interne de chaque monstre commence ainsi.
const MONSTER_MAGIC: i32 = 0x006D_0045;

const ENABLED: usize = 0x10;
const ID: usize = 0x48;
const ROLE_ID: usize = 0x4C;
const LEGENDARY_ID: usize = 0x50;
const CATEGORY: usize = 0x54;
const BASIC_DATA_SIZE: usize = CATEGORY + 4;

const HEALTH: u64 = 0x10;
const MAX_HEALTH: u64 = 0x18;
const ENCRYPTED_VALUE: u64 = 0x10;
const ACTION_ID: u64 = 0xFC;

pub fn read_monsters(
    memory: &impl Memory,
    base: u64,
    map: &AddressMap,
) -> Result<Vec<Monster>, ReadError> {
    let list = memory.follow(
        base + map.address("Game::EnemyManager"),
        map.offsets("Environment::MonsterList"),
    )?;
    let elements = memory.read_pointer(list)?;
    let count = memory.read_i32(list + 8)?.clamp(0, MAX_MONSTERS) as usize;
    let mut pointers = vec![0; count * 8];
    memory.read(elements + 0x20, &mut pointers)?;

    let keys = HealthKeys::read(memory, base, map)?;
    Ok(pointers
        .as_chunks()
        .0
        .iter()
        .map(|bytes| u64::from_le_bytes(*bytes))
        .filter(|address| *address != 0)
        // Un monstre illisible (en cours d'apparition ou de disparition) est ignoré.
        .filter_map(|address| read_monster(memory, address, map, &keys).ok().flatten())
        .collect())
}

/// `None` si ce n'est pas un grand monstre actif.
fn read_monster(
    memory: &impl Memory,
    address: u64,
    map: &AddressMap,
    keys: &HealthKeys,
) -> Result<Option<Monster>, ReadError> {
    let basic_address = memory.follow_pointers(address, map.offsets("Monster::BasicData"))?;
    let mut basic = [0; BASIC_DATA_SIZE];
    memory.read(basic_address, &mut basic)?;
    let field = |offset| i32::from_le_bytes(std::array::from_fn(|index| basic[offset + index]));
    if basic[ENABLED] != 1 || field(CATEGORY) != 0 {
        return Ok(None);
    }
    if last_i32(memory, address, map.offsets("Monster::Magic"))? != MONSTER_MAGIC {
        return Ok(None);
    }
    Ok(Some(Monster {
        address,
        id: field(ID),
        role_id: field(ROLE_ID),
        legendary_id: field(LEGENDARY_ID),
        target_key: last_i32(memory, address, map.offsets("Monster::TargetKey")).ok(),
        status: read_status(memory, address, map).ok(),
        health: read_health(memory, address, map, keys).ok().flatten(),
    }))
}

/// Suit la chaîne, puis lit un nombre (et non un pointeur) au dernier décalage.
fn last_i32(memory: &impl Memory, address: u64, offsets: &[u64]) -> Result<i32, ReadError> {
    let (last, pointers) = offsets.split_last().ok_or(ReadError::Null)?;
    memory.read_i32(memory.follow_pointers(address, pointers)? + last)
}

fn read_status(
    memory: &impl Memory,
    address: u64,
    map: &AddressMap,
) -> Result<MonsterStatus, ReadError> {
    let ai = memory.follow_pointers(address, map.offsets("Monster::AI"))?;
    Ok(match memory.read_i32(ai + ACTION_ID)? {
        0 => MonsterStatus::Dead,
        10 => MonsterStatus::Captured,
        _ => MonsterStatus::Alive,
    })
}

fn read_health(
    memory: &impl Memory,
    address: u64,
    map: &AddressMap,
    keys: &HealthKeys,
) -> Result<Option<Health>, ReadError> {
    let component = memory.follow_pointers(address, map.offsets("Monster::Health"))?;
    let current = read_stable_block(memory, component + HEALTH)?;
    let max = read_stable_block(memory, component + MAX_HEALTH)?;
    Ok(keys
        .decrypt(current)
        .zip(keys.decrypt(max))
        .map(|(current, max)| Health { current, max }))
}

/// Lit deux fois et compare : un bloc lu pendant que le jeu l'écrit donnerait un faux nombre.
pub(crate) fn read_stable_block(memory: &impl Memory, pointer: u64) -> Result<[u8; 16], ReadError> {
    let address = memory.read_pointer(pointer)? + ENCRYPTED_VALUE;
    let (mut first, mut second) = ([0; 16], [0; 16]);
    memory.read(address, &mut first)?;
    memory.read(address, &mut second)?;
    if first == second {
        Ok(first)
    } else {
        Err(ReadError::Unreadable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::tests::{KEY, ROUND, encrypt};
    use crate::memory::fake::FakeMemory;

    const BASE: u64 = 0x1_4000_0000;
    const MONSTER: u64 = 0x10_0000;
    const BASIC: u64 = MONSTER + 0x4000;
    const AI: u64 = MONSTER + 0x5000;
    const HEALTH_VALUE: u64 = MONSTER + 0x7000;

    fn map() -> AddressMap {
        AddressMap::for_version("1.43.0.0").unwrap()
    }

    fn pointer(memory: &mut FakeMemory, at: u64, to: u64) {
        memory.put(at, &to.to_le_bytes());
    }

    /// Un monstre d'identifiant 16, avec 24 960 PV sur 52 000, et une case vide avant lui.
    fn one_monster() -> FakeMemory {
        let m = &mut FakeMemory::default();
        let (manager, elements) = (0x1000, 0x2000);
        pointer(m, BASE + map().address("Game::EnemyManager"), manager);
        pointer(m, manager + 0x2D0, elements);
        m.put(manager + 0x2D8, &2_i32.to_le_bytes());
        pointer(m, elements + 0x20, 0);
        pointer(m, elements + 0x28, MONSTER);
        m.put(BASE + map().address("Encryption::Key"), &KEY);
        m.put(BASE + map().address("Encryption::Round"), &ROUND);

        let (name, text) = (MONSTER + 0x1000, MONSTER + 0x1100);
        pointer(m, MONSTER + 0x10, name);
        pointer(m, name + 0x28, text);
        m.put(text + 0x14, &MONSTER_MAGIC.to_le_bytes());

        let (context, data, target) = (MONSTER + 0x2000, MONSTER + 0x3000, MONSTER + 0x3800);
        pointer(m, MONSTER + 0x30, context);
        pointer(m, context + 0x40, data);
        pointer(m, data + 0x108, BASIC);
        pointer(m, data + 0x100, target);
        pointer(m, data + 0xE8, AI);
        m.put(target + 0x18, &7_i32.to_le_bytes());
        m.put(AI + 0xFC, &55_i32.to_le_bytes());
        m.put(BASIC, &[0; BASIC_DATA_SIZE]);
        m.put(BASIC + 0x10, &[1]);
        m.put(BASIC + 0x48, &16_i32.to_le_bytes());
        m.put(BASIC + 0x50, &1_i32.to_le_bytes());

        let (holder, component) = (MONSTER + 0x6000, MONSTER + 0x6800);
        pointer(m, context + 0x38, holder);
        pointer(m, holder + 0x10, component);
        pointer(m, component + 0x10, HEALTH_VALUE);
        pointer(m, component + 0x18, HEALTH_VALUE + 0x100);
        m.put(HEALTH_VALUE + 0x10, &encrypt(24_960.0));
        m.put(HEALTH_VALUE + 0x110, &encrypt(52_000.0));
        std::mem::take(m)
    }

    fn read(memory: &FakeMemory) -> Vec<Monster> {
        read_monsters(memory, BASE, &map()).unwrap()
    }

    #[test]
    fn reads_a_monster_and_its_health() {
        assert_eq!(
            read(&one_monster()),
            [Monster {
                address: MONSTER,
                id: 16,
                role_id: 0,
                legendary_id: 1,
                target_key: Some(7),
                status: Some(MonsterStatus::Alive),
                health: Some(Health {
                    current: 24_960.0,
                    max: 52_000.0
                }),
            }]
        );
    }

    #[test]
    fn detects_death_and_capture() {
        for (action, expected) in [(0, MonsterStatus::Dead), (10, MonsterStatus::Captured)] {
            let mut memory = one_monster();
            memory.put(AI + 0xFC, &i32::to_le_bytes(action));
            assert_eq!(read(&memory)[0].status, Some(expected));
        }
    }

    #[test]
    fn ignores_disabled_and_small_monsters() {
        let mut disabled = one_monster();
        disabled.put(BASIC + 0x10, &[0]);
        assert!(read(&disabled).is_empty());

        let mut small = one_monster();
        small.put(BASIC + 0x54, &1_i32.to_le_bytes());
        assert!(read(&small).is_empty());
    }

    #[test]
    fn missing_health_is_not_zero_health() {
        let mut memory = one_monster();
        memory.put(MONSTER + 0x6810, &0_u64.to_le_bytes());
        assert_eq!(read(&memory)[0].health, None);
    }

    #[test]
    fn absurd_health_is_not_plausible() {
        let health = |current, max| Health { current, max };
        assert!(health(0.0, 52_000.0).is_plausible());
        assert!(health(52_000.0, 52_000.0).is_plausible());
        assert!(!health(0.0, 0.0).is_plausible());
        assert!(!health(-1.0, 52_000.0).is_plausible());
        assert!(!health(60_000.0, 52_000.0).is_plausible());
        assert!(!health(f32::NAN, 52_000.0).is_plausible());
        assert!(!health(1.0, f32::INFINITY).is_plausible());
    }
}
