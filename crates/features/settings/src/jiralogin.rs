use prw_core::config::Settings;
use prw_core::jira::ticket::Person;
use prw_core::jira::Fail;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;

use crate::pattern;

pub struct JiraLogin;

impl JiraLogin {
    fn said(ok: bool, text: impl Into<String>) -> (bool, String) {
        (ok, text.into())
    }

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

    pub fn who(me: Result<&Person, &Fail>) -> (bool, String) {
        Self::answered(me)
    }

    fn answered(me: Result<&Person, &Fail>) -> (bool, String) {
        match me {
            Ok(person) => Self::said(true, format!("Connected as {}", person.label())),
            Err(Fail::Refused(line)) => Self::said(
                false,
                format!(
                    "{}: Jira refused this email and token. Use your work email. A personal address fails even with a good token.",
                    Self::refused_with(line)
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

    pub fn test(
        state_dir: &StateDir,
        board: &dyn TicketBoard,
        site: &str,
        email: &str,
        token: &str,
    ) -> (bool, String) {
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
        if !pattern::HTTPS.fits(&site) {
            return Self::said(false, "The Jira site must start with https://");
        }
        let me = board.test_login(&site, email, token);
        Self::answered(me.as_ref())
    }

    pub fn save(board: &dyn TicketBoard, email: &str, token: &str) -> (bool, String) {
        let email = email.trim();
        if email.is_empty() {
            return Self::said(false, "Write your work email.");
        }
        match board.save_login(email, token) {
            Ok(file) => Self::said(
                true,
                format!("Saved to {}, readable only by you.", file.display()),
            ),
            Err(Fail::NoLogin(why)) => Self::said(false, why),
            Err(Fail::Failed { line, .. }) => Self::said(false, format!("Not saved: {line}")),
            Err(other) => Self::said(false, format!("Not saved: {other}")),
        }
    }
}

#[cfg(test)]
#[path = "tests/jiralogin.rs"]
mod tests;
