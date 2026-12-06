use serde_json::{json, Value};

use prw_core::account::Account;
use prw_core::claudenet::ClaudeNet;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::programs::Programs;
use prw_core::statedir::StateDir;
use prw_core::ticketboard::TicketBoard;
use prw_install::check::{Check, Item, State};

use crate::before;
use crate::providerprompt::ProviderPrompt;

pub struct Missing {
    pub items: Vec<Item>,
    pub watched: usize,
    pub jira_wants_login: bool,
    pub github_gone: bool,
    pub provider: ProviderPrompt,
}

impl Missing {
    pub fn read(
        state_dir: &StateDir,
        programs: &dyn Programs,
        account: Option<&dyn Account>,
        board: &dyn TicketBoard,
    ) -> Missing {
        let mut found = Missing::of(state_dir, programs, account, board);
        let net = ClaudeNet::new(state_dir);
        let claude_in = net.login_state_for(Cli::Claude).is_none();
        let agy_in = net.login_state_for(Cli::Agy).is_none();
        let settings = Settings::of(state_dir);
        let unset = settings.setting("sessions").get("cli").is_none();
        found.provider = if claude_in && agy_in && unset {
            ProviderPrompt::Pick
        } else if !claude_in && !agy_in && net.wanted() && found.watched == 0 {
            ProviderPrompt::None
        } else {
            ProviderPrompt::Ready
        };
        found
    }

    fn of(
        state_dir: &StateDir,
        programs: &dyn Programs,
        account: Option<&dyn Account>,
        board: &dyn TicketBoard,
    ) -> Missing {
        let settings = Settings::of(state_dir);
        let items = Check::new(state_dir, programs, account).needed();
        let signed_out = items
            .iter()
            .any(|item| item.key == "login" && item.state == State::Missing);
        let github_gone = signed_out
            && account.is_some_and(|account| account.unreachable(&settings.github_host()));
        Missing {
            items,
            watched: settings.watched().len(),
            jira_wants_login: board.wants_login(),
            github_gone,
            provider: ProviderPrompt::Ready,
        }
    }

    fn lacks(&self, key: &str) -> Option<&Item> {
        self.items
            .iter()
            .find(|item| item.key == key && item.state == State::Missing)
    }

    fn tool(key: &str, say: &str, link: &str, after: &str) -> Value {
        let (title, button, _) = before::words(key);
        let button = if after.is_empty() { button } else { "" };
        Self::row(key, title, say, button, link, after)
    }

    fn row(key: &str, title: &str, say: &str, button: &str, link: &str, after: &str) -> Value {
        json!({
            "key": key, "title": title, "say": say, "button": button, "link": link, "after": after,
        })
    }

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
            if !self.github_gone {
                rows.push(Self::tool("login", signin, "", ""));
            }
        } else if self.lacks("gh").is_some() {
            rows.push(Self::tool(
                "login",
                signin,
                "",
                "After the GitHub CLI is installed.",
            ));
        }
        match self.provider {
            ProviderPrompt::Pick => {
                rows.push(json!({
                    "key": "provider-pick",
                    "title": "Pick the default provider",
                    "say": "Claude Code and Antigravity are both signed in. Sessions run on the default unless a rule says otherwise.",
                    "button": "",
                    "link": "",
                    "after": "",
                    "choices": [
                        {"value": "claude", "label": "Use Claude Code"},
                        {"value": "agy", "label": "Use Antigravity"},
                    ],
                }));
            }
            ProviderPrompt::None => {
                rows.push(Self::row(
                    "provider-none",
                    "No AI provider signed in",
                    "Sign in to Claude Code or Antigravity to run PR Watch's sessions.",
                    "Open Settings › AI provider",
                    "",
                    "",
                ));
            }
            ProviderPrompt::Ready => {}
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
