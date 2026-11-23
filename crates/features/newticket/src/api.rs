//! The page's New ticket addresses as functions of the db; each answers (status, body). The routes in prw-serve call them.

use prw_chat::api::Api;
use prw_core::chat::{Chat, NEW_TICKET, TICKET};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::bodydiff::BodyDiff;
use crate::create::Press;
use crate::draft::Draft;

const NOT_THERE: &str = "That draft is not there.";
const NO_ASK: &str = "That ask is not there any more.";

/// The page's New ticket addresses over the db.
pub struct NewTicketApi<'a> {
    state_dir: &'a StateDir,
    conn: &'a mut Connection,
    now: i64,
}

impl<'a> NewTicketApi<'a> {
    pub fn new(state_dir: &'a StateDir, conn: &'a mut Connection, now: i64) -> Self {
        Self {
            state_dir,
            conn,
            now,
        }
    }

    fn missing(message: &str) -> (u16, Value) {
        (404, json!({"ok": false, "message": message}))
    }

    /// The id of a chat of these uses that is there, else none.
    fn chat_id(&self, request: &Value) -> Option<String> {
        let id = request["chat"].as_str()?;
        Chat::get(self.conn, id)
            .filter(|chat| [NEW_TICKET, TICKET].contains(&chat.spec.as_str()))?;
        Some(id.to_string())
    }

