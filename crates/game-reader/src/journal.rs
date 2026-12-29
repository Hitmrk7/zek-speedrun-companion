//! Journal d'une chasse : un fichier JSON Lines par run, dans `logs/`.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::{RunEvent, RunRecord};

/// Date et heure du PC.
#[derive(Clone, Copy)]
pub struct Clock {
    pub unix_ms: u64,
    year: u16,
    month: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millisecond: u16,
}

impl Clock {
    pub fn now() -> Self {
        // SAFETY: structure C composée d'entiers, valide à zéro, remplie par Windows.
        let time = unsafe {
            let mut time = std::mem::zeroed();
            GetLocalTime(&mut time);
            time
        };
        Self {
            unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_millis() as u64),
            year: time.wYear,
            month: time.wMonth,
            day: time.wDay,
            hour: time.wHour,
            minute: time.wMinute,
            second: time.wSecond,
            millisecond: time.wMilliseconds,
        }
    }

    fn text(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}",
            self.year, self.month, self.day, self.hour, self.minute, self.second, self.millisecond
        )
    }
}

#[derive(Serialize)]
struct Line<'a> {
    date: String,
    quest_ms: Option<u32>,
    #[serde(flatten)]
    event: &'a RunEvent,
}

/// Une run terminée et le nom de son fichier, sans l'extension.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedRun {
    pub id: String,
    pub run: RunRecord,
}

impl SavedRun {
    /// Relit le journal d'une run. `None` si elle a été coupée avant la fin.
    pub fn parse(id: String, text: &str) -> Option<serde_json::Result<Self>> {
        // La fin de run est toujours la dernière ligne ; elle manque si la run a été coupée.
        let last = text.lines().last()?;
        last.contains(r#""type":"run_finished""#)
            .then(|| serde_json::from_str(last).map(|run| Self { id, run }))
    }
}

pub struct Journal {
    folder: PathBuf,
    file: Option<File>,
    run_id: String,
}

impl Journal {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            file: None,
            run_id: String::new(),
        }
    }

    /// Nom du dernier fichier commencé, sans l'extension.
    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    pub fn write(
        &mut self,
        event: &RunEvent,
        clock: &Clock,
        quest_ms: Option<u32>,
    ) -> io::Result<()> {
        let date = clock.text();
        if let RunEvent::RunStarted { quest_id, .. } = event {
            fs::create_dir_all(&self.folder)?;
            // Si la création échoue, la suite ne doit pas aller dans le fichier d'avant.
            self.file = None;
            self.run_id = format!("{}_quest-{quest_id}", date.replace([':', '.'], "-"));
            let name = format!("{}.jsonl", self.run_id);
            self.file = Some(File::create_new(self.folder.join(name))?);
        }
        let Some(file) = &mut self.file else {
            return Ok(());
        };
        let mut line = serde_json::to_string(&Line {
            date,
            quest_ms,
            event,
        })?;
        line.push('\n');
        file.write_all(line.as_bytes())?;
        if matches!(event, RunEvent::RunFinished(_)) {
            self.file = None;
        }
        Ok(())
    }

    /// Relit les runs terminées. Renvoie aussi le nombre de lignes de fin illisibles.
    pub fn load_runs(&self) -> io::Result<(Vec<SavedRun>, usize)> {
        let mut runs = Vec::new();
        let mut unreadable = 0;
        if !self.folder.exists() {
            return Ok((runs, unreadable));
        }
        for entry in fs::read_dir(&self.folder)? {
            let path = entry?.path();
            if path
                .extension()
                .is_none_or(|extension| extension != "jsonl")
            {
                continue;
            }
            let text = fs::read_to_string(&path)?;
            let id = path
                .file_stem()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            match SavedRun::parse(id, &text) {
                Some(Ok(saved)) => runs.push(saved),
                Some(Err(_)) => unreadable += 1,
                None => {}
            }
        }
        runs.sort_by_key(|saved: &SavedRun| saved.run.started_at_ms);
        Ok((runs, unreadable))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MonsterRecord, MonsterStatus, RunResult, SplitTimes, Weapon};

    fn run() -> RunRecord {
        RunRecord {
            format: 1,
            game_version: "1.43.0.0".to_owned(),
            started_at_ms: 5,
            quest_id: 76,
            quest_origin: Some(0),
            quest_level: None,
            quest_strength: None,
            result: RunResult::Cleared,
            final_ms: Some(75_929),
            kill_ms: Some(75_929),
            official_ms: Some(75_929),
            seen_from_start: true,
            weapon: Some(Weapon::Bow),
            weapons_used: vec![Weapon::Bow],
            players: Some(1),
            equipment: None,
            damage: None,
            dps: None,
            first_hit_ms: None,
            monsters: vec![MonsterRecord {
                target_key: 7,
                id: 19,
                role_id: 0,
                legendary_id: 0,
                max_health: Some(3_840.0),
                outcome: Some(MonsterStatus::Dead),
                splits: SplitTimes {
                    hp75: Some(20_000),
                    hp50: None,
                    hp25: Some(60_000),
                    end: Some(75_929),
                },
                damage_at_splits: None,
            }],
            rejected_health_readings: 2,
        }
    }

    /// Les journaux d'avant l'équipement et le DPS doivent rester lisibles.
    #[test]
    fn a_log_without_equipment_is_still_readable() {
        let mut old = serde_json::to_value(run()).unwrap();
        for name in ["equipment", "damage", "dps", "first_hit_ms"] {
            old.as_object_mut().unwrap().remove(name).unwrap();
        }
        let monster = old["monsters"][0].as_object_mut().unwrap();
        monster.remove("damage_at_splits").unwrap();
        assert_eq!(serde_json::from_value::<RunRecord>(old).unwrap(), run());
    }

    #[test]
    fn a_saved_run_is_read_back_identical() {
        let folder = std::env::temp_dir().join(format!("zek-journal-{}", std::process::id()));
        let mut journal = Journal::new(folder.clone());
        assert!(journal.load_runs().unwrap().0.is_empty());

        let clock = Clock::now();
        let started = RunEvent::RunStarted {
            quest_id: 76,
            seen_from_start: true,
        };
        journal.write(&started, &clock, Some(100)).unwrap();
        // Run encore en cours : pas de résultat à relire.
        assert!(journal.load_runs().unwrap().0.is_empty());
        journal
            .write(&RunEvent::RunFinished(run()), &clock, Some(75_929))
            .unwrap();

        // Un fichier abîmé est signalé, sans bloquer les autres.
        fs::write(folder.join("broken.jsonl"), r#"{"type":"run_finished"}"#).unwrap();
        let loaded = journal.load_runs().unwrap();
        fs::remove_dir_all(&folder).unwrap();
        let expected = SavedRun {
            id: journal.run_id().to_owned(),
            run: run(),
        };
        assert_eq!(loaded, (vec![expected], 1));
    }
}
