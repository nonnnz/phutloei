//! State shared with windows. The live session is not here; see `controller`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::controller::Msg;
use crate::history::History;
use crate::settings::Settings;
use crate::worker::Worker;

#[derive(Clone, Debug, Default, Serialize)]
pub struct LastSession {
    pub transcript: String,
    pub raw: String,
    pub phrases: Vec<String>,
    pub app: String,
}

#[derive(Clone, Deserialize)]
struct Pack {
    id: String,
    name: String,
    entries: Vec<Entry>,
}

#[derive(Clone, Deserialize)]
struct Entry {
    written: String,
    spoken: Vec<String>,
}

pub struct AppState {
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    last: Mutex<Option<LastSession>>,
    packs: Vec<Pack>,
    pub data_dir: PathBuf,
    pub history: History,
    pub worker: Arc<Worker>,
    pub controller: Sender<Msg>,
    pub shortcut_errors: Mutex<BTreeMap<String, String>>,
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    pub fn new(
        data_dir: PathBuf,
        vocabulary: &std::path::Path,
        settings: Settings,
        worker: Arc<Worker>,
        controller: Sender<Msg>,
    ) -> Self {
        let mut packs: Vec<Pack> = std::fs::read_dir(vocabulary)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| serde_json::from_slice(&std::fs::read(f.path()).ok()?).ok())
            .collect();
        packs.sort_by(|a, b| a.name.cmp(&b.name));
        Self {
            settings: Mutex::new(settings),
            settings_path: data_dir.join("settings.json"),
            last: Mutex::default(),
            packs,
            history: History::new(data_dir.join("history.db")),
            data_dir,
            worker,
            controller,
            shortcut_errors: Mutex::default(),
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
        let mut settings = lock(&self.settings);
        change(&mut settings);
        settings.clamp();
        settings.save(&self.settings_path).map_err(|e| e.to_string())?;
        Ok(settings.clone())
    }

    pub fn packs(&self) -> Vec<(String, String, usize)> {
        self.packs.iter().map(|p| (p.id.clone(), p.name.clone(), p.entries.len())).collect()
    }

    /// Personal entries win over packs.
    pub fn vocabulary(&self, settings: &Settings) -> BTreeMap<String, String> {
        let enabled = self.packs.iter().filter(|p| settings.text.packs.contains(&p.id));
        let mut out: BTreeMap<_, _> = enabled
            .flat_map(|p| &p.entries)
            .flat_map(|e| e.spoken.iter().map(|s| (s.clone(), e.written.clone())))
            .collect();
        out.extend(settings.text.personal.clone());
        out
    }

    pub fn last(&self) -> Option<LastSession> {
        lock(&self.last).clone()
    }

    pub fn remember(&self, last: LastSession) {
        if self.settings().privacy.history {
            if let Err(error) = self.history.add(&last) {
                log::warn!("history was not saved: {error}");
            }
        }
        *lock(&self.last) = Some(last);
    }

    pub fn edit_last(&self, transcript: String) {
        if let Some(last) = lock(&self.last).as_mut() {
            last.phrases = vec![transcript.clone()];
            last.transcript = transcript;
        }
    }

    pub fn forget_last(&self) {
        *lock(&self.last) = None;
    }

    pub fn send(&self, message: Msg) {
        let _ = self.controller.send(message);
    }
}
