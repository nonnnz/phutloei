//! One thread owns the dictation state. Shortcuts, the worker, windows and the microphone only
//! send it messages, so there are no locks around the session and no reordering.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::audio::Recorder;
use crate::native::{self, InsertError, Target};
use crate::session::{Delivery, Phase, Session};
use crate::settings::{ActivationMode, InsertMethod, OutputMode, RadialAction, Settings};
use crate::state::{AppState, LastSession};
use crate::worker::{Event, Reply, Worker};
use crate::{shortcuts, sounds, windows};

pub enum Msg {
    Shortcut(&'static str, bool),
    Worker(Event),
    Started(String, Reply),
    MicrophoneLost(String, String),
    Menu(RadialAction),
    SettingsChanged,
    /// Inserts text chosen in a Phutloei window into the app used for the last dictation.
    PasteIntoTarget(String),
    UpdateAvailable(String),
    Quit,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Listening,
    Finishing,
    Notice,
}

#[derive(Clone, Serialize)]
pub struct Overlay {
    pub status: Status,
    pub text: String,
    pub processing: bool,
    /// Name of the app that must regain focus before waiting text is inserted.
    pub waiting_for: Option<String>,
    pub started_ms: u64,
}

struct Active {
    session: Session,
    recorder: Option<Recorder>,
    target: Option<Target>,
    started: Instant,
    processing: bool,
    waiting: bool,
    deadline: Option<Instant>,
    problem: Option<String>,
}

pub struct Controller {
    app: AppHandle,
    worker: Arc<Worker>,
    inbox: Receiver<Msg>,
    outbox: Sender<Msg>,
    active: Option<Active>,
    target: Option<Target>,
    notice_until: Option<Instant>,
    crashes: Vec<Instant>,
}

const FINISH_TIMEOUT: Duration = Duration::from_secs(20);

impl Controller {
    pub fn new(app: AppHandle, worker: Arc<Worker>, inbox: Receiver<Msg>, outbox: Sender<Msg>) -> Self {
        Self { app, worker, inbox, outbox, active: None, target: None, notice_until: None, crashes: vec![] }
    }

    fn settings(&self) -> Settings {
        self.app.state::<AppState>().settings()
    }

