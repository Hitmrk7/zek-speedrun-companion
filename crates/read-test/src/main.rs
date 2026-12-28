//! Programme de test console : quête, PV, arme, paliers, PB et journal.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use game_data::{Database, SkillKind};
use game_reader::{
    AddressMap, AttachError, Clock, Equipment, GameProcess, GameReader, Journal, Monster,
    MonsterStatus, Observation, QuestSnapshot, QuestState, ReadError, RecorderLock, RunEvent,
    RunRecord, RunTracker, SplitTimes, best_run, read_equipment,
};
use windows_sys::Win32::System::Console::{
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_OUTPUT_HANDLE,
    SetConsoleMode,
};

/// Lecture rapide pour des paliers précis, affichage 5 fois moins souvent.
const READ_EVERY: Duration = Duration::from_millis(20);
const DRAW_EVERY: Duration = Duration::from_millis(100);
const RETRY: Duration = Duration::from_secs(1);
const MAX_EVENTS: usize = 20;

fn main() -> io::Result<()> {
    enable_ansi();
    let database = Database::load()?;
    if std::env::args().any(|argument| argument == "--equipment") {
        return print_equipment(&database);
    }
    let Some(_lock) = RecorderLock::acquire() else {
        println!("Zek Speedrun Companion is already recording. Close it first.");
        return Ok(());
    };
    print!("\x1b[2J");
    let mut screen = Screen::new();
    let logs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../logs");
    let mut history = History::load(Journal::new(logs), &mut screen);
    loop {
        match GameProcess::attach() {
            Ok(game) => follow_game(&game, &database, &mut screen, &mut history)?,
            Err(error) => {
                let state = match error {
                    AttachError::GameNotRunning => "GAME CLOSED",
                    AttachError::NotReady(_) => "GAME STARTING",
                    AttachError::OpenRefused(_) => "ACCESS REFUSED",
                };
                screen.event_if_changed(state, state.to_owned());
                screen.draw(&[format!("Game: ---   State: {state}"), error.to_string()])?;
                thread::sleep(RETRY);
            }
        }
    }
}

/// Affiche une seule fois l'équipement, avec les noms et l'effet de chaque skill.
fn print_equipment(database: &Database) -> io::Result<()> {
    let game = GameProcess::attach().map_err(|error| io::Error::other(error.to_string()))?;
    let equipment = AddressMap::for_version(&game.version)
        .and_then(|map| read_equipment(&game, game.base, &map).ok().flatten());
    for line in describe_equipment(equipment.as_ref(), database) {
        println!("{line}");
    }
    let Some(equipment) = equipment else {
        return Ok(());
    };
    let (totals, unknown) = database.skills(&equipment);
    println!("\nSkills (computed from the equipment, weapon in hand only):");
    for total in &totals {
        let skill = total.skill;
        let level = match skill.kind {
            SkillKind::Armor | SkillKind::Weapon => String::new(),
            kind => format!(" ({kind:?} bonus, {} piece(s))", total.points),
        };
        match total.rank() {
            Some(rank) => {
                let name = rank.name.clone();
                let rank_name = name.unwrap_or_else(|| format!("Lv {}", rank.level));
                println!("  {}{level} {rank_name}   {}", skill.name, rank.effect);
            }
            None => println!("  {}{level} not active", skill.name),
        }
    }
    if unknown > 0 {
        println!("  WARNING: incomplete, {unknown} unknown item(s)");
    }
    Ok(())
}

