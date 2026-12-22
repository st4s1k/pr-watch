use crate::reader::procs::Proc;
use prw_errors::Record;
use prw_store::applock::AppLock;
use prw_store::store::Store;
use prw_types::statedir::StateDir;
use serde_json::Value;

const EDITIONS: [&str; 3] = [
    "/PR Watch.app/Contents/MacOS/PR Watch",
    "/PR Watch Plus.app/Contents/MacOS/PR Watch Plus",
    "/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)",
];

#[derive(Clone, Debug, PartialEq)]
pub enum Serving {
    Answers(Vec<Value>),
    Silent,
    Unread,
}

impl Serving {
    pub fn runs(table: &[Proc]) -> bool {
        table.iter().any(|p| {
            EDITIONS.iter().any(|edition| {
                p.command
                    .split_once(edition)
                    .is_some_and(|(_, rest)| rest.is_empty() || rest.starts_with(' '))
            })
        })
    }

    pub fn read(table: Option<&[Proc]>, state: &StateDir) -> Serving {
        let running = match table {
            Some(procs) => Self::runs(procs),
            None => match AppLock::is_running(state) {
                Ok(running) => running,
                Err(_) => return Serving::Unread,
            },
        };
        if !running || !state.db().is_file() {
            return Serving::Silent;
        }
        let Ok(conn) = Store::open_read(&state.db()) else {
            return Serving::Unread;
        };
        let Ok(records) = Record::list(&conn, true) else {
            return Serving::Unread;
        };
        Serving::Answers(records.iter().map(Record::json).collect())
    }
}
