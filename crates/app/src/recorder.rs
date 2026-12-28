//! Suit le jeu en arrière-plan : enregistre les runs et met l'overlay à jour.

use std::thread;
use std::time::{Duration, Instant};

use game_reader::{
    AttachError, Clock, GameProcess, GameReader, Journal, Observation, QuestState, RunEvent,
    RunTracker, SavedRun,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::overlay::{OverlayView, overlay_view};
use crate::{App, lock, window};

/// Lecture rapide pour des paliers précis, affichage moins souvent.
const READ_EVERY: Duration = Duration::from_millis(20);
const DRAW_EVERY: Duration = Duration::from_millis(50);
const RETRY: Duration = Duration::from_secs(1);
/// Le résultat reste affiché après la quête.
const KEEP_RESULT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Status {
    pub text: String,
    pub recording: bool,
    /// Problème à signaler, par exemple un journal impossible à écrire.
    pub error: Option<String>,
}

pub struct Recorder {
    app: AppHandle,
    journal: Journal,
    result_until: Option<Instant>,
    last_draw: Option<Instant>,
    last_view: Option<OverlayView>,
}

impl Recorder {
    pub fn new(app: AppHandle, journal: Journal) -> Self {
        Self {
            app,
            journal,
            result_until: None,
            last_draw: None,
            last_view: None,
        }
    }

    pub fn run(mut self) {
        loop {
            match GameProcess::attach() {
                Ok(game) => self.follow(&game),
                Err(error) => {
                    self.status(
                        match error {
                            AttachError::GameNotRunning => "Game not running",
                            AttachError::NotReady(_) => "Game starting",
                            AttachError::OpenRefused(_) => "Windows refused access to the game",
                        },
                        false,
                    );
                    self.hide_old_result();
                    thread::sleep(RETRY);
                }
            }
        }
    }

    fn follow(&mut self, game: &GameProcess) {
        let Some(mut reader) = GameReader::new(game) else {
            let text = format!("Game version {} is not supported yet", game.version);
            while game.is_running() {
                self.status(&text, false);
                self.hide_old_result();
                thread::sleep(RETRY);
            }
            return;
        };
        let mut tracker = RunTracker::new(game.version.clone());
        while game.is_running() {
            let started = Instant::now();
            let (seen, _) = reader.observe();
            self.tick(&mut tracker, &seen, Clock::now());
            thread::sleep(READ_EVERY.saturating_sub(started.elapsed()));
        }
        for event in tracker.interrupt() {
            self.record(event, Clock::now(), None);
        }
    }

    pub fn tick(&mut self, tracker: &mut RunTracker, seen: &Observation, clock: Clock) {
        let elapsed = seen.quest.elapsed_ms.map(|elapsed| elapsed as u32);
        for event in tracker.update(seen, clock.unix_ms) {
            self.record(event, clock, elapsed);
        }
        if self
            .last_draw
            .is_some_and(|last| last.elapsed() < DRAW_EVERY)
        {
            return;
        }
        self.last_draw = Some(Instant::now());
        match (tracker.current(), elapsed) {
            (Some(run), Some(elapsed)) => {
                self.status("Recording", true);
                let state = self.app.state::<App>();
                let view = overlay_view(&state.database, &lock(&state.runs), &run, elapsed, false);
                self.result_until = None;
                self.show(view);
            }
            // Données absentes un court instant : on garde l'affichage tel quel.
            (Some(_), None) => {}
            (None, _) => {
                self.status(
                    match seen.quest.state {
                        QuestState::NotReady | QuestState::Invalid => "Game loading",
                        _ => "Ready, waiting for a quest",
                    },
                    false,
                );
                self.hide_old_result();
            }
        }
    }

    fn record(&mut self, event: RunEvent, clock: Clock, quest_ms: Option<u32>) {
        let saved = self.journal.write(&event, &clock, quest_ms);
        if let Err(error) = saved {
            self.error(format!("This run could not be saved: {error}"));
        }
        let RunEvent::RunFinished(run) = event else {
            return;
        };
        let state = self.app.state::<App>();
        let elapsed = quest_ms.or(run.official_ms).unwrap_or(0);
        let view = {
            let mut runs = lock(&state.runs);
            let view = overlay_view(&state.database, &runs, &run, elapsed, true);
            runs.push(SavedRun {
                id: self.journal.run_id().to_owned(),
                run,
            });
            view
        };
        self.result_until = Some(Instant::now() + KEEP_RESULT);
        self.show(view);
        let _ = self.app.emit("runs-changed", ());
    }

    fn show(&mut self, view: OverlayView) {
        if self.last_view.as_ref() == Some(&view) {
            return;
        }
        let _ = self.app.emit_to("overlay", "overlay", &view);
        if self.last_view.is_none() {
            window::set_active(&self.app, true);
        }
        self.last_view = Some(view);
    }

    fn hide_old_result(&mut self) {
        let expired = self
            .result_until
            .is_none_or(|until| Instant::now() >= until);
        if expired && self.last_view.take().is_some() {
            window::set_active(&self.app, false);
        }
    }

    fn status(&self, text: &str, recording: bool) {
        let state = self.app.state::<App>();
        let mut status = lock(&state.status);
        if status.text != text || status.recording != recording {
            status.text = text.to_owned();
            status.recording = recording;
            let _ = self.app.emit("status", &*status);
        }
    }

    fn error(&self, text: String) {
        let state = self.app.state::<App>();
        let mut status = lock(&state.status);
        status.error = Some(text);
        let _ = self.app.emit("status", &*status);
    }
}
