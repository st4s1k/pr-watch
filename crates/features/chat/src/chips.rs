use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use prw_action::a2ui::{Dynamic, Message, Surface};
use prw_core::cli::modelflags::ModelFlags;
use prw_core::cli::models::Models;
use prw_core::cli::pick::Pick;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::notifier::Notifier;
use prw_core::session::Kind;
use prw_core::turn::Turn;
use prw_sessions::handover::Handover;
use prw_store::chat::Chat;
use prw_store::keep::Keep;
use prw_store::store::{self, Db};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::check::Check;
use crate::context::Context;
use crate::origin::Origin;
use crate::widget::Widget;

pub const SURFACE_ID: &str = "chips";
const ASKED: &str = "chat-chips-asked";
const LIMIT: Duration = Duration::from_secs(60);
const MIN_CHIPS: usize = 3;
const MAX_CHIPS: usize = 5;

const ASK_CHIPS: &str = "\nThe user has said nothing yet. Answer with 3 to 5 short questions the user would ask next here, as one A2UI widget and nothing else.\n\
Send one `createSurface` line with `surfaceId` \"chips\" (and optional `updateComponents`).\n\
The root component (id \"root\") must be a `Row` whose `children` are 3 to 5 `Button`s.\n\
Each `Button` has a short `Text` child as its label, and an `action` whose `event.name` is \"say\" and whose `event.context` is `{\"text\": \"<the full question>\"}`.\n\
Make each button's short `Text` label differ from its full question in `context.text`.\n\n";

pub struct PreparedChips {
    cli: Cli,
    prompt: String,
    folder: PathBuf,
    flags: ModelFlags,
}

impl PreparedChips {
    pub fn ask(&self, provider: &dyn Provider) -> Option<Vec<String>> {
        let reply = provider
            .turn(&Turn {
                cli: self.cli,
                name: "PR Watch \u{b7} chat chips",
                prompt: &self.prompt,
                folder: &self.folder,
                reads: &[],
                flags: &self.flags,
                limit: LIMIT,
                no_tools: false,
            })
            .ok()?;
        Chips::parse(&reply)
    }
}

pub struct Chips;

impl Chips {
    pub fn is_surface(message: &Value) -> bool {
        message["kind"] == "surface" && message["fields"]["surfaceId"] == SURFACE_ID
    }

    pub fn claim(conn: &mut Db, chat: &Chat) -> bool {
        if !Chat::messages(conn, &chat.id, 0).is_empty() {
            return false;
        }
        Keep::on(conn)
            .note_claim(ASKED, &chat.id, "1")
            .ok()
            .flatten()
            .is_some()
    }

    pub fn prompt(state_dir: &StateDir, conn: &Db, chat: &Chat, card: &str) -> String {
        let origin = Origin::of(state_dir, conn, chat);
        let context = Context::of(state_dir, chat).text(&origin.first, card, &[]);
        let catalog = Widget::catalog().unwrap_or_default();
        format!("{context}{ASK_CHIPS}{catalog}")
    }

