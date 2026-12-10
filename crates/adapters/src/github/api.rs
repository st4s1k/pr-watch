use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::HeaderMap;
use serde_json::{json, Value};

use super::call::Call;
use crate::gh::Gh;
use crate::keychain::Keychain;
use prw_core::process::{self, Failed};

const REASON: usize = 300;

pub(super) struct Api {
    client: Client,
}

pub(super) struct Answer {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: String,
}

impl Answer {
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
            304 => Err(Failed::Said("HTTP 304".into())),
            400.. => {
                let said = serde_json::from_str::<Value>(&self.body)
                    .ok()
                    .and_then(|body| body["message"].as_str().map(String::from))
                    .unwrap_or_else(|| self.body.trim().chars().take(REASON).collect());
                Err(Failed::Said(format!("{said} (HTTP {})", self.status)))
            }
            _ => Ok(self),
        }
    }
}

impl Api {
    pub fn new() -> Result<Api, Failed> {
        let client = Client::builder()
            .user_agent("prw")
            .build()
            .map_err(|why| Failed::Said(format!("the HTTPS client cannot start: {why}")))?;
        Ok(Api { client })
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

    pub fn get(&self, host: &str, path: &str, limit: Duration) -> Result<Answer, Failed> {
        self.fetch(
            host,
            Keychain::get(host).as_deref(),
            &Call::get(path, limit),
        )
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
        let answer = self
            .fetch(host, Keychain::get(host).as_deref(), &call)?
            .ok()?;
        let said = serde_json::from_str::<Value>(&answer.body)
            .ok()
            .and_then(|body| {
                let errors = body["errors"].as_array().filter(|list| !list.is_empty())?;
                let messages: Vec<&str> = errors
                    .iter()
                    .filter_map(|one| one["message"].as_str())
                    .collect();
                Some(messages.join(", "))
            });
        match said {
            Some(messages) => Err(Failed::Said(format!("GraphQL: {messages}"))),
            None => Ok(answer.body),
        }
    }

    pub fn fetch(&self, host: &str, token: Option<&str>, call: &Call) -> Result<Answer, Failed> {
        let limit = std::env::var("PRW_GH_LIMIT_MS")
            .ok()
            .and_then(|ms| ms.parse().ok())
            .map_or(call.limit, Duration::from_millis);
        let what = format!("{} {}", call.method, Gh::endpoint(&call.path));
        let span = tracing::info_span!(target: "spans", "github.call", what = what.as_str(), ok = tracing::field::Empty)
            .entered();
        let result = self.send(host, token, call, limit);
        span.record("ok", result.is_ok());
        result
    }

    fn send(
        &self,
        host: &str,
        token: Option<&str>,
        call: &Call,
        limit: Duration,
    ) -> Result<Answer, Failed> {
        if process::is_halted() {
            return Err(Failed::Said(format!("GitHub {}", process::STOPPED)));
        }
        let url = if call.path.starts_with("http") {
            call.path.clone()
        } else {
            format!("{}/{}", Self::base(host), call.path.trim_start_matches('/'))
        };
        let method = reqwest::Method::from_bytes(call.method.as_bytes())
            .map_err(|why| Failed::Said(format!("not an HTTP method: {why}")))?;
        let mut request = self
            .client
            .request(method, url)
            .timeout(limit)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(json) = &call.json {
            request = request.json(json);
        }
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let reply = request.send().map_err(|why| Self::failed(host, &why))?;
        let (status, headers) = (reply.status().as_u16(), reply.headers().clone());
        let body = reply.text().map_err(|why| Self::failed(host, &why))?;
        Ok(Answer {
            status,
            headers,
            body,
        })
    }

    fn failed(host: &str, why: &reqwest::Error) -> Failed {
        if why.is_timeout() {
            Failed::TimedOut
        } else {
            let host = if host.is_empty() { "github.com" } else { host };
            Failed::Said(format!("error connecting to {host}: {why}"))
        }
    }
}

#[cfg(test)]
#[path = "tests/api.rs"]
mod tests;
