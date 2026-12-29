use std::sync::Arc;
use std::time::Duration;

use reqwest::blocking::{Client, RequestBuilder};
use serde_json::Value;

use crate::httpbody::{self, BodyError, HttpBody};
use crate::httppool::{self, HttpPool};
use crate::keychain::{jira::KeptJira, Keychain};
use prw_core::config::Settings;
use prw_core::jira::{adf, Fail, Wrote};
use prw_core::reach::Reach;
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;

mod call;
mod restboard;

use call::JiraCall;

pub use restboard::RestBoard;

const TIMEOUT: Duration = Duration::from_secs(20);
const LONG: Duration = Duration::from_secs(60);
const MAX_REDIRECTS: usize = 5;
const SEARCH: &str = "/rest/api/3/search/jql";

#[derive(Clone)]
struct Login {
    email: String,
    token: String,
}

const LOGIN_HINT: &str = "paste a token in Settings › Accounts";

struct Jira {
    site: String,
    login: Login,
    http: Arc<HttpPool>,
}

struct JiraReply {
    status: u16,
    body: Vec<u8>,
}

enum Hop {
    Reply(JiraReply),
    Redirect { status: u16, location: String },
}

impl Hop {
    fn into_reply(self) -> Result<JiraReply, JiraErr> {
        match self {
            Self::Reply(reply) => Ok(reply),
            Self::Redirect { status, .. } => Err(JiraErr {
                status: Some(status),
                why: "http",
                fail: Fail::Failed {
                    status: Some(status),
                    line: format!("HTTP {status}"),
                },
            }),
        }
    }
}

struct JiraErr {
    status: Option<u16>,
    why: &'static str,
    fail: Fail,
}

impl Jira {
    fn saved(state_dir: &StateDir) -> Result<Option<KeptJira>, Fail> {
        Keychain::in_dir(state_dir)
            .get_jira()
            .map_err(|why| Fail::Failed {
                status: None,
                line: format!("the keychain did not give the Jira login: {why}"),
            })
    }

    fn site_of(state_dir: &StateDir) -> String {
        Settings::of(state_dir)
            .setting("jira_site")
            .as_str()
            .unwrap_or("")
            .trim()
            .trim_end_matches('/')
            .to_string()
    }

    fn check_site(site: &str) -> Result<String, Fail> {
        let trimmed = site.trim().trim_end_matches('/');
        let parsed = reqwest::Url::parse(trimmed).map_err(|_| Fail::Failed {
            status: None,
            line: format!("Jira site must use https://: {trimmed}"),
        })?;
        let allowed = match parsed.scheme() {
            "https" => parsed.host_str().is_some(),
            "http" => HttpBody::is_loopback_host(parsed.host_str()),
            _ => false,
        };
        if !allowed {
            return Err(Fail::Failed {
                status: None,
                line: format!("Jira site must use https://: {trimmed}"),
            });
        }
        Ok(trimmed.to_string())
    }

    fn credentials(state_dir: &StateDir) -> Result<(String, Login), Fail> {
        let site = Self::site_of(state_dir);
        if site.is_empty() {
            return Err(Fail::NoSite(format!(
                "no Jira site: write it in Settings › Accounts, then {LOGIN_HINT}"
            )));
        }
        let site = Self::check_site(&site)?;
        let kept = Self::saved(state_dir)?
            .ok_or_else(|| Fail::NoLogin(format!("no Jira login saved: {LOGIN_HINT}")))?;
        Ok((
            site,
            Login {
                email: kept.login.email,
                token: kept.login.token,
            },
        ))
    }

    fn client(https_only: bool) -> Result<Client, reqwest::Error> {
        Client::builder()
            .https_only(https_only)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(httppool::CONNECT_LIMIT)
            .pool_idle_timeout(httppool::IDLE_LIMIT)
            .timeout(LONG)
            .build()
    }

    fn pool() -> Arc<HttpPool> {
        Arc::new(HttpPool::new(|| Self::client(true)))
    }

    fn loopback_pool() -> Arc<HttpPool> {
        Arc::new(HttpPool::new(|| Self::client(false)))
    }

    #[cfg(test)]
    fn pool_for(site: &str) -> Arc<HttpPool> {
        if HttpBody::is_loopback_http(site) {
            Self::loopback_pool()
        } else {
            Self::pool()
        }
    }

    fn http_client(&self) -> Result<Client, Fail> {
        self.http.client().map_err(|why| Fail::Failed {
            status: None,
            line: format!("the Jira client did not start: {why}"),
        })
    }

