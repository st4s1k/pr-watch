//! The board's own Jira: REST over HTTPS (reqwest with rustls), with timeouts. The login is the plain file
//! `~/.config/jira/credentials` (`JIRA_SITE`, `JIRA_EMAIL`, `JIRA_TOKEN`). The site is `JIRA_SITE`, else the config's
//! `jira_site`. The board only reads: `get`, `text` and `search`. A fake Jira at an `http://` site stands in for tests.
use std::fmt;
use std::fs;
use std::path::Path;
use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder};
use serde_json::Value;

use crate::config::{home, Config};

const TIMEOUT: Duration = Duration::from_secs(20);
const LONG: Duration = Duration::from_secs(60);

/// The line of a board with no Jira login.
pub const NO_LOGIN: &str =
    "no Jira login: write JIRA_SITE, JIRA_EMAIL and JIRA_TOKEN in ~/.config/jira/credentials";
const LOGIN_HINT: &str = "check JIRA_EMAIL and JIRA_TOKEN in ~/.config/jira/credentials";

/// Your Jira email and API token.
pub struct Login {
    pub email: String,
    pub token: String,
}

/// What the credentials file says: each part none while it is missing or empty.
struct Credentials {
    site: Option<String>,
    email: Option<String>,
    token: Option<String>,
}

impl Credentials {
    /// The file of the user in `home`; a missing file says nothing.
    fn read(home: &Path) -> Credentials {
        let text = fs::read_to_string(home.join(".config/jira/credentials")).unwrap_or_default();
        let value = |name: &str| {
            text.lines()
                .map(|line| line.trim().trim_start_matches("export "))
                .filter_map(|line| line.split_once('='))
                .find(|(key, _)| key.trim() == name)
                .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_string())
                .filter(|value| !value.is_empty())
        };
        Credentials {
            site: value("JIRA_SITE"),
            email: value("JIRA_EMAIL"),
            token: value("JIRA_TOKEN"),
        }
    }
}

/// Why a Jira call did not give its answer.
#[derive(Debug)]
pub enum Fail {
    /// No site or no login.
    NoLogin(String),
    /// Jira refused the login (HTTP 401 or 403).
    Refused(String),
    /// Any other answer, or none.
    Failed { status: Option<u16>, line: String },
}

impl fmt::Display for Fail {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fail::NoLogin(line) | Fail::Refused(line) | Fail::Failed { line, .. } => {
                out.write_str(line)
            }
        }
    }
}

pub struct Jira {
    site: String,
    login: Login,
    http: Client,
}

impl Jira {
    /// Jira for the credentials of `$HOME` and the config's site.
    pub fn open(config: &Config) -> Result<Jira, Fail> {
        Self::open_in(&home(), config)
    }

    /// `open` for the user in `home`.
    pub fn open_in(home: &Path, config: &Config) -> Result<Jira, Fail> {
        let saved = Credentials::read(home);
        let site = saved.site.unwrap_or_else(|| config.jira_site.clone());
        match (saved.email, saved.token) {
            (Some(email), Some(token)) if !site.is_empty() => {
                Self::with(&site, Login { email, token })
            }
            _ => Err(Fail::NoLogin(NO_LOGIN.into())),
        }
    }

    /// Jira for `site` and a login.
    pub fn with(site: &str, login: Login) -> Result<Jira, Fail> {
        let site = site.trim().trim_end_matches('/').to_string();
        let http = Client::builder()
            .timeout(LONG)
            .build()
            .map_err(|why| Fail::Failed {
                status: None,
                line: format!("the Jira client did not start: {why}"),
            })?;
        Ok(Jira { site, login, http })
    }

    pub fn site(&self) -> &str {
        &self.site
    }

    fn asking(&self, request: RequestBuilder, accept: &str) -> RequestBuilder {
        request
            .basic_auth(&self.login.email, Some(&self.login.token))
            .header("Accept", accept)
    }

    fn answer(&self, request: RequestBuilder, limit: Duration) -> Result<Vec<u8>, Fail> {
        let sent = request.timeout(limit).send().map_err(|why| Fail::Failed {
            status: None,
            line: format!("no answer from {}: {}", self.site, short(&why.to_string())),
        })?;
        let code = sent.status().as_u16();
        // an answer cut off before its end is no answer: an empty body would read as "nothing found"
        let body = sent.bytes().map_err(|why| Fail::Failed {
            status: Some(code),
            line: format!(
                "the answer from {} was cut off: {}",
                self.site,
                short(&why.to_string())
            ),
        })?;
        let body = body.to_vec();
        if (200..300).contains(&code) {
            return Ok(body);
        }
        let mut line = format!("HTTP {code}");
        let detail = detail_of(&body);
        if !detail.is_empty() {
            line = format!("{line}: {detail}");
        }
        Err(if code == 401 || code == 403 {
            Fail::Refused(format!("Jira refused the login ({line}): {LOGIN_HINT}"))
        } else {
            Fail::Failed {
                status: Some(code),
                line,
            }
        })
    }

    fn json_of(body: &[u8]) -> Result<Value, Fail> {
        if body.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(body).map_err(|_| Fail::Failed {
            status: None,
            line: "its answer is not JSON".into(),
        })
    }

    /// Jira's JSON answer to GET `path`.
    pub fn get(&self, path: &str) -> Result<Value, Fail> {
        let request = self.asking(
            self.http.get(format!("{}{path}", self.site)),
            "application/json",
        );
        Self::json_of(&self.answer(request, TIMEOUT)?)
    }

    /// The text of GET `path` (the XML export).
    pub fn text(&self, path: &str, accept: &str) -> Result<String, Fail> {
        let request = self.asking(self.http.get(format!("{}{path}", self.site)), accept);
        let body = self.answer(request, LONG)?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    /// A search: JQL goes in a POST body, and it only reads.
    pub fn search(&self, body: &Value) -> Result<Value, Fail> {
        let request = self
            .asking(
                self.http
                    .post(format!("{}/rest/api/3/search/jql", self.site)),
                "application/json",
            )
            .json(body);
        Self::json_of(&self.answer(request, TIMEOUT)?)
    }
}

fn short(text: &str) -> String {
    text.chars().take(120).collect()
}

/// What an error body says is wrong, as one line: Jira's `errorMessages`, then each field's error.
fn detail_of(body: &[u8]) -> String {
    let Ok(said) = serde_json::from_slice::<Value>(body) else {
        return String::new();
    };
    let mut found: Vec<String> = said["errorMessages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one.as_str().map(String::from))
        .collect();
    if let Some(errors) = said["errors"].as_object() {
        found.extend(
            errors
                .iter()
                .map(|(name, why)| format!("{name}: {}", why.as_str().unwrap_or(""))),
        );
    }
    found.join("; ").chars().take(300).collect()
}

#[cfg(test)]
#[path = "tests/jiraapi.rs"]
mod tests;
