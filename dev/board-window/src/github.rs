use crate::ship::prw::Prw;
use crate::Error;
use prw_adapters::github::GithubApi;
use prw_core::githost::GitHost;
use reqwest::blocking::{Client, RequestBuilder};
use reqwest::header::HeaderMap;
use reqwest::Method;
use serde_json::Value;
use std::fmt::Write;
use std::path::Path;
use std::time::Duration;

const PAGES: usize = 100;

#[derive(Debug, PartialEq)]
pub enum Pages {
    Ok(Vec<Value>),
    Denied(u16),
}

pub struct Github {
    api: GithubApi,
    client: Client,
}

impl Default for Github {
    fn default() -> Self {
        Self::new()
    }
}

impl Github {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("prw-dev")
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            api: GithubApi::new(),
            client,
        }
    }

    pub fn signed_in(&self, host: &str) -> bool {
        self.api.signed_in(host)
    }

    pub fn base(host: &str) -> String {
        if let Ok(base) = std::env::var("PRW_GITHUB_API") {
            let trimmed = base.trim().trim_end_matches('/');
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if host.is_empty() || host == "github.com" {
            "https://api.github.com".to_string()
        } else {
            format!("https://{host}/api/v3")
        }
    }

    pub fn url(host: &str, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") {
            path.to_string()
        } else {
            format!("{}/{}", Self::base(host), path.trim_start_matches('/'))
        }
    }

    pub fn git_credential_args(tools: &Path) -> Vec<String> {
        let program = Prw::path(tools);
        let quoted = program.to_string_lossy().replace('\'', "'\\''");
        vec![
            "-c".to_string(),
            "credential.helper=".to_string(),
            "-c".to_string(),
            format!("credential.helper=!'{quoted}' git-credential"),
        ]
    }

    fn request(&self, host: &str, method: Method, path: &str, timeout: Duration) -> RequestBuilder {
        let url = Self::url(host, path);
        let mut req = self
            .client
            .request(method, &url)
            .timeout(timeout)
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = self
            .api
            .credential(host)
            .filter(|_| GithubApi::token_goes_to(host, &url))
        {
            req = req.header("Authorization", format!("Bearer {token}"));
        }
        req
    }

    pub fn get(&self, host: &str, path: &str, timeout: Duration) -> Result<String, Error> {
        let resp = self
            .request(host, Method::GET, path, timeout)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|why| Error::Failed(format!("GitHub {path}: {why}")))?;
        if !resp.status().is_success() {
            return Err(Error::Failed(format!(
                "GitHub {path}: HTTP {}",
                resp.status().as_u16()
            )));
        }
        resp.text()
            .map_err(|why| Error::Failed(format!("GitHub {path}: {why}")))
    }

    pub fn get_optional(
        &self,
        host: &str,
        path: &str,
        timeout: Duration,
    ) -> Result<Option<String>, Error> {
        let resp = self
            .request(host, Method::GET, path, timeout)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|why| Error::Failed(format!("GitHub {path}: {why}")))?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(Error::Failed(format!(
                "GitHub {path}: HTTP {}",
                resp.status().as_u16()
            )));
        }
        resp.text()
            .map(Some)
            .map_err(|why| Error::Failed(format!("GitHub {path}: {why}")))
    }

    pub fn get_bytes(
        &self,
        host: &str,
        url: &str,
        accept: &str,
        timeout: Duration,
    ) -> Result<Vec<u8>, Error> {
        let resp = self
            .request(host, Method::GET, url, timeout)
            .header("Accept", accept)
            .send()
            .map_err(|why| Error::Failed(format!("GitHub {url}: {why}")))?;
        if !resp.status().is_success() {
            return Err(Error::Failed(format!(
                "GitHub {url}: HTTP {}",
                resp.status().as_u16()
            )));
        }
        resp.bytes()
            .map(|b| b.to_vec())
            .map_err(|why| Error::Failed(format!("GitHub {url}: {why}")))
    }

    pub fn get_pages(
        &self,
        host: &str,
        path: &str,
        timeout: Duration,
    ) -> Result<Vec<Value>, Error> {
        match self.fetch_pages(host, path, timeout, false)? {
            Pages::Ok(all) => Ok(all),
            Pages::Denied(code) => Err(Error::Failed(format!("GitHub {path}: HTTP {code}"))),
        }
    }

    pub fn get_pages_checked(
        &self,
        host: &str,
        path: &str,
        timeout: Duration,
    ) -> Result<Pages, Error> {
        self.fetch_pages(host, path, timeout, true)
    }

    pub fn find_in_pages<F>(
        &self,
        host: &str,
        path: &str,
        timeout: Duration,
        mut matches: F,
    ) -> Result<Option<Value>, Error>
    where
        F: FnMut(&Value) -> bool,
    {
        let mut current = Self::url(host, path);
        for _ in 0..PAGES {
            let resp = self
                .request(host, Method::GET, &current, timeout)
                .header("Accept", "application/vnd.github+json")
                .send()
                .map_err(|why| Error::Failed(format!("GitHub {current}: {why}")))?;
            if !resp.status().is_success() {
                return Err(Error::Failed(format!(
                    "GitHub {current}: HTTP {}",
                    resp.status().as_u16()
                )));
            }
            let next = next_link(resp.headers());
            let body = resp
                .text()
                .map_err(|why| Error::Failed(format!("GitHub {current}: {why}")))?;
            let page: Vec<Value> = serde_json::from_str(&body)
                .map_err(|why| Error::Unread(format!("GitHub {current}: {why}")))?;
            if let Some(found) = page.into_iter().find(&mut matches) {
                return Ok(Some(found));
            }
            let Some(next) =
                next.and_then(|link| reqwest::Url::parse(&current).ok()?.join(&link).ok())
            else {
                break;
            };
            current = next.into();
        }
        Ok(None)
    }

    fn fetch_pages(
        &self,
        host: &str,
        path: &str,
        timeout: Duration,
        allow_denied: bool,
    ) -> Result<Pages, Error> {
        let mut all = Vec::new();
        let mut current = Self::url(host, path);
        for _ in 0..PAGES {
            let resp = self
                .request(host, Method::GET, &current, timeout)
                .header("Accept", "application/vnd.github+json")
                .send()
                .map_err(|why| Error::Failed(format!("GitHub {current}: {why}")))?;
            if allow_denied
                && matches!(
                    resp.status(),
                    reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::NOT_FOUND
                )
            {
                return Ok(Pages::Denied(resp.status().as_u16()));
            }
            if !resp.status().is_success() {
                return Err(Error::Failed(format!(
                    "GitHub {current}: HTTP {}",
                    resp.status().as_u16()
                )));
            }
            let next = next_link(resp.headers());
            let body = resp
                .text()
                .map_err(|why| Error::Failed(format!("GitHub {current}: {why}")))?;
            let page: Vec<Value> = serde_json::from_str(&body)
                .map_err(|why| Error::Unread(format!("GitHub {current}: {why}")))?;
            all.extend(page);
            let Some(next) =
                next.and_then(|link| reqwest::Url::parse(&current).ok()?.join(&link).ok())
            else {
                break;
            };
            current = next.into();
        }
        Ok(Pages::Ok(all))
    }

    pub fn write(
        &self,
        host: &str,
        method: Method,
        path: &str,
        body: Option<&Value>,
        timeout: Duration,
    ) -> Result<String, Error> {
        let mut req = self
            .request(host, method, path, timeout)
            .header("Accept", "application/vnd.github+json");
        if let Some(json) = body {
            req = req.json(json);
        }
        let resp = req
            .send()
            .map_err(|why| Error::Failed(format!("GitHub {path}: {why}")))?;
        if !resp.status().is_success() {
            return Err(Error::Failed(format!(
                "GitHub {path}: HTTP {}",
                resp.status().as_u16()
            )));
        }
        resp.text()
            .map_err(|why| Error::Failed(format!("GitHub {path}: {why}")))
    }

    pub fn upload_asset(
        &self,
        host: &str,
        upload_url: &str,
        name: &str,
        content_type: &str,
        bytes: Vec<u8>,
        timeout: Duration,
    ) -> Result<(), Error> {
        let base = upload_url.split('{').next().unwrap_or(upload_url);
        let url = format!("{base}?name={}", encode_query(name));
        let mime = if content_type.is_empty() {
            "application/octet-stream"
        } else {
            content_type
        };
        let resp = self
            .request(host, Method::POST, &url, timeout)
            .header("Accept", "application/vnd.github+json")
            .header("Content-Type", mime)
            .body(bytes)
            .send()
            .map_err(|why| Error::Failed(format!("GitHub upload {name}: {why}")))?;
        if !resp.status().is_success() {
            return Err(Error::Failed(format!(
                "GitHub upload {name}: HTTP {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }
}

fn next_link(headers: &HeaderMap) -> Option<String> {
    let header = headers.get("link")?.to_str().ok()?;
    for part in header.split(',') {
        let trimmed = part.trim();
        let Some(after_open) = trimmed.strip_prefix('<') else {
            continue;
        };
        let Some((target, params)) = after_open.split_once('>') else {
            continue;
        };
        let is_next = params.split(';').skip(1).any(|param| {
            let p = param.trim();
            p.eq_ignore_ascii_case("rel=\"next\"") || p.eq_ignore_ascii_case("rel=next")
        });
        if is_next && !target.trim().is_empty() {
            return Some(target.trim().to_string());
        }
    }
    None
}

fn encode_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            other => {
                let _ = write!(out, "%{other:02X}");
            }
        }
    }
    out
}
