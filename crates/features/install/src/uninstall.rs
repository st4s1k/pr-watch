use prw_answers::uninstall::AppFate;
use prw_core::config::Settings;
use prw_core::sessions::Sessions;
use prw_core::tokens::Tokens;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use std::collections::BTreeSet;
use std::fs;

use crate::hook::Hook;
use crate::purge::Purge;
use crate::rules::Rules;
use crate::sharedapp::SharedApp;
use crate::skills::{Skills, Which};
use crate::Error;

const SIGN_INS_KEPT: &str =
    "GitHub token and Jira login: kept, the PR Watch in ~/.pr-watch uses them too";
const RULE_KEPT: &str = "permission rule: kept, the PR Watch in ~/.pr-watch uses it too";
const CONFIG_UNREAD: &str = "config.json cannot be read: a token of another GitHub host may still be in your password store";

pub struct Ask {
    pub keep: bool,
    pub dry: bool,
    pub leave_app: bool,
}

pub struct Outcome {
    pub lines: Vec<String>,
    pub left: Vec<String>,
    pub app: AppFate,
}

struct Step {
    line: String,
    removed: Option<&'static str>,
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
        let app = SharedApp::after_uninstall(state_dir);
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
        let mut removed = vec!["the skill links"];
        for step in [self.hook(), self.rule(app)] {
            lines.push(step.line);
            removed.extend(step.removed);
        }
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
            lines.extend(self.purge(app)?);
            removed.extend(["your settings", "the state", "the logs"]);
        }
        lines.push(self.closing(&removed, app));
        Ok(Outcome { lines, left, app })
    }

    fn hook(&self) -> Step {
        match Hook::new(self.state_dir).change(true, self.ask.dry) {
            Ok(done) => Step {
                line: format!("waiting-PRs hook: {}", done.status),
                removed: Some("the waiting-PRs hook"),
            },
            Err(why) => Step {
                line: format!("the waiting-PRs hook was not removed: {why}"),
                removed: None,
            },
        }
    }

    fn rule(&self, app: AppFate) -> Step {
        if app == AppFate::Stays {
            return Step {
                line: RULE_KEPT.into(),
                removed: None,
            };
        }
        let line = match Rules::new(self.state_dir).remove(self.ask.dry) {
            Ok(0) => "permission rule: absent".into(),
            Ok(taken) if self.ask.dry => {
                format!("permission rule: would be ({taken}) removed")
            }
            Ok(taken) => format!("permission rule: {taken} removed"),
            Err(why) => {
                return Step {
                    line: format!("the permission rule was not removed: {why}"),
                    removed: None,
                }
            }
        };
        Step {
            line,
            removed: Some("the permission rule"),
        }
    }

    fn sign_out(&self) -> Vec<String> {
        let settings = Settings::of(self.state_dir);
        let mut hosts: BTreeSet<String> = settings.hosts().into_iter().collect();
        hosts.insert("github.com".into());
        let mut lines = if self.ask.dry {
            hosts
                .iter()
                .map(|host| format!("would remove GitHub token for {host}"))
                .chain(["would remove Jira login".into()])
                .collect()
        } else {
            self.forget(&hosts)
        };
        if settings.raw().is_null() && self.state_dir.config().exists() {
            lines.push(CONFIG_UNREAD.into());
        }
        lines
    }

    fn forget(&self, hosts: &BTreeSet<String>) -> Vec<String> {
        let mut lines = Vec::new();
        for host in hosts {
            match self.tokens.forget_github(host) {
                Ok(()) => lines.push(format!("GitHub token for {host}: removed")),
                Err(why) => lines.push(format!("GitHub token for {host}: not removed: {why}")),
            }
        }
        match self.tokens.forget_jira() {
            Ok(()) => lines.push("Jira login: removed".into()),
            Err(why) => lines.push(format!("Jira login: not removed: {why}")),
        }
        match self.tokens.forget_slack() {
            Ok(()) => lines.push("Slack token: removed".into()),
            Err(why) => lines.push(format!("Slack token: not removed: {why}")),
        }
        lines
    }

    fn purge(&self, app: AppFate) -> Result<Vec<String>, Error> {
        let folder = Purge::new(self.state_dir);
        let mut lines = match app {
            AppFate::Goes => self.sign_out(),
            AppFate::Stays => vec![SIGN_INS_KEPT.into()],
        };
        lines.extend(if self.ask.dry {
            folder.would()?
        } else {
            folder.run()?
        });
        Ok(lines)
    }

    fn closing(&self, removed: &[&str], app: AppFate) -> String {
        self.closing_for(removed, app, prw_types::System::current())
    }

    pub(crate) fn closing_for(
        &self,
        removed: &[&str],
        app: AppFate,
        system: prw_types::System,
    ) -> String {
        let ask = self.ask;
        if ask.dry {
            return "Dry run: nothing was removed.".into();
        }
        let what = match removed {
            [before @ .., last] if !before.is_empty() => {
                format!("{} and {last}", before.join(", "))
            }
            all => all.concat(),
        };
        let the_app = if system == prw_types::System::Mac {
            match app {
                AppFate::Goes if ask.leave_app => "The app moves itself to the Trash and quits.",
                AppFate::Goes => {
                    "To remove the app itself, drag it from Applications to the Trash."
                }
                AppFate::Stays => {
                    "The app and its login item stay, the PR Watch in ~/.pr-watch uses them too. This copy quits."
                }
            }
        } else {
            match app {
                AppFate::Goes => {
                    "After quitting, delete the extracted app folder to remove the app itself."
                }
                AppFate::Stays => {
                    "The app stays, the PR Watch in ~/.pr-watch uses it too. This copy quits."
                }
            }
        };
        let revoke = if app == AppFate::Goes && !ask.keep {
            " Tokens stay valid until you revoke them at GitHub and Atlassian."
        } else {
            ""
        };
        format!("Removed {what}. {the_app}{revoke}")
    }
}

#[cfg(test)]
#[path = "tests/uninstall.rs"]
mod tests;
