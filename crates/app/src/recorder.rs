//! Suit le jeu en arrière-plan : enregistre les runs et met l'overlay à jour.

use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use game_reader::{
    AttachError, Clock, GameProcess, GameReader, Journal, Monster, MonsterDetails, Observation,
    Party, QuestState, ReadError, RunEvent, RunTracker, SavedRun,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::bar::{BarTracker, BarView};
use crate::guide::{Change, GuideTracker};
use crate::meter::{MeterTracker, MeterView};
use crate::overlay::{OverlayView, overlay_view};
use crate::window::{self, Overlay};
use crate::{App, lock};

/// Lecture rapide pour des paliers précis, affichage moins souvent.
const READ_EVERY: Duration = Duration::from_millis(20);
const DRAW_EVERY: Duration = Duration::from_millis(50);
const RETRY: Duration = Duration::from_secs(1);
const METER_EVERY: Duration = Duration::from_millis(100);
/// Une lecture ratée ne doit pas faire clignoter la barre de vie ou le DPS meter.
const KEEP: Duration = Duration::from_millis(500);
/// Le résultat reste affiché après la quête.
const KEEP_RESULT: Duration = Duration::from_secs(30);
const GAME_CLOSED: &str = "Game not running";

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Status {
    pub text: String,
    pub recording: bool,
    /// Le jeu n'est pas ouvert : le logiciel peut le lancer.
    pub game_closed: bool,
    /// Problème à signaler, par exemple un journal impossible à écrire.
    pub error: Option<String>,
}

pub struct Recorder {
    app: AppHandle,
    journal: Journal,
    result_until: Option<Instant>,
    last_draw: Option<Instant>,
    last_view: Option<OverlayView>,
    bar: BarTracker,
    last_bar_draw: Option<Instant>,
    last_bar: Option<BarView>,
    bar_until: Option<Instant>,
    guide: GuideTracker,
    guide_until: Option<Instant>,
    meter: Option<MeterTracker>,
    last_meter_draw: Option<Instant>,
    last_meter: Option<MeterView>,
    meter_until: Option<Instant>,
}

impl Recorder {
    pub fn new(app: AppHandle, journal: Journal) -> Self {
        Self {
            app,
            journal,
            result_until: None,
            last_draw: None,
            last_view: None,
            bar: BarTracker::default(),
            last_bar_draw: None,
            last_bar: None,
            bar_until: None,
            guide: GuideTracker::default(),
            guide_until: None,
            meter: None,
            last_meter_draw: None,
            last_meter: None,
            meter_until: None,
        }
    }

    pub fn run(mut self) {
        loop {
            match GameProcess::attach() {
                Ok(game) => self.follow(&game),
                Err(error) => {
                    self.status(
                        match error {
                            AttachError::GameNotRunning => GAME_CLOSED,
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
        self.set_game_open(true);
        while game.is_running() {
            let started = Instant::now();
            let (seen, _) = reader.observe();
            self.tick(&mut tracker, &seen, Clock::now());
            self.draw_bar(&seen, |monsters| reader.details(monsters));
            self.draw_meter(&seen, || reader.party(&seen));
            thread::sleep(READ_EVERY.saturating_sub(started.elapsed()));
        }
        for event in tracker.interrupt() {
            self.record(event, Clock::now(), None);
        }
        self.show_bar(None);
        self.hide_guide();
        self.stop_meter();
        self.set_game_open(false);
    }

    /// Sans le jeu, rien ne doit s'afficher par-dessus l'écran.
    pub fn set_game_open(&self, open: bool) {
        let records = &self.app.state::<App>().records;
        records.game_open.store(open, Ordering::Relaxed);
    }

    /// Barre de vie, hitzones et objets des monstres. `details` n'est lu que lorsqu'il faut dessiner.
    pub fn draw_bar(
        &mut self,
        seen: &Observation,
        details: impl FnOnce(&[Monster]) -> Vec<MonsterDetails>,
    ) {
        let now = Instant::now();
        if self
            .last_bar_draw
            .is_some_and(|last| now - last < DRAW_EVERY)
        {
            return;
        }
        self.last_bar_draw = Some(now);
        let monsters = &seen.monsters;
        let details = details(monsters);
        self.draw_guide(now, seen, &details);
        let view = {
            let state = self.app.state::<App>();
            self.bar.update(now, &state.database, monsters, &details)
        };
        if view.is_some() {
            self.bar_until = Some(now + KEEP);
        } else if self.bar_until.is_some_and(|until| now < until) {
            return;
        }
        self.show_bar(view);
    }

    fn draw_guide(&mut self, now: Instant, seen: &Observation, details: &[MonsterDetails]) {
        // Une liste vide peut être une lecture ratée.
        if !seen.monsters.is_empty() {
            self.guide_until = Some(now + KEEP);
        } else if self.guide_until.is_some_and(|until| now < until) {
            return;
        }
        let database = &self.app.state::<App>().database;
        let shown = match self.guide.update(database, seen, details) {
            Change::Same => return,
            Change::Hide => false,
            Change::Show(guide) => {
                let _ = self.app.emit_to("hitzones", "hitzones", guide.hitzones);
                let _ = self.app.emit_to("drops", "drops", guide.drops);
                true
            }
        };
        self.show_guide(shown);
    }

    fn show_guide(&self, shown: bool) {
        for overlay in [Overlay::Hitzones, Overlay::Drops] {
            if window::is_active(&self.app.state::<App>(), overlay) != shown {
                window::set_active(&self.app, overlay, shown);
            }
        }
    }

    fn hide_guide(&mut self) {
        self.guide = GuideTracker::default();
        self.show_guide(false);
    }

    fn show_bar(&mut self, view: Option<BarView>) {
        if self.last_bar == view {
            return;
        }
        if let Some(view) = &view {
            let _ = self.app.emit_to("monsters", "monsters", view);
        }
        if self.last_bar.is_some() != view.is_some() {
            window::set_active(&self.app, Overlay::Monsters, view.is_some());
        }
        self.last_bar = view;
    }

    /// DPS meter. `party` n'est jamais lu s'il est décoché : cette lecture concerne aussi les autres
    /// joueurs. Rien n'est enregistré ici : les dégâts gardés avec la run sont lus à part, par `observe`.
    pub fn draw_meter(
        &mut self,
        seen: &Observation,
        party: impl FnOnce() -> Result<Party, ReadError>,
    ) {
        let now = Instant::now();
        if self
            .last_meter_draw
            .is_some_and(|last| now - last < METER_EVERY)
        {
            return;
        }
        self.last_meter_draw = Some(now);
        let state = self.app.state::<App>();
        let enabled = Overlay::Meter.is_enabled(&lock(&state.settings));
        if !enabled {
            return self.stop_meter();
        }
        let view = party().ok().and_then(|party| {
            let meter = self.meter.get_or_insert_with(|| MeterTracker::new(now));
            let quest = &seen.quest;
            meter.update(now, &state.database, quest.state, quest.elapsed_ms, party)
        });
        if view.is_some() {
            self.meter_until = Some(now + KEEP);
        } else if self.meter_until.is_some_and(|until| now < until) {
            return;
        }
        self.show_meter(view);
    }

    fn stop_meter(&mut self) {
        self.meter = None;
        self.show_meter(None);
    }

    fn show_meter(&mut self, view: Option<MeterView>) {
        if self.last_meter == view {
            return;
        }
        if let Some(view) = &view {
            let _ = self.app.emit_to("meter", "meter", view);
        }
        if self.last_meter.is_some() != view.is_some() {
            window::set_active(&self.app, Overlay::Meter, view.is_some());
        }
        self.last_meter = view;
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
        state.account.wake();
        self.show(view);
        let _ = self.app.emit("runs-changed", ());
    }

    fn show(&mut self, view: OverlayView) {
        if self.last_view.as_ref() == Some(&view) {
            return;
        }
        let _ = self.app.emit_to("overlay", "overlay", &view);
        if self.last_view.is_none() {
            window::set_active(&self.app, Overlay::Timer, true);
        }
        self.last_view = Some(view);
    }

    fn hide_old_result(&mut self) {
        let expired = self
            .result_until
            .is_none_or(|until| Instant::now() >= until);
        if expired && self.last_view.take().is_some() {
            window::set_active(&self.app, Overlay::Timer, false);
        }
    }

    fn status(&self, text: &str, recording: bool) {
        let state = self.app.state::<App>();
        let mut status = lock(&state.status);
        if status.text != text || status.recording != recording {
            status.game_closed = text == GAME_CLOSED;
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
