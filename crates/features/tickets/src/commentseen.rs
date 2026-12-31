use crate::newcomment::{CommentEvent, NewComment, KEPT, PRINT};
use crate::read::Read;
use crate::rules::newcomments::{CommentTriage, TriageDue};
use crate::testing::Testing;
use crate::Error;
use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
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

    pub fn into_chat(
        &self,
        conn: &mut Db,
        state_dir: &StateDir,
        chat_id: &str,
    ) -> Option<TriagedMessage> {
        let Self { key, now, .. } = *self;
        let state = NewComment::of(conn, key).state();
        let comment = NewComment::note(conn, KEPT, key);
        let pending_id = NewComment::pending_triage_id(conn, key);
        let triaged_id = NewComment::triaged_id(conn, key);
        let kept = Read::kept(conn);
        let row = kept["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| row["key"].as_str() == Some(key));
        let status = row.and_then(|row| row["status"].as_str()).unwrap_or("");
        let category = row.and_then(|row| row["category"].as_str()).unwrap_or("");
        let in_testing = Testing::given(state_dir).named(status);
        let triage = TriageDue {
            key,
            category,
            status,
            in_testing,
            held: row.is_some_and(crate::read::held_in_jira),
            state,
            comment: comment.as_ref(),
            pending_id: pending_id.as_deref(),
            triaged_id: triaged_id.as_deref(),
        }
        .decide();
        if let Some(ref triage) = triage {
            NewComment::set_pending_triage(conn, key, &triage.comment_id);
        }
        self.press(conn).or_log("comment seen");
        let triage = triage?;
        let n = match NewComment::put_bubble(conn, chat_id, &triage, now) {
            Ok(n) => n,
            Err(why) => {
                Err::<(), _>(why).or_log("comment into chat");
                return None;
            }
        };
        Some(TriagedMessage { n, triage })
    }
}
