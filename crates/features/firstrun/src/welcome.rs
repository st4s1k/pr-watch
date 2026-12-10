use std::collections::BTreeMap;

use serde_json::{json, Value};

use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::programs::Programs;
use prw_core::ticketboard::TicketBoard;
use prw_install::check::{Check, Item, State};
use prw_types::statedir::StateDir;

use crate::before;
use crate::providerprompt::ProviderPrompt;

pub struct Missing {
    pub items: Vec<Item>,
    pub watched: usize,
    pub jira_wants_login: bool,
    pub github_gone: bool,
    pub token_pages: BTreeMap<String, String>,
    pub provider: ProviderPrompt,
    pub provider_targets: Vec<Cli>,
}

impl Missing {
    pub fn read(
        state_dir: &StateDir,
        programs: &dyn Programs,
        account: Option<&dyn GitHost>,
        board: &dyn TicketBoard,
    ) -> Missing {
        let mut found = Missing::of(state_dir, programs, account, board);
        let net = Providers::new(state_dir);
        let claude_in = net.login_state_for(Cli::Claude).is_none();
        let agy_in = net.login_state_for(Cli::Agy).is_none();
        let settings = Settings::of(state_dir);
        let unset = settings.setting("sessions").get("cli").is_none();
        found.provider_targets = [Cli::Claude, Cli::Agy]
            .into_iter()
            .filter(|cli| programs.find(cli.word()).is_some())
            .collect();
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
        account: Option<&dyn GitHost>,
        board: &dyn TicketBoard,
    ) -> Missing {
        let settings = Settings::of(state_dir);
        let items = Check::new(state_dir, programs, account).needed();
        let missing_hosts: Vec<&str> = items
            .iter()
            .filter(|item| item.key == "login" && item.state == State::Missing)
            .map(|item| item.host.as_deref().unwrap_or("github.com"))
            .collect();
        let github_gone = !missing_hosts.is_empty()
            && account.is_some_and(|account| missing_hosts.iter().all(|h| account.unreachable(h)));
        let token_pages = match account {
            Some(account) if !missing_hosts.is_empty() => {
                let note = programs.mac_name();
                missing_hosts
                    .iter()
                    .map(|host| (host.to_string(), account.token_page(host, &note)))
                    .collect()
            }
            _ => BTreeMap::new(),
        };
        Missing {
            items,
            watched: settings.watched().len(),
            jira_wants_login: board.wants_login(),
            github_gone,
            token_pages,
            provider: ProviderPrompt::Ready,
            provider_targets: Vec::new(),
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
        let signin = "Paste a token so PR Watch can read your PRs.";
        let missing_logins: Vec<&Item> = self
            .items
            .iter()
            .filter(|item| item.key == "login" && item.state == State::Missing)
            .collect();
        if !missing_logins.is_empty() {
            if !self.github_gone {
                for item in &missing_logins {
                    let host = item.host.as_deref().unwrap_or("github.com");
                    let key = if missing_logins.len() == 1 {
                        "login".to_string()
                    } else {
                        format!("login:{host}")
                    };
                    let title = if missing_logins.len() == 1 && host == "github.com" {
                        "GitHub: not signed in".to_string()
                    } else {
                        format!("GitHub: not signed in on {host}")
                    };
                    rows.push(json!({
                        "key": key,
                        "title": title,
                        "say": signin,
                        "button": "",
                        "link": "",
                        "after": "",
                        "token": host,
                        "tokenPage": self.token_pages.get(host).cloned().unwrap_or_default(),
                    }));
                }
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
                if let [cli] = self.provider_targets.as_slice() {
                    rows.push(json!({
                        "key": "provider-none",
                        "title": "No AI provider signed in",
                        "say": "Sign in to Claude Code or Antigravity to run PR Watch's sessions.",
                        "button": "Sign in…",
                        "link": "",
                        "after": "",
                        "signIn": cli.word(),
                        "command": cli.sign_in_command_text(),
                    }));
                } else {
                    rows.push(json!({
                        "key": "provider-none",
                        "title": "No AI provider signed in",
                        "say": "Sign in to Claude Code or Antigravity to run PR Watch's sessions.",
                        "button": "Open Settings › AI provider",
                        "link": "",
                        "after": "",
                        "command": Cli::Claude.sign_in_command_text(),
                    }));
                }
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