fn follow_game(
    game: &GameProcess,
    database: &Database,
    screen: &mut Screen,
    history: &mut History,
) -> io::Result<()> {
    let Some(mut reader) = GameReader::new(game) else {
        screen.event_if_changed("UNSUPPORTED", "UNSUPPORTED VERSION".to_owned());
        while game.is_running() {
            screen.draw(&[format!(
                "Game: {}   State: UNSUPPORTED VERSION (nothing is read)",
                game.version
            )])?;
            thread::sleep(RETRY);
        }
        return Ok(());
    };
    let mut tracker = RunTracker::new(game.version.clone());
    let mut last_draw: Option<Instant> = None;
    while game.is_running() {
        let started = Instant::now();
        let (seen, monster_error) = reader.observe();
        let quest = seen.quest;
        screen.event_if_changed(state_name(quest.state), describe(&quest));
        let clock = Clock::now();
        for event in tracker.update(&seen, clock.unix_ms) {
            history.record(event, &clock, quest.elapsed_ms, screen);
        }
        if last_draw.is_none_or(|last| last.elapsed() >= DRAW_EVERY) {
            last_draw = Some(Instant::now());
            screen.draw(&live_lines(
                game,
                database,
                &seen,
                monster_error,
                &tracker,
                history,
            ))?;
        }
        thread::sleep(READ_EVERY.saturating_sub(started.elapsed()));
    }
    let clock = Clock::now();
    for event in tracker.interrupt() {
        history.record(event, &clock, None, screen);
    }
    Ok(())
}

/// Les runs déjà enregistrées et le journal en cours.
struct History {
    journal: Journal,
    runs: Vec<RunRecord>,
}

impl History {
    fn load(journal: Journal, screen: &mut Screen) -> Self {
        let runs = match journal.load_runs() {
            Ok((runs, unreadable)) => {
                screen.event(format!("{} saved run(s) loaded", runs.len()));
                if unreadable > 0 {
                    screen.event(format!("WARNING: {unreadable} unreadable log(s) ignored"));
                }
                runs.into_iter().map(|saved| saved.run).collect()
            }
            Err(error) => {
                screen.event(format!("LOGS NOT READABLE: {error}"));
                Vec::new()
            }
        };
        Self { journal, runs }
    }

    fn record(
        &mut self,
        event: RunEvent,
        clock: &Clock,
        elapsed_ms: Option<f32>,
        screen: &mut Screen,
    ) {
        let quest_ms = elapsed_ms.map(|elapsed| elapsed as u32);
        let saved = self.journal.write(&event, clock, quest_ms);
        if let Err(error) = &saved {
            screen.event(format!("LOG NOT WRITTEN: {error}"));
        }
        match event {
            RunEvent::Split { name, time_ms, .. } => {
                screen.event(format!("Split {name}   {}", format_time(Some(time_ms), 3)));
            }
            RunEvent::RunFinished(run) => {
                let old = best_run(&self.runs, &run).and_then(|best| best.final_ms);
                let is_pb = run
                    .final_ms
                    .is_some_and(|new| old.is_none_or(|old| new < old));
                screen.event(format!(
                    "RUN {}   {:?}   final {}   official {}{}",
                    if saved.is_ok() { "SAVED" } else { "NOT SAVED" },
                    run.result,
                    format_time(run.final_ms, 3),
                    format_time(run.official_ms, 3),
                    if is_pb { "   NEW PB" } else { "" }
                ));
                self.runs.push(run);
            }
            _ => {}
        }
    }
}

