//! The draft of one New ticket chat, kept in pr-watch.db (`drafts`) so a restart or the phone shows the same draft:
//! {version, mode create|edit, key, fields, shown, body, before, plan, history}. `fields`: type, project, parent,
//! links [{kind, key}], summary, assignee, sprint, labels, priority, like (the ticket whose fields Create copies),
//! looks-like (a ticket that may be the same), customfield_*. `shown`: the words of a value Jira knows by an id.
//! `before`: an edit's ticket as it was read. `history`: the draft before each change, so Undo puts it back. Each call
//! that changes the draft counts one version.
use crate::Error;
use prw_core::chat::Chat;
use prw_core::store::{self, Connection};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

const WITH_WORDS: [&str; 3] = ["assignee", "sprint", "priority"];
const KEYED: [&str; 3] = ["parent", "like", "looks-like"];
/// Drafts kept for Undo.
const HISTORY: usize = 50;
/// Characters of a value in a Changed line.
const SHORT: usize = 70;

/// The draft of one chat, read and written through the connection.
pub struct Draft<'a> {
    conn: &'a mut Connection,
    chat: &'a str,
}

impl<'a> Draft<'a> {
    pub const FIELDS: [&'static str; 10] = [
        "type",
        "project",
        "parent",
        "summary",
        "assignee",
        "sprint",
        "labels",
        "priority",
        "like",
        "looks-like",
    ];

    pub fn new(conn: &'a mut Connection, chat: &'a str) -> Self {
        Self { conn, chat }
    }

    /// A ticket key such as SHOP-12.
    pub fn is_key(text: &str) -> bool {
        text.split_once('-').is_some_and(|(project, number)| {
            project
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
                && project.len() >= 2
                && project
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                && !number.is_empty()
                && number.chars().all(|c| c.is_ascii_digit())
        })
    }

    /// A link's words and key: "is blocked by SHOP-12".
    fn link_parts(value: &str) -> Option<(&str, &str)> {
        let (kind, key) = value.rsplit_once(' ')?;
        let letters = |c: char| c.is_ascii_lowercase() || c == ' ';
        (Self::is_key(key)
            && kind.chars().all(letters)
            && kind.starts_with(|c: char| c.is_ascii_lowercase())
            && kind.ends_with(|c: char| c.is_ascii_lowercase()))
        .then_some((kind, key))
    }

    fn fresh() -> Value {
        json!({"version": 0, "mode": "create", "key": "", "body": "", "before": null, "plan": null, "history": [], "shown": {},
        "fields": {"type": "Task", "assignee": "", "sprint": "", "project": "", "parent": "", "summary": "",
            "labels": [], "priority": "", "like": "", "looks-like": "", "links": []}})
    }

    pub fn load(&self) -> Option<Value> {
        let data: String = self
            .conn
            .query_row(
                "SELECT data FROM drafts WHERE chat = ?1",
                [self.chat],
                |row| row.get(0),
            )
            .optional()
            .ok()??;
        serde_json::from_str(&data).ok()
    }

    pub fn remove(&mut self) {
        if let Ok(tx) = store::Store::write(self.conn) {
            let _ = tx.execute("DELETE FROM drafts WHERE chat = ?1", [self.chat]);
            let _ = tx.commit();
        }
    }

    /// `change(draft)` run on the chat's draft (a new one when there is none) in one write, then kept: the draft and what
    /// `change` returned.
    pub fn update<T>(&mut self, change: impl FnOnce(&mut Value) -> T) -> Result<(Value, T), Error> {
        let chat = self.chat;
        let tx = store::Store::write(self.conn)?;
        let kept: Option<String> = tx
            .query_row("SELECT data FROM drafts WHERE chat = ?1", [chat], |row| {
                row.get(0)
            })
            .optional()?;
        let mut draft = kept
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_else(Self::fresh);
        let answer = change(&mut draft);
        tx.execute(
        "INSERT INTO drafts (chat, data) VALUES (?1, ?2) ON CONFLICT(chat) DO UPDATE SET data = ?2",
        params![chat, draft.to_string()],
    )?;
        tx.commit()?;
        Ok((draft, answer))
    }

    /// A field in words: what `shown` holds, else its value (a list as its items).
    pub fn shown(draft: &Value, name: &str) -> String {
        let words = draft["shown"][name]
            .as_str()
            .filter(|text| !text.is_empty());
        if let Some(words) = words {
            return words.to_string();
        }
        match &draft["fields"][name] {
            Value::Array(list) => list
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            Value::String(text) => text.clone(),
            _ => String::new(),
        }
    }

    pub fn short(text: &str) -> String {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.chars().count() <= SHORT {
            text
        } else {
            format!("{}…", text.chars().take(SHORT - 1).collect::<String>())
        }
    }

