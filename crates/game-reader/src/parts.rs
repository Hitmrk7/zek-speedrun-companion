//! Vie des parties d'un monstre : tête, queue, ailes...
//!
//! Elle est chiffrée comme les PV. L'utilisateur a autorisé sa lecture le 28 décembre 2026.
//! La disposition des données et les calculs viennent de HunterPie (Apache-2.0, voir
//! `THIRD_PARTY.md`).

use crate::crypto::HealthKeys;
use crate::details::Gauge;
use crate::monster::read_stable_block;
use crate::{Memory, ReadError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    /// Peut seulement faire vaciller le monstre.
    Flinch,
    Breakable,
    Severable,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub kind: PartKind,
    /// Casses, ou vacillements pour une partie qui ne se casse pas.
    pub count: i32,
    /// Vie avant le prochain vacillement. `None` si elle est illisible un court instant.
    pub flinch: Option<Gauge>,
    /// Vie avant la casse ou la coupe.
    pub damage: Option<Gauge>,
    /// Déjà cassée ou tranchée.
    pub done: bool,
}

const SEVERABLE_PARTS: u64 = 0x18;
const BREAKS: u64 = 0x20;
const SEVERABLE_BREAKS: u64 = 0x28;
const PARTS: u64 = 0x78;

const PART_MAX: u64 = 0x10;
const PART_CURRENT: u64 = 0x28;
const PART_RESETS: u64 = 0x58;

const BREAK_MAX: u64 = 0x10;
const BREAK_MULTIPLIER: u64 = 0x14;
const BREAK_COUNT: u64 = 0x18;
/// Deux octets : la partie se tranche, puis la casse est possible.
const BREAK_FLAGS: u64 = 0x31;

const ARRAY_COUNT: u64 = 0x1C;
const ARRAY_ITEMS: u64 = 0x20;
const MAX_PARTS: i32 = 64;

pub fn read_parts(
    memory: &impl Memory,
    address: u64,
    keys: &HealthKeys,
) -> Result<Vec<Part>, ReadError> {
    let array = |offset| memory.read_pointer(address + offset);
    let mut parts = read_pair(memory, array(PARTS)?, array(BREAKS)?, keys)?;
    // Tous les monstres n'ont pas de partie à trancher.
    if let (Ok(items), Ok(breaks)) = (array(SEVERABLE_PARTS), array(SEVERABLE_BREAKS)) {
        parts.extend(read_pair(memory, items, breaks, keys)?);
    }
    Ok(parts)
}

/// Les deux tableaux vont ensemble : même nombre, même ordre.
fn read_pair(
    memory: &impl Memory,
    parts: u64,
    breaks: u64,
    keys: &HealthKeys,
) -> Result<Vec<Part>, ReadError> {
    let (parts, breaks) = (read_array(memory, parts)?, read_array(memory, breaks)?);
    if breaks.len() < parts.len() {
        return Err(ReadError::Unreadable);
    }
    let pairs = parts.into_iter().zip(breaks);
    pairs
        .map(|(part, breaks)| read_part(memory, part, breaks, keys))
        .collect()
}

fn read_array(memory: &impl Memory, array: u64) -> Result<Vec<u64>, ReadError> {
    let count = memory.read_i32(array + ARRAY_COUNT)?.clamp(0, MAX_PARTS) as usize;
    let mut pointers = vec![0; count * 8];
    memory.read(array + ARRAY_ITEMS, &mut pointers)?;
    let pointers = pointers.as_chunks().0;
    Ok(pointers
        .iter()
        .map(|bytes| u64::from_le_bytes(*bytes))
        .collect())
}

