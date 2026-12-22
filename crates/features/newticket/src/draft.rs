use crate::update::UpdateSends;
use crate::Error;
use prw_core::log::OrLog;
use prw_store::chat::Chat;
use prw_store::store::{params, AsRx, Db, Tx};
use prw_tickets::{DraftUnread, LostPress, MadeInChat};
use prw_types::clock::LOCK_STUCK;
use prw_types::computer::Computer;
use prw_types::TicketKey;
use serde_json::{json, Value};
use std::fmt::Write as _;

const WITH_WORDS: [&str; 3] = ["assignee", "sprint", "priority"];
const KEYED: [&str; 3] = ["parent", "like", "looks-like"];
const HISTORY: usize = 50;
const SHORT: usize = 70;

pub struct Draft<'a> {
    conn: &'a mut Db,
    chat: &'a str,
}

pub enum Removed {
    NotThere,
    Whole,
    Damaged(DraftUnread),
}

impl<'a> Draft<'a> {
    pub const FIELDS: [&'static str; 11] = [
        "type",
        "project",
        "parent",
        "answers",
        "summary",
        "assignee",
        "sprint",
        "labels",
        "priority",
        "like",
        "looks-like",
    ];

    pub fn new(conn: &'a mut Db, chat: &'a str) -> Self {
        Self { conn, chat }
    }

    fn link_parts(value: &str) -> Option<(&str, &str)> {
        let (kind, key) = value.rsplit_once(' ')?;
        let letters = |c: char| c.is_ascii_lowercase() || c == ' ';
        (key.parse::<TicketKey>().is_ok()
            && kind.chars().all(letters)
            && kind.starts_with(|c: char| c.is_ascii_lowercase())
            && kind.ends_with(|c: char| c.is_ascii_lowercase()))
        .then_some((kind, key))
    }

    fn fresh() -> Value {
        json!({"version": 0, "mode": "create", "key": "", "body": "", "before": null, "plan": null, "history": [], "shown": {},
        "fields": {"type": "Task", "assignee": "", "sprint": "", "project": "", "parent": "", "answers": "", "summary": "",
            "labels": [], "priority": "", "like": "", "looks-like": "", "links": []}})
    }

    pub fn is_edit(draft: &Value) -> bool {
        draft["mode"] == "edit"
    }

    fn is_written(one: &Value) -> bool {
        one["kind"] == "status"
            && one["fields"]["link"]
                .as_str()
                .is_some_and(|link| !link.is_empty())
    }

    pub fn written(messages: &[Value]) -> Option<&Value> {
        messages.iter().rfind(|one| Self::is_written(one))
    }

    pub fn since_written(messages: &[Value]) -> &[Value] {
        let written = messages.iter().rposition(Self::is_written);
        &messages[written.map_or(0, |at| at + 1)..]
    }

    pub fn find(conn: &impl AsRx, chat: &str) -> Result<Option<Value>, Error> {
        let data: Option<String> =
            conn.as_rx()
                .query_opt("SELECT data FROM drafts WHERE chat = ?1", [chat], |row| {
                    row.get(0)
                })?;
        data.map(|data| serde_json::from_str(&data).map_err(DraftUnread::NotJson))
            .transpose()
            .map_err(Error::from)
    }

    pub fn load(&self) -> Option<Value> {
        Self::find(self.conn, self.chat).ok().flatten()
    }

    pub fn remove(&mut self) -> Result<Removed, Error> {
        let chat = self.chat;
        self.conn.write(|tx| {
            let damage = match Self::lost_presses(tx, chat) {
                Ok(presses) => {
                    MadeInChat::keep_lost_presses(tx, &presses)?;
                    None
                }
                Err(Error::DraftUnread(why)) => Some(why),
                Err(why) => return Err(why),
            };
            let gone = tx.exec("DELETE FROM drafts WHERE chat = ?1", [chat])? > 0;
            Ok(match damage {
                Some(why) => Removed::Damaged(why),
                None if gone => Removed::Whole,
                None => Removed::NotThere,
            })
        })
    }

    fn lost_presses(tx: &Tx<'_>, chat: &str) -> Result<Vec<LostPress>, Error> {
        match Self::find(tx, chat)? {
            Some(draft) if draft["created"].is_null() => Ok(LostPress::of_draft(&draft)?),
            _ => Ok(Vec::new()),
        }
    }

    pub fn being_sent(draft: &Value, now: i64) -> bool {
        let press = &draft["pressing"];
        let owner = press["pid"]
            .as_u64()
            .and_then(|pid| u32::try_from(pid).ok());
        let fresh = press["at"]
            .as_i64()
            .is_some_and(|at| now.saturating_sub(at) < LOCK_STUCK);
        fresh && owner.is_some_and(Computer::alive)
    }

    pub fn discard(&mut self, now: i64) -> Result<bool, Error> {
        let said = match self.remove()? {
            Removed::NotThere => return Ok(false),
            Removed::Whole => "Changed: draft discarded".to_string(),
            Removed::Damaged(why) => format!(
                "Changed: damaged draft discarded ({why}). If its Create got no answer, Plan by itself may start the ticket Jira made."
            ),
        };
        Chat::add(
            self.conn,
            self.chat,
            "session",
            "changed",
            &said,
            &json!({}),
            now,
        )
        .or_log("discard draft message");
        Ok(true)
    }

