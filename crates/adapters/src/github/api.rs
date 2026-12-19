use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use reqwest::header::HeaderMap;
use serde_json::{json, Value};

use super::call::Call;
use crate::keychain::Keychain;
use prw_core::process::{self, Failed};
use prw_core::reach::Reach;
use prw_core::HostError;
use prw_types::statedir::StateDir;

const REASON: usize = 300;
const PAGES: usize = 100;
const UPLOADS: &str = "https://uploads.github.com";
pub const CONNECT_LIMIT: Duration = Duration::from_secs(4);
const RETRY_WAITS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];

pub(super) struct Api {
    client: Client,
    sleep: Arc<dyn Fn(Duration) + Send + Sync>,
    away: Mutex<HashSet<String>>,
    state_dir: Option<StateDir>,
}

struct SendErr {
    status: Option<u16>,
    why: &'static str,
    failed: Failed,
}

pub(super) struct Answer {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: String,
}

impl Answer {
    pub fn etag(&self) -> Option<String> {
        self.headers.get("etag")?.to_str().ok().map(String::from)
    }

    pub fn next_link(&self) -> Option<String> {
        let mut rest = self.headers.get("link")?.to_str().ok()?;
        while !rest.is_empty() {
            let trimmed = rest.trim_start();
            let Some(after_open) = trimmed.strip_prefix('<') else {
                let (_, tail) = split_link_params(trimmed);
                rest = tail;
                continue;
            };
            let (target, after_close) = after_open.split_once('>')?;
            let (params, tail) = split_link_params(after_close);
            let is_next = params.split(';').skip(1).any(|param| {
                let trimmed = param.trim();
                trimmed.eq_ignore_ascii_case("rel=\"next\"")
                    || trimmed.eq_ignore_ascii_case("rel=next")
            });
            if is_next && !target.trim().is_empty() {
                return Some(target.trim().to_string());
            }
            rest = tail;
        }
        None
    }

    pub fn scopes(&self) -> Option<Vec<String>> {
        let line = self.headers.get("x-oauth-scopes")?.to_str().ok()?;
        Some(
            line.split(',')
                .map(|scope| scope.trim().to_string())
                .filter(|scope| !scope.is_empty())
                .collect(),
        )
    }

    pub fn ok(self) -> Result<Answer, Failed> {
        match self.status {
            304 => Err(Failed::Said(HostError::status_line("Not Modified", 304))),
            400.. => {
                let said = serde_json::from_str::<Value>(&self.body)
                    .ok()
                    .and_then(|body| body["message"].as_str().map(String::from))
                    .unwrap_or_else(|| self.body.trim().chars().take(REASON).collect());
                let low = said.to_lowercase();
                let turned = matches!(self.status, 401 | 429 | 500..=599)
                    || low.contains("rate limit")
                    || low.contains("try again");
                let line = HostError::status_line(&said, self.status);
                if turned {
                    Err(Failed::Reach {
                        reach: Reach::Turned,
                        why: line,
                    })
                } else {
                    Err(Failed::Said(line))
                }
            }
            _ => Ok(self),
        }
    }
}

impl Api {
    pub fn new() -> Result<Api, Failed> {
        Self::with_connect_timeout(CONNECT_LIMIT)
    }

    pub fn in_dir(state_dir: &StateDir) -> Result<Api, Failed> {
        let mut api = Self::with_connect_timeout(CONNECT_LIMIT)?;
        api.state_dir = Some(state_dir.clone());
        Ok(api)
    }

    pub fn state_dir(&self) -> Option<&StateDir> {
        self.state_dir.as_ref()
    }

    fn token(&self, host: &str) -> Option<String> {
        Keychain::for_optional(self.state_dir.as_ref()).get_github(host)
    }

    pub(super) fn with_connect_timeout(limit: Duration) -> Result<Api, Failed> {
        let client = Client::builder()
            .user_agent("prw")
            .connect_timeout(limit)
            .build()
            .map_err(|why| Failed::Said(format!("the HTTPS client cannot start: {why}")))?;
        Ok(Api {
            client,
            sleep: Arc::new(|wait| std::thread::sleep(prw_types::clock::real(wait.as_secs_f64()))),
            away: Mutex::default(),
            state_dir: None,
        })
    }

    #[cfg(test)]
    pub(super) fn with_sleep(mut self, sleep: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        self.sleep = Arc::new(sleep);
        self
    }

    pub fn base(host: &str) -> String {
        if let Ok(base) = std::env::var("PRW_GITHUB_API") {
            return base.trim_end_matches('/').to_string();
        }
        if host.is_empty() || host == "github.com" {
            "https://api.github.com".into()
        } else {
            format!("https://{host}/api/v3")
        }
    }

