//! Jira login test and save for Settings: tests a site, email and API token against Jira without saving, and
//! saves the pair where `prw jira login` keeps it (readable only by you), keeping the saved token when left empty.
use prw_core::config::Settings;
use prw_core::jira::{self, Fail, Jira, Login};
use prw_core::statedir::StateDir;

/// Testing and saving Jira's work email and API token.
pub struct JiraLogin;

impl JiraLogin {
    fn said(ok: bool, text: impl Into<String>) -> (bool, String) {
        (ok, text.into())
    }

    /// The status Jira refused with (`HTTP 401`), read from the adapter's line.
    fn refused_with(line: &str) -> String {
        line.split("HTTP ")
            .nth(1)
            .map(|rest| {
                rest.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            })
            .filter(|code| !code.is_empty())
            .map_or("HTTP 401".into(), |code| format!("HTTP {code}"))
    }

    /// Asks Jira who `login` belongs to at `site`, without saving anything.
    pub fn who(site: &str, login: Login) -> (bool, String) {
        if login.email.is_empty() || login.token.is_empty() {
            return Self::said(false, "Write your work email and paste the token first.");
        }
        match Jira::with(site, login).and_then(|jira| jira.me()) {
            Ok(name) => Self::said(true, format!("Connected as {name}")),
            Err(Fail::Refused(line)) => Self::said(
                false,
                format!(
                    "{}: Jira refused this email and token. Use your work email. A personal address fails even with a good token.",
                    Self::refused_with(&line)
                ),
            ),
            Err(Fail::Failed {
                status: Some(404), ..
            }) => Self::said(
                false,
                "HTTP 404: no Jira answers at this Site. Write only its address, e.g. https://acme.atlassian.net.",
            ),
            Err(other) => Self::said(false, other.to_string()),
        }
    }

    /// Tests a site, work email and API token against Jira; empty fields fall back to the saved config and login.
    pub fn test(state_dir: &StateDir, site: &str, email: &str, token: &str) -> (bool, String) {
        let typed_site = site.trim();
        let site = if typed_site.is_empty() {
            Settings::of(state_dir)
                .setting("jira_site")
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string()
        } else {
            typed_site.to_string()
        };
        if site.is_empty() {
            return Self::said(
                false,
                "Write the Jira site first, e.g. https://acme.atlassian.net.",
            );
        }
        let saved = jira::saved();
        let pick = |typed: &str, kept: Option<&str>| {
            let trimmed = typed.trim();
            if trimmed.is_empty() {
                kept.unwrap_or("").to_string()
            } else {
                trimmed.to_string()
            }
        };
        let login = Login {
            email: pick(email, saved.as_ref().map(|login| login.email.as_str())),
            token: pick(token, saved.as_ref().map(|login| login.token.as_str())),
        };
        Self::who(&site, login)
    }

    /// Saves `email` and `token` to the Jira credentials file; an empty token keeps the saved one.
    pub fn save(email: &str, token: &str) -> (bool, String) {
        let email = email.trim();
        if email.is_empty() {
            return Self::said(false, "Write your work email.");
        }
        let typed_token = token.trim();
        let token = if typed_token.is_empty() {
            jira::saved().map(|login| login.token).unwrap_or_default()
        } else {
            typed_token.to_string()
        };
        if token.is_empty() {
            return Self::said(false, "Paste the token: none is saved yet.");
        }
        match jira::save(email, &token) {
            Ok(file) => Self::said(
                true,
                format!("Saved to {}, readable only by you.", file.display()),
            ),
            Err(why) => Self::said(false, format!("Not saved: {why}")),
        }
    }
}
