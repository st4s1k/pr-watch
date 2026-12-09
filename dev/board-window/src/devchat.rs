use crate::away::Away;
use crate::chatprovider::ChatProvider;
use crate::cmds::usage::chatroom::ChatRoom;
use crate::topics;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_core::cli::hookreply::HookReply;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::sessions::Sessions;
use prw_sessions::record::Record;
use prw_sessions::Session;
use prw_store::chat::Chat;
use prw_store::store::Connection;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const NAME: &str = "pr-watch-dev";
pub const TITLE: &str = NAME;

pub struct DevChat;

impl DevChat {
    pub fn is_agy(hook: &Value) -> bool {
        Cli::Agy.provider().read_hook(hook).detected
    }

    pub fn context_output(agy: bool, claude_event: &str, text: &str) -> Value {
        let cli = if agy { Cli::Agy } else { Cli::Claude };
        let out = cli
            .provider()
            .hook_reply(&HookReply::Context {
                event: claude_event,
                text,
            })
            .unwrap_or_default();
        serde_json::from_str(&out).unwrap_or(Value::Null)
    }

    pub fn tool_and_input(hook: &Value) -> Option<(String, Value)> {
        let parsed = Cli::of_payload(hook).provider().read_hook(hook);
        Some((parsed.tool_name?, parsed.tool_input?))
    }

    pub fn transcript_path(hook: &Value) -> Option<String> {
        Cli::ALL
            .into_iter()
            .find_map(|cli| cli.provider().read_hook(hook).transcript_path)
    }

    pub fn session_id(hook: &Value) -> Option<prw_types::ConversationId> {
        Cli::ALL
            .into_iter()
            .find_map(|cli| cli.provider().read_hook(hook).session_id)
    }

    pub fn name(hook: &Value) -> Option<String> {
        if let Some(title) = hook["session_title"].as_str() {
            return Some(title.to_string());
        }
        let log = std::fs::read_to_string(transcript_of(hook)?).ok()?;
        log.lines()
            .rev()
            .filter(|l| l.contains("\"custom-title\""))
            .find_map(|l| {
                let record: Value = serde_json::from_str(l).ok()?;
                (record["type"] == "custom-title")
                    .then(|| record["customTitle"].as_str().map(String::from))?
            })
    }