fn live_lines(
    game: &GameProcess,
    database: &Database,
    seen: &Observation,
    monster_error: Option<ReadError>,
    tracker: &RunTracker,
    history: &History,
) -> Vec<String> {
    let quest = &seen.quest;
    let mut lines = vec![
        format!(
            "Game: {}   State: {}",
            game.version,
            state_name(quest.state)
        ),
        format!(
            "Quest: {}   Time: {}",
            describe_quest_name(quest, database),
            format_time(quest.elapsed_ms.map(|elapsed| elapsed as u32), 1)
        ),
        format!(
            "Weapon: {}   Players: {}",
            seen.weapon.map_or("---", |weapon| weapon.name()),
            seen.players
                .map_or("---".to_owned(), |players| players.to_string())
        ),
    ];
    lines.extend(describe_equipment(seen.equipment.as_ref(), database));
    lines.extend(
        seen.monsters
            .iter()
            .map(|monster| describe_monster(monster, &seen.targets, database)),
    );
    if seen.monsters.is_empty() {
        lines.push(
            match monster_error {
                None => "Monster: ---",
                Some(ReadError::Null) => "Monster: --- (not loaded)",
                Some(ReadError::Unreadable) => "Monster: LIST NOT READABLE",
            }
            .to_owned(),
        );
    }
    lines.push(String::new());

    // Pendant une run : la run en cours. Sinon : la dernière terminée.
    let current = tracker.current();
    let (title, run) = match &current {
        Some(run) => ("Splits:  ", run),
        None => match history.runs.last() {
            Some(run) => ("Last run:", run),
            None => return lines,
        },
    };
    let Some(splits) = run.splits() else {
        lines.push(match run.monsters.len() {
            0 => format!("{title} no target seen"),
            count => format!("{title} {count} targets, splits are in the log file"),
        });
        return lines;
    };
    lines.push(format!("{title} {}", describe_splits(&splits)));
    let best = best_run(&history.runs, run);
    lines.push(match best.and_then(RunRecord::splits) {
        Some(best) => format!("PB:       {}", describe_splits(&best)),
        None => "PB:       no PB yet".to_owned(),
    });
    lines
}

fn describe_quest_name(quest: &QuestSnapshot, database: &Database) -> String {
    match quest.quest_id {
        None => "---".to_owned(),
        Some(_) if quest.is_investigation() => "Investigation".to_owned(),
        Some(id) => name_or_number(database.quest(id), id),
    }
}

/// Un nom absent de la base reste visible, avec son numéro.
fn name_or_number(name: Option<&str>, number: impl std::fmt::Display) -> String {
    name.map_or_else(|| format!("unknown #{number}"), str::to_owned)
}

fn describe_equipment(equipment: Option<&Equipment>, database: &Database) -> Vec<String> {
    let Some(equipment) = equipment else {
        return vec!["Equipment: not readable".to_owned()];
    };
    let mut lines = vec!["Equipment:".to_owned()];
    for item in &equipment.0 {
        let jewels: Vec<_> = item
            .jewels
            .iter()
            .map(|jewel| jewel.map_or("-".to_owned(), |id| name_or_number(database.jewel(id), id)))
            .collect();
        lines.push(format!(
            "  {:<8} {}   {}",
            format!("{:?}", item.slot),
            name_or_number(database.item(item), format!("{:?}", item.values)),
            jewels.join(" | ")
        ));
    }
    lines
}

fn describe_splits(splits: &SplitTimes) -> String {
    let time = |time| format_time(time, 1);
    format!(
        "75% {} | 50% {} | 25% {} | End {}",
        time(splits.hp75),
        time(splits.hp50),
        time(splits.hp25),
        time(splits.end)
    )
}

fn describe(quest: &QuestSnapshot) -> String {
    let mut text = state_name(quest.state).to_owned();
    if let Some(id) = quest.quest_id {
        text += &format!("   quest {id}");
    }
    if let Some(elapsed) = quest.elapsed_ms {
        text += &format!("   time {}", format_time(Some(elapsed as u32), 3));
    }
    if let Some((success, failure)) = quest.raw_codes {
        text += &format!("   codes {success}/{failure}");
    }
    if let Some(origin) = quest.origin {
        let level = quest
            .level
            .map_or("---".to_owned(), |level| level.to_string());
        text += &format!("   origin {origin}   level {level}");
        if let Some(strength) = quest.strength {
            text += &format!("   strength {strength}");
        }
    }
    text
}

