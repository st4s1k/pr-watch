use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use reqwest::header::HeaderMap;
use serde_json::{json, Value};

pub(super) use super::answer::Answer;
use super::call::Call;
use super::pagebodies::PageBodies;
use super::pause::{Pause, Resource};
#[cfg(test)]
use crate::httppool::Stamp;
pub use crate::httppool::CONNECT_LIMIT;
use crate::httppool::{self, HttpPool};
use crate::keychain::Keychain;
use prw_core::process::{self, Failed};
use prw_core::reach::Reach;
use prw_core::HostError;
use prw_types::clock;
use prw_types::statedir::StateDir;

const PAGES: usize = 100;
const UPLOADS: &str = "https://uploads.github.com";
const UNFINISHED: &str = "GitHub could not finish the query";
const RETRY_WAITS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];

pub(super) struct Api {
    pool: HttpPool,
    sleep: Arc<dyn Fn(Duration) + Send + Sync>,
    now: Arc<dyn Fn() -> Instant + Send + Sync>,
    away: Mutex<HashSet<String>>,
    pause: Pause,
    state_dir: Option<StateDir>,
}

struct SendErr {
    status: Option<u16>,
    why: &'static str,
    left: Option<u64>,
    failed: Failed,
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

    fn token(&self, host: &str) -> Result<Option<String>, Failed> {
        Keychain::for_optional(self.state_dir.as_ref())
            .get_github(host)
            .map_err(|failed| match failed {
                Failed::Halted(_) => failed,
                Failed::TimedOut | Failed::Reach { .. } | Failed::Said(_) => Failed::Reach {
                    reach: Reach::Turned,
                    why: format!("the keychain did not give the GitHub token: {failed}"),
                },
            })
    }

    pub(super) fn with_connect_timeout(limit: Duration) -> Result<Api, Failed> {
        let pool = HttpPool::new(move || {
            Client::builder()
                .user_agent("prw")
                .connect_timeout(limit)
                .pool_idle_timeout(httppool::IDLE_LIMIT)
                .build()
        });
        pool.client()
            .map_err(|why| Failed::Said(format!("the HTTPS client cannot start: {why}")))?;
        Ok(Api {
            pool,
            sleep: Arc::new(|wait| std::thread::sleep(prw_types::clock::real(wait.as_secs_f64()))),
            now: Arc::new(Instant::now),
            away: Mutex::default(),
            pause: Pause::default(),
            state_dir: None,
        })
    }

    #[cfg(test)]
    pub(super) fn with_pool_clock(
        mut self,
        clock: impl Fn() -> Stamp + Send + Sync + 'static,
    ) -> Self {
        self.pool = self.pool.with_clock(clock);
        self.pool.reset();
        self
    }

    #[cfg(test)]
    pub(super) fn with_sleep(mut self, sleep: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        self.sleep = Arc::new(sleep);
        self
    }

    #[cfg(test)]
    pub(super) fn with_now(mut self, now: impl Fn() -> Instant + Send + Sync + 'static) -> Self {
        self.now = Arc::new(now);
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
        self.fetch_saved(host, &Call::get(path, limit))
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
        self.fetch_saved(host, &call)?.ok()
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
            .fetch_saved(host, &Call::write(method, path, json, limit))?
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
        let token = self.token(host)?;
        let limit = Self::limit(&call);
        let what = format!("{} {}", call.method, endpoint(&call.path));
        let span = tracing::info_span!(
            target: "spans",
            "github.download",
            what = what.as_str(),
            status = tracing::field::Empty,
            ok = tracing::field::Empty,
            why = tracing::field::Empty,
            left = tracing::field::Empty
        )
        .entered();
        match self.send_bytes(host, token.as_deref(), &call, limit, true) {
            Ok((status, bytes)) => {
                Self::record_span(&span, Some(status), true, None);
                Ok(bytes)
            }
            Err(err) => {
                let good = err.status == Some(304);
                let why = if good { None } else { Some(err.why) };
                if let Some(left) = err.left {
                    span.record("left", left);
                }
                Self::record_span(&span, err.status, good, why);
                Err(err.failed)
            }
        }
    }

