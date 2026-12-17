use crate::newcomment::{CommentEvent, NewComment, KEPT, PRINT};
use crate::Error;
use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_store::chat::Chat;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use serde_json::json;

#[derive(Clone, Copy)]
pub struct CommentSeen<'a> {
    pub reg: &'a Registry,
    pub key: &'a str,
    pub now: i64,
}

impl CommentSeen<'_> {
    pub fn press(&self, conn: &mut Db) -> Result<(), Error> {
        let Self { reg, key, now } = *self;
        if NewComment::of(conn, key).state() != Some(NewComment::New) {
            return Ok(());
        }
        let machine = NewComment::of(conn, key);
        NewComment::send(machine.advance(CommentEvent::See, Who::You), reg, conn, now)?;
        let at = NewComment::note(conn, KEPT, key).and_then(|kept| kept["at"].as_i64());
        if let (Some(at), Some(mut print)) = (at, NewComment::note(conn, PRINT, key)) {
            print["since"] = json!(at);
            NewComment::put(conn, PRINT, key, &print);
        }
        Ok(())
    }

    pub fn into_chat(&self, conn: &mut Db, chat_id: &str) {
        let Self { key, now, .. } = *self;
        if NewComment::of(conn, key).state() != Some(NewComment::New) {
            return;
        }
        let Some(comment) = NewComment::note(conn, KEPT, key) else {
            return;
        };
        let minutes = clock::local_minutes(comment["at"].as_i64().unwrap_or(now));
        let text = format!(
            "{} commented on {key} at {:02}:{:02}: {} {}",
            comment["who"].as_str().unwrap_or("Someone"),
            minutes / 60,
            minutes % 60,
            comment["text"].as_str().unwrap_or(""),
            comment["url"].as_str().unwrap_or("")
        );
        let fields = json!({"from": "Jira", "comment": comment["id"]});
        if Chat::add(conn, chat_id, "session", "say", &text, &fields, now).is_ok() {
            self.press(conn).or_log("comment seen");
        }
    }
}
