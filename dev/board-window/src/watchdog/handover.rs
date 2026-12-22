use super::claudecheck::{ClaudeCheck, ClaudeSource};
use super::clock::Clock;
use super::sessions::Sessions;
use super::state::WatchState;
use prw_core::cli::Cli;
use std::path::Path;

pub const HANDOVER_SESSION: &str = "pr-watch-dev-handover";
pub const DEFAULT_PROMPT: &str =
    "read ~/.pr-watch-dev/topics/handover-agy.md, then continue the open topics.";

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
        active: Option<Cli>,
        room: Room,
    ) -> Option<Cli> {
        if !away || handover_running {
            return None;
        }
        match active? {
            Cli::Claude => (!room.claude && room.agy).then_some(Cli::Agy),
            Cli::Agy => (!room.agy && room.claude).then_some(Cli::Claude),
        }
    }

    fn moves_when_claude_refuses(active: Cli) -> bool {
        let claude_refuses = Room {
            claude: false,
            agy: true,
        };
        Self::decide(true, false, Some(active), claude_refuses).is_some()
    }

    pub fn prompt(topic_md: &str) -> String {
        let Some(after_head) = topic_md.split("## Start").nth(1) else {
            return DEFAULT_PROMPT.to_string();
        };
        let section = after_head.split("\n## ").next().unwrap_or(after_head);
        let parts = Cli::Agy
            .provider()
            .command(&prw_core::cli::runcommand::RunCommand::Interactive(""));
        let prefix = format!(
            "{} \"",
            parts
                .iter()
                .filter(|part| !part.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" ")
        );
        let Some(after_flag) = section.split(&prefix).nth(1) else {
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

    pub fn command(clone: &Path, target: Cli, prompt: &str) -> String {
        let quoted_clone = Self::sh_quote(&clone.display().to_string());
        let args = target
            .provider()
            .command(&prw_core::cli::runcommand::RunCommand::Interactive(prompt));
        let cli = args
            .iter()
            .enumerate()
            .map(|(idx, arg)| {
                if idx == 0 || arg.starts_with('-') {
                    arg.clone()
                } else {
                    Self::sh_quote(arg)
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!("cd {quoted_clone} && PRW_DEV_CHAT=1 {cli}")
    }

    pub fn look(
        clock: &dyn Clock,
        state: &dyn WatchState,
        sessions: &dyn Sessions,
        claude: &dyn ClaudeSource,
    ) {
        let away = sessions.away_mode();
        if !away {
            return;
        }
        let handover_running = sessions.has(HANDOVER_SESSION);
        if handover_running {
            return;
        }
        let Some(active) = sessions.dev_chat_provider() else {
            return;
        };
        if Self::moves_when_claude_refuses(active) {
            ClaudeCheck::look(clock, state, claude);
        }
        let room = Room {
            claude: sessions.claude_has_room(),
            agy: sessions.agy_has_room(),
        };
        let Some(target) = Self::decide(away, handover_running, Some(active), room) else {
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
        state.say(&format!(
            "watchdog: started {HANDOVER_SESSION} on {}",
            target.word()
        ));
    }
}

#[cfg(test)]
#[path = "tests/handover.rs"]
mod tests;
