use prw_core::config::Settings;
use prw_core::sessions::Sessions;
use prw_core::tokens::Tokens;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use std::collections::BTreeSet;
use std::fs;

use crate::hook::Hook;
use crate::rules::Rules;
use crate::skills::{Skills, Which};
use crate::Error;

pub struct Ask {
    pub keep: bool,
    pub dry: bool,
    pub leave_app: bool,
}

pub struct Outcome {
    pub lines: Vec<String>,
    pub left: Vec<String>,
}

pub struct Uninstall<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub tokens: &'a dyn Tokens,
    pub ask: &'a Ask,
}

impl<'a> Uninstall<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        sessions: &'a dyn Sessions,
        tokens: &'a dyn Tokens,
        ask: &'a Ask,
    ) -> Uninstall<'a> {
        Uninstall {
            state_dir,
            sessions,
            tokens,
            ask,
        }
    }

    fn live(&self) -> Vec<String> {
        self.sessions
            .list()
            .iter()
            .filter_map(|session| session["id"].as_str().map(String::from))
            .collect()
    }

    pub fn run(&self) -> Result<Outcome, Error> {
        let (state_dir, ask) = (self.state_dir, self.ask);
        let mut lines = Vec::new();
        let sessions = self.live();
        for id in &sessions {
            if ask.dry {
                lines.push(format!("would end the session {id}"));
            } else if let Ok(session_id) = id.parse::<SessionId>() {
                if let Err(why) = self.sessions.end(&session_id) {
                    lines.push(format!("the session {id} did not end: {why}"));
                } else {
                    lines.push(format!("ended the session {id}"));
                }
            }
        }
        lines.extend(Skills::new(state_dir).remove_links(ask.dry, Which::All));
        lines.push(match Hook::new(state_dir).change(true, ask.dry) {
            Ok(done) => format!("waiting-PRs hook: {}", done.status),
            Err(why) => format!("the waiting-PRs hook was not removed: {why}"),
        });
        lines.push(match Rules::new(state_dir).remove(ask.dry) {
            Ok(0) => "permission rule: absent".into(),
            Ok(taken) => format!(
                "permission rule: {} removed",
                if ask.dry {
                    format!("would be ({taken})")
                } else {
                    taken.to_string()
                }
            ),
            Err(why) => format!("the permission rule was not removed: {why}"),
        });
        let left: Vec<String> = if ask.dry {
            Vec::new()
        } else {
            self.live()
                .into_iter()
                .map(|id| format!("session {id}: it did not end"))
                .collect()
        };
        let agents = state_dir.session_agents_root();
        if agents.exists() {
            if ask.dry {
                lines.push(format!("would remove {}", agents.display()));
            } else if let Err(why) = fs::remove_dir_all(&agents) {
                lines.push(format!("session-agents was not removed: {why}"));
            } else {
                lines.push("session-agents: removed".into());
            }
        }
        if !ask.keep {
            lines.extend(self.purge()?);
        }
        lines.push(self.closing());
        Ok(Outcome { lines, left })
    }

    fn hosts(&self) -> Vec<String> {
        let mut hosts: BTreeSet<String> =
            Settings::of(self.state_dir).hosts().into_iter().collect();
        hosts.insert("github.com".into());
        hosts.into_iter().collect()
    }

    fn purge(&self) -> Result<Vec<String>, Error> {
        let state_dir = self.state_dir;
        let home = prw_types::computer::Computer::user_dir();
        if state_dir.as_os_str().is_empty()
            || state_dir.parent().is_none()
            || home.as_deref() == Some(state_dir)
        {
            return Err(Error::NotPurging(state_dir.to_path_buf()));
        }
        let hosts = self.hosts();
        let mut lines = Vec::new();
        if self.ask.dry {
            for host in hosts {
                lines.push(format!("would remove GitHub token for {host}"));
            }
            lines.push("would remove Jira login file".into());
            lines.push(format!(
                "would remove {} and everything in it",
                state_dir.display()
            ));
            return Ok(lines);
        }
        for host in hosts {
            match self.tokens.forget_github(&host) {
                Ok(()) => lines.push(format!("GitHub token for {host}: removed")),
                Err(why) => lines.push(format!("GitHub token for {host}: not removed: {why}")),
            }
        }
        match self.tokens.forget_jira() {
            Ok(()) => lines.push("Jira login file: removed".into()),
            Err(why) => lines.push(format!("Jira login file: not removed: {why}")),
        }
        for file in [
            state_dir.config(),
            state_dir.config().with_extension("json.bak"),
        ] {
            let _ = fs::remove_file(file);
        }
        let removed = fs::remove_dir_all(state_dir)
            .map(|()| {
                format!(
                    "removed {}: your settings, the state and the logs",
                    state_dir.display()
                )
            })
            .map_err(|why| Error::NotRemoved {
                path: state_dir.to_path_buf(),
                why,
            })?;
        lines.push(removed);
        Ok(lines)
    }

    fn closing(&self) -> String {
        let ask = self.ask;
        if ask.dry {
            return "Dry run: nothing was removed.".into();
        }
        let what = if ask.keep {
            "the skill links, the waiting-PRs hook and the permission rule"
        } else {
            "the skill links, the waiting-PRs hook, the permission rule, your settings, the state folder and the logs"
        };
        let app = if ask.leave_app {
            " The app moves itself to the Trash and quits."
        } else {
            " To remove the app itself, drag it from Applications to the Trash."
        };
        let revoke = if ask.keep {
            ""
        } else {
            " Tokens stay valid until you revoke them at GitHub and Jira."
        };
        format!("Removed {what}.{app}{revoke}")
    }
}

#[cfg(test)]
#[path = "tests/uninstall.rs"]
mod tests;
