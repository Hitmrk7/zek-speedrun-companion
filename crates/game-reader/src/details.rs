//! Ce que la barre de vie montre en plus des PV : ciblage, endurance, rage, seuil de capture,
//! taille, altérations et parties. Seule la vie des parties est chiffrée, voir `parts.rs`.
//!
//! La disposition des données vient de HunterPie (Apache-2.0, voir `THIRD_PARTY.md`).

use crate::crypto::HealthKeys;
use crate::parts::{Part, read_parts};
use crate::{AddressMap, Memory, ReadError};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Gauge {
    pub current: f32,
    pub max: f32,
}

impl Gauge {
    pub(crate) fn checked(current: f32, max: f32) -> Option<Self> {
        let is_valid = current.is_finite() && max.is_finite() && current >= 0.0 && max > 0.0;
        is_valid.then_some(Self { current, max })
    }
}

/// Une altération, ou la rage et l'endurance qui sont rangées pareil.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ailment {
    pub id: i32,
    pub active: bool,
    /// Accumulation avant le déclenchement.
    pub buildup: Option<Gauge>,
    /// Temps restant, en secondes. `None` si l'altération n'est pas active.
    pub timer: Option<Gauge>,
}

/// `None` : donnée illisible, à ne pas afficher.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MonsterDetails {
    /// Le joueur a verrouillé la caméra sur ce monstre.
    pub targeted: bool,
    pub stamina: Option<Gauge>,
    pub enrage: Option<Ailment>,
    /// Part des PV (0 à 1) sous laquelle le monstre est capturable.
    pub capture: Option<f32>,
    /// Taille en pourcentage de la taille normale.
    pub size: Option<i16>,
    pub ailments: Vec<Ailment>,
    /// Dans l'ordre du jeu.
    pub parts: Option<Vec<Part>>,
}

const BUILDUP: u64 = 0x20;
const BUILDUP_CURRENT: u64 = 0x14;
const BUILDUP_MAX: u64 = 0x1C;
const TIMER_CURRENT: u64 = 0x48;
const TIMER_MAX: u64 = 0x4C;
const IS_ACTIVE: u64 = 0x58;
const AILMENT_ID: u64 = 0xB4;

const ARRAY_COUNT: u64 = 0x1C;
const ARRAY_ITEMS: u64 = 0x20;
const MAX_AILMENTS: i32 = 30;

const CAPTURE: u64 = 0x20;
const SIZE: u64 = 0x3EC;
const HAS_FIXED_SIZE: u64 = 0x3F0;
const FIXED_SIZE: u64 = 0x3F2;

/// Monstre verrouillé par la caméra. `None` s'il n'y en a pas.
pub fn read_target(memory: &impl Memory, base: u64, map: &AddressMap) -> Option<u64> {
    let manager = base + map.address("Game::CameraManager");
    let target = memory
        .follow(manager, map.offsets("Camera::Monster::Target"))
        .ok()?;
    memory.read_pointer(target).ok()
}

pub fn read_details(
    memory: &impl Memory,
    monster: u64,
    map: &AddressMap,
    target: Option<u64>,
    keys: Option<&HealthKeys>,
) -> MonsterDetails {
    let find = |name| memory.follow_pointers(monster, map.offsets(name));
    let ailment = |name| {
        find(name)
            .and_then(|address| read_ailment(memory, address))
            .ok()
    };
    MonsterDetails {
        targeted: target.is_some() && find("Monster::Context").ok() == target,
        // Un monstre épuisé récupère : son endurance remonte avec le chrono.
        stamina: ailment("Monster::Stamina").and_then(|stamina| {
            if stamina.active {
                stamina.timer
            } else {
                stamina.buildup
            }
        }),
        enrage: ailment("Monster::Enrage"),
        capture: find("Monster::Thresholds")
            .and_then(|address| memory.read_f32(address + CAPTURE))
            .ok()
            .filter(|share| (0.0..=1.0).contains(share)),
        size: find("Monster::ContextData")
            .and_then(|address| read_size(memory, address))
            .ok()
            .filter(|size| *size > 0),
        ailments: find("Monster::Ailments")
            .and_then(|address| read_ailments(memory, address))
            .unwrap_or_default(),
        parts: keys
            .zip(find("Monster::Parts").ok())
            .and_then(|(keys, address)| read_parts(memory, address, keys).ok()),
    }
}

fn read_ailment(memory: &impl Memory, address: u64) -> Result<Ailment, ReadError> {
    let active = memory.read_i32(address + IS_ACTIVE)? == 1;
    let buildup = memory.read_pointer(address + BUILDUP)?;
    let elapsed = memory.read_f32(address + TIMER_CURRENT)?;
    let duration = memory.read_f32(address + TIMER_MAX)?;
    Ok(Ailment {
        id: memory.read_i32(address + AILMENT_ID)?,
        active,
        buildup: Gauge::checked(
            memory.read_f32(buildup + BUILDUP_CURRENT)?,
            memory.read_f32(buildup + BUILDUP_MAX)?,
        ),
        timer: active
            .then(|| Gauge::checked(duration - elapsed, duration))
            .flatten(),
    })
}

fn read_ailments(memory: &impl Memory, array: u64) -> Result<Vec<Ailment>, ReadError> {
    let count = memory.read_i32(array + ARRAY_COUNT)?.clamp(0, MAX_AILMENTS) as usize;
    let mut pointers = vec![0; count * 8];
    memory.read(array + ARRAY_ITEMS, &mut pointers)?;
    Ok(pointers
        .as_chunks()
        .0
        .iter()
        .filter_map(|bytes| read_ailment(memory, u64::from_le_bytes(*bytes)).ok())
        .collect())
}

