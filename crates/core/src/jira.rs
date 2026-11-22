//! The Jira adapter: Jira's REST API over HTTPS (reqwest with rustls), with timeouts. The site is `config.json`'s
//! `jira_site`; the work email and API token are what `prw jira login` saved in `~/.config/jira/credentials`, readable
//! only by you and never in `config.json`. Its stand-in in tests is the testkit's fake Jira, reached by an `http://`
//! site. The read side is `get`, `text` and `bytes`; the write side is `post` and `put`: every Jira write goes
//! through those two. `adf` is Jira's document format, and `log_work` (`worklog`) is the verb that logs time.
use crate::config::Settings;
use std::fmt;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder};
use serde_json::Value;

use crate::clock;
use crate::computer::Computer;
use crate::statedir::StateDir;

pub mod adf;
mod worklog;

pub use worklog::{Worklog, Wrote};

const TIMEOUT: Duration = Duration::from_secs(20);
const LONG: Duration = Duration::from_secs(60);

/// Your Jira email and API token.
pub struct Login {
    pub email: String,
    pub token: String,
}

/// Where `prw jira login` keeps the login.
pub fn credentials_file() -> Option<PathBuf> {
    Computer::user_dir().map(|home| home.join(".config").join("jira").join("credentials"))
}

/// The saved login; none while the file, the email or the token is missing.
pub fn saved() -> Option<Login> {
    let text = fs::read_to_string(credentials_file()?).ok()?;
    let value = |name: &str| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(key, _)| key.trim() == name)
            .map(|(_, value)| value.trim().trim_matches(['"', '\'']).to_string())
            .filter(|value| !value.is_empty())
    };
    Some(Login {
        email: value("JIRA_EMAIL")?,
        token: value("JIRA_TOKEN")?,
    })
}

/// Save the login where only you can read it.
pub fn save(email: &str, token: &str) -> io::Result<PathBuf> {
    let file =
        credentials_file().ok_or_else(|| io::Error::other("the home folder is not known"))?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let body = format!("JIRA_EMAIL={email}\nJIRA_TOKEN={token}\n");
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&file)?;
        out.write_all(body.as_bytes())?;
    }
    #[cfg(not(unix))]
    fs::write(&file, body)?;
    Ok(file)
}

/// Why a Jira call did not give its answer.
#[derive(Debug)]
pub enum Fail {
    /// No site or no login: say to run `prw jira login`.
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

impl Fail {
    /// Whether Jira's answer found `field` wrong and nothing else, as in "HTTP 400: assignee: Please select a valid
    /// user.". An answer that also names another field is not about `field` alone.
    pub fn about(&self, field: &str) -> bool {
        let Fail::Failed { line, .. } = self else {
            return false;
        };
        let prefix = format!("{field}: ");
        line.split_once(": ").is_some_and(|(_, found)| {
            let mut found = found.split("; ").peekable();
            found.peek().is_some() && found.all(|one| one.starts_with(&prefix))
        })
    }

    /// The HTTP status Jira gave, when it gave one.
    pub fn status(&self) -> Option<u16> {
        match self {
            Fail::Refused(_) => Some(401),
            Fail::Failed { status, .. } => *status,
            Fail::NoLogin(_) => None,
        }
    }
}

pub const LOGIN_HINT: &str = "run `prw jira login`";

pub struct Jira {
    site: String,
    login: Login,
    http: Client,
}

impl Jira {
    fn site_of(state_dir: &StateDir) -> String {
        Settings::of(state_dir)
            .setting("jira_site")
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_end_matches('/')
            .to_string()
    }

    /// Whether Jira is signed in: a non-empty `jira_site` in settings and a saved login.
    pub fn signed_in(state_dir: &StateDir) -> bool {
        !Self::site_of(state_dir).is_empty() && saved().is_some()
    }

    /// Whether Jira is in use but not signed in: a `jira_site` is set and no login is saved.
    pub fn wants_login(state_dir: &StateDir) -> bool {
        !Self::site_of(state_dir).is_empty() && saved().is_none()
    }

