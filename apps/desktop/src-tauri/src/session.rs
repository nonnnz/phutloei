//! The dictation session as a pure state machine.
//!
//! Phrases are accepted exactly once and in order. A phrase is `Sending` before the first
//! keystroke leaves, so an attempt that fails midway is never retried: a missing phrase is
//! recoverable from the transcript, a duplicated one in the user's document is not.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Recording,
    /// The microphone is off; the last phrase is still being recognised.
    Stopping,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Finalised and waiting, possibly because the user is in another app.
    Waiting,
    Sending,
    Done,
    /// Insertion was attempted and did not complete.
    Failed,
    /// Kept in the transcript only (review and copy modes).
    Kept,
}

#[derive(Clone, Debug)]
pub struct Phrase {
    pub seq: u32,
    pub raw: String,
    pub text: String,
    pub delivery: Delivery,
}

#[derive(Debug)]
pub struct Session {
    pub id: String,
    pub phase: Phase,
    pub partial: String,
    pub phrases: Vec<Phrase>,
    insert: bool,
    spaced: bool,
}

impl Session {
    pub fn new(id: String, insert: bool, spaced: bool) -> Self {
        Self { id, phase: Phase::Recording, partial: String::new(), phrases: vec![], insert, spaced }
    }

    /// Returns true when the overlay should change.
    pub fn on_partial(&mut self, session: &str, seq: u32, text: &str) -> bool {
        if session != self.id || self.phase == Phase::Finished || seq != self.next_seq() {
            return false;
        }
        self.partial = text.to_owned();
        true
    }

    /// Accepts a finalised phrase. Duplicates, gaps and stale sessions are refused.
    pub fn on_phrase(&mut self, session: &str, seq: u32, raw: &str, text: &str) -> bool {
        if session != self.id || self.phase == Phase::Finished || seq != self.next_seq() {
            return false;
        }
        self.partial.clear();
        // A line break could submit a chat message, so phrases are always a single line.
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let delivery = if self.insert { Delivery::Waiting } else { Delivery::Kept };
        self.phrases.push(Phrase { seq, raw: raw.to_owned(), text, delivery });
        true
    }

    pub fn on_discarded(&mut self, session: &str) {
        if session == self.id {
            self.partial.clear();
        }
    }

    pub fn stop(&mut self) -> bool {
        let active = self.phase == Phase::Recording;
        if active {
            self.phase = Phase::Stopping;
        }
        active
    }

    pub fn finish(&mut self) {
        self.phase = Phase::Finished;
        self.partial.clear();
    }

    fn next_seq(&self) -> u32 {
        self.phrases.len() as u32 + 1
    }

    /// Takes the next phrase to insert, or `None` while one is in flight.
    pub fn next_insertion(&mut self) -> Option<(u32, String)> {
        if self.phrases.iter().any(|p| p.delivery == Delivery::Sending) {
            return None;
        }
        let i = self.phrases.iter().position(|p| p.delivery == Delivery::Waiting)?;
        self.phrases[i].delivery = Delivery::Sending;
        let lead = if self.spaced && i > 0 { " " } else { "" };
        Some((self.phrases[i].seq, format!("{lead}{}", self.phrases[i].text)))
    }

    pub fn on_inserted(&mut self, seq: u32, outcome: Delivery) {
        if let Some(p) = self.phrases.iter_mut().find(|p| p.seq == seq) {
            if p.delivery == Delivery::Sending {
                p.delivery = outcome;
            }
        }
    }

    pub fn undelivered(&self) -> String {
        self.join(|p| matches!(p.delivery, Delivery::Waiting | Delivery::Failed))
    }

    pub fn transcript(&self) -> String {
        self.join(|_| true)
    }

    fn join(&self, keep: impl Fn(&Phrase) -> bool) -> String {
        let parts: Vec<_> = self.phrases.iter().filter(|p| keep(p)).map(|p| p.text.as_str()).collect();
        parts.join(if self.spaced { " " } else { "" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        Session::new("a".into(), true, true)
    }

    #[test]
    fn phrases_are_inserted_once_and_in_order() {
        let mut s = session();
        assert!(s.on_phrase("a", 1, "x", "one"));
        assert!(s.on_phrase("a", 2, "x", "two"));
        assert!(!s.on_phrase("a", 2, "x", "two"), "duplicate");
        assert!(!s.on_phrase("a", 5, "x", "gap"));
        assert_eq!(s.next_insertion(), Some((1, "one".into())));
        assert_eq!(s.next_insertion(), None, "one at a time");
        s.on_inserted(1, Delivery::Done);
        assert_eq!(s.next_insertion(), Some((2, " two".into())));
        s.on_inserted(2, Delivery::Done);
        s.on_inserted(2, Delivery::Waiting);
        assert_eq!(s.next_insertion(), None, "late results cannot reopen a phrase");
        assert_eq!(s.transcript(), "one two");
    }

    #[test]
    fn stale_sessions_and_late_partials_are_ignored() {
        let mut s = session();
        assert!(!s.on_partial("old", 1, "x") && !s.on_phrase("old", 1, "x", "x"));
        assert!(s.on_partial("a", 1, "he"));
        s.on_phrase("a", 1, "hello", "hello");
        assert!(!s.on_partial("a", 1, "hel"), "a partial cannot reappear after its phrase");
        assert!(s.partial.is_empty());
        s.finish();
        assert!(!s.on_phrase("a", 2, "x", "x"));
    }

    #[test]
    fn last_phrase_arrives_after_stop() {
        let mut s = session();
        assert!(s.stop() && !s.stop());
        assert!(s.on_phrase("a", 1, "end", "end"));
        assert_eq!(s.next_insertion().unwrap().1, "end");
    }

    #[test]
    fn focus_change_waits_but_failure_is_never_retried() {
        let mut s = session();
        s.on_phrase("a", 1, "", "one");
        s.on_phrase("a", 2, "", "two");
        s.next_insertion();
        s.on_inserted(1, Delivery::Waiting);
        assert_eq!(s.next_insertion(), Some((1, "one".into())));
        s.on_inserted(1, Delivery::Failed);
        assert_eq!(s.next_insertion(), Some((2, " two".into())));
        s.on_inserted(2, Delivery::Waiting);
        assert_eq!(s.undelivered(), "one two");
    }

    #[test]
    fn line_breaks_never_reach_the_target_app() {
        let mut s = session();
        s.on_phrase("a", 1, "", "send\nthis\r\n now");
        assert_eq!(s.next_insertion().unwrap().1, "send this now");
    }

    #[test]
    fn review_mode_inserts_nothing() {
        let mut s = Session::new("a".into(), false, true);
        s.on_phrase("a", 1, "", "one");
        assert_eq!(s.next_insertion(), None);
        assert_eq!((s.transcript().as_str(), s.undelivered().as_str()), ("one", ""));
    }
}
