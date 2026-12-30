use std::sync::Arc;
use std::time::Duration;

use prw_core::reach::Reach;
use prw_core::slack::Fail;
use reqwest::blocking::Client;
use serde_json::Value;
use tracing::span::EnteredSpan;

use crate::httpbody::{self, BodyError, HttpBody};
use crate::httppool::{self, HttpPool};

const TIMEOUT: Duration = Duration::from_secs(20);
const DEFAULT_WAIT: u64 = 60;
const SETTINGS_HINT: &str = "paste a new token in Settings › Accounts";

pub(crate) struct SlackCall {
    kind: &'static str,
    page: Option<usize>,
}

impl SlackCall {
    pub(crate) fn of(kind: &'static str) -> Self {
        Self { kind, page: None }
    }

    pub(crate) fn page(self, number: usize) -> Self {
        Self {
            page: Some(number),
            ..self
        }
    }

    fn span(&self) -> EnteredSpan {
        tracing::info_span!(
            target: "spans",
            "slack.call",
            kind = self.kind,
            page = self.page.map(|n| n as u64),
            status = tracing::field::Empty,
            ok = tracing::field::Empty,
            why = tracing::field::Empty
        )
        .entered()
    }
}

pub(crate) struct SlackHttp {
    base: String,
    http: Arc<HttpPool>,
}

impl SlackHttp {
    pub(crate) fn new(base: &str) -> Self {
        let trimmed = base.trim().trim_end_matches('/').to_string();
        let https_only = !HttpBody::is_loopback_http(&trimmed);
        let http = Arc::new(HttpPool::new(move || {
            Client::builder()
                .https_only(https_only)
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(httppool::CONNECT_LIMIT)
                .pool_idle_timeout(httppool::IDLE_LIMIT)
                .timeout(Duration::from_secs(60))
                .build()
        }));
        Self {
            base: trimmed,
            http,
        }
    }

    pub(crate) fn post(&self, call: &SlackCall, token: &str) -> Result<Value, Fail> {
        let url = format!("{}/{}", self.base, call.kind);
        self.send(call, token, |client| client.post(&url))
    }

    pub(crate) fn get(
        &self,
        call: &SlackCall,
        token: &str,
        params: &[(&str, &str)],
    ) -> Result<Value, Fail> {
        let mut url =
            reqwest::Url::parse(&format!("{}/{}", self.base, call.kind)).map_err(|_| {
                Fail::Failed {
                    code: String::new(),
                    line: format!("invalid Slack URL for {}", call.kind),
                }
            })?;
        {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in params {
                pairs.append_pair(key, value);
            }
        }
        let target = url.to_string();
        self.send(call, token, |client| client.get(&target))
    }

    fn send(
        &self,
        call: &SlackCall,
        token: &str,
        build: impl Fn(&Client) -> reqwest::blocking::RequestBuilder,
    ) -> Result<Value, Fail> {
        let span = call.span();
        let client = self.http.client().map_err(|why| {
            Self::record(&span, None, false, Some("client"));
            Fail::Failed {
                code: String::new(),
                line: format!(
                    "the Slack client did not start: {}",
                    short(&why.to_string())
                ),
            }
        })?;
        let sent = build(&client)
            .bearer_auth(token)
            .header("Accept", "application/json")
            .timeout(TIMEOUT)
            .send()
            .map_err(|why| {
                let reason = reqwest_why(&why);
                Self::record(&span, None, false, Some(reason));
                let reach = if why.is_connect() {
                    Reach::Offline
                } else {
                    Reach::Lost
                };
                Fail::Network {
                    reach,
                    line: format!("no answer from Slack: {}", short(&why.to_string())),
                }
            })?;
        let status = sent.status().as_u16();
        let retry_after = parse_retry_after(sent.headers());
        let body = HttpBody::read_bytes(sent, httpbody::API_LIMIT).map_err(|why| match why {
            BodyError::TooLarge { limit } => {
                Self::record(&span, Some(status), false, Some("http"));
                Fail::Failed {
                    code: String::new(),
                    line: format!("Slack answer exceeded {limit} bytes"),
                }
            }
            BodyError::Read(ref err) => {
                let reason = if why.is_timeout() {
                    "timeout"
                } else {
                    "closed"
                };
                Self::record(&span, Some(status), false, Some(reason));
                Fail::Network {
                    reach: Reach::Lost,
                    line: format!("Slack answer was cut off: {}", short(&err.to_string())),
                }
            }
        })?;
        Self::parse_response(&span, status, retry_after, &body)
    }