fn describe_monster(monster: &Monster, targets: &[i32], database: &Database) -> String {
    let health = match monster.health {
        Some(health) if health.is_plausible() => format!(
            "{:.0} / {:.0} ({:.1}%)",
            health.current,
            health.max,
            health.current / health.max * 100.0
        ),
        Some(health) => format!("INVALID ({} / {})", health.current, health.max),
        None => "not readable".to_owned(),
    };
    let status = match monster.status {
        Some(MonsterStatus::Alive) => "alive",
        Some(MonsterStatus::Dead) => "DEAD",
        Some(MonsterStatus::Captured) => "CAPTURED",
        None => "unknown",
    };
    let is_target = monster.target_key.is_some_and(|key| targets.contains(&key));
    format!(
        "{} {}   HP: {health}   {status}",
        if is_target { "TARGET " } else { "Monster" },
        name_or_number(
            database.monster(monster.id, monster.role_id, monster.legendary_id),
            monster.id
        )
    )
}

fn state_name(state: QuestState) -> &'static str {
    match state {
        QuestState::NotReady => "LOADING",
        QuestState::NoQuest => "NO QUEST",
        QuestState::InQuest => "IN QUEST",
        QuestState::Cleared => "QUEST CLEARED",
        QuestState::Failed => "QUEST FAILED",
        QuestState::Abandoned => "QUEST ABANDONED",
        QuestState::Retrying => "QUEST RETRYING",
        QuestState::Ending => "QUEST ENDING",
        QuestState::Invalid => "INVALID DATA",
    }
}

/// `MM:SS.d`, tronqué (jamais arrondi vers le haut), avec 1 à 3 décimales.
fn format_time(milliseconds: Option<u32>, decimals: usize) -> String {
    let Some(total) = milliseconds else {
        return "---".to_owned();
    };
    let fraction = format!("{:03}", total % 1000);
    format!(
        "{:02}:{:02}.{}",
        total / 60_000,
        total / 1000 % 60,
        &fraction[..decimals]
    )
}

struct Screen {
    started: Instant,
    last_state: String,
    events: VecDeque<String>,
}

impl Screen {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            last_state: String::new(),
            events: VecDeque::new(),
        }
    }

    /// Garde les derniers changements d'état à l'écran, pour les relire après la chasse.
    fn event_if_changed(&mut self, state: &str, text: String) {
        if self.last_state == state {
            return;
        }
        state.clone_into(&mut self.last_state);
        self.event(text);
    }

    fn event(&mut self, text: String) {
        if self.events.len() == MAX_EVENTS {
            self.events.pop_front();
        }
        let seconds = self.started.elapsed().as_secs();
        self.events
            .push_back(format!("[+{:02}:{:02}] {text}", seconds / 60, seconds % 60));
    }

    fn draw(&self, lines: &[String]) -> io::Result<()> {
        // Retour en haut, puis effacement de la fin de chaque ligne : pas de clignotement.
        let mut frame = String::from(
            "\x1b[HZek Speedrun Companion - read-test (Ctrl+C to quit)\x1b[K\n\x1b[K\n",
        );
        for line in lines {
            frame += &format!("{line}\x1b[K\n");
        }
        frame += "\x1b[K\nEvents:\x1b[K\n";
        for event in &self.events {
            frame += &format!("  {event}\x1b[K\n");
        }
        frame += "\x1b[J";
        let mut out = io::stdout().lock();
        out.write_all(frame.as_bytes())?;
        out.flush()
    }
}

/// Active les codes ANSI dans l'ancienne console Windows. Sans effet si la sortie est redirigée.
fn enable_ansi() {
    // SAFETY: `mode` vit pendant l'appel ; un handle invalide fait seulement échouer l'appel.
    unsafe {
        let output = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(output, &mut mode) != 0 {
            SetConsoleMode(output, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::format_time;

    #[test]
    fn times_are_truncated_not_rounded() {
        assert_eq!(format_time(Some(153_499), 1), "02:33.4");
        assert_eq!(format_time(Some(296_278), 3), "04:56.278");
        assert_eq!(format_time(Some(59_999), 1), "00:59.9");
        assert_eq!(format_time(None, 1), "---");
    }
}