    pub fn graphql_url(host: &str) -> String {
        if let Ok(base) = std::env::var("PRW_GITHUB_API") {
            return format!("{}/graphql", base.trim_end_matches('/'));
        }
        if host.is_empty() || host == "github.com" {
            "https://api.github.com/graphql".into()
        } else {
            format!("https://{host}/api/graphql")
        }
    }

    pub fn token_goes_to(host: &str, url: &str) -> bool {
        let Ok(target) = reqwest::Url::parse(url) else {
            return false;
        };
        let is_target = |address: &str| {
            reqwest::Url::parse(address).is_ok_and(|own| own.origin() == target.origin())
        };
        is_target(&Self::base(host))
            || (std::env::var_os("PRW_GITHUB_API").is_none()
                && (host.is_empty() || host == "github.com")
                && is_target(UPLOADS))
    }

    pub fn url(host: &str, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") {
            path.into()
        } else {
            format!("{}/{}", Self::base(host), path.trim_start_matches('/'))
        }
    }

    pub fn get(&self, host: &str, path: &str, limit: Duration) -> Result<Answer, Failed> {
        self.fetch(host, self.token(host).as_deref(), &Call::get(path, limit))
    }

    pub fn read(&self, host: &str, path: &str, limit: Duration) -> Result<String, Failed> {
        Ok(self.get(host, path, limit)?.ok()?.body)
    }

    pub fn read_with(
        &self,
        host: &str,
        path: &str,
        headers: &[(&'static str, &str)],
        limit: Duration,
    ) -> Result<Answer, Failed> {
        let call = headers
            .iter()
            .fold(Call::get(path, limit), |call, (name, value)| {
                call.header(name, *value)
            });
        self.fetch(host, self.token(host).as_deref(), &call)?.ok()
    }

    pub fn write(
        &self,
        host: &str,
        method: &'static str,
        path: &str,
        json: Option<Value>,
        limit: Duration,
    ) -> Result<String, Failed> {
        Ok(self
            .fetch(
                host,
                self.token(host).as_deref(),
                &Call::write(method, path, json, limit),
            )?
            .ok()?
            .body)
    }

    pub fn read_bytes(
        &self,
        host: &str,
        path: &str,
        headers: &[(&'static str, &str)],
        limit: Duration,
    ) -> Result<Vec<u8>, Failed> {
        let call = headers
            .iter()
            .fold(Call::get(path, limit), |call, (name, value)| {
                call.header(name, *value)
            });
        let limit = Self::limit(&call);
        let what = format!("{} {}", call.method, endpoint(&call.path));
        let span = tracing::info_span!(
            target: "spans",
            "github.download",
            what = what.as_str(),
            status = tracing::field::Empty,
            ok = tracing::field::Empty,
            why = tracing::field::Empty
        )
        .entered();
        match self.send_bytes(host, self.token(host).as_deref(), &call, limit) {
            Ok((status, bytes)) => {
                Self::record_span(&span, Some(status), true, None);
                Ok(bytes)
            }
            Err(err) => {
                let good = err.status == Some(304);
                let why = if good { None } else { Some(err.why) };
                Self::record_span(&span, err.status, good, why);
                Err(err.failed)
            }
        }
    }

    pub fn pages(&self, host: &str, path: &str, limit: Duration) -> Result<Vec<Value>, Failed> {
        let mut all = Vec::new();
        let mut url = Self::url(host, path);
        for _ in 0..PAGES {
            let answer = self
                .fetch(host, self.token(host).as_deref(), &Call::get(&url, limit))?
                .ok()?;
            let next = answer.next_link();
            let page: Vec<Value> = serde_json::from_str(&answer.body)
                .map_err(|why| Failed::Said(format!("GitHub's page is no JSON array: {why}")))?;
            all.extend(page);
            let Some(next) = next.and_then(|link| reqwest::Url::parse(&url).ok()?.join(&link).ok())
            else {
                break;
            };
            url = next.into();
        }
        Ok(all)
    }

    pub fn graphql(
        &self,
        host: &str,
        query: &str,
        variables: &Value,
        limit: Duration,
    ) -> Result<String, Failed> {
        let call = Call::post(
            &Self::graphql_url(host),
            json!({"query": query, "variables": variables}),
            limit,
        );
        self.post_graphql(host, self.token(host).as_deref(), &call)
    }

    pub fn mutate(
        &self,
        host: &str,
        query: &str,
        variables: &Value,
        limit: Duration,
    ) -> Result<String, Failed> {
        let call = Call::mutate(
            &Self::graphql_url(host),
            json!({"query": query, "variables": variables}),
            limit,
        );
        self.post_graphql(host, self.token(host).as_deref(), &call)
    }

    fn post_graphql(&self, host: &str, token: Option<&str>, call: &Call) -> Result<String, Failed> {
        let limit = Self::limit(call);
        let what = format!("{} {}", call.method, endpoint(&call.path));
        let span = tracing::info_span!(
            target: "spans",
            "github.call",
            what = what.as_str(),
            status = tracing::field::Empty,
            ok = tracing::field::Empty,
            why = tracing::field::Empty,
            tries = tracing::field::Empty
        )
        .entered();
        let (result, tries) = self.send_with_retry(host, token, call, limit);
        span.record("tries", tries);
        let answer = match result {
            Ok(answer) => answer,
            Err(err) => {
                Self::record_span(&span, err.status, false, Some(err.why));
                return Err(err.failed);
            }
        };
        let status = answer.status;
        if let Some(messages) = Self::graphql_errors(&answer.body) {
            if Self::is_good_status(status) {
                Self::record_span(&span, Some(status), false, Some("graphql"));
                let line = format!("GraphQL: {messages}");
                if messages.to_lowercase().contains("rate limit") {
                    return Err(Failed::Reach {
                        reach: Reach::Turned,
                        why: line,
                    });
                }
                return Err(Failed::Said(line));
            }
        }
        let good = Self::is_good_status(status);
        Self::record_span(&span, Some(status), good, (!good).then_some("http"));
        Ok(answer.ok()?.body)
    }

    fn graphql_errors(body: &str) -> Option<String> {
        serde_json::from_str::<Value>(body).ok().and_then(|body| {
            let errors = body["errors"].as_array().filter(|list| !list.is_empty())?;
            let messages: Vec<&str> = errors
                .iter()
                .filter_map(|one| one["message"].as_str())
                .collect();
            Some(messages.join(", "))
        })
    }

    pub fn fetch(&self, host: &str, token: Option<&str>, call: &Call) -> Result<Answer, Failed> {
        let limit = Self::limit(call);
        let what = format!("{} {}", call.method, endpoint(&call.path));
        let span = tracing::info_span!(
            target: "spans",
            "github.call",
            what = what.as_str(),
            status = tracing::field::Empty,
            ok = tracing::field::Empty,
            why = tracing::field::Empty,
            tries = tracing::field::Empty
        )
        .entered();
        let (result, tries) = self.send_with_retry(host, token, call, limit);
        span.record("tries", tries);
        match result {
            Ok(answer) => {
                let good = Self::is_good_status(answer.status);
                Self::record_span(&span, Some(answer.status), good, (!good).then_some("http"));
                Ok(answer)
            }
            Err(err) => {
                Self::record_span(&span, err.status, false, Some(err.why));
                Err(err.failed)
            }
        }
    }

    fn named(host: &str) -> &str {
        if host.is_empty() {
            "github.com"
        } else {
            host
        }
    }

    fn away(&self) -> MutexGuard<'_, HashSet<String>> {
        self.away.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send_with_retry(
        &self,
        host: &str,
        token: Option<&str>,
        call: &Call,
        limit: Duration,
    ) -> (Result<Answer, SendErr>, u64) {
        let began = Instant::now();
        let mut tries = 0u64;
        loop {
            tries += 1;
            let left = limit.saturating_sub(began.elapsed());
            match self.send(host, token, call, left) {
                Ok(answer) => {
                    self.away().remove(Self::named(host));
                    return (Ok(answer), tries);
                }
                Err(err) => {
                    if err.why == "connect" {
                        self.away().insert(Self::named(host).to_string());
                        return (Err(err), tries);
                    }
                    let network = matches!(err.why, "timeout" | "closed");
                    if !(call.retryable && network && !process::is_halted()) {
                        return (Err(err), tries);
                    }
                    let left = limit.saturating_sub(began.elapsed());
                    let wait = usize::try_from(tries - 1)
                        .ok()
                        .and_then(|idx| RETRY_WAITS.get(idx))
                        .filter(|wait| left > **wait && !self.away().contains(Self::named(host)));
                    let Some(&wait) = wait else {
                        self.away().insert(Self::named(host).to_string());
                        return (Err(err), tries);
                    };
                    (self.sleep)(wait);
                }
            }
        }
    }

    fn is_good_status(status: u16) -> bool {
        (200..300).contains(&status) || status == 304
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

    fn limit(call: &Call) -> Duration {
        std::env::var("PRW_GITHUB_LIMIT_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(call.limit, Duration::from_millis)
    }

    fn build_request(
        &self,
        host: &str,
        token: Option<&str>,
        call: &Call,
        limit: Duration,
    ) -> Result<reqwest::blocking::RequestBuilder, SendErr> {
        if process::is_halted() {
            return Err(SendErr {
                status: None,
                why: "halted",
                failed: Failed::Halted(format!("GitHub {}", process::STOPPED)),
            });
        }
        let url = Self::url(host, &call.path);
        let method =
            reqwest::Method::from_bytes(call.method.as_bytes()).map_err(|why| SendErr {
                status: None,
                why: "http",
                failed: Failed::Said(format!("not an HTTP method: {why}")),
            })?;
        let mut request = self
            .client
            .request(method, &url)
            .timeout(limit)
            .header("X-GitHub-Api-Version", "2022-11-28");
        if !call
            .headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("accept"))
        {
            request = request.header("Accept", "application/vnd.github+json");
        }
        for (name, value) in &call.headers {
            request = request.header(*name, value);
        }
        if let Some(json) = &call.json {
            request = request.json(json);
        }
        if let Some(token) = token.filter(|_| Self::token_goes_to(host, &url)) {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        Ok(request)
    }

    fn send(
        &self,
        host: &str,
        token: Option<&str>,
        call: &Call,
        limit: Duration,
    ) -> Result<Answer, SendErr> {
        let reply = self
            .build_request(host, token, call, limit)?
            .send()
            .map_err(|why| SendErr {
                status: None,
                why: Self::reqwest_why(&why),
                failed: Self::failed(host, &why),
            })?;
        let (status, headers) = (reply.status().as_u16(), reply.headers().clone());
        let body = reply.text().map_err(|why| SendErr {
            status: Some(status),
            why: if why.is_timeout() {
                "timeout"
            } else {
                "closed"
            },
            failed: Self::failed(host, &why),
        })?;
        Ok(Answer {
            status,
            headers,
            body,
        })
    }

    fn send_bytes(
        &self,
        host: &str,
        token: Option<&str>,
        call: &Call,
        limit: Duration,
    ) -> Result<(u16, Vec<u8>), SendErr> {
        let reply = self
            .build_request(host, token, call, limit)?
            .send()
            .map_err(|why| SendErr {
                status: None,
                why: Self::reqwest_why(&why),
                failed: Self::failed(host, &why),
            })?;
        let (status, headers) = (reply.status().as_u16(), reply.headers().clone());
        if status == 304 || status >= 400 {
            let bytes = reply.bytes().map_err(|why| SendErr {
                status: Some(status),
                why: if why.is_timeout() {
                    "timeout"
                } else {
                    "closed"
                },
                failed: Self::failed(host, &why),
            })?;
            let answer = Answer {
                status,
                headers,
                body: String::from_utf8_lossy(&bytes).into_owned(),
            };
            return answer
                .ok()
                .map(|_| (status, Vec::new()))
                .map_err(|failed| SendErr {
                    status: Some(status),
                    why: "http",
                    failed,
                });
        }
        let bytes = reply
            .bytes()
            .map(|bytes| bytes.to_vec())
            .map_err(|why| SendErr {
                status: Some(status),
                why: if why.is_timeout() {
                    "timeout"
                } else {
                    "closed"
                },
                failed: Self::failed(host, &why),
            })?;
        Ok((status, bytes))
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

    fn failed(host: &str, why: &reqwest::Error) -> Failed {
        let host = Self::named(host);
        if why.is_connect() {
            let line = if why.is_timeout() {
                format!("could not reach {host}")
            } else {
                format!("error connecting to {host}: {why}")
            };
            Failed::Reach {
                reach: Reach::Offline,
                why: line,
            }
        } else if why.is_timeout() {
            Failed::TimedOut
        } else {
            Failed::Reach {
                reach: Reach::Lost,
                why: format!("no answer from {host}: {why}"),
            }
        }
    }
}

fn split_link_params(after_close: &str) -> (&str, &str) {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in after_close.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' && in_quotes {
            escaped = true;
        } else if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ',' && !in_quotes {
            return (&after_close[..idx], &after_close[idx + 1..]);
        }
    }
    (after_close, "")
}

fn endpoint(path: &str) -> &str {
    let path = path.split('?').next().unwrap_or_default().trim_matches('/');
    let parts: Vec<&str> = path.split('/').collect();
    let first = parts.first().copied().unwrap_or_default();
    let owned = match first {
        "repos" => 2,
        "orgs" | "users" => 1,
        _ => 0,
    };
    parts
        .iter()
        .skip(1 + owned)
        .rev()
        .find(|part| !part.bytes().all(|byte| byte.is_ascii_digit()))
        .copied()
        .unwrap_or(first)
}

#[cfg(test)]
#[path = "tests/api.rs"]
mod tests;
