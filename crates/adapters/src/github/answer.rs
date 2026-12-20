use prw_core::process::Failed;
use prw_core::reach::Reach;
use prw_core::HostError;
use reqwest::header::HeaderMap;
use serde_json::Value;

const REASON: usize = 300;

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
