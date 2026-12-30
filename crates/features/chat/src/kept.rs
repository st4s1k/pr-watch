use prw_store::chat::Chat;
use prw_store::store::Db;
use serde_json::Value;

pub(crate) const UNTOLD: &str = "untold";
pub(crate) const HELD: &str = "held";
pub(crate) const CLOSED_UNTOLD: &str = "closed_untold";

pub(crate) struct Kept;

impl Kept {
    pub(crate) fn is(message: &Value) -> bool {
        Self::line(message).is_some() || Self::is_held(message)
    }

    pub(crate) fn is_held(message: &Value) -> bool {
        message["fields"][HELD] == true
    }

    pub(crate) fn is_closed_untold(message: &Value) -> bool {
        message["kind"] == "surface"
            && message["fields"]["closed"] == true
            && message["fields"][CLOSED_UNTOLD] == true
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

    pub(crate) fn closed_untold(conn: &Db, chat: &str) -> Vec<(i64, String)> {
        Chat::messages(conn, chat, 0)
            .iter()
            .filter(|message| Self::is_closed_untold(message))
            .filter_map(|message| {
                Some((
                    message["n"].as_i64()?,
                    message["fields"]["surfaceId"].as_str()?.to_string(),
                ))
            })
            .collect()
    }

    pub(crate) fn clear_closed(conn: &mut Db, chat: &str, ns: &[i64]) {
        for &n in ns {
            Chat::mark(conn, chat, n, CLOSED_UNTOLD, Value::Null);
        }
    }

    pub(crate) fn clear(conn: &mut Db, chat: &str, given: &[i64]) {
        for message in Chat::messages(conn, chat, 0) {
            let Some(n) = message["n"].as_i64().filter(|n| given.contains(n)) else {
                continue;
            };
            for mark in [UNTOLD, HELD, CLOSED_UNTOLD] {
                if !message["fields"][mark].is_null() {
                    Chat::mark(conn, chat, n, mark, Value::Null);
                }
            }
        }
    }
}
