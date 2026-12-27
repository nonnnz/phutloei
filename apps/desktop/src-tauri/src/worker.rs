//! Owns the AI worker process and its private pipe.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Deserialize;
use serde_json::{json, Value};

pub const PROTOCOL: u32 = 1;

/// Unsolicited messages from the worker. Unknown fields are ignored on purpose.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Ready {
        protocol: u32,
        version: String,
    },
    ModelStatus {
        model: Option<String>,
        status: String,
    },
    SpeechStart {
        session: String,
        seq: u32,
    },
    Partial {
        session: String,
        seq: u32,
        text: String,
    },
    Finalizing {
        session: String,
        seq: u32,
    },
    Segment {
        session: String,
        seq: u32,
        raw: String,
        text: String,
        finalize_ms: f64,
    },
    Discarded {
        session: String,
        seq: u32,
    },
    SessionEnd {
        session: String,
        segments: u32,
    },
    DownloadProgress {
        model: String,
        done: u64,
        total: u64,
    },
    Error {
        code: String,
        message: String,
        session: Option<String>,
    },
    /// Produced locally when the process goes away.
    #[serde(skip)]
    Exited {
        generation: u64,
    },
}

pub type Reply = Result<Value, String>;
type Callback = Box<dyn FnOnce(Reply) + Send>;

pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub models: PathBuf,
    pub catalog: PathBuf,
}

struct Running {
    child: Child,
    stdin: Option<ChildStdin>,
}

