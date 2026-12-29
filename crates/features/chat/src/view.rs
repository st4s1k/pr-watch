use prw_core::cli::models::Models;
use prw_core::config::Settings;
use prw_core::ticketboard::TicketBoard;
use prw_store::chat::{Chat, ENDED};
use prw_store::claimed::{self, Claims};
use prw_store::store::Db;
use prw_store::TicketAsks;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::activity::TurnActivity;
use crate::ask::Ask;
use crate::chips::Chips;
use crate::session::ChatSession;
use crate::spec::Spec;
use crate::thread::Thread;

const LONGEST: usize = 120;
const ASKS: [&str; 3] = ["ask", "plan", "ticket-needed"];
const ENDS: [&str; 2] = ["status", "pr-ready"];
pub(crate) const QUIET: [&str; 3] = ["status", "working", "compacted"];

pub struct View<'a> {
    state_dir: &'a StateDir,
    conn: &'a Db,
    board: &'a dyn TicketBoard,
}

impl<'a> View<'a> {
    pub fn of(state_dir: &'a StateDir, conn: &'a Db, board: &'a dyn TicketBoard) -> Self {
        Self {
            state_dir,
            conn,
            board,
        }
    }

    fn links(&self) -> Value {
        let repos: serde_json::Map<String, Value> = Settings::of(self.state_dir)
            .watched()
            .into_iter()
            .flat_map(|repo| {
                let host = Some(repo.host.as_str())
                    .filter(|host| !host.is_empty())
                    .unwrap_or("github.com");
                let url = json!(format!("https://{host}/{}", repo.repo));
                let short = repo.repo.name().to_string();
                [(short, url.clone()), (repo.name.to_string(), url)]
            })
            .collect();
        let projects = Claims(self.conn)
            .read()
            .map(|read| claimed::projects(&read))
            .unwrap_or_default();
        json!({"jira": self.board.site(), "repos": repos, "projects": projects})
    }

    fn said(message: &Value) -> String {
        let text = message["fields"]["label"]
            .as_str()
            .filter(|label| !label.is_empty())
            .or_else(|| message["text"].as_str())
            .unwrap_or("");
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(LONGEST)
            .collect()
    }

    fn line_of(messages: &[Value], asks: &BTreeMap<String, bool>) -> (String, bool) {
        for message in messages.iter().rev() {
            let kind = message["kind"].as_str().unwrap_or("");
            if message["who"] == "you" || ENDS.contains(&kind) {
                break;
            }
            if ASKS.contains(&kind) {
                if Thread::ask_open(message, asks) == Some(false) {
                    continue;
                }
                return (Self::said(message), true);
            }
        }
        let shown = messages.iter().rev().find(|one| {
            !QUIET.contains(&one["kind"].as_str().unwrap_or("")) && !Chips::is_surface(one)
        });
        (shown.map_or_else(String::new, Self::said), false)
    }

    fn unread(messages: &[Value], seen: i64) -> bool {
        messages.iter().any(|one| {
            one["who"] == "session"
                && !QUIET.contains(&one["kind"].as_str().unwrap_or(""))
                && !Chips::is_surface(one)
                && one["n"].as_i64().unwrap_or(0) > seen
        })
    }

    fn model(&self, chat: &Chat) -> Value {
        let (cli, model) = ChatSession::model(self.state_dir, self.conn, chat);
        let models: Vec<Value> = Models::of(cli, self.state_dir)
            .list()
            .iter()
            .map(|one| json!({"id": one.id, "name": one.name, "efforts": one.efforts}))
            .collect();
        json!({"face": Models::face(self.state_dir, cli, &model), "id": model.name,
            "effort": model.effort, "models": models, "restart": chat.restart})
    }

    pub fn read(&self, id: &str, since: i64, now: i64) -> (u16, Value) {
        let Some(chat) = Chat::get(self.conn, id) else {
            return (
                404,
                json!({"ok": false, "message": "That chat is not there."}),
            );
        };
        let doing = ChatSession::live(self.conn, &chat);
        let session = doing.as_ref().map_or_else(
            || ChatSession::name(self.state_dir, self.conn, &chat),
            |record| record.id.to_string(),
        );
        let public = Spec::public(&chat);
        let asks = TicketAsks::open_states(self.conn);
        let mut all = Chat::messages(self.conn, &chat.id, 0);
        Thread::worded(&public, &mut all, &asks);
        let working = Thread::working(
            &all,
            doing.as_ref().map_or("", |record| record.tool.as_str()),
        );
        let unanswered = doing.is_some()
            && all.last().is_some_and(|last| {
                last["who"] == "you"
                    && clock::parse(last["at"].as_str().unwrap_or(""))
                        .is_some_and(|at| Ask::unanswered(at, now))
            });
        let waits = Self::line_of(&all, &asks).1;
        let unread = Self::unread(&all, chat.seen);
        let messages: Vec<Value> = all
            .into_iter()
            .filter(|one| one["n"].as_i64().unwrap_or(0) > since)
            .collect();
        let model = self.model(&chat);
        let terminal = doing.as_ref().map_or(
            Value::Null,
            |record| json!({"id": record.id, "name": "The chat's session"}),
        );
        let activity = doing
            .as_ref()
            .filter(|record| record.state == "working")
            .and_then(|record| {
                TurnActivity::collect(self.conn, record.id.as_str(), Some(record), now, true)
            })
            .unwrap_or(Value::Null);
        let (live, busy, doing_now, since_tool) = doing.map_or(
            (Value::Null, false, String::new(), String::new()),
            |record| {
                (
                    if record.now.is_empty() {
                        Value::Null
                    } else {
                        json!(record.now)
                    },
                    record.state == "working",
                    record.tool.clone(),
                    if record.tool_at > 0 {
                        clock::stamp(record.tool_at)
                    } else {
                        String::new()
                    },
                )
            },
        );
        (
            200,
            json!({"ok": true, "chat": public, "messages": messages, "live": live, "busy": busy,
                "now": doing_now, "nowSince": since_tool, "activity": activity, "noAnswer": unanswered, "seen": chat.seen, "working": working,
                "terminal": terminal, "waits": waits, "unread": unread, "session": session, "links": self.links(),
                "model": model}),
        )
    }

    pub fn ticket_chats(&self, keys: &[&str]) -> Value {
        let asks = TicketAsks::open_states(self.conn);
        let mut found = serde_json::Map::new();
        for chat in Chat::all(self.conn).unwrap_or_default() {
            let Some(key) = chat.ticket().filter(|key| keys.contains(key)) else {
                continue;
            };
            if chat.state == ENDED {
                continue;
            }
            let messages = Chat::messages(self.conn, &chat.id, 0);
            let (line, waits) = Self::line_of(&messages, &asks);
            found.insert(
                key.to_string(),
                json!({"id": chat.id, "on": ChatSession::live(self.conn, &chat).is_some(), "line": line, "waits": waits,
                    "unread": Self::unread(&messages, chat.seen),
                    "last": messages.last().and_then(|one| one["n"].as_i64()).unwrap_or(0)}),
            );
        }
        json!({"ok": true, "chats": found})
    }
}

#[cfg(test)]
#[path = "tests/view.rs"]
mod tests;
