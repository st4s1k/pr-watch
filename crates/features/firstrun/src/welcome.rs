//! The window's Welcome tab: one row for each thing PR Watch lacks, with the button that fixes it. The rows are git, the
//! GitHub CLI, the GitHub sign-in, a watched repo and a Jira login, in that order; Claude Code and Docker never are.
use serde_json::{json, Value};

use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::statedir::StateDir;
use prw_install::check::{Check, Item, State};

use crate::before;

/// What the computer lacks, as the checks found it.
pub struct Missing {
    pub items: Vec<Item>,
    pub watched: usize,
    pub jira_wants_login: bool,
    /// GitHub did not answer for lack of a network: a failed sign-in check then says nothing about the sign-in.
    pub github_gone: bool,
}

impl Missing {
    /// The checks of `state_dir`: git, gh and the sign-in only (the window reads again every few seconds, so no other
    /// program is started), the watched repos and whether Jira has a site but no login. When the sign-in check failed,
    /// GitHub is asked whether it answers at all.
    pub fn read(state_dir: &StateDir) -> Missing {
        let settings = Settings::of(state_dir);
        let items = Check::new(state_dir).needed();
        let signed_out = items
            .iter()
            .any(|item| item.key == "login" && item.state == State::Missing);
        let github_gone = signed_out
            && Github::find().is_ok_and(|github| github.unreachable(&settings.github_host()));
        Missing {
            items,
            watched: settings.watched().len(),
            jira_wants_login: Jira::wants_login(state_dir),
            github_gone,
        }
    }

    fn lacks(&self, key: &str) -> Option<&Item> {
        self.items
            .iter()
            .find(|item| item.key == key && item.state == State::Missing)
    }

    /// A row of a dependency: its words from screen 1's table, its fix's download page as `link`.
    fn tool(key: &str, say: &str, link: &str, after: &str) -> Value {
        let (title, button, _) = before::words(key);
        // a row that waits for another step offers no button
        let button = if after.is_empty() { button } else { "" };
        Self::row(key, title, say, button, link, after)
    }

    fn row(key: &str, title: &str, say: &str, button: &str, link: &str, after: &str) -> Value {
        json!({
            "key": key, "title": title, "say": say, "button": button, "link": link, "after": after,
        })
    }

    /// `{"rows": [{key, title, say, button, link, after}]}`: empty when nothing is missing.
    pub fn answer(&self) -> Value {
        let mut rows = Vec::new();
        for (key, say) in [
            ("git", "PR Watch uses git to read your code."),
            ("gh", "PR Watch uses the GitHub CLI to talk to GitHub."),
        ] {
            if let Some(item) = self.lacks(key) {
                let link = item.fix.as_ref().map_or("", |fix| fix.link);
                rows.push(Self::tool(key, say, link, ""));
            }
        }
        let signin = "Sign in so PR Watch can read your PRs.";
        if self.lacks("login").is_some() {
            // offline the failed check says nothing of the sign-in: no row, the window has its offline cover
            if !self.github_gone {
                rows.push(Self::tool("login", signin, "", ""));
            }
        } else if self.lacks("gh").is_some() {
            // without gh there is no sign-in item: its row waits for the install
            rows.push(Self::tool(
                "login",
                signin,
                "",
                "After the GitHub CLI is installed.",
            ));
        }
        if self.watched == 0 {
            rows.push(Self::row(
                "repo",
                "No repo is watched",
                "Add a repo so PR Watch has PRs to watch.",
                "Add repo",
                "",
                "",
            ));
        }
        if self.jira_wants_login {
            rows.push(Self::row(
                "jira",
                "Jira: no login saved",
                "Tickets stay hidden until you save your Jira login.",
                "Open Settings › Jira",
                "",
                "",
            ));
        }
        json!({"rows": rows})
    }
}

#[cfg(test)]
#[path = "tests/welcome.rs"]
mod tests;