fn read_part(
    memory: &impl Memory,
    part: u64,
    breaks: u64,
    keys: &HealthKeys,
) -> Result<Part, ReadError> {
    let value = |offset| {
        let block = read_stable_block(memory, part + offset).ok()?;
        keys.decrypt(block)
    };
    let flinch = value(PART_CURRENT)
        .zip(value(PART_MAX))
        .and_then(|(current, max)| Gauge::checked(current, max))
        .filter(|gauge| gauge.current <= gauge.max);
    let resets = memory.read_i32(part + PART_RESETS)?;

    // Une partie sans fiche de casse ne se casse pas.
    let mut flags = [0; 2];
    if breaks != 0 {
        memory.read(breaks + BREAK_FLAGS, &mut flags)?;
    }
    let [severable, enabled] = flags.map(|flag| flag != 0);
    if !enabled {
        return Ok(Part {
            kind: PartKind::Flinch,
            count: resets,
            flinch,
            damage: None,
            done: false,
        });
    }
    let max_count = memory.read_i32(breaks + BREAK_MAX)?;
    let multiplier = memory.read_i32(breaks + BREAK_MULTIPLIER)?;
    let count = memory.read_i32(breaks + BREAK_COUNT)?;

    // La vie se vide plusieurs fois avant la casse : `multiplier` est le nombre de fois.
    let left = (i64::from(multiplier) - 1 - i64::from(resets)).max(0) as f32;
    let remaining = |times: f32| {
        flinch.and_then(|flinch| {
            Gauge::checked(flinch.max * left + flinch.current, flinch.max * times)
        })
    };
    Ok(if severable {
        let damage = remaining(multiplier as f32 * max_count as f32);
        let touched = resets > 0 || flinch.is_some_and(|flinch| flinch.current != flinch.max);
        Part {
            kind: PartKind::Severable,
            count: resets,
            flinch,
            damage,
            done: touched && damage.is_some_and(|damage| damage.current == damage.max),
        }
    } else {
        Part {
            kind: PartKind::Breakable,
            count,
            flinch,
            damage: remaining(multiplier as f32),
            done: max_count > 0 && count >= max_count,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AddressMap;
    use crate::crypto::tests::{KEY, ROUND, encrypt};
    use crate::memory::fake::FakeMemory;

    const DATA: u64 = 0x10_0000;
    const BASE: u64 = 0x1_4000_0000;

    fn pointer(memory: &mut FakeMemory, at: u64, to: u64) {
        memory.put(at, &to.to_le_bytes());
    }

    fn put_array(m: &mut FakeMemory, field: u64, array: u64, items: &[u64]) {
        pointer(m, DATA + field, array);
        m.put(array + ARRAY_COUNT, &(items.len() as i32).to_le_bytes());
        for (index, item) in (0..).zip(items) {
            pointer(m, array + ARRAY_ITEMS + index * 8, *item);
        }
    }

    fn put_part(m: &mut FakeMemory, at: u64, health: [f32; 2], resets: i32) {
        for (offset, value, block) in [
            (PART_CURRENT, health[0], at + 0x100),
            (PART_MAX, health[1], at + 0x200),
        ] {
            pointer(m, at + offset, block);
            m.put(block + 0x10, &encrypt(value));
        }
        m.put(at + PART_RESETS, &resets.to_le_bytes());
    }

    fn put_break(m: &mut FakeMemory, at: u64, [max, multiplier, count]: [i32; 3], flags: [u8; 2]) {
        m.put(at + BREAK_MAX, &max.to_le_bytes());
        m.put(at + BREAK_MULTIPLIER, &multiplier.to_le_bytes());
        m.put(at + BREAK_COUNT, &count.to_le_bytes());
        m.put(at + BREAK_FLAGS, &flags);
    }

    fn read(m: &mut FakeMemory) -> Result<Vec<Part>, ReadError> {
        let map = AddressMap::for_version("1.43.0.0").unwrap();
        m.put(BASE + map.address("Encryption::Key"), &KEY);
        m.put(BASE + map.address("Encryption::Round"), &ROUND);
        read_parts(m, DATA, &HealthKeys::read(m, BASE, &map).unwrap())
    }

    fn three_parts() -> FakeMemory {
        let mut memory = FakeMemory::default();
        let m = &mut memory;
        let (back, head, tail) = (0x20_0000, 0x21_0000, 0x22_0000);
        let (head_break, tail_break) = (0x23_0000, 0x24_0000);
        put_part(m, back, [260.0, 300.0], 1);
        put_part(m, head, [120.0, 400.0], 0);
        put_part(m, tail, [900.0, 1_000.0], 0);
        put_break(m, head_break, [2, 2, 0], [0, 1]);
        put_break(m, tail_break, [1, 2, 0], [1, 1]);
        put_array(m, PARTS, 0x30_0000, &[back, head]);
        put_array(m, BREAKS, 0x31_0000, &[0, head_break]);
        put_array(m, SEVERABLE_PARTS, 0x32_0000, &[tail]);
        put_array(m, SEVERABLE_BREAKS, 0x33_0000, &[tail_break]);
        memory
    }

    fn gauge(current: f32, max: f32) -> Option<Gauge> {
        Some(Gauge { current, max })
    }

    #[test]
    fn reads_the_three_kinds_of_parts() {
        let parts = read(&mut three_parts()).unwrap();
        let [back, head, tail] = parts[..] else {
            panic!("trois parties attendues");
        };
        assert_eq!(
            (back.kind, back.count, back.done),
            (PartKind::Flinch, 1, false)
        );
        assert_eq!((back.flinch, back.damage), (gauge(260.0, 300.0), None));
        assert_eq!((head.kind, head.done), (PartKind::Breakable, false));
        assert_eq!(head.damage, gauge(520.0, 800.0));
        assert_eq!((tail.kind, tail.done), (PartKind::Severable, false));
        assert_eq!(tail.damage, gauge(1_900.0, 2_000.0));
    }

    #[test]
    fn a_broken_or_severed_part_is_done() {
        let mut memory = three_parts();
        put_break(&mut memory, 0x23_0000, [2, 2, 1], [0, 1]);
        assert!(!read(&mut memory).unwrap()[1].done);
        put_break(&mut memory, 0x23_0000, [2, 2, 2], [0, 1]);
        put_break(&mut memory, 0x24_0000, [1, 1, 1], [1, 1]);
        put_part(&mut memory, 0x22_0000, [1_000.0, 1_000.0], 1);
        let parts = read(&mut memory).unwrap();
        assert!(parts[1].done && parts[2].done);
        assert_eq!(parts[1].count, 2);
    }

    #[test]
    fn an_unreadable_part_keeps_its_place_and_a_missing_table_is_an_error() {
        let mut memory = three_parts();
        pointer(&mut memory, 0x21_0000 + PART_CURRENT, 0);
        let parts = read(&mut memory).unwrap();
        assert_eq!((parts.len(), parts[1].flinch), (3, None));
        pointer(&mut memory, DATA + PARTS, 0);
        assert_eq!(read(&mut memory), Err(ReadError::Null));
    }
}