    /// Jira for the config's site and the saved login.
    pub fn open(state_dir: &StateDir) -> Result<Jira, Fail> {
        let site = Self::site_of(state_dir);
        if site.is_empty() {
            return Err(Fail::NoLogin(
                "no Jira site: set jira_site in Settings, then run `prw jira login`".into(),
            ));
        }
        let login =
            saved().ok_or_else(|| Fail::NoLogin(format!("no Jira login saved: {LOGIN_HINT}")))?;
        Self::with(&site, login)
    }

    /// Jira for `site` and a login that is not saved (yet): what Settings' Test asks with.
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

    /// Who the login belongs to: the name Jira shows, else the address, else "token works".
    pub fn me(&self) -> Result<String, Fail> {
        let body = self.get("/rest/api/3/myself")?;
        Ok(["displayName", "emailAddress"]
            .iter()
            .find_map(|key| body[*key].as_str().filter(|name| !name.is_empty()))
            .unwrap_or("token works")
            .to_string())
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

    /// The bytes of GET `path` (an attachment).
    pub fn bytes(&self, path: &str) -> Result<Vec<u8>, Fail> {
        let request = self.asking(self.http.get(format!("{}{path}", self.site)), "*/*");
        self.answer(request, LONG)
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

    /// Write side: POST `body` as JSON to `path`.
    pub fn post(&self, path: &str, body: &Value) -> Result<Value, Fail> {
        let request = self
            .asking(
                self.http.post(format!("{}{path}", self.site)),
                "application/json",
            )
            .json(body);
        Self::json_of(&self.answer(request, TIMEOUT)?)
    }

    /// Write side: PUT `body` as JSON to `path`.
    pub fn put(&self, path: &str, body: &Value) -> Result<Value, Fail> {
        let request = self
            .asking(
                self.http.put(format!("{}{path}", self.site)),
                "application/json",
            )
            .json(body);
        Self::json_of(&self.answer(request, TIMEOUT)?)
    }

    /// Posts `work` on `key`, unless a worklog with the same start and words is there: Jira has no key to make a
    /// repeat safe.
    pub fn log_work(&self, key: &str, work: &Worklog) -> Result<Wrote, Fail> {
        self.log_request(key, &work.body())
    }

    /// `log_work` for a request that is already built: a `Worklog::body` whose comment has its mentions filled.
    pub fn log_request(&self, key: &str, request: &Value) -> Result<Wrote, Fail> {
        if let Some(id) = self.logged(key, request)? {
            return Ok(Wrote::AlreadyThere(id));
        }
        let said = self.post(&format!("/rest/api/3/issue/{key}/worklog"), request)?;
        Ok(Wrote::Posted(
            said["id"].as_str().unwrap_or_default().to_string(),
        ))
    }

    /// The id of a worklog on `key` that begins when the request's begins and says the same words: the time is there.
    fn logged(&self, key: &str, request: &Value) -> Result<Option<String>, Fail> {
        let listed = self.get(&format!("/rest/api/3/issue/{key}/worklog"))?;
        let (began, words) = (
            request["started"].as_str().and_then(instant),
            adf::plain(&request["comment"]),
        );
        Ok(listed["worklogs"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["started"].as_str().and_then(instant) == began
                    && adf::plain(&one["comment"]).trim() == words.trim()
            })
            .map(|one| one["id"].as_str().unwrap_or_default().to_string()))
    }
}

/// The instant of a Jira time (`2026-11-04T10:00:00.000+0100`), whatever zone Jira shows it in.
fn instant(text: &str) -> Option<i64> {
    let secs = clock::parse(&format!("{}Z", text.get(..19)?))?;
    let zone = text.get(23..)?;
    let (sign, digits) = match zone.split_at_checked(1)? {
        ("+", digits) => (1, digits),
        ("-", digits) => (-1, digits),
        _ => return None,
    };
    let (hours, minutes): (i64, i64) = (
        digits.get(..2)?.parse().ok()?,
        digits.get(2..4)?.parse().ok()?,
    );
    Some(secs - sign * (hours * 3600 + minutes * 60))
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