    pub fn pages(&self, host: &str, path: &str, limit: Duration) -> Result<Vec<Value>, Failed> {
        let mut all = Vec::new();
        for body in self.page_bodies(host, path, limit, PAGES)?.bodies {
            let page: Vec<Value> = serde_json::from_str(&body)
                .map_err(|why| Failed::Said(format!("GitHub's page is no JSON array: {why}")))?;
            all.extend(page);
        }
        Ok(all)
    }

    pub fn page_bodies(
        &self,
        host: &str,
        path: &str,
        limit: Duration,
        most: usize,
    ) -> Result<PageBodies, Failed> {
        let mut bodies = Vec::new();
        let mut unread = Some(Self::url(host, path));
        while bodies.len() < most {
            let Some(url) = unread else {
                break;
            };
            let answer = self.fetch_saved(host, &Call::get(&url, limit))?.ok()?;
            unread = answer
                .next_link()
                .map(|link| Self::joined(&url, &link))
                .transpose()?;
            bodies.push(answer.body);
        }
        Ok(PageBodies { bodies, unread })
    }

    fn joined(url: &str, link: &str) -> Result<String, Failed> {
        reqwest::Url::parse(url)
            .and_then(|url| url.join(link))
            .map(String::from)
            .map_err(|why| Failed::Said(format!("GitHub's next page has no address: {why}")))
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
        self.post_graphql(host, self.token(host)?.as_deref(), &call)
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
        self.post_graphql(host, self.token(host)?.as_deref(), &call)
    }

    fn post_graphql(&self, host: &str, token: Option<&str>, call: &Call) -> Result<String, Failed> {
        let (span, answer) = self.sent(host, token, call, true);
        let mut answer = answer?;
        let status = answer.status;
        let good = Self::is_good_status(status);
        if let Some(messages) = Self::graphql_errors(&answer.body) {
            let is_unfinished = messages.contains(UNFINISHED);
            let is_limited = messages.to_lowercase().contains("rate limit");
            if is_unfinished && call.retryable && !is_limited {
                let why = if good { "graphql" } else { "http" };
                Self::record_span(&span, Some(status), false, Some(why));
                return Err(Self::unfinished(status));
            }
            if good {
                Self::record_span(&span, Some(status), false, Some("graphql"));
                if is_limited {
                    let why = self
                        .pause
                        .record(
                            Self::named(host),
                            Resource::Graphql,
                            &answer.headers,
                            &messages,
                            (self.now)(),
                            clock::now(),
                        )
                        .unwrap_or_else(|| format!("GraphQL: {messages}"));
                    return Err(Failed::Reach {
                        reach: Reach::Turned,
                        why,
                    });
                }
                return Err(Failed::Said(format!("GraphQL: {messages}")));
            }
            if is_unfinished {
                answer.body = messages;
            }
        }
        Self::record_span(&span, Some(status), good, (!good).then_some("http"));
        Ok(answer.ok()?.body)
    }

    fn graphql_errors(body: &str) -> Option<String> {
        serde_json::from_str::<Value>(body).ok().and_then(|body| {
            let errors = body["errors"].as_array().filter(|list| !list.is_empty())?;
            let messages: Vec<&str> = errors
                .iter()
                .filter_map(|one| one["message"].as_str())
                .map(Self::without_request_id)
                .collect();
            Some(messages.join(", "))
        })
    }

    fn unfinished(status: u16) -> Failed {
        Failed::Reach {
            reach: Reach::Turned,
            why: if Self::is_good_status(status) {
                UNFINISHED.into()
            } else {
                HostError::status_line(UNFINISHED, status)
            },
        }
    }

    fn without_request_id(message: &str) -> &str {
        if message.contains("went wrong while executing your query") {
            UNFINISHED
        } else {
            message
        }
    }

