use std::fmt::Write as _;

use prw_action::a2ui::{Fault, Message, Surface, UserAction};
use prw_core::log::OrLog;
use prw_sessions::lane::Lane;
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::{refused, Failure};
use serde_json::{json, Value};

use crate::check::Check;
use crate::kept::CLOSED_UNTOLD;
use crate::session::ChatSession;

const KIND: &str = "surface";

pub struct Press<'p> {
    pub n: i64,
    pub label: &'p str,
    pub name: &'p str,
    pub source: &'p str,
    pub key: &'p str,
    pub context: Value,
}

struct Kept {
    id: String,
    n: Option<i64>,
    messages: Vec<Value>,
    closes: bool,
}

pub struct Widget<'a> {
    conn: &'a mut Db,
    chat: &'a Chat,
    now: i64,
}

impl<'a> Widget<'a> {
    pub fn new(conn: &'a mut Db, chat: &'a Chat, now: i64) -> Self {
        Self { conn, chat, now }
    }

    pub fn catalog() -> Result<String, Failure> {
        Ok(format!("{}\n", Check::ours()?.catalog()))
    }

    fn surfaces(&self) -> Vec<Value> {
        Chat::messages(self.conn, &self.chat.id, 0)
            .into_iter()
            .filter(|one| one["kind"] == KIND)
            .collect()
    }

    fn open(&self, id: &str) -> Option<Kept> {
        self.surfaces()
            .into_iter()
            .rfind(|one| one["fields"]["surfaceId"] == id)
            .filter(|one| one["fields"]["closed"] != true)
            .map(|one| Kept {
                id: id.to_string(),
                n: one["n"].as_i64(),
                messages: one["fields"]["messages"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
                closes: false,
            })
    }

    fn fold(&self, kept: &mut Vec<Kept>, line: &str, message: &Message) -> Result<(), Fault> {
        let id = message.surface_id();
        let value: Value = serde_json::from_str(line).unwrap_or_default();
        let at = kept.iter().rposition(|one| one.id == id).or_else(|| {
            self.open(id).map(|open| {
                kept.push(open);
                kept.len() - 1
            })
        });
        let live = at.filter(|at| !kept[*at].closes);
        match (message, live) {
            (Message::CreateSurface(_), Some(_)) => Err(Fault::integrity(
                id,
                format!("The surface {id} is open in this chat already: delete it first, or give the widget another surfaceId."),
            )),
            (Message::CreateSurface(_), None) => {
                kept.push(Kept {
                    id: id.to_string(),
                    n: None,
                    messages: vec![value],
                    closes: false,
                });
                Ok(())
            }
            (_, None) => Err(Fault::integrity(
                id,
                format!("The surface {id} is not open in this chat: it was never created, or it is closed."),
            )),
            (Message::DeleteSurface(_), Some(at)) => {
                kept[at].closes = true;
                Ok(())
            }
            (_, Some(at)) => {
                kept[at].messages.push(value);
                Ok(())
            }
        }
    }

    pub fn keep(&mut self, lines: &[&str]) -> Result<String, Failure> {
        let check = Check::ours()?;
        let mut kept = Vec::new();
        for line in lines.iter().filter(|line| !line.trim().is_empty()) {
            let message = check.message(line)?;
            self.fold(&mut kept, line, &message)?;
        }
        let (conn, chat, now) = (&mut *self.conn, self.chat, self.now);
        let mut said = String::new();
        for one in kept {
            let n = match one.n {
                Some(n) => {
                    Chat::mark(conn, &chat.id, n, "messages", json!(one.messages));
                    Chat::mark(conn, &chat.id, n, "acted", json!([]));
                    n
                }
                None => Chat::add(
                    conn,
                    &chat.id,
                    "session",
                    KIND,
                    &format!("Widget {}", one.id),
                    &json!({"surfaceId": one.id, "messages": one.messages}),
                    now,
                )
                .map_err(refused)?,
            };
            if one.closes {
                Chat::mark(conn, &chat.id, n, "closed", json!(true));
            }
            let _ = writeln!(said, "kept surface {} #{n}", one.id);
        }
        Ok(said)
    }

    fn surface(&self, n: i64) -> Result<Value, Failure> {
        self.surfaces()
            .into_iter()
            .find(|one| one["n"] == n)
            .ok_or_else(|| refused(format!("#{n} is no widget of this chat.")))
    }

    pub fn close(&mut self, n: i64) -> Result<(), Failure> {
        let shown = self.surface(n)?;
        if shown["fields"]["closed"] != true {
            Chat::mark(self.conn, &self.chat.id, n, "closed", json!(true));
            Chat::mark(self.conn, &self.chat.id, n, CLOSED_UNTOLD, json!(true));
        }
        Ok(())
    }

    fn presses(key: &str, source: &str) -> bool {
        key.strip_prefix(source)
            .is_some_and(|scope| scope.is_empty() || scope.starts_with('@'))
    }

    pub fn act(
        lane: &impl Lane,
        session: &ChatSession,
        chat: &Chat,
        now: i64,
        press: Press,
    ) -> Result<Vec<Value>, Failure> {
        let (n, label, name, source) = (
            press.n,
            press.label.to_string(),
            press.name.to_string(),
            press.source.to_string(),
        );
        let (key, context, chat_id) = (press.key.to_string(), press.context, chat.clone());
        let claimed = lane
            .write(move |conn| {
                let press = Press {
                    n,
                    label: &label,
                    name: &name,
                    source: &source,
                    key: &key,
                    context,
                };
                Widget::new(conn, &chat_id, now).claim(press)
            })
            .map_err(refused)??;
        let Some((action, acted)) = claimed else {
            return Ok(Vec::new());
        };
        let id = chat.id.clone();
        session
            .act(lane, press.label, &action, now)
            .inspect_err(|_| {
                lane.write(move |conn| Chat::mark(conn, &id, n, "acted", json!(acted)))
                    .or_log("widget acted mark");
            })
            .map_err(refused)
    }

    fn claim(&mut self, press: Press) -> Result<Option<(UserAction, Vec<Value>)>, Failure> {
        let check = Check::ours()?;
        let shown = self.surface(press.n)?;
        let fields = &shown["fields"];
        let id = fields["surfaceId"].as_str().unwrap_or_default();
        if fields["closed"] == true {
            return Err(refused(format!("The widget {id} is closed.")));
        }
        let messages: Vec<Message> = fields["messages"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|one| Message::of(one.clone()).ok())
            .collect();
        if Surface::of(&messages).component(press.source).is_none() {
            return Err(refused(format!(
                "{} is no component of the widget {id}.",
                press.source
            )));
        }
        if !Self::presses(press.key, press.source) {
            return Err(refused(format!(
                "{} is no press of {}.",
                press.key, press.source
            )));
        }
        let acted: Vec<Value> = fields["acted"].as_array().cloned().unwrap_or_default();
        if acted.iter().any(|one| one == press.key) {
            return Ok(None);
        }
        let context = if press.context.is_object() {
            press.context
        } else {
            json!({})
        };
        let action = UserAction {
            name: press.name.to_string(),
            surface_id: id.to_string(),
            source_component_id: press.source.to_string(),
            timestamp: clock::stamp(self.now),
            context,
        };
        check.action(&action)?;
        let mut pressed = acted.clone();
        pressed.push(json!(press.key));
        Chat::mark(self.conn, &self.chat.id, press.n, "acted", json!(pressed));
        Ok(Some((action, acted)))
    }
}

#[cfg(test)]
#[path = "tests/widget.rs"]
mod tests;