fn read_size(memory: &impl Memory, context: u64) -> Result<i16, ReadError> {
    let mut fixed = [0];
    memory.read(context + HAS_FIXED_SIZE, &mut fixed)?;
    let mut size = [0; 2];
    let offset = if fixed == [0] { SIZE } else { FIXED_SIZE };
    memory.read(context + offset, &mut size)?;
    Ok(i16::from_le_bytes(size))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::fake::FakeMemory;

    const BASE: u64 = 0x1_4000_0000;
    const MONSTER: u64 = 0x10_0000;
    const CONTEXT: u64 = 0x11_0000;
    const DATA: u64 = 0x12_0000;
    const ENRAGE: u64 = 0x13_0000;
    const STAMINA: u64 = 0x14_0000;
    const POISON: u64 = 0x15_0000;
    const THRESHOLDS: u64 = 0x16_0000;

    fn map() -> AddressMap {
        AddressMap::for_version("1.43.0.0").unwrap()
    }

    fn pointer(memory: &mut FakeMemory, at: u64, to: u64) {
        memory.put(at, &to.to_le_bytes());
    }

    fn put_ailment(m: &mut FakeMemory, at: u64, id: i32, buildup: [f32; 2], timer: [f32; 2]) {
        pointer(m, at + BUILDUP, at + 0x1000);
        m.put(at + 0x1000 + BUILDUP_CURRENT, &buildup[0].to_le_bytes());
        m.put(at + 0x1000 + BUILDUP_MAX, &buildup[1].to_le_bytes());
        m.put(at + TIMER_CURRENT, &timer[0].to_le_bytes());
        m.put(at + TIMER_MAX, &timer[1].to_le_bytes());
        m.put(at + IS_ACTIVE, &i32::from(timer[0] > 0.0).to_le_bytes());
        m.put(at + AILMENT_ID, &id.to_le_bytes());
    }

    fn one_monster() -> FakeMemory {
        let mut memory = FakeMemory::default();
        let m = &mut memory;
        pointer(m, MONSTER + 0x30, CONTEXT);
        pointer(m, CONTEXT + 0x40, DATA);
        let conditions = 0x17_0000;
        pointer(m, DATA + 0x138, conditions);
        pointer(m, conditions + 0x18, ENRAGE);
        pointer(m, conditions + 0x20, STAMINA);
        // Enragé depuis 20 s sur 60, endurance à 62 %.
        put_ailment(m, ENRAGE, 0, [0.0, 500.0], [20.0, 60.0]);
        put_ailment(m, STAMINA, 1, [62.0, 100.0], [0.0, 15.0]);
        put_ailment(m, POISON, 3, [70.0, 100.0], [0.0, 30.0]);
        let array = 0x18_0000;
        pointer(m, conditions + 0xC0, array);
        m.put(array + ARRAY_COUNT, &2_i32.to_le_bytes());
        pointer(m, array + ARRAY_ITEMS, POISON);
        pointer(m, array + ARRAY_ITEMS + 8, 0xDEAD_0000);
        pointer(m, DATA + 0x188, THRESHOLDS);
        m.put(THRESHOLDS + CAPTURE, &0.2_f32.to_le_bytes());
        m.put(DATA + SIZE, &101_i16.to_le_bytes());
        m.put(DATA + HAS_FIXED_SIZE, &[0]);

        let (camera, a, b, c) = (0x20_0000, 0x21_0000, 0x22_0000, 0x23_0000);
        pointer(m, BASE + map().address("Game::CameraManager"), camera);
        pointer(m, camera + 0xB0, a);
        pointer(m, a + 0x230, b);
        pointer(m, b + 0x20, c);
        pointer(m, c + 0x30, CONTEXT);
        memory
    }

    #[test]
    fn reads_everything_the_bar_shows() {
        let memory = one_monster();
        let target = read_target(&memory, BASE, &map());
        assert_eq!(target, Some(CONTEXT));
        let seen = read_details(&memory, MONSTER, &map(), target, None);
        assert!(seen.targeted);
        let gauge = |current, max| Some(Gauge { current, max });
        assert_eq!(seen.stamina, gauge(62.0, 100.0));
        let enrage = seen.enrage.unwrap();
        assert!(enrage.active);
        assert_eq!(enrage.timer, gauge(40.0, 60.0));
        assert_eq!((seen.capture, seen.size), (Some(0.2), Some(101)));
        // L'altération illisible est ignorée, pas les autres.
        assert_eq!(seen.ailments.len(), 1);
        assert_eq!(seen.ailments[0].buildup, gauge(70.0, 100.0));
        assert_eq!(seen.ailments[0].timer, None);
    }

    #[test]
    fn a_fixed_size_replaces_the_usual_one() {
        let mut memory = one_monster();
        memory.put(DATA + HAS_FIXED_SIZE, &[1]);
        memory.put(DATA + FIXED_SIZE, &123_i16.to_le_bytes());
        let seen = read_details(&memory, MONSTER, &map(), None, None);
        assert_eq!(seen.size, Some(123));
        assert!(!seen.targeted);
    }

    #[test]
    fn unreadable_data_stays_unknown() {
        let nothing = read_details(&FakeMemory::default(), MONSTER, &map(), None, None);
        assert_eq!(nothing, MonsterDetails::default());
        assert_eq!(read_target(&FakeMemory::default(), BASE, &map()), None);
    }
}