    pub fn fetch(&self, host: &str, token: Option<&str>, call: &Call) -> Result<Answer, Failed> {
        self.fetch_inner(host, token, call, false)
    }

    fn fetch_saved(&self, host: &str, call: &Call) -> Result<Answer, Failed> {
        self.fetch_inner(host, self.token(host)?.as_deref(), call, true)
    }

    fn fetch_inner(
        &self,
        host: &str,
        token: Option<&str>,
        call: &Call,
        use_pause: bool,
    ) -> Result<Answer, Failed> {
        let (span, answer) = self.sent(host, token, call, use_pause);
        let answer = answer?;
        let good = Self::is_good_status(answer.status);
        Self::record_span(&span, Some(answer.status), good, (!good).then_some("http"));
        Ok(answer)
    }

    fn sent(
        &self,
        host: &str,
        token: Option<&str>,
        call: &Call,
        use_pause: bool,
    ) -> (tracing::span::EnteredSpan, Result<Answer, Failed>) {
        let limit = Self::limit(call);
        let what = format!("{} {}", call.method, endpoint(&call.path));
        let span = tracing::info_span!(
            target: "spans",
            "github.call",
            what = what.as_str(),
            status = tracing::field::Empty,
            ok = tracing::field::Empty,
            why = tracing::field::Empty,
            tries = tracing::field::Empty,
            left = tracing::field::Empty,
            bytes = tracing::field::Empty
        )
        .entered();
        let (result, tries) = self.send_with_retry(host, token, call, limit, use_pause);
        span.record("tries", tries);
        let answer = match result {
            Ok(answer) => {
                span.record("bytes", answer.body.len());
                Ok(answer)
            }
            Err(err) => {
                if let Some(left) = err.left {
                    span.record("left", left);
                }
                Self::record_span(&span, err.status, false, Some(err.why));
                Err(err.failed)
            }
        };
        (span, answer)
    }

    fn named(host: &str) -> &str {
        if host.is_empty() {
            "github.com"
        } else {
            host
        }
    }

    fn resource(host: &str, path: &str) -> Resource {
        if path == Self::graphql_url(host) {
            Resource::Graphql
        } else {
            Resource::Rest
        }
    }

    fn paused_err(&self, host: &str, resource: Resource) -> Option<SendErr> {
        let paused = self
            .pause
            .check(Self::named(host), resource, (self.now)(), clock::now())?;
        Some(SendErr {
            status: None,
            why: "paused",
            left: Some(paused.left),
            failed: Failed::Reach {
                reach: Reach::Turned,
                why: paused.why,
            },
        })
    }

