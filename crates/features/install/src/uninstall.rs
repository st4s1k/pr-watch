use prw_core::config::Settings;
use prw_core::sessions::Sessions;
use prw_core::tokens::Tokens;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use std::collections::BTreeSet;
use std::fs;

use crate::defaultfolder::DefaultFolder;
use crate::hook::Hook;
use crate::purge::Purge;
use crate::rules::Rules;
use crate::skills::{Skills, Which};
use crate::Error;

const SIGN_INS_KEPT: &str =
    "GitHub token and Jira login: kept, the PR Watch in ~/.pr-watch uses them too";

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

    pub fn refuse(&self) -> Result<(), Error> {
        if self.ask.keep {
            return Ok(());
        }
        Purge::new(self.state_dir).refuse()
    }

    pub fn run(&self) -> Result<Outcome, Error> {
        self.refuse()?;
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
        let signs_out = !ask.keep && DefaultFolder::is(state_dir);
        if !ask.keep {
            lines.extend(self.purge(signs_out)?);
        }
        lines.push(self.closing(signs_out));
        Ok(Outcome { lines, left })
    }

    fn hosts(&self) -> Vec<String> {
        let mut hosts: BTreeSet<String> =
            Settings::of(self.state_dir).hosts().into_iter().collect();
        hosts.insert("github.com".into());
        hosts.into_iter().collect()
    }

    fn sign_out(&self) -> Vec<String> {
        let hosts = self.hosts();
        if self.ask.dry {
            return hosts
                .iter()
                .map(|host| format!("would remove GitHub token for {host}"))
                .chain(["would remove Jira login".into()])
                .collect();
        }
        let mut lines = Vec::new();
        for host in hosts {
            match self.tokens.forget_github(&host) {
                Ok(()) => lines.push(format!("GitHub token for {host}: removed")),
                Err(why) => lines.push(format!("GitHub token for {host}: not removed: {why}")),
            }
        }
        match self.tokens.forget_jira() {
            Ok(()) => lines.push("Jira login: removed".into()),
            Err(why) => lines.push(format!("Jira login: not removed: {why}")),
        }
        lines
    }

    fn purge(&self, signs_out: bool) -> Result<Vec<String>, Error> {
        let folder = Purge::new(self.state_dir);
        let mut lines = if signs_out {
            self.sign_out()
        } else {
            vec![SIGN_INS_KEPT.into()]
        };
        lines.extend(if self.ask.dry {
            folder.would()?
        } else {
            folder.run()?
        });
        Ok(lines)
    }

    fn closing(&self, signs_out: bool) -> String {
        let ask = self.ask;
        if ask.dry {
            return "Dry run: nothing was removed.".into();
        }
        let what = if ask.keep {
            "the skill links, the waiting-PRs hook and the permission rule"
        } else {
            "the skill links, the waiting-PRs hook, the permission rule, your settings, the state and the logs"
        };
        let app = if ask.leave_app {
            " The app moves itself to the Trash and quits."
        } else {
            " To remove the app itself, drag it from Applications to the Trash."
        };
        let revoke = if signs_out {
            " Tokens stay valid until you revoke them at GitHub and Atlassian."
        } else {
            ""
        };
        format!("Removed {what}.{app}{revoke}")
    }
}

#[cfg(test)]
#[path = "tests/uninstall.rs"]
mod tests;
