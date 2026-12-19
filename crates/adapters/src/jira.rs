use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder};
use serde_json::Value;

use prw_core::config::Settings;
use prw_core::jira::{adf, Fail, Wrote};
use prw_core::reach::Reach;
use prw_types::clock;
use prw_types::computer::Computer;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;

mod call;
mod restboard;

use call::JiraCall;

pub use restboard::RestBoard;

const TIMEOUT: Duration = Duration::from_secs(20);
const LONG: Duration = Duration::from_secs(60);
const SEARCH: &str = "/rest/api/3/search/jql";

#[derive(Clone)]
struct Login {
    email: String,
    token: String,
}

fn credentials_file() -> Option<PathBuf> {
    Computer::user_dir().map(|home| home.join(".config").join("jira").join("credentials"))
}

pub fn forget() -> io::Result<()> {
    let Some(file) = credentials_file() else {
        return Ok(());
    };
    match fs::remove_file(file) {
        Ok(()) => Ok(()),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(why) => Err(why),
    }
}

fn saved() -> Option<Login> {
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

fn save(email: &str, token: &str) -> io::Result<PathBuf> {
    let file =
        credentials_file().ok_or_else(|| io::Error::other("the home folder is not known"))?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    write_login(&file, email, token)?;
    Ok(file)
}

fn write_login(file: &Path, email: &str, token: &str) -> io::Result<()> {
    let body = format!("JIRA_EMAIL={email}\nJIRA_TOKEN={token}\n");
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(file)?;
        out.set_permissions(fs::Permissions::from_mode(0o600))?;
        out.write_all(body.as_bytes())
    }
    #[cfg(not(unix))]
    fs::write(file, body)
}

const LOGIN_HINT: &str = "paste a token in Settings › Jira";

struct Jira {
    site: String,
    login: Login,
    http: Client,
}

struct JiraReply {
    status: u16,
    body: Vec<u8>,
}

struct JiraErr {
    status: Option<u16>,
    why: &'static str,
    fail: Fail,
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

    fn signed_in(state_dir: &StateDir) -> bool {
        !Self::site_of(state_dir).is_empty() && saved().is_some()
    }

    fn wants_login(state_dir: &StateDir) -> bool {
        !Self::site_of(state_dir).is_empty() && saved().is_none()
    }

    fn credentials(state_dir: &StateDir) -> Result<(String, Login), Fail> {
        let site = Self::site_of(state_dir);
        if site.is_empty() {
            return Err(Fail::NoSite(format!(
                "no Jira site: write it in Settings › Jira, then {LOGIN_HINT}"
            )));
        }
        let login =
            saved().ok_or_else(|| Fail::NoLogin(format!("no Jira login saved: {LOGIN_HINT}")))?;
        Ok((site, login))
    }

    fn client() -> Result<Client, Fail> {
        Client::builder()
            .timeout(LONG)
            .build()
            .map_err(|why| Fail::Failed {
                status: None,
                line: format!("the Jira client did not start: {why}"),
            })
    }

    fn with_client(site: &str, login: Login, http: Client) -> Self {
        let site = site.trim().trim_end_matches('/').to_string();
        Self { site, login, http }
    }

    fn site(&self) -> &str {
        &self.site
    }

    fn asking(&self, request: RequestBuilder, accept: &str) -> RequestBuilder {
        request
            .basic_auth(&self.login.email, Some(&self.login.token))
            .header("Accept", accept)
    }

