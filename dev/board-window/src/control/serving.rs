use crate::reader::procs::Proc;
use prw_types::statedir::StateDir;
use serde_json::Value;
use std::sync::mpsc;
use std::time::Duration;

const EDITIONS: [&str; 2] = ["/PR Watch.app/", "/PR Watch (Dev).app/"];
const PROGRAM: &str = "/prw serve";
const LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq)]
pub enum Serving {
    Answers(Vec<Value>),
    Silent,
    Unread,
}

impl Serving {
    pub fn runs(table: &[Proc]) -> bool {
        table.iter().any(|p| {
            EDITIONS.iter().any(|e| p.command.contains(e))
                && p.command
                    .split_once(PROGRAM)
                    .is_some_and(|(_, rest)| rest.is_empty() || rest.starts_with(' '))
        })
    }

    pub fn read(table: Option<&[Proc]>, state: &StateDir) -> Serving {
        if table.is_some_and(|t| !Self::runs(t)) || !state.db().is_file() {
            return Serving::Silent;
        }
        let (said, heard) = mpsc::channel();
        let state = state.clone();
        std::thread::spawn(move || said.send(prw_serve::Serve::of(&state).get("/api/errors").ok()));
        match heard.recv_timeout(LIMIT) {
            Ok(Some((200, body))) => Self::of(&body),
            _ => Serving::Silent,
        }
    }

    fn of(body: &str) -> Serving {
        serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|v| v["errors"].as_array().cloned())
            .map_or(Serving::Unread, Serving::Answers)
    }
}
