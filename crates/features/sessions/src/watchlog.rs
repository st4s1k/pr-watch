use prw_store::store::Connection;
use prw_store::{door, keep};
use prw_types::clock;

use crate::record::Record;
use crate::Session;
use serde::{Deserialize, Serialize};

const NOTE: &str = "watchlog";
const CAP: usize = 20;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub at: i64,
    pub state: String,
    pub silent: i64,
    pub step: String,
    pub note: String,
    pub count: u32,
    pub from: i64,
    #[serde(default)]
    pub start: bool,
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
            start: false,
        }
    }

    fn started(at: i64) -> Entry {
        Entry {
            start: true,
            ..Entry::new(at, "", 0, "", "")
        }
    }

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
            .then(|| {
                door::Kept::read(conn, "step", &session.key.to_string())
                    .ok()
                    .flatten()
            })
            .flatten()
            .map_or_else(|| session.kind.word().to_string(), |kept| kept.state);
        let state = Session::state_word(&session.state);
        Entry::new(now, &state, silent / 60, &step, note)
    }

    pub fn keep(self, conn: &mut Connection, id: &str) {
        let mut log = WatchLog::read(conn, id);
        log.add(self);
        log.save(conn, id);
    }

    fn same(&self, other: &Entry) -> bool {
        !self.start
            && !other.start
            && Entry::date(self.at) == Entry::date(other.at)
            && (&self.state, &self.step, &self.note) == (&other.state, &other.step, &other.note)
    }

    pub fn line(&self, now: i64) -> String {
        if self.start {
            return format!("{} started", Entry::when(self.at, now));
        }
        let note = match (self.note.is_empty(), self.count) {
            (false, _) => self.note.clone(),
            (true, 0 | 1) => "ok".into(),
            (true, count) => format!("ok ×{count} since {}", Entry::when(self.from, now)),
        };
        let silent = format!("silent {} min", self.silent);
        [
            Entry::when(self.at, now),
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

    fn when(at: i64, now: i64) -> String {
        let hour = clock::local_time(at);
        let date = Entry::date(at);
        if date == Entry::date(now) {
            return hour;
        }
        format!("{} {hour}", &date[5..])
    }

    fn date(at: i64) -> String {
        clock::day(at + clock::local_offset(at))
    }
}

pub struct WatchLog(Vec<Entry>);

impl WatchLog {
    pub fn read(conn: &Connection, id: &str) -> WatchLog {
        WatchLog(
            keep::Keep::on(conn)
                .note_get(NOTE, id)
                .ok()
                .flatten()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default(),
        )
    }

    pub fn started(conn: &mut Connection, id: &str, now: i64) {
        Entry::started(now).keep(conn, id);
    }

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
        let _ = keep::Keep::on(conn).note_put(NOTE, id, &serde_json::json!(self.0).to_string());
    }

    pub fn last_at(&self) -> i64 {
        self.0.last().map_or(0, |last| last.at)
    }

    pub fn lines(&self, now: i64) -> Vec<String> {
        self.0.iter().map(|entry| entry.line(now)).collect()
    }

    pub fn newest(&self, now: i64) -> Option<String> {
        self.0.last().map(|entry| entry.line(now))
    }
}

#[cfg(test)]
#[path = "tests/watchlog.rs"]
mod tests;