    fn reqwest_why(why: &reqwest::Error) -> &'static str {
        if why.is_connect() {
            "connect"
        } else if why.is_timeout() {
            "timeout"
        } else {
            "closed"
        }
    }

    fn record_span(
        span: &tracing::span::EnteredSpan,
        status: Option<u16>,
        ok: bool,
        why: Option<&str>,
    ) {
        if let Some(code) = status {
            span.record("status", u64::from(code));
        }
        span.record("ok", ok);
        if let Some(why) = why {
            span.record("why", why);
        }
    }

    fn answer(
        &self,
        call: &JiraCall,
        request: RequestBuilder,
        limit: Duration,
    ) -> Result<Vec<u8>, Fail> {
        let span = call.span();
        match self.read_answer(request, limit) {
            Ok(reply) => {
                Self::record_span(&span, Some(reply.status), true, None);
                Ok(reply.body)
            }
            Err(err) => {
                Self::record_span(&span, err.status, false, Some(err.why));
                Err(err.fail)
            }
        }
    }

    fn answer_json(
        &self,
        call: &JiraCall,
        request: RequestBuilder,
        limit: Duration,
    ) -> Result<Value, Fail> {
        let span = call.span();
        let reply = match self.read_answer(request, limit) {
            Ok(reply) => reply,
            Err(err) => {
                Self::record_span(&span, err.status, false, Some(err.why));
                return Err(err.fail);
            }
        };
        match Self::json_of(&reply.body) {
            Ok(value) => {
                Self::record_span(&span, Some(reply.status), true, None);
                Ok(value)
            }
            Err(fail) => {
                Self::record_span(&span, Some(reply.status), false, Some("garbled"));
                Err(fail)
            }
        }
    }

    fn limit(default: Duration) -> Duration {
        std::env::var("PRW_JIRA_LIMIT_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(default, Duration::from_millis)
    }

    fn read_answer(&self, request: RequestBuilder, limit: Duration) -> Result<JiraReply, JiraErr> {
        let sent = request.timeout(Self::limit(limit)).send().map_err(|why| {
            let reach = if why.is_connect() {
                Reach::Offline
            } else {
                Reach::Lost
            };
            JiraErr {
                status: None,
                why: Self::reqwest_why(&why),
                fail: Fail::Network {
                    reach,
                    line: format!("no answer from {}: {}", self.site, short(&why.to_string())),
                },
            }
        })?;
        let code = sent.status().as_u16();
        let body = sent.bytes().map_err(|why| JiraErr {
            status: Some(code),
            why: if why.is_timeout() {
                "timeout"
            } else {
                "closed"
            },
            fail: Fail::Network {
                reach: Reach::Lost,
                line: format!(
                    "the answer from {} was cut off: {}",
                    self.site,
                    short(&why.to_string())
                ),
            },
        })?;
        let body = body.to_vec();
        if (200..300).contains(&code) {
            return Ok(JiraReply { status: code, body });
        }
        let mut line = format!("HTTP {code}");
        let detail = detail_of(&body);
        if !detail.is_empty() {
            line = format!("{line}: {detail}");
        }
        let fail = if code == 401 || code == 403 {
            Fail::Refused(format!("Jira refused the login ({line}): {LOGIN_HINT}"))
        } else {
            Fail::Failed {
                status: Some(code),
                line,
            }
        };
        Err(JiraErr {
            status: Some(code),
            why: "http",
            fail,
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

    fn get(&self, path: &str) -> Result<Value, Fail> {
        let request = self.asking(
            self.http.get(format!("{}{path}", self.site)),
            "application/json",
        );
        self.answer_json(&JiraCall::of("GET", path), request, TIMEOUT)
    }

    fn text(&self, path: &str, accept: &str) -> Result<String, Fail> {
        let request = self.asking(self.http.get(format!("{}{path}", self.site)), accept);
        let body = self.answer(&JiraCall::of("GET", path), request, LONG)?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    fn bytes(&self, path: &str) -> Result<Vec<u8>, Fail> {
        let request = self.asking(self.http.get(format!("{}{path}", self.site)), "*/*");
        self.answer(&JiraCall::of("GET", path), request, LONG)
    }

    fn search(&self, body: &Value, page: usize) -> Result<Value, Fail> {
        let request = self
            .asking(
                self.http.post(format!("{}{SEARCH}", self.site)),
                "application/json",
            )
            .json(body);
        self.answer_json(&JiraCall::of("POST", SEARCH).page(page), request, TIMEOUT)
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, Fail> {
        let request = self
            .asking(
                self.http.post(format!("{}{path}", self.site)),
                "application/json",
            )
            .json(body);
        self.answer_json(&JiraCall::of("POST", path), request, TIMEOUT)
    }

    fn put(&self, path: &str, body: &Value) -> Result<Value, Fail> {
        let request = self
            .asking(
                self.http.put(format!("{}{path}", self.site)),
                "application/json",
            )
            .json(body);
        self.answer_json(&JiraCall::of("PUT", path), request, TIMEOUT)
    }

    fn log_request(&self, key: &TicketKey, request: &Value) -> Result<Wrote, Fail> {
        if let Some(id) = self.logged(key, request)? {
            return Ok(Wrote::AlreadyThere(id));
        }
        let said = self.post(&format!("/rest/api/3/issue/{key}/worklog"), request)?;
        Ok(Wrote::Posted(
            said["id"].as_str().unwrap_or_default().to_string(),
        ))
    }

    fn logged(&self, key: &TicketKey, request: &Value) -> Result<Option<String>, Fail> {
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
#[path = "tests/jira.rs"]
mod tests;