    fn with_pool(site: &str, login: Login, http: Arc<HttpPool>) -> Result<Self, Fail> {
        let site = Self::check_site(site)?;
        Ok(Self { site, login, http })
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
        if why.is_builder() {
            "http"
        } else if why.is_connect() {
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

    fn finish_bytes(call: &JiraCall, result: Result<JiraReply, JiraErr>) -> Result<Vec<u8>, Fail> {
        let span = call.span();
        match result {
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

    fn finish_json(call: &JiraCall, result: Result<JiraReply, JiraErr>) -> Result<Value, Fail> {
        let span = call.span();
        let reply = match result {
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

    #[cfg(test)]
    fn answer(
        &self,
        call: &JiraCall,
        request: RequestBuilder,
        limit: Duration,
    ) -> Result<Vec<u8>, Fail> {
        Self::finish_bytes(call, self.read_answer(request, limit, httpbody::API_LIMIT))
    }

    fn read_get_hop(
        &self,
        build: impl Fn(&Client) -> RequestBuilder,
        limit: Duration,
        max_bytes: u64,
        follow_redirects: bool,
    ) -> Result<Hop, JiraErr> {
        let client = self.http_client().map_err(|fail| JiraErr {
            status: None,
            why: "client",
            fail,
        })?;
        match self.read_hop(build(&client), limit, max_bytes, follow_redirects) {
            Ok(hop) => Ok(hop),
            Err(err) if matches!(err.why, "closed" | "timeout") => {
                self.http.reset();
                let fresh = self.http_client().map_err(|fail| JiraErr {
                    status: None,
                    why: "client",
                    fail,
                })?;
                self.read_hop(build(&fresh), limit, max_bytes, follow_redirects)
            }
            Err(err) => Err(err),
        }
    }

    fn read_get(
        &self,
        build: impl Fn(&Client) -> RequestBuilder,
        limit: Duration,
        max_bytes: u64,
    ) -> Result<JiraReply, JiraErr> {
        self.read_get_hop(build, limit, max_bytes, false)?
            .into_reply()
    }

    fn answer_get(
        &self,
        call: &JiraCall,
        build: impl Fn(&Client) -> RequestBuilder,
        limit: Duration,
        max_bytes: u64,
    ) -> Result<Vec<u8>, Fail> {
        Self::finish_bytes(call, self.read_get(build, limit, max_bytes))
    }

    fn answer_get_json(
        &self,
        call: &JiraCall,
        build: impl Fn(&Client) -> RequestBuilder,
        limit: Duration,
    ) -> Result<Value, Fail> {
        Self::finish_json(call, self.read_get(build, limit, httpbody::API_LIMIT))
    }

    fn answer_json(
        &self,
        call: &JiraCall,
        request: RequestBuilder,
        limit: Duration,
    ) -> Result<Value, Fail> {
        Self::finish_json(call, self.read_answer(request, limit, httpbody::API_LIMIT))
    }

    fn limit(default: Duration) -> Duration {
        std::env::var("PRW_JIRA_LIMIT_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(default, Duration::from_millis)
    }

    fn read_answer(
        &self,
        request: RequestBuilder,
        limit: Duration,
        max_bytes: u64,
    ) -> Result<JiraReply, JiraErr> {
        self.read_hop(request, limit, max_bytes, false)?
            .into_reply()
    }

    fn redirect_location(
        &self,
        sent: &reqwest::blocking::Response,
        code: u16,
        follow_redirects: bool,
    ) -> Result<Option<String>, JiraErr> {
        if !follow_redirects || !is_redirect(code) {
            return Ok(None);
        }
        let Some(value) = sent.headers().get(reqwest::header::LOCATION) else {
            return Ok(None);
        };
        value
            .to_str()
            .map(|s| Some(s.to_owned()))
            .map_err(|_| JiraErr {
                status: Some(code),
                why: "http",
                fail: Fail::Failed {
                    status: Some(code),
                    line: format!("invalid redirect Location from {}", self.site),
                },
            })
    }

    fn read_hop(
        &self,
        request: RequestBuilder,
        limit: Duration,
        max_bytes: u64,
        follow_redirects: bool,
    ) -> Result<Hop, JiraErr> {
        let sent = request.timeout(Self::limit(limit)).send().map_err(|why| {
            if why.is_builder() {
                return JiraErr {
                    status: None,
                    why: "http",
                    fail: Fail::Failed {
                        status: None,
                        line: format!(
                            "refused request to {}: {}",
                            self.site,
                            short(&why.to_string())
                        ),
                    },
                };
            }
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
        let location = self.redirect_location(&sent, code, follow_redirects)?;
        let body = HttpBody::read_bytes(sent, max_bytes).map_err(|why| match why {
            BodyError::TooLarge { limit } => JiraErr {
                status: Some(code),
                why: "http",
                fail: Fail::Failed {
                    status: Some(code),
                    line: format!("the answer from {} exceeded {limit} bytes", self.site),
                },
            },
            BodyError::Read(ref err) => JiraErr {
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
                        short(&err.to_string())
                    ),
                },
            },
        })?;
        if (200..300).contains(&code) {
            return Ok(Hop::Reply(JiraReply { status: code, body }));
        }
        if let Some(location) = location {
            return Ok(Hop::Redirect {
                status: code,
                location,
            });
        }
        Err(http_error(code, &body))
    }

    fn resolve_redirect(
        &self,
        current: &reqwest::Url,
        location: &str,
        status: u16,
    ) -> Result<reqwest::Url, JiraErr> {
        let next = current.join(location).map_err(|_| JiraErr {
            status: Some(status),
            why: "http",
            fail: Fail::Failed {
                status: Some(status),
                line: format!("invalid redirect Location from {}", self.site),
            },
        })?;
        let allowed = match next.scheme() {
            "https" => next.host_str().is_some(),
            "http" => {
                HttpBody::is_loopback_http(&self.site) && HttpBody::is_loopback_http(next.as_str())
            }
            _ => false,
        };
        if !allowed {
            return Err(JiraErr {
                status: Some(status),
                why: "http",
                fail: Fail::Failed {
                    status: Some(status),
                    line: format!("refused redirect to non-HTTPS URL: {next}"),
                },
            });
        }
        Ok(next)
    }

    fn read_bytes_following(
        &self,
        path: &str,
        limit: Duration,
        max_bytes: u64,
    ) -> Result<JiraReply, JiraErr> {
        let site_url = reqwest::Url::parse(&self.site).map_err(|_| JiraErr {
            status: None,
            why: "http",
            fail: Fail::Failed {
                status: None,
                line: format!("invalid Jira site URL: {}", self.site),
            },
        })?;
        let mut current =
            reqwest::Url::parse(&format!("{}{path}", self.site)).map_err(|_| JiraErr {
                status: None,
                why: "http",
                fail: Fail::Failed {
                    status: None,
                    line: format!("invalid Jira URL: {}{path}", self.site),
                },
            })?;
        let mut hops = 0;
        loop {
            let with_auth = same_origin(&site_url, &current);
            let url = current.as_str().to_string();
            match self.read_get_hop(
                |client| {
                    let req = client.get(&url);
                    if with_auth {
                        self.asking(req, "*/*")
                    } else {
                        req.header("Accept", "*/*")
                    }
                },
                limit,
                max_bytes,
                true,
            )? {
                Hop::Reply(reply) => return Ok(reply),
                Hop::Redirect { status, location } => {
                    if hops >= MAX_REDIRECTS {
                        return Err(JiraErr {
                            status: Some(status),
                            why: "http",
                            fail: Fail::Failed {
                                status: Some(status),
                                line: format!("too many redirects from {}", self.site),
                            },
                        });
                    }
                    hops += 1;
                    current = self.resolve_redirect(&current, &location, status)?;
                }
            }
        }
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
        let url = format!("{}{path}", self.site);
        self.answer_get_json(
            &JiraCall::of("GET", path),
            |client| self.asking(client.get(&url), "application/json"),
            TIMEOUT,
        )
    }

    fn text(&self, path: &str, accept: &str) -> Result<String, Fail> {
        let url = format!("{}{path}", self.site);
        let body = self.answer_get(
            &JiraCall::of("GET", path),
            |client| self.asking(client.get(&url), accept),
            LONG,
            httpbody::API_LIMIT,
        )?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    fn bytes(&self, path: &str) -> Result<Vec<u8>, Fail> {
        Self::finish_bytes(
            &JiraCall::of("GET", path),
            self.read_bytes_following(path, LONG, httpbody::DOWNLOAD_LIMIT),
        )
    }

    fn search(&self, body: &Value, page: usize) -> Result<Value, Fail> {
        let client = self.http_client()?;
        let request = self
            .asking(
                client.post(format!("{}{SEARCH}", self.site)),
                "application/json",
            )
            .json(body);
        self.answer_json(&JiraCall::of("POST", SEARCH).page(page), request, TIMEOUT)
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, Fail> {
        let client = self.http_client()?;
        let request = self
            .asking(
                client.post(format!("{}{path}", self.site)),
                "application/json",
            )
            .json(body);
        self.answer_json(&JiraCall::of("POST", path), request, TIMEOUT)
    }

    fn put(&self, path: &str, body: &Value) -> Result<Value, Fail> {
        let client = self.http_client()?;
        let request = self
            .asking(
                client.put(format!("{}{path}", self.site)),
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

fn http_error(code: u16, body: &[u8]) -> JiraErr {
    let mut line = format!("HTTP {code}");
    let detail = detail_of(body);
    if !detail.is_empty() {
        line = format!("{line}: {detail}");
    }
    let fail = if code == 401 {
        Fail::Refused(format!("Jira refused the login ({line}): {LOGIN_HINT}"))
    } else {
        Fail::Failed {
            status: Some(code),
            line,
        }
    };
    JiraErr {
        status: Some(code),
        why: "http",
        fail,
    }
}

fn is_redirect(code: u16) -> bool {
    matches!(code, 301 | 302 | 303 | 307 | 308)
}

fn same_origin(a: &reqwest::Url, b: &reqwest::Url) -> bool {
    a.scheme() == b.scheme()
        && a.host() == b.host()
        && a.port_or_known_default() == b.port_or_known_default()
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