    /// (name, value) of "name=value". Why in words for a pair no field takes.
    pub fn parse(pair: &str) -> Result<(String, String), Error> {
        let Some((name, value)) = pair.split_once('=') else {
            return Err(Error::NotNameValue(pair.to_string()));
        };
        let (name, value) = (name.trim(), value.trim());
        let custom = name
            .strip_prefix("customfield_")
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if name == "link" {
            if Self::link_parts(value).is_none() {
                return Err(Error::LinkTakes);
            }
        } else if name == "unlink" {
            if !Self::is_key(value) {
                return Err(Error::UnlinkTakesKey);
            }
        } else if !Self::FIELDS.contains(&name) && !custom {
            return Err(Error::NotAField {
                name: name.to_string(),
                fields: Self::FIELDS.join(", "),
            });
        } else if KEYED.contains(&name) && !value.is_empty() && !Self::is_key(value) {
            return Err(Error::TakesKey(name.to_string()));
        } else if name == "project"
            && !value.is_empty()
            && !(value.starts_with(|c: char| c.is_ascii_uppercase())
                && value
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        {
            return Err(Error::ProjectTakesKey);
        }
        Ok((name.to_string(), value.to_string()))
    }

    fn snapshot(draft: &Value) -> Value {
        json!({"version": draft["version"], "fields": draft["fields"], "shown": draft["shown"], "body": draft["body"]})
    }

    /// `what(draft)`'s changes as the words of a Changed line; the version moves, and the draft before is kept for Undo,
    /// only when something changed.
    fn changed(draft: &mut Value, what: impl FnOnce(&mut Value) -> Vec<String>) -> Vec<String> {
        let before = Self::snapshot(draft);
        let parts = what(draft);
        if !parts.is_empty() {
            let mut history = draft["history"].as_array().cloned().unwrap_or_default();
            history.push(before);
            let from = history.len().saturating_sub(HISTORY);
            draft["history"] = Value::Array(history[from..].to_vec());
            draft["version"] = json!(draft["version"].as_i64().unwrap_or(0) + 1);
        }
        parts
    }

    /// `<id> (<words>)`: the id and the words.
    fn worded(value: &str) -> Option<(&str, &str)> {
        let (id, rest) = value.split_once(' ')?;
        let words = rest.strip_prefix('(')?.strip_suffix(')')?;
        (!id.is_empty() && !words.is_empty()).then_some((id, words))
    }

    /// Each (name, value) put in the draft: the words of what changed, none when nothing did.
    pub fn set_fields(draft: &mut Value, pairs: &[(String, String)]) -> Vec<String> {
        Self::changed(draft, |found| {
            let mut parts = Vec::new();
            for (name, value) in pairs {
                if name == "link" {
                    if let Some((kind, key)) = Self::link_parts(value) {
                        let one = json!({"kind": kind, "key": key});
                        if !found["fields"]["links"]
                            .as_array()
                            .is_some_and(|all| all.contains(&one))
                        {
                            if let Some(all) = found["fields"]["links"].as_array_mut() {
                                all.push(one);
                            }
                            parts.push(format!("link → {kind} {key}"));
                        }
                    }
                    continue;
                }
                if name == "unlink" {
                    let all = found["fields"]["links"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    let (gone, kept): (Vec<Value>, Vec<Value>) = all
                        .into_iter()
                        .partition(|one| one["key"] == value.as_str());
                    found["fields"]["links"] = Value::Array(kept);
                    parts.extend(gone.iter().map(|one| {
                        format!("unlinked {} {value}", one["kind"].as_str().unwrap_or(""))
                    }));
                    continue;
                }
                let old = Self::shown(found, name);
                let old_kept = found["fields"][name].clone();
                let words = (WITH_WORDS.contains(&name.as_str())
                    || name.starts_with("customfield_"))
                .then(|| Self::worded(value))
                .flatten();
                found["fields"][name] = if name == "labels" {
                    json!(value
                        .split(',')
                        .map(str::trim)
                        .filter(|one| !one.is_empty())
                        .collect::<Vec<_>>())
                } else {
                    json!(words.map_or(value.as_str(), |(id, _)| id))
                };
                if let Some(map) = found["shown"].as_object_mut() {
                    map.remove(name);
                }
                if let Some((_, words)) = words {
                    found["shown"][name] = json!(words);
                }
                let new = Self::shown(found, name);
                if new != old {
                    parts.push(if old.is_empty() {
                        format!("{name} → {}", Self::short(&new))
                    } else {
                        format!("{name} {} → {}", Self::short(&old), Self::short(&new))
                    });
                } else if found["fields"][name] != old_kept {
                    parts.push(format!("{name} {}, id → {value}", Self::short(&new)));
                }
            }
            parts
        })
    }

    /// The whole draft in lines, for the session's `show`: each field with the id it keeps, the links and the body.
    pub fn lines(draft: &Value) -> String {
        let mode = if draft["mode"] == "edit" {
            format!("edit {}", draft["key"].as_str().unwrap_or(""))
        } else {
            "create".to_string()
        };
        let mut out = format!("Draft {} · {mode}\n", draft["version"]);
        let custom = draft["fields"]
            .as_object()
            .into_iter()
            .flat_map(|all| all.keys())
            .filter(|name| name.starts_with("customfield_"))
            .map(String::as_str);
        for name in Self::FIELDS.into_iter().chain(custom) {
            let words = Self::shown(draft, name);
            let kept = match &draft["fields"][name] {
                Value::String(text) => text.clone(),
                _ => words.clone(),
            };
            out += &match (words.is_empty(), words == kept) {
                (true, _) => format!("{name}: (none)\n"),
                (false, true) => format!("{name}: {words}\n"),
                (false, false) => format!("{name}: {words} ({kept})\n"),
            };
        }
        let links: Vec<String> = draft["fields"]["links"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| {
                format!(
                    "{} {}",
                    one["kind"].as_str().unwrap_or(""),
                    one["key"].as_str().unwrap_or("")
                )
            })
            .collect();
        out += &format!(
            "links: {}\n",
            if links.is_empty() {
                "(none)".into()
            } else {
                links.join(", ")
            }
        );
        let body = draft["body"].as_str().unwrap_or("");
        out + &format!(
            "body: {} lines, {} criteria\n",
            body.lines().count(),
            Self::criteria(body)
        )
    }

    /// How many numbered criteria the body has: its numbered items under the heading that names criteria.
    pub fn criteria(body: &str) -> usize {
        let mut inside = false;
        let mut count = 0;
        for line in body.split('\n') {
            if line.starts_with('#') {
                inside = line.to_lowercase().contains("criteria");
            } else if inside {
                let digits = line.chars().take_while(char::is_ascii_digit).count();
                if digits > 0 && line[digits..].starts_with(". ") {
                    count += 1;
                }
            }
        }
        count
    }

    /// The body (markdown) from `text`: a first line "# <title>" is not part of it, it is the summary while the draft has
    /// none. The words of what changed, none when nothing did.
    pub fn set_body(draft: &mut Value, text: &str) -> Vec<String> {
        Self::changed(draft, |found| {
            let mut parts = Vec::new();
            let (title, rest) = match text
                .strip_prefix("# ")
                .and_then(|rest| rest.split_once('\n'))
            {
                Some((title, rest)) => (Some(title.trim()), rest),
                None => (None, text),
            };
            let body = rest.trim_matches('\n');
            if let Some(title) = title.filter(|_| found["fields"]["summary"] == "") {
                let name = title
                    .split_once(" · ")
                    .filter(|(key, _)| Self::is_key(key))
                    .map_or(title, |(_, name)| name);
                found["fields"]["summary"] = json!(name);
                parts.push(format!("summary → {}", Self::short(name)));
            }
            if body != found["body"].as_str().unwrap_or("") {
                found["body"] = json!(body);
                let count = Self::criteria(body);
                let criteria = if count > 0 {
                    format!(", {count} criteria")
                } else {
                    String::new()
                };
                parts.push(format!("body → {} lines{criteria}", body.lines().count()));
            }
            parts
        })
    }

    /// The draft put back as it was at version `token` (the one the Changed line came from): what it did, in words; none
    /// when the draft or that version is not there.
    pub fn undo(&mut self, token: &str) -> Option<String> {
        self.load()?;
        self.update(|found| {
            let old = found["history"]
                .as_array()?
                .iter()
                .find(|one| one["version"] == token.parse::<i64>().unwrap_or(-1))?
                .clone();
            found["fields"] = old["fields"].clone();
            found["shown"] = old["shown"].clone();
            found["body"] = old["body"].clone();
            found["version"] = json!(found["version"].as_i64().unwrap_or(0) + 1);
            Some(format!(
                "the draft is back as it was in version {}",
                old["version"]
            ))
        })
        .ok()?
        .1
    }

    /// One Changed line for what `parts` say on the kept draft `found`, its Undo the version before; none: "nothing
    /// changed".
    pub fn changed_line(&mut self, found: &Value, parts: &[String], now: i64) -> String {
        let before = found["version"].as_i64().unwrap_or(1) - 1;
        if parts.is_empty() {
            return "nothing changed\n".into();
        }
        let text = format!("Changed: {}", parts.join(" · "));
        let n = Chat::add(
            self.conn,
            self.chat,
            "session",
            "changed",
            &text,
            &json!({"undo": before.to_string()}),
            now,
        )
        .unwrap_or(0);
        format!("kept changed #{n}\n")
    }
}
