use prw_store::chat::Chat;
use prw_store::store::Db;
use serde_json::Value;

pub(crate) const UNTOLD: &str = "untold";
pub(crate) const HELD: &str = "held";

pub(crate) struct Kept;

impl Kept {
    pub(crate) fn is(message: &Value) -> bool {
        Self::line(message).is_some() || Self::is_held(message)
    }

    pub(crate) fn is_held(message: &Value) -> bool {
        message["fields"][HELD] == true
    }

    fn line(message: &Value) -> Option<&str> {
        message["fields"][UNTOLD].as_str()
    }

    pub(crate) fn untold(conn: &Db, chat: &str) -> Vec<(i64, String)> {
        Chat::messages(conn, chat, 0)
            .iter()
            .filter_map(|message| Some((message["n"].as_i64()?, Self::line(message)?.to_string())))
            .collect()
    }

    pub(crate) fn clear(conn: &mut Db, chat: &str, given: &[i64]) {
        for message in Chat::messages(conn, chat, 0) {
            let Some(n) = message["n"].as_i64().filter(|n| given.contains(n)) else {
                continue;
            };
            for mark in [UNTOLD, HELD] {
                if !message["fields"][mark].is_null() {
                    Chat::mark(conn, chat, n, mark, Value::Null);
                }
            }
        }
    }
}
