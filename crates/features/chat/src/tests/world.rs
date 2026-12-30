use std::path::PathBuf;

use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_sessions::record::Record;
use prw_store::chat::Chat;
use prw_store::store::{self, Db};
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

pub(crate) const NOW: i64 = 1_000_000;
pub(crate) const MINE: &str = "chat-1";

pub(crate) struct World {
    pub dir: PathBuf,
    pub state_dir: StateDir,
    pub conn: Db,
    pub chat: Chat,
}

impl World {
    pub fn new(name: &str) -> World {
        let dir = fresh_dir(&format!("prw-chat-{name}"));
        let state_dir = StateDir::new(&dir);
        let mut conn = store::open(&state_dir.db()).unwrap();
        let chat = Chat::open_record(&mut conn, &json!({}), NOW).unwrap();
        World {
            dir,
            state_dir,
            conn,
            chat,
        }
    }

    pub fn session(&mut self, id: &str, kind: &str, state: &str) -> Record {
        self.conn
            .write(|tx| tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, now)
                 VALUES (?1, ?2, '', '', ?2, ?1, '', ?3, ?4, '', ?3, '')",
                prw_store::store::params![id, kind, NOW, state],
            ))
            .unwrap();
        self.record(id)
    }

    pub fn live(&mut self, kind: &str, state: &str) -> Record {
        let record = self.session(MINE, kind, state);
        Chat::set(&mut self.conn, &self.chat.id, Some(MINE), "started", "").unwrap();
        self.chat = Chat::get(&self.conn, &self.chat.id).unwrap();
        record
    }

    pub fn record(&self, id: &str) -> Record {
        Record::get(&self.conn, &id.parse().unwrap())
            .unwrap()
            .unwrap()
    }

    pub fn thread(&self) -> Vec<Value> {
        Chat::messages(&self.conn, &self.chat.id, 0)
    }

    pub fn said(&self, kind: &str) -> Vec<String> {
        self.thread()
            .iter()
            .filter(|one| one["kind"] == kind)
            .filter_map(|one| one["text"].as_str().map(String::from))
            .collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(crate) fn hears_matching(
    host: &str,
    times: usize,
    check: impl Fn(&str) -> bool + Send + 'static,
) -> MockSessions {
    let host = host.to_string();
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .withf(move |id, said| id.as_str() == host && check(said))
        .times(times)
        .returning(|_, _| Ok(()));
    sessions
}

pub(crate) fn hears(host: &str, text: &str, times: usize) -> MockSessions {
    let text = text.to_string();
    hears_matching(host, times, move |said| said.contains(&text))
}

pub(crate) fn refuses(host: &str) -> MockSessions {
    let host = host.to_string();
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .withf(move |id, _| id.as_str() == host)
        .times(1)
        .returning(|id, _| Err(ClientError::NotRunning(id.to_string())));
    sessions
}
