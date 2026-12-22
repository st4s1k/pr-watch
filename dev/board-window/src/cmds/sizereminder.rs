use crate::cmds::chatsize::ChatSize;
use crate::cmds::devhome::DevHome;
use crate::devchat::DevChat;
use crate::hookspan::HookSpan;
use prw_core::cli::Cli;
use prw_types::ConversationId;
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const FIRST: u64 = 250_000;
const STEP: u64 = 25_000;
const HAND_OVER_NOW: u64 = 300_000;
const COMPACTS_NEAR: u64 = 367_000;
const HOLD_UNDER: u64 = 800_000;

pub struct SizeReminder;

impl SizeReminder {
    fn mark(tokens: u64) -> Option<u64> {
        Some(tokens.checked_sub(FIRST)? / STEP)
    }

    fn reminder(tokens: u64, last: Option<u64>, topics: &Path) -> Option<String> {
        let mark = Self::mark(tokens)?;
        if last.and_then(Self::mark).is_some_and(|told| mark <= told) {
            return None;
        }
        let hand_over = if tokens < HAND_OVER_NOW {
            "at the first point where the open topic waits only on agents or on the maintainer, run /handover yourself"
        } else {
            "run /handover yourself in this reply"
        };
        Some(format!(
            "This chat holds {} thousand tokens, and every reply rereads them. Claude Code compacts a chat by itself near \
    {} thousand: a summary then replaces it. Before answering, save progress so nothing is lost: what is in flight and \
    what waits for the maintainer into the open topic's file {}/<name>.md, and memory for anything settled. Then \
    {hand_over} (never ask the maintainer to type it), and say in one line where the notes are.",
            tokens / 1000,
            COMPACTS_NEAR / 1000,
            topics.display()
        ))
    }

    fn payload() -> Option<Value> {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn tokens(hook: &Value) -> Option<u64> {
        if !DevChat::is(hook) {
            return None;
        }
        let path = DevChat::transcript_path(hook)?;
        ChatSize::tokens(Cli::of_payload(hook), Path::new(&path))
    }

    fn session(hook: &Value) -> String {
        DevChat::session_id(hook)
            .as_ref()
            .map_or("", ConversationId::as_str)
            .to_string()
    }

    fn kept_file(tools: &Path) -> PathBuf {
        DevHome::of(tools).join("state/.session-size-reminded.json")
    }

    fn kept(tools: &Path) -> Map<String, Value> {
        fs::read_to_string(Self::kept_file(tools))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn keep(tools: &Path, kept: Map<String, Value>) -> Option<()> {
        fs::write(Self::kept_file(tools), Value::Object(kept).to_string()).ok()
    }

    fn forget(tools: &Path, session: &str) {
        let mut kept = Self::kept(tools);
        if kept.remove(session).is_some() {
            let _ = Self::keep(tools, kept);
        }
    }

    fn remind(tools: &Path, hook: &Value) -> Option<String> {
        let tokens = Self::tokens(hook)?;
        let session = Self::session(hook);
        let mut last = Self::kept(tools).get(&session).and_then(Value::as_u64);
        if last.is_some_and(|told| tokens < told) {
            Self::forget(tools, &session);
            last = None;
        }
        let note = Self::reminder(tokens, last, &DevHome::of(tools).join("topics"))?;
        let mut kept = Self::kept(tools);
        kept.insert(session, json!(tokens));
        Self::keep(tools, kept)?;
        let agy = DevChat::is_agy(hook);
        Some(DevChat::context_output(agy, "UserPromptSubmit", &note).to_string())
    }

    fn hold(tools: &Path, hook: &Value) -> Option<String> {
        if hook["trigger"] != "auto" {
            return None;
        }
        let tokens = Self::tokens(hook).filter(|tokens| *tokens < HOLD_UNDER)?;
        Self::forget(tools, &Self::session(hook));
        Some(format!(
            "Compaction held: this chat holds {} thousand tokens and must hand over first. Save the open topic and run /handover.",
            tokens / 1000
        ))
    }

    pub fn main(tools: &Path) -> i32 {
        let hook = Self::payload();
        let span = HookSpan::open("size-reminder", hook.as_ref());
        let said = hook.and_then(|hook| Self::remind(tools, &hook));
        span.verdict(if said.is_some() { "remind" } else { "pass" });
        if let Some(said) = said {
            println!("{said}");
        }
        0
    }

    pub fn compact_hold(tools: &Path) -> i32 {
        let hook = Self::payload();
        let span = HookSpan::open("compact-hold", hook.as_ref());
        let held = hook.and_then(|hook| Self::hold(tools, &hook));
        span.verdict(if held.is_some() { "hold" } else { "pass" });
        let Some(held) = held else {
            return 0;
        };
        eprintln!("{held}");
        2
    }
}