    pub fn update<T>(&mut self, change: impl FnOnce(&mut Value) -> T) -> Result<(Value, T), Error> {
        self.conn.write(|tx| Self::update_in(tx, self.chat, change))
    }

    pub fn set(&mut self, pairs: &[(String, String)]) -> Result<(Value, Vec<String>), Error> {
        let (draft, parts) = self.update(|one| Self::set_fields(one, pairs))?;
        Ok((draft, parts?))
    }

    pub fn ticket_made(&mut self, key: &TicketKey, created: Value) -> Result<(), Error> {
        self.conn.write(|tx| {
            MadeInChat::keep(tx, key)?;
            Self::update_in(tx, self.chat, |one| one["created"] = created)?;
            Ok(())
        })
    }

    fn update_in<T>(
        tx: &Tx<'_>,
        chat: &str,
        change: impl FnOnce(&mut Value) -> T,
    ) -> Result<(Value, T), Error> {
        let kept: Option<String> =
            tx.query_opt("SELECT data FROM drafts WHERE chat = ?1", [chat], |row| {
                row.get(0)
            })?;
        let mut draft = kept
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_else(Self::fresh);
        let answer = change(&mut draft);
        tx.exec(
            "INSERT INTO drafts (chat, data) VALUES (?1, ?2) ON CONFLICT(chat) DO UPDATE SET data = ?2",
            params![chat, draft.to_string()],
        )?;
        Ok((draft, answer))
    }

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
            if value.parse::<TicketKey>().is_err() {
                return Err(Error::UnlinkTakesKey);
            }
        } else if !Self::FIELDS.contains(&name) && !custom {
            return Err(Error::NotAField {
                name: name.to_string(),
                fields: Self::FIELDS.join(", "),
            });
        } else if KEYED.contains(&name) && !value.is_empty() && value.parse::<TicketKey>().is_err()
        {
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

    fn worded(value: &str) -> Option<(&str, &str)> {
        let (id, rest) = value.split_once(' ')?;
        let words = rest.strip_prefix('(')?.strip_suffix(')')?;
        (!id.is_empty() && !words.is_empty()).then_some((id, words))
    }

    pub fn set_fields(draft: &mut Value, pairs: &[(String, String)]) -> Result<Vec<String>, Error> {
        UpdateSends::takes(draft, pairs)?;
        Ok(Self::changed(draft, |found| {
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
        }))
    }

    pub fn drop_unsent(draft: &mut Value) -> Vec<String> {
        let mut dropped: Vec<String> = Self::links(draft)
            .iter()
            .map(|link| format!("link {link}"))
            .collect();
        let mut fresh = Self::fresh()["fields"].take();
        draft["fields"]["links"] = fresh["links"].take();
        let custom = Self::custom(draft);
        let names = Self::FIELDS
            .into_iter()
            .chain(custom.iter().map(String::as_str));
        for name in names.filter(|name| !UpdateSends::has(name)) {
            let words = Self::shown(draft, name);
            if !words.is_empty() && draft["fields"][name] != fresh[name] {
                dropped.push(format!("{name} {}", Self::short(&words)));
            }
            draft["fields"][name] = fresh[name].take();
            if let Some(shown) = draft["shown"].as_object_mut() {
                shown.remove(name);
            }
        }
        if let Some(fields) = draft["fields"].as_object_mut() {
            fields.retain(|name, _| !custom.contains(name));
        }
        dropped
    }

    fn custom(draft: &Value) -> Vec<String> {
        draft["fields"]
            .as_object()
            .into_iter()
            .flat_map(|all| all.keys())
            .filter(|name| name.starts_with("customfield_"))
            .cloned()
            .collect()
    }

    pub fn links(draft: &Value) -> Vec<String> {
        draft["fields"]["links"]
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
            .collect()
    }

    pub fn lines(draft: &Value) -> String {
        let mode = if Self::is_edit(draft) {
            format!("edit {}", draft["key"].as_str().unwrap_or(""))
        } else {
            "create".to_string()
        };
        let mut out = format!("Draft {} · {mode}\n", draft["version"]);
        let custom = Self::custom(draft);
        for name in Self::FIELDS
            .into_iter()
            .chain(custom.iter().map(String::as_str))
        {
            let words = Self::shown(draft, name);
            let kept = match &draft["fields"][name] {
                Value::String(text) => text.clone(),
                _ => words.clone(),
            };
            let _ = match (words.is_empty(), words == kept) {
                (true, _) => writeln!(out, "{name}: (none)"),
                (false, true) => writeln!(out, "{name}: {words}"),
                (false, false) => writeln!(out, "{name}: {words} ({kept})"),
            };
        }
        let links = Self::links(draft);
        let _ = writeln!(
            out,
            "links: {}",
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
                    .filter(|(key, _)| key.parse::<TicketKey>().is_ok())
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
            let dropped = if Self::is_edit(found) {
                Self::drop_unsent(found)
            } else {
                Vec::new()
            };
            let back = format!("the draft is back as it was in version {}", old["version"]);
            Some(match UpdateSends::left_out(&dropped) {
                Some(left_out) => format!("{back}, {left_out}"),
                None => back,
            })
        })
        .ok()?
        .1
    }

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
