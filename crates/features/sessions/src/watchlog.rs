//! The watch log of a session: what the watch saw of it, one line every 10 minutes and one for each move, 20 lines at
//! most, newest last. A note of the session (key: its id), a JSON list. A line equal to the last one but for its time
//! folds into it: "ok ×4 since 00:00". The card shows the newest line grey under the session's row, its view all 20.
use prw_core::store::Connection;
use prw_core::{clock, door, keep};

use crate::record::Record;
use serde::{Deserialize, Serialize};

const NOTE: &str = "watchlog";
/// Lines kept.
const CAP: usize = 20;

/// One line of the log.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub at: i64,
    /// The session's state word.
    pub state: String,
    /// Whole minutes of awake time since its last beat.
    pub silent: i64,
    /// Its step, or what it says it does.
    pub step: String,
    /// What the watch did about it (a message, a look, a move); empty: nothing, it is ok.
    pub note: String,
    /// Lines folded into this one, and when the first came.
    pub count: u32,
    pub from: i64,
}

impl Entry {
    pub fn new(at: i64, state: &str, silent: i64, step: &str, note: &str) -> Entry {
        Entry {
            at,
            state: state.into(),
            silent,
            step: step.into(),
            note: note.into(),
            count: 1,
            from: at,
        }
    }

    /// The line for `session` as the watch writes it, whoever writes it: its state word, its silence in whole minutes
    /// (`silent` seconds), its ticket's step (a plan or build) or its kind, and `note`.
    pub fn of_session(
        conn: &Connection,
        session: &Record,
        silent: i64,
        now: i64,
        note: &str,
    ) -> Entry {
        let step = session
            .kind
            .on_ticket()
            .then(|| door::read(conn, "step", &session.key).ok().flatten())
            .flatten()
            .map_or_else(|| session.kind.word().to_string(), |kept| kept.state);
        let state = crate::state_word(&session.state);
        Entry::new(now, &state, silent / 60, &step, note)
    }

    /// Adds the line to the session's log: into the last line when only the time differs, else as a new line.
    pub fn keep(self, conn: &mut Connection, id: &str) {
        let mut log = WatchLog::read(conn, id);
        log.add(self);
        log.save(conn, id);
    }

    /// Same state, step and note: the time and the silence are all that changed.
    fn same(&self, other: &Entry) -> bool {
        (&self.state, &self.step, &self.note) == (&other.state, &other.step, &other.note)
    }

    /// `HH:MM · state · silent N min · step or doing · note`; a folded `ok` line says "ok ×N since HH:MM".
    pub fn line(&self) -> String {
        let note = match (self.note.is_empty(), self.count) {
            (false, _) => self.note.clone(),
            (true, 0 | 1) => "ok".into(),
            (true, count) => format!("ok ×{count} since {}", hour(self.from)),
        };
        let silent = format!("silent {} min", self.silent);
        [
            hour(self.at),
            self.state.clone(),
            silent,
            self.step.clone(),
            note,
        ]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

fn hour(at: i64) -> String {
    let minutes = clock::local_minutes(at);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// A session's log: its lines, oldest first.
pub struct WatchLog(Vec<Entry>);

impl WatchLog {
    /// The log kept for session `id`; empty for a session with none.
    pub fn read(conn: &Connection, id: &str) -> WatchLog {
        WatchLog(
            keep::note_get(conn, NOTE, id)
                .ok()
                .flatten()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
        )
    }

    /// Adds `entry`: into the last line when only the time differs, else as a new line; the oldest go past 20.
    fn add(&mut self, entry: Entry) {
        match self.0.last_mut() {
            Some(last) if last.same(&entry) => {
                last.at = entry.at;
                last.silent = entry.silent;
                last.count += entry.count.max(1);
            }
            _ => self.0.push(entry),
        }
        let extra = self.0.len().saturating_sub(CAP);
        self.0.drain(..extra);
    }

    fn save(&self, conn: &mut Connection, id: &str) {
        let _ = keep::note_put(conn, NOTE, id, &serde_json::json!(self.0).to_string());
    }

    /// When the newest line was written; 0 for a session with no log.
    pub fn last_at(&self) -> i64 {
        self.0.last().map_or(0, |last| last.at)
    }

    /// The lines as text, oldest first.
    pub fn lines(&self) -> Vec<String> {
        self.0.iter().map(Entry::line).collect()
    }

    /// The newest line, for the card.
    pub fn newest(&self) -> Option<String> {
        self.0.last().map(Entry::line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prw_core::store;

    fn conn(name: &str) -> (Connection, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("prw-watchlog-{}-{name}", std::process::id()));
        (store::open(&dir.join("pr-watch.db")).unwrap(), dir)
    }

    fn ok(at: i64) -> Entry {
        Entry::new(at, "working", 0, "build", "")
    }

    #[test]
    fn equal_lines_fold_to_ok_times_n() {
        let (mut conn, dir) = conn("fold");
        for minute in 0..4 {
            ok(minute * 600).keep(&mut conn, "s");
        }
        let shown = WatchLog::read(&conn, "s").lines();
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(
            shown[0].ends_with(&format!("ok ×4 since {}", hour(0))),
            "{shown:?}"
        );
        assert!(
            shown[0].contains("working · silent 0 min · build"),
            "{shown:?}"
        );
        drop(std::fs::remove_dir_all(dir));
    }

    #[test]
    fn a_move_is_its_own_line_and_the_next_ok_starts_again() {
        let (mut conn, dir) = conn("moves");
        ok(0).keep(&mut conn, "s");
        Entry::new(600, "working", 16, "build", "told: silent").keep(&mut conn, "s");
        ok(1200).keep(&mut conn, "s");
        let log = WatchLog::read(&conn, "s");
        assert_eq!(log.lines().len(), 3);
        assert_eq!(
            log.newest().unwrap(),
            format!("{} · working · silent 0 min · build · ok", hour(1200))
        );
        drop(std::fs::remove_dir_all(dir));
    }

    #[test]
    fn it_holds_20_lines() {
        let (mut conn, dir) = conn("cap");
        for number in 0..30 {
            let step = format!("step {number}");
            Entry::new(number * 600, "working", 0, &step, "").keep(&mut conn, "s");
        }
        let shown = WatchLog::read(&conn, "s").lines();
        assert_eq!(shown.len(), 20);
        assert!(shown[0].contains("step 10") && shown[19].contains("step 29"));
        drop(std::fs::remove_dir_all(dir));
    }
}