pub struct Worker {
    launch: Launch,
    running: Mutex<Option<Running>>,
    pending: Arc<Mutex<HashMap<u64, Callback>>>,
    next_id: AtomicU64,
    generation: AtomicU64,
    /// Set when the app is leaving, so that nothing starts the process again.
    closed: AtomicBool,
    events: Arc<dyn Fn(Event) + Send + Sync>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Worker {
    pub fn new(launch: Launch, events: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self {
            launch,
            running: Mutex::default(),
            pending: Arc::default(),
            next_id: AtomicU64::new(1),
            generation: AtomicU64::new(0),
            closed: AtomicBool::new(false),
            events: Arc::new(events),
        }
    }

    pub fn start(&self) -> Result<(), String> {
        let mut running = lock(&self.running);
        if self.closed.load(Ordering::SeqCst) {
            return Err("Phutloei is closing".into());
        }
        if running.is_some() {
            return Ok(());
        }
        let mut command = Command::new(&self.launch.program);
        command
            .args(&self.launch.args)
            .arg("--models-dir")
            .arg(&self.launch.models)
            .arg("--catalog")
            .arg(&self.launch.catalog)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(if cfg!(debug_assertions) { Stdio::inherit() } else { Stdio::null() });
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let mut child = command.spawn().map_err(|e| format!("the speech engine could not start: {e}"))?;
        let stdout = child.stdout.take().ok_or("the speech engine has no output")?;
        let stdin = child.stdin.take();
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let (pending, events) = (self.pending.clone(), self.events.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                dispatch(&line, &pending, events.as_ref());
            }
            for (_, callback) in std::mem::take(&mut *lock(&pending)) {
                callback(Err("the speech engine stopped".into()));
            }
            events(Event::Exited { generation });
        });
        *running = Some(Running { child, stdin });
        Ok(())
    }

    /// Forgets a dead process so that `start` can launch a new one.
    pub fn reap(&self, generation: u64) {
        if self.generation.load(Ordering::SeqCst) == generation {
            if let Some(mut old) = lock(&self.running).take() {
                let _ = old.child.kill();
                let _ = old.child.wait();
            }
        }
    }

    /// Ends the process for good. An update replaces its files, so it must not come back.
    pub fn shutdown(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Some(mut old) = lock(&self.running).take() {
            // Closing the pipe asks the worker to exit; kill covers a worker that is stuck.
            drop(old.stdin.take());
            for _ in 0..20 {
                if matches!(old.child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            let _ = old.child.kill();
            let _ = old.child.wait();
        }
    }

    fn write(&self, message: &Value, payload: &[u8]) -> Result<(), String> {
        let mut data = serde_json::to_vec(message).map_err(|e| e.to_string())?;
        data.push(b'\n');
        data.extend_from_slice(payload);
        let mut running = lock(&self.running);
        let stdin = running.as_mut().and_then(|r| r.stdin.as_mut());
        let stdin = stdin.ok_or("the speech engine is not running")?;
        stdin.write_all(&data).and_then(|()| stdin.flush()).map_err(|e| e.to_string())
    }

    pub fn send(&self, message: &Value) -> Result<(), String> {
        self.write(message, &[])
    }

    pub fn audio(&self, session: &str, pcm: &[u8]) {
        let header = json!({"type": "audio", "session": session, "bytes": pcm.len()});
        let _ = self.write(&header, pcm);
    }

    pub fn request(&self, mut message: Value, callback: impl FnOnce(Reply) + Send + 'static) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        message["id"] = id.into();
        lock(&self.pending).insert(id, Box::new(callback));
        if let Err(error) = self.start().and_then(|()| self.send(&message)) {
            if let Some(callback) = lock(&self.pending).remove(&id) {
                callback(Err(error));
            }
        }
    }

    /// Blocks the calling thread. Never call from the main thread.
    pub fn call(&self, message: Value) -> Reply {
        let (tx, rx) = std::sync::mpsc::channel();
        self.request(message, move |reply| drop(tx.send(reply)));
        rx.recv().unwrap_or_else(|_| Err("the speech engine stopped".into()))
    }
}

fn dispatch(line: &str, pending: &Mutex<HashMap<u64, Callback>>, events: &dyn Fn(Event)) {
    let Ok(mut value) = serde_json::from_str::<Value>(line) else {
        return log::warn!("unreadable worker message");
    };
    if value["type"] == "response" {
        let callback = value["id"].as_u64().and_then(|id| lock(pending).remove(&id));
        if let Some(callback) = callback {
            callback(if value["ok"] == true {
                Ok(value["result"].take())
            } else {
                Err(value["message"].as_str().unwrap_or("unknown error").to_owned())
            });
        }
        return;
    }
    match serde_json::from_value(value) {
        Ok(event) => events(event),
        Err(error) => log::warn!("unexpected worker message: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_every_message_in_the_contract() {
        let text = include_str!("../../../../packages/contracts/messages.json");
        let contract: Value = serde_json::from_str(text).unwrap();
        assert_eq!(contract["protocol"], PROTOCOL);
        for message in contract["from_worker"].as_array().unwrap() {
            if message["type"] != "response" {
                serde_json::from_value::<Event>(message.clone()).unwrap();
            }
        }
        // The configuration this app produces must have the shape the worker is tested with.
        let ours = crate::settings::Settings::default().worker_config(Default::default());
        let theirs = &contract["to_worker"][0]["config"];
        let keys = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!(keys(&ours), keys(theirs));
        for section in ["endpoint", "text"] {
            assert_eq!(keys(&ours[section]), keys(&theirs[section]));
        }
    }

    #[test]
    fn stays_closed_after_shutdown() {
        let launch =
            Launch { program: "/bin/cat".into(), args: vec![], models: "m".into(), catalog: "c".into() };
        let worker = Worker::new(launch, |_| {});
        worker.shutdown();
        assert_eq!(worker.call(json!({"type": "load"})), Err("Phutloei is closing".into()));
    }

    #[test]
    fn replies_reach_only_their_request() {
        let pending = Mutex::new(HashMap::new());
        let got = Arc::new(Mutex::new(vec![]));
        for id in [1, 2] {
            let got = got.clone();
            let callback: Callback = Box::new(move |r| got.lock().unwrap().push((id, r)));
            pending.lock().unwrap().insert(id, callback);
        }
        let none = |_: Event| panic!("not an event");
        dispatch(r#"{"type":"response","id":2,"ok":false,"message":"no"}"#, &pending, &none);
        dispatch(r#"{"type":"response","id":9,"ok":true,"result":{}}"#, &pending, &none);
        assert_eq!(*got.lock().unwrap(), vec![(2, Err("no".into()))]);
    }
}