    /// The preview's two lines: what the ticket is and where, then what Create copies and what stays empty.
    fn lines(found: &Value) -> Vec<String> {
        let (given, plan) = (&found["fields"], &found["plan"]);
        let text = |name: &str| given[name].as_str().unwrap_or("");
        if found["mode"] == "edit" {
            return vec![
                format!("Changing {}", found["key"].as_str().unwrap_or("")),
                "Its summary and description change; nothing else does.".into(),
            ];
        }
        let mut first = text("type").to_string();
        if !text("project").is_empty() {
            first.push_str(&format!(" in {}", text("project")));
        }
        if !text("parent").is_empty() {
            first.push_str(&format!(", under {}", text("parent")));
        }
        let copied = plan["copied"]
            .as_array()
            .filter(|list| !list.is_empty())
            .map_or("nothing".to_string(), |list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            });
        let mut second = if text("like").is_empty() {
            "Nothing is copied from another ticket.".to_string()
        } else {
            format!("Copied from {}: {copied}.", text("like"))
        };
        let mut own: Vec<String> = ["assignee", "sprint", "labels", "priority"]
            .iter()
            .filter(|name| {
                !given[**name].is_null() && given[**name] != "" && given[**name] != json!([])
            })
            .map(|name| format!("{name} {}", Draft::shown(found, name)))
            .collect();
        let mut custom: Vec<&String> = given
            .as_object()
            .into_iter()
            .flat_map(|all| all.keys())
            .filter(|name| name.starts_with("customfield_"))
            .collect();
        custom.sort();
        own.extend(
            custom
                .into_iter()
                .filter(|name| given[name.as_str()] != "")
                .map(|name| format!("{name} {}", Draft::shown(found, name))),
        );
        if !own.is_empty() {
            second.push_str(&format!(" Set here: {}.", own.join(", ")));
        }
        if text("assignee").is_empty() && text("sprint").is_empty() {
            second.push_str(" Assignee and sprint stay empty.");
        }
        vec![first, second]
    }

    fn preview(found: &Value) -> Value {
        let given = &found["fields"];
        let body = found["body"].as_str().unwrap_or("");
        let mut shown = json!({"ok": true, "mode": found["mode"], "key": found["key"], "version": found["version"],
        "type": given["type"], "summary": given["summary"], "body": body, "criteria": Draft::criteria(body),
        "lines": Self::lines(found), "labels": given["labels"],
        "links": given["links"].as_array().into_iter().flatten()
            .map(|one| format!("{} {}", one["kind"].as_str().unwrap_or(""), one["key"].as_str().unwrap_or(""))).collect::<Vec<_>>(),
        "assignee": Draft::shown(found, "assignee"), "sprint": Draft::shown(found, "sprint"),
        "looksLike": given["looks-like"], "missing": found["plan"]["missing"].as_array().cloned().unwrap_or_default(),
        "parent": given["parent"], "like": given["like"], "copied": found["plan"]["copied"].as_array().cloned().unwrap_or_default()});
        shown["empty"] = json!(["assignee", "sprint"]
            .iter()
            .filter(|name| Draft::shown(found, name).is_empty())
            .map(|name| format!("{}{}", name[..1].to_uppercase(), &name[1..]))
            .collect::<Vec<_>>());
        if found["mode"] == "edit" {
            shown["before"] = found["before"].clone();
            shown["after"] = json!({"summary": given["summary"],
            "body": if body.is_empty() { found["before"]["body"].clone() } else { json!(body) }});
            shown["diff"] = BodyDiff::new(
                found["before"]["body"].as_str().unwrap_or(""),
                shown["after"]["body"].as_str().unwrap_or(""),
            )
            .value();
        }
        shown
    }

    /// `GET /api/newticket/draft?chat=`.
    pub fn read(&mut self, request: &Value) -> (u16, Value) {
        let Some(id) = self.chat_id(request) else {
            return Self::missing(NOT_THERE);
        };
        let loaded = Draft::new(self.conn, &id).load();
        let conn = &*self.conn;
        match loaded {
            Some(found) => {
                let mut shown = Self::preview(&found);
                shown["change"] = Chat::newest(conn, &id, "changed")
                    .map_or(Value::Null, |one| Self::change_of(&one));
                shown["ready"] = json!(Chat::newest(conn, &id, "draft").is_some());
                (200, shown)
            }
            None => Self::missing(NOT_THERE),
        }
    }

    /// A Changed line as `{n, at, text, undo, undone}`: the view's "Updated" note.
    fn change_of(one: &Value) -> Value {
        json!({"n": one["n"], "at": one["at"], "text": one["text"],
        "undo": one["fields"]["undo"], "undone": one["fields"]["undone"]})
    }

    /// `POST /api/newticket/title {"chat", "summary"}`: the title typed in the draft view, one Changed line.
    pub fn title(&mut self, request: &Value) -> (u16, Value) {
        let Some(id) = self.chat_id(request) else {
            return Self::missing(NOT_THERE);
        };
        let summary = request["summary"].as_str().unwrap_or("").trim();
        if summary.is_empty() {
            return (
                400,
                json!({"ok": false, "message": "A title cannot be empty."}),
            );
        }
        let changed = Draft::new(self.conn, &id)
            .update(|one| Draft::set_fields(one, &[("summary".into(), summary.into())]));
        match changed {
            Ok((found, parts)) => {
                Draft::new(self.conn, &id).changed_line(&found, &parts, self.now);
                (200, json!({"ok": true, "version": found["version"]}))
            }
            Err(_) => Self::missing(NOT_THERE),
        }
    }

    fn seen(request: &Value) -> Option<i64> {
        request["version"].as_i64()
    }

    /// `POST /api/newticket/create {"chat", "anyway", "version"}`.
    pub fn make(&mut self, request: &Value) -> (u16, Value) {
        match self.chat_id(request) {
            Some(id) => Press::new(self.state_dir, self.conn, &id, self.now)
                .create(request["anyway"] == true, Self::seen(request)),
            None => Self::missing(NOT_THERE),
        }
    }

    /// `POST /api/newticket/update {"chat", "version"}`.
    pub fn change(&mut self, request: &Value) -> (u16, Value) {
        match self.chat_id(request) {
            Some(id) => {
                Press::new(self.state_dir, self.conn, &id, self.now).update(Self::seen(request))
            }
            None => Self::missing(NOT_THERE),
        }
    }

    /// `POST /api/newticket/unlink {"chat", "key"}`: the link to a ticket comes off the draft.
    pub fn unlink(&mut self, request: &Value) -> (u16, Value) {
        let Some(id) = self.chat_id(request) else {
            return Self::missing(NOT_THERE);
        };
        let key = request["key"].as_str().unwrap_or("");
        if !Draft::is_key(key) {
            return Self::missing("That link is not there.");
        }
        let changed = Draft::new(self.conn, &id)
            .update(|one| Draft::set_fields(one, &[("unlink".into(), key.into())]));
        match changed {
            Ok((found, parts)) if !parts.is_empty() => {
                (200, json!({"ok": true, "version": found["version"]}))
            }
            _ => Self::missing("That link is not there."),
        }
    }

    /// Undo of a change to the draft: what it did, in words.
    pub fn undo(conn: &mut Connection, chat: &Chat, token: &str) -> Option<String> {
        Draft::new(conn, &chat.id).undo(token)
    }

    /// An ask with the words My tickets shows: say, from, again (when asked more than once), line (once a chat has it).
    fn words(ask: &Value) -> Value {
        let mut shown = ask.clone();
        let key = ask["key"].as_str().unwrap_or("");
        shown["say"] = json!("A ticket is needed");
        shown["from"] = json!(format!("From: {key}'s session and its notes."));
        if ask["count"].as_i64().unwrap_or(1) > 1 {
            shown["again"] = json!("asked again");
        }
        let new = ask["created"].as_str().unwrap_or("");
        let story = ask["story"].as_str().unwrap_or("");
        let line = match (ask["state"].as_str().unwrap_or(""), ask["told"] == true) {
            ("chat", _) => Some(format!(
                "New ticket chat started · drafting from {key}'s ask"
            )),
            ("created", true) => Some(format!("{new} created · {key}'s session told the key")),
            ("created", false) => Some(format!(
                "{new} created · {key}'s session is told when a session of {story} runs"
            )),
            _ => None,
        };
        if let Some(line) = line {
            shown["line"] = json!(line);
        }
        shown
    }

    /// `GET /api/newticket/needed`.
    pub fn needed(&self) -> (u16, Value) {
        let asks: Vec<Value> = prw_tickets::Asks::listed(self.conn)
            .iter()
            .map(Self::words)
            .collect();
        (200, json!({"asks": asks}))
    }

    /// `POST /api/newticket/needed/open {"id", "how"}`: the ask's New ticket chat (the one open already, for a second press),
    /// seeded as a subtask of the story, yours. "open" drafts at once, "chat" talks first.
    pub fn needed_open(&mut self, request: &Value) -> (u16, Value) {
        let (state_dir, conn, now) = (self.state_dir, &mut *self.conn, self.now);
        let how = request["how"]
            .as_str()
            .filter(|how| ["open", "chat"].contains(how));
        let ask = request["id"]
            .as_str()
            .and_then(|id| prw_tickets::Asks::get(conn, id))
            .map(|ask| prw_tickets::Asks::reads(conn, &ask));
        let (Some(how), Some(ask)) = (
            how,
            ask.filter(|ask| {
                prw_tickets::Asks::LIVE.contains(&ask["state"].as_str().unwrap_or(""))
            }),
        ) else {
            return Self::missing(NO_ASK);
        };
        let id = ask["id"].as_str().unwrap_or("");
        let args = json!({"needed": id});
        let Ok(record) = Chat::open_record(conn, NEW_TICKET, &args, now) else {
            return (
                500,
                json!({"ok": false, "message": "the chat was not kept"}),
            );
        };
        let story = ask["story"].as_str().unwrap_or("");
        let project = story
            .rsplit_once('-')
            .map_or("", |(project, _)| project)
            .to_string();
        let _ = Draft::new(conn, &record.id).update(|one| {
            if one["version"] == 0 {
                one["fields"]["type"] = json!("Sub-task");
                one["fields"]["parent"] = json!(story);
                one["fields"]["project"] = json!(project);
                one["fields"]["assignee"] = json!("me");
            }
        });
        let how_words = if how == "open" {
            "Draft it now, then show."
        } else {
            "Talk first: say what you understood and ask; draft only when your user says so."
        };
        let extra = format!(
        "{key}'s session says a ticket is needed.\nWhat: {what}\nWhy: {why}\nStory: {story}\nThe draft is already a subtask of {story}, assigned to your user; any of it changes on your user's word (`set`).\n{how_words}\n",
        key = ask["key"].as_str().unwrap_or(""),
        what = ask["what"].as_str().unwrap_or(""),
        why = ask["why"].as_str().unwrap_or(""),
    );
        prw_tickets::Asks::edit(conn, id, &[], |one| {
            one["state"] = json!("chat");
            one["chat"] = json!(record.id);
            one["how"] = json!(how);
        });
        let opened =
            Api::new(state_dir, conn, now).open(&json!({"spec": NEW_TICKET, "args": args}), &extra);
        (
            opened.0,
            json!({"ok": opened.0 == 200, "chat": {"id": record.id}}),
        )
    }

    /// `POST /api/newticket/needed/dismiss {"id"}`: Not needed.
    pub fn dismiss(&mut self, request: &Value) -> (u16, Value) {
        match request["id"]
            .as_str()
            .and_then(|id| prw_tickets::Asks::dismiss(self.conn, id))
        {
            Some(_) => (200, json!({"ok": true})),
            None => Self::missing(NO_ASK),
        }
    }
}