    fn record_pause(
        &self,
        host: &str,
        resource: Resource,
        status: u16,
        headers: &HeaderMap,
        body: &str,
    ) -> Option<SendErr> {
        if !matches!(status, 403 | 429) {
            return None;
        }
        let why = self.pause.record(
            Self::named(host),
            resource,
            headers,
            body,
            (self.now)(),
            clock::now(),
        )?;
        Some(SendErr {
            status: Some(status),
            why: "http",
            left: None,
            failed: Failed::Reach {
                reach: Reach::Turned,
                why,
            },
        })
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
        use_pause: bool,
    ) -> (Result<Answer, SendErr>, u64) {
        let resource = Self::resource(host, &call.path);
        if use_pause {
            if let Some(err) = self.paused_err(host, resource) {
                return (Err(err), 1);
            }
        }
        let mut spent = Duration::ZERO;
        let mut tries = 0u64;
        loop {
            tries += 1;
            let left = limit.saturating_sub(spent);
            let sent = Instant::now();
            let result = self.send(host, token, call, left, use_pause, resource);
            spent += sent.elapsed();
            match result {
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
                    let left = limit.saturating_sub(spent);
                    let wait = usize::try_from(tries - 1)
                        .ok()
                        .and_then(|idx| RETRY_WAITS.get(idx))
                        .filter(|wait| left > **wait && !self.away().contains(Self::named(host)));
                    let Some(&wait) = wait else {
                        self.away().insert(Self::named(host).to_string());
                        return (Err(err), tries);
                    };
                    self.pool.reset();
                    (self.sleep)(wait);
                    spent += wait;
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
                left: None,
                failed: Failed::Halted(format!("GitHub {}", process::STOPPED)),
            });
        }
        let url = Self::url(host, &call.path);
        let method =
            reqwest::Method::from_bytes(call.method.as_bytes()).map_err(|why| SendErr {
                status: None,
                why: "http",
                left: None,
                failed: Failed::Said(format!("not an HTTP method: {why}")),
            })?;
        let client = self.pool.client().map_err(|why| SendErr {
            status: None,
            why: "client",
            left: None,
            failed: Failed::Said(format!("the HTTPS client cannot start: {why}")),
        })?;
        let mut request = client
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
        use_pause: bool,
        resource: Resource,
    ) -> Result<Answer, SendErr> {
        let reply = self
            .build_request(host, token, call, limit)?
            .send()
            .map_err(|why| SendErr {
                status: None,
                why: Self::reqwest_why(&why),
                left: None,
                failed: Self::failed(host, &why),
            })?;
        let (status, headers) = (reply.status().as_u16(), reply.headers().clone());
        let body = reply
            .text()
            .map_err(|why| Self::body_err(host, status, &why))?;
        if use_pause {
            if let Some(err) = self.record_pause(host, resource, status, &headers, &body) {
                return Err(err);
            }
        }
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
        use_pause: bool,
    ) -> Result<(u16, Vec<u8>), SendErr> {
        let resource = Self::resource(host, &call.path);
        if use_pause {
            if let Some(err) = self.paused_err(host, resource) {
                return Err(err);
            }
        }
        let reply = self
            .build_request(host, token, call, limit)?
            .send()
            .map_err(|why| SendErr {
                status: None,
                why: Self::reqwest_why(&why),
                left: None,
                failed: Self::failed(host, &why),
            })?;
        let (status, headers) = (reply.status().as_u16(), reply.headers().clone());
        if status == 304 || status >= 400 {
            let bytes = reply
                .bytes()
                .map_err(|why| Self::body_err(host, status, &why))?;
            let answer = Answer {
                status,
                headers,
                body: String::from_utf8_lossy(&bytes).into_owned(),
            };
            if use_pause {
                if let Some(err) =
                    self.record_pause(host, resource, status, &answer.headers, &answer.body)
                {
                    return Err(err);
                }
            }
            return answer
                .ok()
                .map(|_| (status, Vec::new()))
                .map_err(|failed| SendErr {
                    status: Some(status),
                    why: "http",
                    left: None,
                    failed,
                });
        }
        let bytes = reply
            .bytes()
            .map(|bytes| bytes.to_vec())
            .map_err(|why| Self::body_err(host, status, &why))?;
        Ok((status, bytes))
    }

    fn body_err(host: &str, status: u16, why: &reqwest::Error) -> SendErr {
        SendErr {
            status: Some(status),
            why: if why.is_timeout() {
                "timeout"
            } else {
                "closed"
            },
            left: None,
            failed: Self::failed(host, why),
        }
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

fn endpoint(path: &str) -> &str {
    let path = path.split('?').next().unwrap_or_default().trim_matches('/');
    let parts: Vec<&str> = path.split('/').collect();
    let first = parts.first().copied().unwrap_or_default();
    let owned = match first {
        "repos" => 2,
        "orgs" | "users" => 1,
        _ => 0,
    };
    let named = || parts.iter().skip(1 + owned);
    named()
        .find(|part| matches!(**part, "heads" | "compare" | "contents" | "tags"))
        .or_else(|| {
            named()
                .rev()
                .find(|part| !part.bytes().all(|byte| byte.is_ascii_digit()))
        })
        .copied()
        .unwrap_or(first)
}

#[cfg(test)]
#[path = "tests/api.rs"]
mod tests;
