//! Lecture de la quête en cours.
//!
//! La disposition des données et le sens des codes viennent de HunterPie
//! (Apache-2.0, voir `THIRD_PARTY.md`).

use serde::Serialize;

use crate::{AddressMap, Memory, ReadError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum QuestState {
    /// Le jeu n'a pas encore chargé ses données de quête.
    NotReady,
    NoQuest,
    InQuest,
    Cleared,
    Failed,
    Abandoned,
    /// La quête est relancée depuis le menu.
    Retrying,
    /// Le jeu indique une fin de quête, mais pas encore son résultat.
    Ending,
    /// Valeurs illisibles ou incohérentes : à ne jamais utiliser pour un palier.
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuestSnapshot {
    pub state: QuestState,
    pub quest_id: Option<i32>,
    pub origin: Option<i32>,
    /// Nombre d'étoiles.
    pub level: Option<u8>,
    /// Losanges violets de la fiche d'une enquête (« agressivité »). Le nom est de nous.
    pub strength: Option<u8>,
    /// Temps écoulé du jeu, en millisecondes.
    pub elapsed_ms: Option<f32>,
    /// Codes bruts du jeu (résultat, cause), pour vérifier leur sens en test.
    pub raw_codes: Option<(i32, i32)>,
}

impl QuestSnapshot {
    /// Enquête générée par le jeu : son identifiant ne désigne pas une quête précise.
    pub fn is_investigation(&self) -> bool {
        self.origin == Some(INVESTIGATION)
    }

    fn empty(state: QuestState) -> Self {
        Self {
            state,
            quest_id: None,
            origin: None,
            level: None,
            strength: None,
            elapsed_ms: None,
            raw_codes: None,
        }
    }
}

const DETAILS: u64 = 0x18;
const DETAILS_LEVEL: u64 = 0xA6;
/// Origine des enquêtes générées par le jeu, relevée en jeu sur deux enquêtes.
pub(crate) const INVESTIGATION: i32 = 4;
/// Étoiles d'une enquête : relevé par nous sur deux exemples (4 et 6), absent de HunterPie.
const INVESTIGATION_DETAILS: u64 = 0x20;
const INVESTIGATION_LEVEL: u64 = 0x7E;
const MAX_LEVEL: u8 = 10;
/// Agressivité : relevé par nous sur deux exemples (4 et 5), absent de HunterPie.
const INVESTIGATION_TARGET: u64 = 0x10;
const TARGET_DIFFICULTY: u64 = 0x88;
const DIFFICULTY_STRENGTH: u64 = 0x88;
const MAX_STRENGTH: i32 = 10;
const TARGET_KEYS: u64 = 0x20;
const MAX_TARGETS: i32 = 20;
const QUEST_ID: u64 = 0x38;
const QUEST_ORIGIN: u64 = 0x3C;
const TIMER: usize = 0xE0;
const MAX_TIMER: usize = 0xE4;
const SUCCESS_STATE: usize = 0x108;
const FAILURE_STATE: usize = 0x114;
const INFORMATION_SIZE: usize = FAILURE_STATE + 4;

pub fn read_quest(memory: &impl Memory, base: u64, map: &AddressMap) -> QuestSnapshot {
    let manager = base + map.address("Game::QuestManager");
    match memory.read_pointer(manager) {
        Ok(_) => {}
        Err(ReadError::Null) => return QuestSnapshot::empty(QuestState::NotReady),
        Err(ReadError::Unreadable) => return QuestSnapshot::empty(QuestState::Invalid),
    }
    match read_active_quest(memory, manager, map) {
        Ok(snapshot) => snapshot,
        Err(ReadError::Null) => QuestSnapshot::empty(QuestState::NoQuest),
        Err(ReadError::Unreadable) => QuestSnapshot::empty(QuestState::Invalid),
    }
}

fn read_active_quest(
    memory: &impl Memory,
    manager: u64,
    map: &AddressMap,
) -> Result<QuestSnapshot, ReadError> {
    let pointer_at = |name| memory.read_pointer(memory.follow(manager, map.offsets(name))?);
    let quest = pointer_at("Quest::Data")?;
    let information = pointer_at("Quest::CurrentInformation")?;

    let id = memory.read_i32(quest + QUEST_ID)?;
    let origin = memory.read_i32(quest + QUEST_ORIGIN)?;
    let (details, level_offset) = if origin == INVESTIGATION {
        (INVESTIGATION_DETAILS, INVESTIGATION_LEVEL)
    } else {
        (DETAILS, DETAILS_LEVEL)
    };
    let level = memory
        .read_pointer(quest + details)
        .and_then(|details| {
            let mut level = [0];
            memory.read(details + level_offset, &mut level)?;
            Ok(level[0])
        })
        .ok()
        .filter(|level| (1..=MAX_LEVEL).contains(level));
    let strength = if origin == INVESTIGATION {
        read_strength(memory, quest).ok().flatten()
    } else {
        None
    };

    // Lu en un seul bloc pour que le temps et le résultat viennent du même instant.
    let mut block = [0; INFORMATION_SIZE];
    memory.read(information, &mut block)?;

    let mut retrying = [0];
    memory.read(
        memory.follow(manager, map.offsets("Quest::IsRetrying"))?,
        &mut retrying,
    )?;

    let timer = f32::from_le_bytes(four_bytes(&block, TIMER));
    let max_timer = f32::from_le_bytes(four_bytes(&block, MAX_TIMER));
    let success = i32::from_le_bytes(four_bytes(&block, SUCCESS_STATE));
    let failure = i32::from_le_bytes(four_bytes(&block, FAILURE_STATE));

    let state = decide_state(timer, max_timer, success, failure, retrying[0] != 0);
    Ok(QuestSnapshot {
        state,
        quest_id: Some(id),
        origin: Some(origin),
        level,
        strength,
        elapsed_ms: (state != QuestState::Invalid).then_some(timer),
        raw_codes: Some((success, failure)),
    })
}

fn read_strength(memory: &impl Memory, quest: u64) -> Result<Option<u8>, ReadError> {
    let details = memory.read_pointer(quest + INVESTIGATION_DETAILS)?;
    let target = memory.read_pointer(details + INVESTIGATION_TARGET)?;
    let difficulty = memory.read_pointer(target + TARGET_DIFFICULTY)?;
    let strength = memory.read_i32(difficulty + DIFFICULTY_STRENGTH)?;
    Ok((1..=MAX_STRENGTH)
        .contains(&strength)
        .then_some(strength as u8))
}

/// Clés des monstres à chasser. À relier à `Monster::target_key`.
pub fn read_quest_targets(
    memory: &impl Memory,
    base: u64,
    map: &AddressMap,
) -> Result<Vec<i32>, ReadError> {
    let manager = base + map.address("Game::QuestManager");
    let information =
        memory.read_pointer(memory.follow(manager, map.offsets("Quest::CurrentInformation"))?)?;
    let array = memory.read_pointer(information + TARGET_KEYS)?;
    let count = memory.read_i32(array + 0x1C)?.clamp(0, MAX_TARGETS);
    // Chaque élément contient un type (4 octets), puis la clé (4 octets).
    (0..count as u64)
        .map(|index| memory.read_i32(array + 0x20 + index * 8 + 4))
        .collect()
}

fn decide_state(
    timer: f32,
    max_timer: f32,
    success: i32,
    failure: i32,
    retrying: bool,
) -> QuestState {
    if !timer.is_finite() || !max_timer.is_finite() || timer < 0.0 || max_timer < 0.0 {
        return QuestState::Invalid;
    }
    if retrying {
        return QuestState::Retrying;
    }
    match (success, failure) {
        (1, _) => QuestState::Abandoned,
        (2, _) => QuestState::Cleared,
        (3 | 4, _) => QuestState::Failed,
        (0, 0) if timer > 0.0 => QuestState::InQuest,
        (0, 0) => QuestState::NoQuest,
        (0, 1..=3) => QuestState::Ending,
        _ => QuestState::Invalid,
    }
}

fn four_bytes(block: &[u8], offset: usize) -> [u8; 4] {
    std::array::from_fn(|index| block[offset + index])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::fake::FakeMemory;

    const BASE: u64 = 0x1_4000_0000;
    const MANAGER: u64 = 0x1000;
    const DIRECTOR: u64 = 0x2000;
    const QUEST: u64 = 0x3000;
    const HOLDER: u64 = 0x4000;
    const INFORMATION: u64 = 0x5000;

    fn map() -> AddressMap {
        AddressMap::for_version("1.43.0.0").unwrap()
    }

    fn running_quest() -> FakeMemory {
        let mut memory = FakeMemory::default();
        let manager = BASE + map().address("Game::QuestManager");
        memory.put(manager, &MANAGER.to_le_bytes());
        memory.put(MANAGER + 0x178, &DIRECTOR.to_le_bytes());
        memory.put(DIRECTOR + 0x30, &QUEST.to_le_bytes());
        memory.put(DIRECTOR + 0x38, &HOLDER.to_le_bytes());
        memory.put(DIRECTOR + 0xD5, &[0]);
        memory.put(HOLDER + 0x18, &INFORMATION.to_le_bytes());
        memory.put(QUEST + 0x18, &0x7000_u64.to_le_bytes());
        memory.put(0x7000 + 0xA6, &[5]);
        memory.put(QUEST + 0x38, &42_i32.to_le_bytes());
        memory.put(QUEST + 0x3C, &2_i32.to_le_bytes());
        memory.put(INFORMATION, &[0; INFORMATION_SIZE]);
        memory.put(INFORMATION + 0xE0, &153_400_f32.to_le_bytes());
        memory.put(INFORMATION + 0xE4, &3_000_000_f32.to_le_bytes());
        memory
    }

    fn read(memory: &FakeMemory) -> QuestSnapshot {
        read_quest(memory, BASE, &map())
    }

    #[test]
    fn reads_a_running_quest() {
        assert_eq!(
            read(&running_quest()),
            QuestSnapshot {
                state: QuestState::InQuest,
                quest_id: Some(42),
                origin: Some(2),
                level: Some(5),
                strength: None,
                elapsed_ms: Some(153_400.0),
                raw_codes: Some((0, 0)),
            }
        );
    }

    #[test]
    fn reads_the_stars_and_strength_of_an_investigation() {
        // Valeurs lues en jeu le 28 décembre 2026 : enquête 391, 6 étoiles, 5 losanges.
        let mut memory = running_quest();
        memory.put(QUEST + 0x18, &0_u64.to_le_bytes());
        memory.put(QUEST + 0x20, &0x8000_u64.to_le_bytes());
        memory.put(0x8000 + 0x7C, &[1, 1, 6, 0]);
        memory.put(QUEST + 0x38, &391_i32.to_le_bytes());
        memory.put(QUEST + 0x3C, &4_i32.to_le_bytes());
        assert_eq!(read(&memory).level, Some(6));
        assert_eq!(read(&memory).strength, None);

        memory.put(0x8000 + 0x10, &0x9000_u64.to_le_bytes());
        memory.put(0x9000 + 0x88, &0xA000_u64.to_le_bytes());
        memory.put(0xA000 + 0x88, &5_i32.to_le_bytes());
        assert_eq!(read(&memory).strength, Some(5));

        memory.put(0x8000 + 0x7C, &[1, 1, 200, 0]);
        memory.put(0xA000 + 0x88, &200_i32.to_le_bytes());
        assert_eq!(read(&memory).level, None);
        assert_eq!(read(&memory).strength, None);
    }

    #[test]
    fn reads_each_result_code() {
        for (code, expected) in [
            (1, QuestState::Abandoned),
            (2, QuestState::Cleared),
            (3, QuestState::Failed),
            (4, QuestState::Failed),
            (9, QuestState::Invalid),
        ] {
            let mut memory = running_quest();
            memory.put(INFORMATION + 0x108, &i32::to_le_bytes(code));
            assert_eq!(read(&memory).state, expected, "code {code}");
        }
    }

    #[test]
    fn a_retried_quest_is_not_in_progress() {
        let mut memory = running_quest();
        memory.put(DIRECTOR + 0xD5, &[1]);
        assert_eq!(read(&memory).state, QuestState::Retrying);
    }

    #[test]
    fn null_pointers_mean_loading_or_no_quest() {
        let mut memory = running_quest();
        memory.put(DIRECTOR + 0x38, &0_u64.to_le_bytes());
        assert_eq!(read(&memory), QuestSnapshot::empty(QuestState::NoQuest));

        let manager = BASE + map().address("Game::QuestManager");
        memory.put(manager, &0_u64.to_le_bytes());
        assert_eq!(read(&memory), QuestSnapshot::empty(QuestState::NotReady));
    }

    #[test]
    fn unreadable_or_absurd_values_are_invalid() {
        assert_eq!(read(&FakeMemory::default()).state, QuestState::Invalid);
        for timer in [f32::NAN, f32::INFINITY, -1.0] {
            let mut memory = running_quest();
            memory.put(INFORMATION + 0xE0, &timer.to_le_bytes());
            let snapshot = read(&memory);
            assert_eq!(snapshot.state, QuestState::Invalid);
            assert_eq!(snapshot.elapsed_ms, None);
        }
    }

    #[test]
    fn reads_the_quest_targets() {
        let mut memory = running_quest();
        let array = 0x6000_u64;
        memory.put(INFORMATION + 0x20, &array.to_le_bytes());
        memory.put(array + 0x1C, &2_i32.to_le_bytes());
        memory.put(array + 0x20, &[0; 16]);
        memory.put(array + 0x24, &7_i32.to_le_bytes());
        memory.put(array + 0x2C, &9_i32.to_le_bytes());
        assert_eq!(read_quest_targets(&memory, BASE, &map()), Ok(vec![7, 9]));
    }
}
