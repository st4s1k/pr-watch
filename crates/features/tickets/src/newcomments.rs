use crate::decision::Action;
use crate::newcomment::{CommentEvent, NewComment, PRINT};
use crate::rules::newcomments::Seen;
use crate::shell::{Act, Shell};
use prw_core::jira::ticket::Comment;
use prw_core::state::State;
use prw_core::table::{Registry, Who};
use prw_core::ticketboard::TicketBoard;
use prw_jira::OwnComments;
use prw_store::door::KeyState;
use prw_store::store::Connection;
use prw_types::TicketKey;
use serde_json::{json, Value};

struct Read<'a> {
    key: &'a str,
    updated: &'a str,
    comments: &'a [&'a Comment],
    site: &'a str,
}

pub struct NewComments<'a> {
    pub board: &'a dyn TicketBoard,
    pub data: &'a Value,
    pub now: i64,
}

impl NewComments<'_> {
    fn due(&self, conn: &mut Connection, key: &str, updated: &str) -> Option<TicketKey> {
        let Some(print) = NewComment::note(conn, PRINT, key) else {
            NewComment::put(
                conn,
                PRINT,
                key,
                &json!({"updated": updated, "since": self.now}),
            );
            return None;
        };
        if print["updated"] == updated {
            return None;
        }
        key.parse().ok()
    }

    fn one(&self, reg: &Registry, conn: &mut Connection, read: &Read) -> Vec<String> {
        let Some(print) = NewComment::note(conn, PRINT, read.key) else {
            return Vec::new();
        };
        let me = self.data["meId"]
            .as_str()
            .and_then(|id| id.parse::<prw_types::AccountId>().ok());
        let machine = NewComment::of(conn, read.key);
        let seen = Seen {
            key: read.key,
            updated: read.updated,
            print: &print,
            state: machine.state(),
            version: machine.version(),
            comments: read.comments,
            me: me.as_ref(),
            site: read.site,
            now: self.now,
        };
        let shell = Shell { reg, now: self.now };
        shell.run(conn, &seen.decide(), self).unwrap_or_default()
    }

    pub fn follow(&self, reg: &Registry, conn: &mut Connection) -> Vec<String> {
        let own = OwnComments::of(conn, self.data["meId"].as_str().unwrap_or(""));
        let mut yours = Vec::new();
        let mut due = Vec::new();
        for row in self.data["rows"].as_array().into_iter().flatten() {
            let (Some(key), Some(updated)) = (row["key"].as_str(), row["updated"].as_str()) else {
                continue;
            };
            if row["mine"] == true {
                yours.push(key);
                if !updated.is_empty() {
                    due.extend(self.due(conn, key, updated).map(|ticket| (ticket, updated)));
                }
            }
        }
        let mut lines = Vec::new();
        if !due.is_empty() {
            let site = self.board.site();
            let keys: Vec<TicketKey> = due.iter().map(|(key, _)| key.clone()).collect();
            for ((key, updated), read) in due.iter().zip(self.board.comments_of(&keys)) {
                if let Ok(Some(found)) = read.result {
                    let others: Vec<&Comment> =
                        found.iter().filter(|one| !own.is_own(one)).collect();
                    let read = Read {
                        key: key.as_str(),
                        updated,
                        comments: &others,
                        site: &site,
                    };
                    lines.extend(self.one(reg, conn, &read));
                }
            }
        }
        lines.extend(self.left(reg, conn, &yours));
        lines
    }

    fn left(&self, reg: &Registry, conn: &mut Connection, yours: &[&str]) -> Vec<String> {
        let waiting = KeyState::list(conn, reg, Some(NewComment::TABLE)).unwrap_or_default();
        let mut lines = Vec::new();
        for one in waiting
            .iter()
            .filter(|one| one.state == "new" && !yours.iter().any(|key| *key == one.key))
        {
            let machine = NewComment::of(conn, &one.key);
            let sent = machine.advance(CommentEvent::Answer, Who::Check);
            if NewComment::send(sent, reg, conn, self.now).is_ok() {
                lines.push(format!(
                    "{}: no longer yours, its new comment is cleared",
                    one.key
                ));
            }
        }
        lines
    }
}

impl Act for NewComments<'_> {
    fn act(&self, _: &mut Connection, action: &Action) -> Vec<String> {
        match action {
            Action::Say(_)
            | Action::Log(_)
            | Action::TellToFinish
            | Action::RestartFix
            | Action::BeginPlan => Vec::new(),
        }
    }
}
