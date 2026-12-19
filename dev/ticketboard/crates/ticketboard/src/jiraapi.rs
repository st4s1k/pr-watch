use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder};
use serde_json::Value;

use crate::config::{home, Config};
use crate::process;

const TIMEOUT: Duration = Duration::from_secs(20);
const LONG: Duration = Duration::from_secs(60);

const PLACES: [&str; 9] = [
    "/Applications/PR Watch (Dev).app/Contents/Resources/pr-watch/bin/ticket-workflow",
    "/Applications/PR Watch Plus.app/Contents/Resources/pr-watch/bin/ticket-workflow",
    "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow",
    "/opt/homebrew/bin/ticket-workflow",
    "/usr/local/bin/ticket-workflow",
    "C:\\Program Files\\PR Watch (Dev)\\bin\\ticket-workflow.exe",
    "C:\\Program Files\\PR Watch Plus\\bin\\ticket-workflow.exe",
    "C:\\Program Files\\PR Watch\\bin\\ticket-workflow.exe",
    "C:\\Program Files\\PR Watch\\ticket-workflow.exe",
];

pub const NO_LOGIN: &str =
    "no Jira login: run ticket-workflow jira login or save it in Settings › Jira";
const LOGIN_HINT: &str =
    "check your Jira login in Settings › Jira or run ticket-workflow jira login";

pub struct Login {
    pub email: String,
    pub token: String,
}

struct Credentials {
    site: Option<String>,
    email: Option<String>,
    token: Option<String>,
}

impl Credentials {
    fn read(program: &Path) -> Result<Credentials, Fail> {
        let mut command = Command::new(program);
        command.args(["jira", "credential"]);
        let text = process::run(command, "ticket-workflow", TIMEOUT)
            .map_err(|_| Fail::NoLogin(NO_LOGIN.into()))?;
        Ok(Self::parse(&text))
    }

    fn parse(text: &str) -> Credentials {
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

fn find_program() -> Option<PathBuf> {
    let local = home().join(".local").join("bin").join("ticket-workflow");
    if local.is_file() {
        return Some(local);
    }
    process::find("ticket-workflow", &PLACES)
}

#[derive(Debug)]
pub enum Fail {
    NoLogin(String),
    Refused(String),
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
    pub fn open(config: &Config) -> Result<Jira, Fail> {
        let program = find_program().ok_or_else(|| Fail::NoLogin(NO_LOGIN.into()))?;
        Self::open_with(&program, config)
    }

    pub fn open_with(program: &Path, config: &Config) -> Result<Jira, Fail> {
        let saved = Credentials::read(program)?;
        let site = saved.site.unwrap_or_else(|| config.jira_site.clone());
        match (saved.email, saved.token) {
            (Some(email), Some(token)) if !site.is_empty() => {
                Self::with(&site, Login { email, token })
            }
            _ => Err(Fail::NoLogin(NO_LOGIN.into())),
        }
    }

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

    pub fn get(&self, path: &str) -> Result<Value, Fail> {
        let request = self.asking(
            self.http.get(format!("{}{path}", self.site)),
            "application/json",
        );
        Self::json_of(&self.answer(request, TIMEOUT)?)
    }

    pub fn text(&self, path: &str, accept: &str) -> Result<String, Fail> {
        let request = self.asking(self.http.get(format!("{}{path}", self.site)), accept);
        let body = self.answer(request, LONG)?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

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