    pub fn prepare_claimed(
        state_dir: &StateDir,
        conn: &mut Db,
        chat: &Chat,
        card: &str,
        now: i64,
        provider: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Option<PreparedChips> {
        if !Chat::messages(conn, &chat.id, 0).is_empty() {
            return None;
        }
        let settings = Settings::of(state_dir);
        let pick = Pick::for_state(state_dir, &settings, Kind::Chat);
        let Ok(pick) =
            Handover::before_start(conn, state_dir, pick, Kind::Chat, now, provider, notifier)
        else {
            Keep::on(conn).note_del(ASKED, &chat.id).ok();
            return None;
        };
        let small = pick.cli.provider().info().smallest;
        let flags = Models::of(pick.cli, state_dir).flags(small.model, small.effort);
        let origin = Origin::of(state_dir, conn, chat);
        let folder = if origin.folder.is_dir() {
            origin.folder
        } else {
            state_dir.to_path_buf()
        };
        let prompt = Self::prompt(state_dir, conn, chat, card);
        Some(PreparedChips {
            cli: pick.cli,
            prompt,
            folder,
            flags,
        })
    }

    pub fn prepare_claimed_at(
        state_dir: &StateDir,
        chat_id: &str,
        card: &str,
        now: i64,
        provider: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Option<PreparedChips> {
        let mut conn = store::open(&state_dir.db()).ok()?;
        let chat = Chat::get(&conn, chat_id)?;
        Self::prepare_claimed(state_dir, &mut conn, &chat, card, now, provider, notifier)
    }

    pub fn prepare(
        state_dir: &StateDir,
        conn: &mut Db,
        chat: &Chat,
        card: &str,
        now: i64,
        provider: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> Option<PreparedChips> {
        if !Self::claim(conn, chat) {
            return None;
        }
        Self::prepare_claimed(state_dir, conn, chat, card, now, provider, notifier)
    }

    pub fn keep(conn: &mut Db, chat_id: &str, lines: &[String], now: i64) -> bool {
        if !Chat::messages(conn, chat_id, 0).is_empty() {
            return false;
        }
        let Some(chat) = Chat::get(conn, chat_id) else {
            return false;
        };
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        Widget::new(conn, &chat, now).keep(&refs).is_ok()
    }

    pub fn ask(
        state_dir: &StateDir,
        conn: &mut Db,
        chat: &Chat,
        card: &str,
        now: i64,
        provider: &dyn Provider,
        notifier: &dyn Notifier,
    ) -> bool {
        let Some(prepared) = Self::prepare(state_dir, conn, chat, card, now, provider, notifier)
        else {
            return false;
        };
        let Some(lines) = prepared.ask(provider) else {
            return false;
        };
        Self::keep(conn, &chat.id, &lines, now)
    }

    pub fn spawn(
        state_dir: StateDir,
        chat_id: String,
        card: String,
        now: i64,
        provider: Arc<dyn Provider>,
        notifier: Arc<dyn Notifier>,
    ) {
        std::thread::spawn(move || {
            let Some(prepared) =
                Self::prepare_claimed_at(&state_dir, &chat_id, &card, now, &*provider, &*notifier)
            else {
                return;
            };
            let Some(lines) = prepared.ask(&*provider) else {
                return;
            };
            let Ok(mut conn) = store::open(&state_dir.db()) else {
                return;
            };
            Self::keep(&mut conn, &chat_id, &lines, now);
        });
    }

    pub fn close(conn: &mut Db, chat_id: &str) {
        for message in Chat::messages(conn, chat_id, 0) {
            if Self::is_surface(&message) && message["fields"]["closed"] != true {
                if let Some(n) = message["n"].as_i64() {
                    Chat::mark(conn, chat_id, n, "closed", json!(true));
                }
            }
        }
    }

    fn parse(reply: &str) -> Option<Vec<String>> {
        let lines = Self::split_lines(Self::strip_fences(reply))?;
        let check = Check::ours().ok()?;
        let mut parsed = Vec::with_capacity(lines.len());
        for line in &lines {
            parsed.push(check.message(line).ok()?);
        }
        Self::valid_surface(&parsed).then_some(lines)
    }

    fn strip_fences(reply: &str) -> &str {
        let trimmed = reply.trim();
        let Some(after_open) = trimmed.strip_prefix("```") else {
            return trimmed;
        };
        let Some(nl) = after_open.find('\n') else {
            return trimmed;
        };
        let body = &after_open[nl + 1..];
        body.trim_end()
            .strip_suffix("```")
            .map_or(trimmed, str::trim)
    }

    fn split_lines(text: &str) -> Option<Vec<String>> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.starts_with('[') {
            let values: Vec<Value> = serde_json::from_str(trimmed).ok()?;
            let mut lines = Vec::with_capacity(values.len());
            for value in values {
                lines.push(serde_json::to_string(&value).ok()?);
            }
            return (!lines.is_empty()).then_some(lines);
        }
        let mut lines = Vec::new();
        for item in serde_json::Deserializer::from_str(trimmed).into_iter::<Value>() {
            let value = item.ok()?;
            lines.push(serde_json::to_string(&value).ok()?);
        }
        (!lines.is_empty()).then_some(lines)
    }

    fn valid_surface(messages: &[Message]) -> bool {
        let has_create = messages
            .iter()
            .any(|msg| matches!(msg, Message::CreateSurface(_)));
        let has_delete = messages
            .iter()
            .any(|msg| matches!(msg, Message::DeleteSurface(_)));
        let all_chips = messages.iter().all(|msg| msg.surface_id() == SURFACE_ID);
        if !has_create || has_delete || !all_chips {
            return false;
        }
        let surface = Surface::of(messages);
        let Some(root) = surface.root() else {
            return false;
        };
        if root["component"] != "Row" {
            return false;
        }
        let Some(children) = root["children"].as_array() else {
            return false;
        };
        if !(MIN_CHIPS..=MAX_CHIPS).contains(&children.len()) {
            return false;
        }
        let dyn_ctx = Dynamic {
            surface: &surface,
            scope: "",
        };
        children.iter().all(|child| {
            child
                .as_str()
                .is_some_and(|id| Self::valid_button(&surface, &dyn_ctx, id))
        })
    }

    fn valid_button(surface: &Surface, dyn_ctx: &Dynamic<'_>, id: &str) -> bool {
        let Some(btn) = surface.component(id) else {
            return false;
        };
        if btn["component"] != "Button" {
            return false;
        }
        let Some(face) = btn["child"].as_str().and_then(|cid| surface.component(cid)) else {
            return false;
        };
        if face["component"] != "Text" || dyn_ctx.string(&face["text"]).trim().is_empty() {
            return false;
        }
        let event = &btn["action"]["event"];
        event["name"] == "say" && !dyn_ctx.string(&event["context"]["text"]).trim().is_empty()
    }
}

#[cfg(test)]
#[path = "tests/chips.rs"]
mod tests;
