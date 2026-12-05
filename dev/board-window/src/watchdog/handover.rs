use super::sessions::Sessions;
use super::state::WatchState;
use std::path::Path;

pub const HANDOVER_SESSION: &str = "pr-watch-dev-handover";
pub const DEFAULT_PROMPT: &str =
    "Read ~/.pr-watch-dev/topics/handover-agy.md, then continue from its first open step.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Claude,
    Agy,
}

#[derive(Clone, Copy)]
pub struct Room {
    pub claude: bool,
    pub agy: bool,
}

pub struct Handover;

impl Handover {
    pub fn decide(
        away: bool,
        handover_running: bool,
        active: Option<Provider>,
        room: Room,
    ) -> Option<Provider> {
        if !away || handover_running {
            return None;
        }
        match active? {
            Provider::Claude => (!room.claude && room.agy).then_some(Provider::Agy),
            Provider::Agy => (!room.agy && room.claude).then_some(Provider::Claude),
        }
    }

    pub fn prompt(topic_md: &str) -> String {
        let Some(after_head) = topic_md.split("## Start").nth(1) else {
            return DEFAULT_PROMPT.to_string();
        };
        let section = after_head.split("\n## ").next().unwrap_or(after_head);
        let Some(after_flag) = section.split("agy -i \"").nth(1) else {
            return DEFAULT_PROMPT.to_string();
        };
        let Some(prompt) = after_flag.split('"').next() else {
            return DEFAULT_PROMPT.to_string();
        };
        let prompt = prompt.trim();
        if prompt.is_empty() {
            DEFAULT_PROMPT.to_string()
        } else {
            prompt.to_string()
        }
    }

    fn sh_quote(s: &str) -> String {
        format!("'{}'", s.replace('\'', "'\\''"))
    }

    pub fn command(clone: &Path, target: Provider, prompt: &str) -> String {
        let quoted_clone = Self::sh_quote(&clone.display().to_string());
        let quoted_prompt = Self::sh_quote(prompt);
        let cli = match target {
            Provider::Agy => format!("agy -i {quoted_prompt}"),
            Provider::Claude => format!("claude {quoted_prompt}"),
        };
        format!("cd {quoted_clone} && PRW_DEV_CHAT=1 {cli}")
    }

    pub fn look(state: &dyn WatchState, sessions: &dyn Sessions) {
        let Some(target) = Self::decide(
            sessions.away_mode(),
            sessions.has(HANDOVER_SESSION),
            sessions.dev_chat_provider(),
            Room {
                claude: sessions.claude_has_room(),
                agy: sessions.agy_has_room(),
            },
        ) else {
            return;
        };
        let topic = state.read_topic("handover-agy");
        let prompt = Self::prompt(&topic);
        let tools = state.tools();
        let clone = Path::new(&tools)
            .parent()
            .unwrap_or_else(|| Path::new(&tools));
        let cmd = Self::command(clone, target, &prompt);
        sessions.start(HANDOVER_SESSION, &cmd);
        let label = match target {
            Provider::Agy => "agy",
            Provider::Claude => "claude",
        };
        state.say(&format!("watchdog: started {HANDOVER_SESSION} on {label}"));
    }
}

#[cfg(test)]
#[path = "tests/handover.rs"]
mod tests;
