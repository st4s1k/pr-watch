use prw_chat::api::Api;
use prw_chat::apityped::TypedApi;
use prw_chat::session::ChatSession;
use prw_core::cli::provider::Provider;
use prw_core::log::OrLog;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::ticketboard::TicketBoard;
use prw_sessions::lane::{Direct, Lane};
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::bodydiff::BodyDiff;
use crate::create::Press;
use crate::draft::Draft;

const NOT_THERE: &str = "That draft is not there.";
const NO_ASK: &str = "That ask is not there any more.";

pub struct NewTicketApi<'a, L: Lane = Direct<'a>> {
    state_dir: &'a StateDir,
    sessions: &'a dyn Sessions,
    programs: &'a dyn Programs,
    claude: &'a dyn Provider,
    notifier: &'a dyn Notifier,
    lane: L,
    now: i64,
}

impl<'a> NewTicketApi<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        conn: &'a mut Db,
        now: i64,
    ) -> Self {
        Self::over(
            Direct::on(conn),
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            now,
        )
    }

    pub fn title(conn: &mut Db, request: &Value, now: i64) -> (u16, Value) {
        let Some(id) = Self::chat_in(conn, request) else {
            return Self::missing(NOT_THERE);
        };
        let summary = request["summary"].as_str().unwrap_or("").trim();
        if summary.is_empty() {
            return (
                400,
                json!({"ok": false, "message": "A title cannot be empty."}),
            );
        }
        let changed = Draft::new(conn, &id)
            .update(|one| Draft::set_fields(one, &[("summary".into(), summary.into())]));
        match changed {
            Ok((found, parts)) => {
                Draft::new(conn, &id).changed_line(&found, &parts, now);
                (200, json!({"ok": true, "version": found["version"]}))
            }
            Err(_) => Self::missing(NOT_THERE),
        }
    }

    pub fn unlink(conn: &mut Db, request: &Value) -> (u16, Value) {
        let Some(id) = Self::chat_in(conn, request) else {
            return Self::missing(NOT_THERE);
        };
        let key = request["key"].as_str().unwrap_or("");
        if key.parse::<TicketKey>().is_err() {
            return Self::missing("That link is not there.");
        }
        let changed = Draft::new(conn, &id)
            .update(|one| Draft::set_fields(one, &[("unlink".into(), key.into())]));
        match changed {
            Ok((found, parts)) if !parts.is_empty() => {
                (200, json!({"ok": true, "version": found["version"]}))
            }
            _ => Self::missing("That link is not there."),
        }
    }

    pub fn undo(conn: &mut Db, chat: &Chat, token: &str) -> Option<String> {
        Draft::new(conn, &chat.id).undo(token)
    }

    pub fn discard(conn: &mut Db, request: &Value, now: i64) -> (u16, Value) {
        let Some(id) = Self::chat_in(conn, request) else {
            return Self::missing(NOT_THERE);
        };
        match Draft::new(conn, &id).discard(now) {
            Ok(true) => (200, json!({"ok": true})),
            Ok(false) => Self::missing(NOT_THERE),
            Err(why) => Self::broke(&why),
        }
    }

    pub fn dismiss(conn: &mut Db, request: &Value) -> (u16, Value) {
        match request["id"]
            .as_str()
            .and_then(|id| prw_tickets::Asks::dismiss(conn, id))
        {
            Some(_) => (200, json!({"ok": true})),
            None => Self::missing(NO_ASK),
        }
    }
}

impl<'a, L: Lane> NewTicketApi<'a, L> {
    pub fn over(
        lane: L,
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        claude: &'a dyn Provider,
        notifier: &'a dyn Notifier,
        now: i64,
    ) -> Self {
        Self {
            state_dir,
            sessions,
            programs,
            claude,
            notifier,
            lane,
            now,
        }
    }

    fn missing(message: &str) -> (u16, Value) {
        (404, json!({"ok": false, "message": message}))
    }

    fn broke(why: &impl std::fmt::Display) -> (u16, Value) {
        (500, json!({"ok": false, "message": why.to_string()}))
    }

    fn chat_in(conn: &Db, request: &Value) -> Option<String> {
        let id = request["chat"].as_str()?;
        Chat::get(conn, id)?;
        Some(id.to_string())
    }

    fn chat_id(&self, request: &Value) -> Option<String> {
        self.lane
            .read(|conn| Self::chat_in(conn, request))
            .ok()
            .flatten()
    }

