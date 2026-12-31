//! Hunting Companion : lecture de Monster Hunter Wilds, sans interface.
//!
//! Lecture seule : aucune écriture en mémoire, aucune injection.
//! Voir les limites du logiciel dans `README.md`.

mod activity;
mod addresses;
mod crypto;
mod details;
mod equipment;
mod journal;
mod lock;
mod memory;
mod monster;
mod parts;
mod party;
mod player;
mod process;
mod quest;
mod reader;
mod run;
mod splits;

pub use activity::Activity;
pub use addresses::AddressMap;
pub use details::{Ailment, Gauge, MonsterDetails, read_details, read_target};
pub use equipment::{EquipSlot, Equipment, EquippedItem, read_equipment};
pub use journal::{Clock, Journal, SavedRun};
pub use lock::RecorderLock;
pub use memory::{Memory, ReadError};
pub use monster::{Health, Monster, MonsterStatus, read_monsters};
pub use parts::{Part, PartKind};
pub use party::{MemberName, Party, PartyMember, PartyReader, read_own_damage};
pub use player::{Weapon, read_player_count, read_weapon};
pub use process::{AttachError, GameProcess, is_game_running};
pub use quest::{QuestSnapshot, QuestState, read_quest, read_quest_targets};
pub use reader::GameReader;
pub use run::{
    HuntKey, MonsterRecord, Observation, Phases, RunEvent, RunRecord, RunResult, RunTracker,
    best_run,
};
pub use splits::{SplitTimes, TargetTracker};