    fn parse_response(
        span: &EnteredSpan,
        status: u16,
        retry_after: Option<u64>,
        body: &[u8],
    ) -> Result<Value, Fail> {
        if status == 429 {
            let wait = retry_after.unwrap_or(DEFAULT_WAIT);
            Self::record(span, Some(status), false, Some("limited"));
            return Err(Fail::Limited {
                wait,
                line: format!("Slack rate limit reached: wait {wait} s"),
            });
        }
        let Ok(parsed) = serde_json::from_slice::<Value>(body) else {
            Self::record(span, Some(status), false, Some("garbled"));
            let line = if (200..300).contains(&status) {
                "Slack answer is not JSON".to_string()
            } else {
                format!("Slack returned HTTP {status}")
            };
            return Err(Fail::Failed {
                code: String::new(),
                line,
            });
        };
        let Some(ok) = parsed["ok"].as_bool() else {
            Self::record(span, Some(status), false, Some("garbled"));
            return Err(Fail::Failed {
                code: String::new(),
                line: "Slack answer has no ok field".into(),
            });
        };
        if !ok {
            let fail = map_slack_error(&parsed);
            let why = match &fail {
                Fail::Limited { .. } => "limited",
                Fail::Refused(_) => "refused",
                Fail::Scope(_) => "scope",
                Fail::NoToken(_) | Fail::Network { .. } | Fail::Failed { .. } => "slack",
            };
            Self::record(span, Some(status), false, Some(why));
            return Err(fail);
        }
        if !(200..300).contains(&status) {
            Self::record(span, Some(status), false, Some("http"));
            return Err(Fail::Failed {
                code: String::new(),
                line: format!("Slack returned HTTP {status}"),
            });
        }
        Self::record(span, Some(status), true, None);
        Ok(parsed)
    }

    fn record(span: &EnteredSpan, status: Option<u16>, ok: bool, why: Option<&str>) {
        if let Some(code) = status {
            span.record("status", u64::from(code));
        }
        span.record("ok", ok);
        if let Some(why) = why {
            span.record("why", why);
        }
    }
}

fn map_slack_error(value: &Value) -> Fail {
    let code = value["error"].as_str().unwrap_or_default();
    match code {
        "invalid_auth" | "not_authed" | "token_revoked" | "token_expired" | "account_inactive" => {
            Fail::Refused(format!("Slack refused the token ({code}): {SETTINGS_HINT}"))
        }
        "missing_scope" | "not_allowed_token_type" => {
            let needed = value["needed"].as_str().unwrap_or_default();
            let line = if needed.is_empty() {
                format!("Slack token lacks a required scope ({code})")
            } else {
                format!("Slack token lacks scope {needed} ({code})")
            };
            Fail::Scope(line)
        }
        "ratelimited" => Fail::Limited {
            wait: DEFAULT_WAIT,
            line: format!("Slack rate limit reached: wait {DEFAULT_WAIT} s"),
        },
        other => Fail::Failed {
            code: other.to_string(),
            line: if other.is_empty() {
                "Slack returned an error".into()
            } else {
                format!("Slack returned {other}")
            },
        },
    }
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

fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    let value = headers.get(reqwest::header::RETRY_AFTER)?;
    let Ok(text) = value.to_str() else {
        return None;
    };
    let Ok(secs) = text.trim().parse::<u64>() else {
        return None;
    };
    Some(secs)
}

fn short(text: &str) -> String {
    text.chars().take(120).collect()
}
