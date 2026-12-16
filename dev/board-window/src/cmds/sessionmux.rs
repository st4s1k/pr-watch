use crate::cmds::devhome::DevHome;
use crate::control::mux;
use crate::Error;
use prw_adapters::session::attach::Attach;
use prw_adapters::session::client::Client;
use prw_types::sessionid::SessionId;
use prw_types::statedir::StateDir;
use std::path::Path;

pub struct SessionMux;

impl SessionMux {
    pub fn state_dir(tools: &Path) -> StateDir {
        StateDir::new(DevHome::of(tools).join("h"))
    }

    pub fn screen_in(state: &StateDir, name: &str) -> Result<String, Error> {
        let id: SessionId = name
            .parse()
            .map_err(|why| Error::Usage(format!("invalid session name {name}: {why}")))?;
        let answer = Client::new(state)
            .screen(&id)
            .map_err(|why| Error::Failed(why.to_string()))?;
        let lines: Vec<&str> = answer["lines"]
            .as_array()
            .map(|items| items.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        Ok(lines.join("\n"))
    }

    pub fn attach(tools: &Path, args: &[String]) -> i32 {
        let [name] = args else {
            eprintln!("usage: prw-dev run attach <name>");
            return 2;
        };
        if crate::control::active_tmux() {
            return std::process::Command::new("tmux")
                .args(["attach", "-t", name])
                .status()
                .ok()
                .and_then(|s| s.code())
                .unwrap_or(1);
        }
        let Ok(id) = name.parse::<SessionId>() else {
            eprintln!("invalid session name: {name}");
            return 2;
        };
        let state = Self::state_dir(tools);
        match Attach::new(&state).run(&id) {
            Ok(Some(code)) => code,
            Ok(None) => 0,
            Err(why) => {
                eprintln!("{why}");
                1
            }
        }
    }

    pub fn screen_via_tmux(program: &str, name: &str) -> Result<String, Error> {
        let out = std::process::Command::new(program)
            .args(["capture-pane", "-p", "-t", &format!("={name}")])
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|why| Error::Failed(format!("tmux: {why}")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let msg = err.trim();
            return Err(Error::Failed(if msg.is_empty() {
                format!("session {name} is not running")
            } else {
                msg.to_string()
            }));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .trim_end_matches('\n')
            .to_string())
    }

    pub fn screen(tools: &Path, args: &[String]) -> i32 {
        let [name] = args else {
            eprintln!("usage: prw-dev run screen <name>");
            return 2;
        };
        let result = if crate::control::active_tmux() {
            Self::screen_via_tmux("tmux", name)
        } else {
            let state = Self::state_dir(tools);
            Self::screen_in(&state, name)
        };
        match result {
            Ok(text) => {
                if !text.is_empty() {
                    println!("{text}");
                }
                0
            }
            Err(why) => {
                eprintln!("{why}");
                1
            }
        }
    }

    pub fn restart_session(tools: &Path, args: &[String]) -> i32 {
        let [name, command] = args else {
            eprintln!("usage: prw-dev run restart-session <name> <command>");
            return 2;
        };
        let m = mux(tools);
        m.kill(name);
        m.start(name, command);
        0
    }
}

#[cfg(test)]
#[path = "tests/sessionmux.rs"]
mod tests;