    pub fn run(mut self) {
        self.configure();
        loop {
            // Timers exist only while something is on screen; an idle app never wakes up.
            let busy = self.notice_until.is_some()
                || self.active.as_ref().is_some_and(|a| a.waiting || a.deadline.is_some());
            let message = if busy {
                match self.inbox.recv_timeout(Duration::from_millis(200)) {
                    Err(RecvTimeoutError::Timeout) => None,
                    Ok(message) => Some(message),
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            } else {
                match self.inbox.recv() {
                    Ok(message) => Some(message),
                    Err(_) => return,
                }
            };
            match message {
                Some(Msg::Quit) => {
                    self.active = None;
                    self.worker.shutdown();
                    self.app.exit(0);
                    return;
                }
                Some(message) => self.handle(message),
                None => self.tick(),
            }
        }
    }

    fn handle(&mut self, message: Msg) {
        match message {
            Msg::Shortcut(name, pressed) => self.shortcut(name, pressed),
            Msg::Worker(event) => self.worker_event(event),
            Msg::Started(session, Err(error)) => self.abort(&session, &error),
            Msg::Started(..) => {}
            Msg::MicrophoneLost(session, error) => {
                log::warn!("microphone lost: {error}");
                if self.is_current(&session) {
                    self.problem("The microphone was disconnected");
                    self.stop();
                }
            }
            Msg::Menu(action) => self.menu_action(action),
            Msg::SettingsChanged => self.configure(),
            Msg::PasteIntoTarget(text) => self.paste_into_target(&text),
            Msg::UpdateAvailable(version) => {
                if self.active.is_none() {
                    self.notice(&format!("Phutloei {version} is available in Settings"));
                }
            }
            Msg::Quit => {}
        }
    }

    fn configure(&mut self) {
        let settings = self.settings();
        let state = self.app.state::<AppState>();
        let config = settings.worker_config(state.vocabulary(&settings));
        self.worker.request(json!({"type": "configure", "config": config}), |reply| {
            if let Err(error) = reply {
                log::warn!("engine configuration was refused: {error}");
            }
        });
        if settings.engine.preload {
            self.worker.request(json!({"type": "load"}), |_| {});
        }
    }

    fn shortcut(&mut self, name: &str, pressed: bool) {
        let settings = self.settings();
        let hold = name == "push_to_talk"
            || (name == "dictate" && settings.dictation.activation == ActivationMode::PushToTalk);
        match (name, pressed) {
            ("dictate" | "push_to_talk", true) if hold => {
                if self.active.is_none() {
                    self.start(&settings);
                }
            }
            ("dictate" | "push_to_talk", false) if hold => self.stop(),
            (_, false) => {}
            ("dictate", _) => match &self.active {
                None => self.start(&settings),
                Some(_) => self.stop(),
            },
            ("cancel", _) => self.cancel(),
            ("commit", _) => {
                if let Some(active) = &self.active {
                    let id = &active.session.id;
                    let _ = self.worker.send(&json!({"type": "commit", "session": id}));
                }
            }
            ("copy_last", _) => self.menu_action(RadialAction::Copy),
            ("paste_last", _) => self.menu_action(RadialAction::PasteAgain),
            ("translate_last", _) => self.menu_action(RadialAction::Translate),
            ("toggle_overlay", _) => {
                let state = self.app.state::<AppState>();
                let _ = state.update(|s| s.appearance.show_overlay = !s.appearance.show_overlay);
                self.render();
            }
            ("open_settings", _) => windows::open_settings(&self.app, None),
            _ => {}
        }
    }

    // -- session lifecycle ------------------------------------------------------------------

    fn start(&mut self, settings: &Settings) {
        windows::hide_menu(&self.app);
        self.notice_until = None;
        let insert = settings.dictation.output == OutputMode::Insert;
        let target = native::focused();
        let id = uuid::Uuid::new_v4().to_string();

        // The microphone opens before the model is ready; the pipe keeps the audio until then.
        let (worker, session, app) = (self.worker.clone(), id.clone(), self.app.clone());
        let (outbox, lost_session) = (self.outbox.clone(), id.clone());
        let start = json!({"type": "start", "session": id});
        let (started, started_id) = (self.outbox.clone(), id.clone());
        self.worker.request(start, move |reply| {
            let _ = started.send(Msg::Started(started_id, reply));
        });
        let recorder = Recorder::start(
            &settings.audio.device,
            move |packet| {
                worker.audio(&session, &packet.pcm);
                windows::emit_level(&app, packet.level);
            },
            move |error| drop(outbox.send(Msg::MicrophoneLost(lost_session.clone(), error))),
        );
        let recorder = match recorder {
            Ok(recorder) => recorder,
            Err(error) => {
                let _ = self.worker.send(&json!({"type": "cancel", "session": id}));
                self.notice(&format!("Microphone unavailable: {error}"));
                return;
            }
        };
        if settings.audio.sounds {
            sounds::play(sounds::Cue::Start);
        }
        self.target.clone_from(&target);
        self.active = Some(Active {
            session: Session::new(id, insert, settings.dictation.space_between_phrases),
            recorder: Some(recorder),
            target,
            started: Instant::now(),
            processing: false,
            waiting: false,
            deadline: None,
            problem: None,
        });
        windows::set_recording(&self.app, true);
        self.render();
    }

    fn stop(&mut self) {
        let Some(active) = &mut self.active else { return };
        if !active.session.stop() {
            return;
        }
        // Returns after the last captured sample was written, so `stop` cannot overtake it.
        if let Some(recorder) = active.recorder.take() {
            recorder.stop();
        }
        active.deadline = Some(Instant::now() + FINISH_TIMEOUT);
        let message = json!({"type": "stop", "session": active.session.id});
        windows::set_recording(&self.app, false);
        if self.worker.send(&message).is_err() {
            self.finish();
        } else {
            self.render();
        }
    }

    fn cancel(&mut self) {
        let Some(mut active) = self.active.take() else { return windows::hide_menu(&self.app) };
        active.recorder.take();
        let _ = self.worker.send(&json!({"type": "cancel", "session": active.session.id}));
        windows::set_recording(&self.app, false);
        active.session.finish();
        // Phrases that were already finalised stay available from the tray.
        self.remember(&active);
        self.notice("Cancelled");
    }

    fn abort(&mut self, session: &str, error: &str) {
        if !self.is_current(session) {
            return;
        }
        log::warn!("dictation could not start: {error}");
        self.active = None;
        windows::set_recording(&self.app, false);
        if error.contains("not installed") {
            self.notice("Choose a speech model to begin");
            windows::open_settings(&self.app, Some("models"));
        } else {
            self.notice("The speech engine could not start");
        }
    }

    fn finish(&mut self) {
        self.flush();
        let Some(mut active) = self.active.take() else { return };
        active.recorder.take();
        active.session.finish();
        let settings = self.settings();
        if settings.audio.sounds {
            sounds::play(sounds::Cue::Stop);
        }
        self.remember(&active);
        let transcript = active.session.transcript();
        let missing = active.session.undelivered();
        if transcript.is_empty() {
            match active.problem {
                Some(problem) => self.notice(&problem),
                None => self.notice("No speech was recognised"),
            }
            return;
        }
        let review = settings.dictation.output == OutputMode::Review;
        if !missing.is_empty() {
            let reason = active.problem.unwrap_or_else(|| "Some text was not inserted".into());
            let copied = copy(&missing).is_ok();
            self.notice(&if copied { format!("{reason}. It is on the clipboard.") } else { reason });
        } else if settings.dictation.output == OutputMode::CopyOnly {
            let copied = copy(&transcript).is_ok();
            self.notice(if copied { "Copied" } else { "The clipboard is not available" });
        } else if let Some(problem) = active.problem {
            self.notice(&problem);
        } else {
            self.hide_overlay();
        }
        if review {
            windows::open_panel(&self.app, "edit");
        } else if settings.menu.enabled {
            windows::show_menu(&self.app, &settings);
        }
    }

    fn remember(&self, active: &Active) {
        let phrases: Vec<_> = active.session.phrases.iter().map(|p| p.text.clone()).collect();
        if phrases.is_empty() {
            return;
        }
        let last = LastSession {
            transcript: active.session.transcript(),
            raw: active.session.phrases.iter().map(|p| p.raw.as_str()).collect::<Vec<_>>().join(" "),
            phrases,
            app: active.target.as_ref().map(|t| t.app.clone()).unwrap_or_default(),
        };
        self.app.state::<AppState>().remember(last);
    }

    // -- worker -----------------------------------------------------------------------------

    fn is_current(&self, session: &str) -> bool {
        self.active.as_ref().is_some_and(|a| a.session.id == session)
    }

    fn worker_event(&mut self, event: Event) {
        match event {
            Event::Ready { protocol, version } => {
                log::info!("speech engine {version}, protocol {protocol}");
                if protocol != crate::worker::PROTOCOL {
                    self.notice("The speech engine does not match this version of Phutloei");
                }
            }
            Event::Partial { session, seq, text } => {
                if let Some(active) = &mut self.active {
                    if active.session.on_partial(&session, seq, &text) {
                        self.render();
                    }
                }
            }
            Event::Finalizing { session, .. } if self.is_current(&session) => {
                self.set_processing(true);
            }
            Event::Segment { session, seq, raw, text, finalize_ms } => {
                let Some(active) = &mut self.active else { return };
                if active.session.on_phrase(&session, seq, &raw, &text) {
                    log::debug!("phrase {seq} finalised in {finalize_ms} ms");
                    active.processing = false;
                    self.flush();
                    self.render();
                }
            }
            Event::Discarded { session, .. } => {
                if let Some(active) = &mut self.active {
                    active.session.on_discarded(&session);
                }
                self.set_processing(false);
            }
            Event::SessionEnd { session, .. } if self.is_current(&session) => self.finish(),
            Event::Error { session: Some(session), .. } if self.is_current(&session) => {
                self.problem("The speech engine had a problem");
                self.stop();
            }
            Event::Error { code, .. } => log::warn!("engine error: {code}"),
            Event::Exited { generation } => self.worker_exited(generation),
            event @ (Event::DownloadProgress { .. } | Event::ModelStatus { .. }) => {
                windows::emit_engine(&self.app, &event);
            }
            _ => {}
        }
    }

    fn worker_exited(&mut self, generation: u64) {
        self.worker.reap(generation);
        if self.active.is_some() {
            self.problem("The speech engine stopped and was restarted");
            if let Some(active) = &mut self.active {
                active.session.stop();
            }
            windows::set_recording(&self.app, false);
            self.finish();
        }
        let now = Instant::now();
        self.crashes.retain(|t| now - *t < Duration::from_secs(60));
        self.crashes.push(now);
        if self.crashes.len() <= 3 {
            self.configure();
        } else {
            self.notice("The speech engine keeps stopping. Open Settings, Advanced.");
        }
    }

    // -- insertion --------------------------------------------------------------------------

    fn flush(&mut self) {
        let method = self.settings().dictation.insert_method;
        let Some(active) = &mut self.active else { return };
        while let Some((seq, text)) = active.session.next_insertion() {
            let result = match &active.target {
                Some(target) => insert(target, &text, method),
                None => Err(InsertError::FocusChanged),
            };
            let outcome = match &result {
                Ok(()) => Delivery::Done,
                Err(InsertError::FocusChanged) => Delivery::Waiting,
                Err(_) => Delivery::Failed,
            };
            active.session.on_inserted(seq, outcome);
            active.waiting = outcome == Delivery::Waiting;
            if active.waiting {
                break;
            }
            if let Err(error) = result {
                log::info!("phrase {seq} was not inserted: {error}");
                active.problem = Some(match error {
                    InsertError::NoPermission => "Phutloei needs Accessibility permission to type".into(),
                    InsertError::Secure => "Phutloei does not type into password fields".into(),
                    InsertError::Elevated => format!("{} is running as administrator", app_name(active)),
                    _ => "Some text may be incomplete".into(),
                });
            }
        }
    }

    fn paste_into_target(&mut self, text: &str) {
        let method = self.settings().dictation.insert_method;
        let Some(target) = self.target.clone() else {
            return self.copy_with_notice(text, "Copied");
        };
        target.activate();
        let until = Instant::now() + Duration::from_secs(1);
        while !target.is_frontmost() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        // Focus inside the window settles slightly after the window itself.
        std::thread::sleep(Duration::from_millis(120));
        let single_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        match native::focused().map(|now| insert(&now, &single_line, method)) {
            Some(Ok(())) => {}
            Some(Err(InsertError::Interrupted)) => self.notice("Some text may be incomplete"),
            _ => self.copy_with_notice(text, "Could not insert. It is on the clipboard."),
        }
    }

    fn copy_with_notice(&mut self, text: &str, message: &str) {
        match copy(text) {
            Ok(()) => self.notice(message),
            Err(_) => self.notice("The clipboard is not available"),
        }
    }

    // -- actions ----------------------------------------------------------------------------

    fn menu_action(&mut self, action: RadialAction) {
        windows::hide_menu(&self.app);
        let Some(last) = self.app.state::<AppState>().last() else {
            return self.notice("Nothing has been dictated yet");
        };
        match action {
            RadialAction::Copy => self.copy_with_notice(&last.transcript, "Copied"),
            RadialAction::PasteAgain => self.paste_into_target(&last.transcript),
            RadialAction::Edit => windows::open_panel(&self.app, "edit"),
            RadialAction::Translate => windows::open_panel(&self.app, "translate"),
            RadialAction::GoogleTranslate => {
                if !self.settings().privacy.google_translate_confirmed {
                    windows::open_panel(&self.app, "google");
                } else if let Err(error) = crate::commands::google_translate(&self.app, &last.transcript) {
                    self.notice(&error);
                }
            }
        }
    }

    // -- overlay ----------------------------------------------------------------------------

    fn tick(&mut self) {
        let now = Instant::now();
        if self.notice_until.is_some_and(|t| now >= t) {
            self.notice_until = None;
            if self.active.is_none() {
                self.hide_overlay();
            }
        }
        if self.active.as_ref().is_some_and(|a| a.deadline.is_some_and(|t| now >= t)) {
            self.problem("The last phrase could not be recognised");
            return self.finish();
        }
        if self.active.as_ref().is_some_and(|a| a.waiting && a.session.phase != Phase::Finished) {
            self.flush();
            if self.active.as_ref().is_some_and(|a| !a.waiting) {
                self.render();
            }
        }
    }

    fn problem(&mut self, text: &str) {
        if let Some(active) = &mut self.active {
            active.problem = Some(text.into());
        }
    }

    fn set_processing(&mut self, value: bool) {
        if let Some(active) = &mut self.active {
            active.processing = value;
        }
        self.render();
    }

    fn render(&self) {
        let Some(active) = &self.active else { return };
        let recording = active.session.phase == Phase::Recording;
        windows::show_overlay(
            &self.app,
            &self.settings(),
            Overlay {
                status: if recording { Status::Listening } else { Status::Finishing },
                text: active.session.partial.clone(),
                processing: active.processing,
                waiting_for: active.waiting.then(|| app_name(active)),
                started_ms: active.started.elapsed().as_millis() as u64,
            },
        );
    }

    fn notice(&mut self, text: &str) {
        self.notice_until = Some(Instant::now() + Duration::from_millis(2600));
        let overlay = Overlay {
            status: Status::Notice,
            text: text.into(),
            processing: false,
            waiting_for: None,
            started_ms: 0,
        };
        let mut settings = self.settings();
        // Problems must be visible even when the live transcript is turned off.
        settings.appearance.show_overlay = true;
        windows::show_overlay(&self.app, &settings, overlay);
    }

    fn hide_overlay(&self) {
        windows::hide_overlay(&self.app);
    }
}

fn app_name(active: &Active) -> String {
    active.target.as_ref().map_or_else(|| "the app".into(), |t| t.app.clone())
}

fn insert(target: &Target, text: &str, method: InsertMethod) -> Result<(), InsertError> {
    match method {
        InsertMethod::Type => native::type_text(target, text),
        InsertMethod::Paste => native::paste_text(target, text),
    }
}

pub fn copy(text: &str) -> Result<(), String> {
    arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).map_err(|e| e.to_string())
}

/// Lets a second launch control the running app: `phutloei --toggle`.
pub fn command_line(args: &[String]) -> Option<&'static str> {
    args.iter().skip(1).find_map(|arg| {
        let name = arg.strip_prefix("--")?.replace('-', "_");
        let name = if name == "toggle" { "dictate".to_owned() } else { name };
        shortcuts::NAMES.into_iter().find(|n| *n == name && *n != "push_to_talk")
    })
}

pub fn value_text(value: &Value) -> String {
    value["text"].as_str().unwrap_or_default().to_owned()
}