    fn lines(found: &Value) -> Vec<String> {
        let (given, plan) = (&found["fields"], &found["plan"]);
        let text = |name: &str| given[name].as_str().unwrap_or("");
        if found["mode"] == "edit" {
            let second = if text("sprint").is_empty() {
                "Its summary and description change; nothing else does.".into()
            } else {
                format!(
                    "Its summary, description and sprint ({}) change; nothing else does.",
                    Draft::shown(found, "sprint")
                )
            };
            return vec![
                format!("Changing {}", found["key"].as_str().unwrap_or("")),
                second,
            ];
        }
        let mut first = text("type").to_string();
        if !text("project").is_empty() {
            let _ = write!(first, " in {}", text("project"));
        }
        if !text("parent").is_empty() {
            let _ = write!(first, ", under {}", text("parent"));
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
            let _ = write!(second, " Set here: {}.", own.join(", "));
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
        "type": given["type"], "project": given["project"], "summary": given["summary"], "body": body, "criteria": Draft::criteria(body),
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

    pub fn read(&mut self, request: &Value) -> (u16, Value) {
        self.lane
            .read(|conn| Self::read_in(conn, request))
            .unwrap_or_else(|why| Self::broke(&why))
    }

    fn read_in(conn: &Db, request: &Value) -> (u16, Value) {
        let Some(id) = Self::chat_in(conn, request) else {
            return Self::missing(NOT_THERE);
        };
        match Draft::find(conn, &id).ok().flatten() {
            Some(found) => {
                let mut shown = Self::preview(&found);
                let answers = found["fields"]["answers"].as_str().unwrap_or("");
                shown["answers"] = if answers.is_empty() {
                    json!("")
                } else {
                    let what = prw_tickets::Asks::get(conn, answers)
                        .and_then(|ask| ask["what"].as_str().map(String::from))
                        .filter(|what| !what.is_empty())
                        .unwrap_or_else(|| answers.to_string());
                    json!(what)
                };
                shown["change"] = Chat::newest(conn, &id, "changed")
                    .map_or(Value::Null, |one| Self::change_of(&one));
                let messages = Chat::messages(conn, &id, 0);
                let row = Draft::since_written(&messages)
                    .iter()
                    .rfind(|one| one["kind"] == "draft");
                let unshown = row.is_some_and(|row| {
                    found["version"].as_i64() > row["fields"]["version"].as_i64()
                });
                let busy = unshown
                    && Chat::get(conn, &id)
                        .and_then(|chat| ChatSession::live(conn, &chat))
                        .is_some_and(|record| record.state == "working");
                let titled = !found["fields"]["summary"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .is_empty();
                shown["ready"] = json!(!busy && titled && row.is_some());
                (200, shown)
            }
            None => Self::gone(&Chat::messages(conn, &id, 0)),
        }
    }

    fn gone(messages: &[Value]) -> (u16, Value) {
        let (status, mut answer) = Self::missing(NOT_THERE);
        if let Some(fields) = Draft::written(messages)
            .map(|one| &one["fields"])
            .filter(|fields| fields["said"].is_string())
        {
            answer["written"] = json!({"message": fields["said"], "link": fields["link"]});
        }
        (status, answer)
    }

    fn change_of(one: &Value) -> Value {
        json!({"n": one["n"], "at": one["at"], "text": one["text"],
        "undo": one["fields"]["undo"], "undone": one["fields"]["undone"]})
    }

    fn seen(request: &Value) -> Option<i64> {
        request["version"].as_i64()
    }

    fn press<'p>(&'p self, id: &'p str, board: &'p dyn TicketBoard) -> Press<'p, L> {
        Press {
            state_dir: self.state_dir,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
            lane: &self.lane,
            chat: id,
            now: self.now,
            board,
        }
    }

    pub fn make(&mut self, request: &Value, board: &dyn TicketBoard) -> (u16, Value) {
        match self.chat_id(request) {
            Some(id) => self
                .press(&id, board)
                .create(request["anyway"] == true, Self::seen(request)),
            None => Self::missing(NOT_THERE),
        }
    }

    pub fn change(&mut self, request: &Value, board: &dyn TicketBoard) -> (u16, Value) {
        match self.chat_id(request) {
            Some(id) => self.press(&id, board).update(Self::seen(request)),
            None => Self::missing(NOT_THERE),
        }
    }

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

    pub fn needed(&self) -> (u16, Value) {
        let asks = self
            .lane
            .read(prw_tickets::Asks::listed)
            .unwrap_or_default();
        let asks: Vec<Value> = asks.iter().map(Self::words).collect();
        (200, json!({"asks": asks}))
    }

    fn drafted(conn: &mut Db, request: &Value, now: i64) -> Result<Needed, (u16, Value)> {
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
            return Err(Self::missing(NO_ASK));
        };
        let id = ask["id"].as_str().unwrap_or("");
        let args = json!({"needed": id});
        let Ok(record) = Chat::open_record(conn, &args, now) else {
            return Err((
                500,
                json!({"ok": false, "message": "the chat was not kept"}),
            ));
        };
        let story = ask["story"].as_str().unwrap_or("");
        let project = story
            .rsplit_once('-')
            .map_or("", |(project, _)| project)
            .to_string();
        Draft::new(conn, &record.id)
            .update(|one| {
                if one["version"] == 0 {
                    one["fields"]["type"] = json!("Sub-task");
                    one["fields"]["parent"] = json!(story);
                    one["fields"]["answers"] = json!(id);
                    one["fields"]["project"] = json!(project);
                    one["fields"]["assignee"] = json!("me");
                }
            })
            .or_log("new ticket draft");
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
        Ok(Needed {
            chat: record.id,
            args,
            extra,
        })
    }

    pub fn needed_open(&mut self, request: &Value) -> (u16, Value) {
        let (body, now) = (request.clone(), self.now);
        let drafted = match self.lane.write(move |conn| Self::drafted(conn, &body, now)) {
            Ok(Ok(drafted)) => drafted,
            Ok(Err(refused)) => return refused,
            Err(why) => return (500, json!({"ok": false, "message": why.to_string()})),
        };
        let mut api = Api::over(
            &self.lane,
            self.state_dir,
            self.sessions,
            self.programs,
            self.claude,
            self.notifier,
            now,
        );
        let status = match TypedApi(&mut api).open_typed(&drafted.args, &drafted.extra) {
            Ok(_) => 200,
            Err(refusal) => refusal.kind.code(),
        };
        (
            status,
            json!({"ok": status == 200, "chat": {"id": drafted.chat}}),
        )
    }
}

struct Needed {
    chat: String,
    args: Value,
    extra: String,
}

#[cfg(test)]
#[path = "tests/api.rs"]
mod tests;
