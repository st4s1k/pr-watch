use crate::newcomment::{CommentEvent, NewComment, KEPT, PRINT};
use crate::read::Read;
use crate::rules::newcomments::CommentTriage;
use crate::Error;
use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_store::chat::Chat;
use prw_store::registry::Registry;
use prw_store::store::Db;
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriagedMessage {
    pub n: i64,
    pub triage: CommentTriage,
}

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

    pub fn into_chat(&self, conn: &mut Db, chat_id: &str) -> Option<TriagedMessage> {
        let Self { key, now, .. } = *self;
        if NewComment::of(conn, key).state() != Some(NewComment::New) {
            return None;
        }
        let comment = NewComment::note(conn, KEPT, key)?;
        let status = Read::kept(conn)["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| row["key"].as_str() == Some(key))
            .and_then(|row| row["status"].as_str())
            .unwrap_or("")
            .to_string();
        let triage = CommentTriage::from_kept(key, &status, &comment);
        let already_triaged = !triage.comment_id.is_empty()
            && NewComment::triaged_id(conn, key).as_deref() == Some(triage.comment_id.as_str());
        if already_triaged {
            self.press(conn).or_log("comment seen");
            return None;
        }
        let text = triage.bubble(now);
        let fields = json!({"from": "Jira", "comment": comment["id"]});
        let Ok(n) = Chat::add(conn, chat_id, "session", "say", &text, &fields, now) else {
            return None;
        };
        self.press(conn).or_log("comment seen");
        if !triage.comment_id.is_empty() {
            NewComment::mark_triaged(conn, key, &triage.comment_id);
        }
        Some(TriagedMessage { n, triage })
    }
}