    fn tmux_is_dev_chat() -> bool {
        if std::env::var_os("TMUX").is_none() {
            return false;
        }
        let Ok(out) = Command::new("tmux")
            .args(["display-message", "-p", "#S"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let name = String::from_utf8_lossy(&out.stdout);
        let name = name.trim();
        Self::is_name(name) || name == crate::watchdog::handover::HANDOVER_SESSION
    }

    pub fn is(hook: &Value) -> bool {
        std::env::var_os("PRW_DEV_CHAT").is_some_and(|v| v == "1")
            || Self::name(hook).is_some_and(|name| Self::is_name(&name))
            || Self::tmux_is_dev_chat()
    }

    pub fn is_name(name: &str) -> bool {
        name == NAME
            || name
                .strip_prefix(NAME)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    }

    pub fn checkout(tools: &Path) -> PathBuf {
        tools.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    pub fn args(checkout: &Path) -> Value {
        json!({"folder": checkout, "name": TITLE})
    }

    pub fn claude_has_room(home: &Path, now: Timestamp) -> bool {
        let usage = home.join("usage");
        for name in ["usage-live.json", "usage-anchor.json"] {
            let Ok(text) = fs::read_to_string(usage.join(name)) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let Some(reset) = value["week_reset"]
                .as_str()
                .and_then(|raw| raw.parse::<Timestamp>().ok())
            else {
                continue;
            };
            if reset > now {
                if let Some(week) = value["week"].as_f64() {
                    return week < 100.0;
                }
            }
        }
        true
    }

    pub fn claude_has_room_now(home: &Path) -> bool {
        Self::claude_has_room(home, Timestamp::now())
    }

    pub fn agy_has_room(home: &Path, now: Timestamp) -> bool {
        crate::watchdog::world::agy_has_room_in(&home.join("state"), now)
    }

    pub fn agy_has_room_now(home: &Path) -> bool {
        Self::agy_has_room(home, Timestamp::now())
    }

    pub fn active_cli(home: &Path, state_dir: &Path, now: Timestamp) -> Cli {
        let pick = ChatProvider::load(state_dir);
        pick.resolve(
            Self::claude_has_room(home, now),
            Self::agy_has_room(home, now),
        )
    }

    pub fn prepare_provider(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        conn: &mut Connection,
        chat_id: Option<&str>,
        pick: ChatProvider,
        claude_has_room: bool,
        agy_has_room: bool,
    ) -> Cli {
        let active = pick.resolve(claude_has_room, agy_has_room);
        let _ = Settings::put(state_dir, &["sessions", "cli"], json!(active.word()));
        let _ = Settings::put(
            state_dir,
            &["sessions", "usage_fallback"],
            json!(pick == ChatProvider::Auto),
        );
        if let Some(id) = chat_id {
            if let Some(chat) = Chat::get(conn, id) {
                if let Ok(sid) = chat.session.parse::<SessionId>() {
                    if let Ok(Some(record)) = Record::get(conn, &sid) {
                        if record.cli != active {
                            if record.state != "ended" {
                                if let Err(why) =
                                    Record::set_state(conn, &record.id, Session::Ended)
                                {
                                    eprintln!("{why}");
                                    return active;
                                }
                                if let Some(ref host) = record.host {
                                    let _ = sessions.end(host);
                                }
                            }
                            if let Err(why) = Chat::set(conn, &chat.id, Some(""), "stopped", "") {
                                eprintln!("{why}");
                            }
                        }
                    }
                }
            }
        }
        active
    }

    pub fn usage_room_line(home: &Path, now: Timestamp) -> Option<String> {
        let usage = home.join("usage");
        for name in ["usage-live.json", "usage-anchor.json"] {
            let Ok(text) = fs::read_to_string(usage.join(name)) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                continue;
            };
            let (Some(used), Some(reset)) = (
                value["week"].as_f64(),
                value["week_reset"]
                    .as_str()
                    .and_then(|raw| raw.parse::<Timestamp>().ok()),
            ) else {
                continue;
            };
            if reset <= now {
                continue;
            }
            let tz = TimeZone::system();
            let (line, until, room) =
                ChatRoom::room(used, now.as_millisecond(), reset.as_millisecond(), &tz);
            let when = Timestamp::from_millisecond(until)
                .ok()
                .map(|t| t.to_zoned(tz.clone()).strftime("%A %H:%M").to_string())
                .unwrap_or_default();
            let reset_str = reset.to_zoned(tz).strftime("%A %H:%M").to_string();
            let rule = if room < 0.05 {
                "Start no agent the maintainer did not ask for."
            } else {
                "Start agents only within it."
            };
            return Some(format!(
                "Week used {used:.1} %, line {:.1} % now and {:.1} % a day to {reset_str}, room {room:.1} % until {when} for everything. {rule}",
                line.y0,
                line.per_day(),
            ));
        }
        None
    }

    pub fn first_words_for(checkout: &Path, home: &Path, cli: Cli) -> String {
        let mut lines = vec![
            format!(
                "This is pr-watch-dev, the devboard's dock chat, in {}.",
                checkout.display()
            ),
            "The settled choices: list their titles with grep -n '^- \\*\\*' DECISIONS.md, then open the files in decisions/ your work touches.".to_string(),
            format!("The waiting topics are in {}/topics/.", home.display()),
        ];
        if cli == Cli::Agy {
            lines.push(format!(
                "Read {}/topics/handover-agy.md and the open topics first, then answer. Follow AGENTS.md, load dev skills, and run under the dev guard.",
                home.display()
            ));
        }
        let topics = home.join("topics");
        lines.extend(
            Away::here()
                .mode()
                .map(|mode| topics::mode_line(&mode, &topics)),
        );
        lines.extend(Self::usage_room_line(home, Timestamp::now()));
        lines.join("\n")
    }
}

fn transcript_of(hook: &Value) -> Option<PathBuf> {
    if let Some(path) = DevChat::transcript_path(hook) {
        return Some(path.into());
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    if let Some(id) = Cli::Claude
        .provider()
        .read_hook(hook)
        .session_id
        .filter(|i| !i.as_str().contains('.'))
    {
        let projects = Cli::claude_dir()?.join("projects");
        if let Some(found) = std::fs::read_dir(projects)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| d.path().join(format!("{id}.jsonl")))
            .find(|p| p.exists())
        {
            return Some(found);
        }
    }
    let id = Cli::Agy
        .provider()
        .read_hook(hook)
        .session_id
        .filter(|i| !i.as_str().contains('.'))?;
    let info = Cli::Agy.provider().info();
    let brain = info.brain_dir_in(&home)?;
    info.brain_log_in(&brain, &id)
}

#[cfg(test)]
#[path = "tests/devchat.rs"]
mod tests;
