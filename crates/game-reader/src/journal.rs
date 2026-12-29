//! Journal d'une chasse : un fichier JSON Lines par run, dans `logs/`.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::run::FirstHit;
use crate::splits::{MAX_GAP_MS, first_hit_from_log, phases_from_log};
use crate::{MonsterStatus, Phases, RunEvent, RunRecord, RunResult};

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
        last.contains(r#""type":"run_finished""#).then(|| {
            let mut run = serde_json::from_str(last)?;
            complete(&mut run, text);
            Ok(Self { id, run })
        })
    }
}

/// Une ligne de PV du journal.
#[derive(Deserialize)]
struct HealthLine {
    quest_ms: u32,
    target_key: i32,
    current: f32,
    max: f32,
}

/// Retrouve dans les PV ce que les versions d'avant n'enregistraient pas : les phases de
/// Gogmazios, le premier coup de chaque monstre de « Proof of a Hero », et la mort quand le jeu a fini la quête avant de la signaler.
fn complete(run: &mut RunRecord, text: &str) {
    let lost_end = run.result == RunResult::Cleared
        && matches!(run.monsters.as_slice(), [monster] if monster.splits.end.is_none());
    let lost_phases =
        |monster: &crate::MonsterRecord| monster.has_phases() && monster.phases.is_none();
    let by_monster = run.is_by_monster();
    let lost_hit = |monster: &crate::MonsterRecord| by_monster && monster.first_hit.is_none();
    let lost = |monster: &crate::MonsterRecord| lost_phases(monster) || lost_hit(monster);
    if !lost_end && !run.monsters.iter().any(lost) {
        return;
    }
    let lines: Vec<HealthLine> = text
        .lines()
        .filter(|line| line.contains(r#""type":"health""#))
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    for monster in &mut run.monsters {
        let readings: Vec<_> = lines
            .iter()
            .filter(|line| line.target_key == monster.target_key)
            .map(|line| (line.quest_ms, line.current, line.max))
            .collect();
        if lost_phases(monster) {
            monster.phases = Some(Phases {
                times: phases_from_log(&readings),
                damage: None,
            });
        }
        if lost_hit(monster) {
            monster.first_hit = Some(FirstHit {
                time: first_hit_from_log(&readings),
                damage: None,
            });
        }
        if lost_end
            && let Some(&(at, 0.0, _)) = readings.last()
            && run
                .official_ms
                .is_some_and(|official| official.abs_diff(at) <= MAX_GAP_MS)
        {
            monster.splits.end = Some(at);
            monster.outcome = Some(MonsterStatus::Dead);
            if let Some(damage) = &mut monster.damage_at_splits {
                damage[3] = run.damage;
            }
            run.kill_ms = Some(at);
            run.final_ms = Some(at);
        }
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
    use crate::{MonsterRecord, SplitTimes, Weapon};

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
                phases: None,
                first_hit: None,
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

    /// Une chasse d'avant la 0.9.0 : les phases et la mort viennent des lignes de PV.
    #[test]
    fn an_old_gogmazios_run_gets_its_phases_from_the_log() {
        let mut old = run();
        (old.kill_ms, old.damage) = (None, Some(9_000));
        let monster = &mut old.monsters[0];
        (monster.id, monster.outcome) = (12, None);
        monster.splits.end = None;
        monster.damage_at_splits = Some([Some(1_000), None, Some(5_000), None]);
        let log = |healths: &[(u32, f32)]| {
            let mut text = String::new();
            for (quest_ms, current) in healths {
                text += &format!(
                    r#"{{"date":"","quest_ms":{quest_ms},"type":"health","target_key":7,"current":{current:?},"max":410000.0}}"#
                );
                text.push('\n');
            }
            let mut last = serde_json::to_value(&old).unwrap();
            last["type"] = "run_finished".into();
            // `type` doit suivre la date et le temps, comme dans un vrai journal.
            text + &last.to_string()
        };
        let text = log(&[
            (1_000, 410_000.0),
            (15_000, 356_701.0),
            (16_000, 356_700.0),
            (50_000, 200_000.0),
            (60_000, 176_710.0),
            (75_900, 0.0),
        ]);
        let read = |text: &str| SavedRun::parse("a".to_owned(), text).unwrap().unwrap().run;
        let found = read(&text);
        assert_eq!(
            found.times(),
            Some([16_000, 60_000, 75_900].map(Some).to_vec())
        );
        assert_eq!(
            (found.final_ms, found.kill_ms),
            (Some(75_900), Some(75_900))
        );
        assert_eq!(found.monsters[0].outcome, Some(MonsterStatus::Dead));
        // 4 000 dégâts en 15,9 s.
        assert_eq!(
            found.segment_dps(&found.monsters[0]),
            [None, None, Some(252)]
        );

        // Trop longtemps sans PV avant le passage, ou PV pas à zéro : rien d'inventé.
        let found = read(&log(&[(1_000, 410_000.0), (60_000, 100.0), (75_900, 1.0)]));
        assert_eq!(found.times(), Some(vec![None; 3]));
        assert_eq!(found.kill_ms, None);

        // « Proof of a Hero » : le premier coup, sauf si le monstre était déjà blessé.
        let hero = |text: String| read(&text.replace(r#""quest_id":76"#, r#""quest_id":579"#));
        let found = hero(log(&[
            (1_000, 410_000.0),
            (30_000, 409_000.0),
            (75_900, 0.0),
        ]));
        assert_eq!(found.monsters[0].fight_ms(), Some(45_900));
        let found = hero(log(&[(1_000, 400_000.0), (75_900, 0.0)]));
        assert_eq!(found.monsters[0].fight_ms(), None);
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
