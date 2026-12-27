use reqwest::redirect::{Attempt, Policy};
use reqwest::Url;

use crate::httpbody::HttpBody;

const MOST: usize = 10;

pub(super) struct Redirects;

impl Redirects {
    pub(super) fn policy() -> Policy {
        Policy::custom(|attempt: Attempt| {
            let origin = attempt
                .previous()
                .first()
                .and_then(|first| first.host_str())
                .map(str::to_string);
            if attempt.previous().len() >= MOST {
                attempt.error("too many redirects")
            } else if Self::trusted(attempt.url(), origin.as_deref()) {
                attempt.follow()
            } else {
                attempt.error("a redirect to a host that is not GitHub's")
            }
        })
    }

    pub(super) fn trusted(url: &Url, origin: Option<&str>) -> bool {
        if HttpBody::is_loopback_http(url.as_str()) {
            return true;
        }
        url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|host| Self::github_host(host) || Some(host) == origin)
    }

    pub(super) fn github_host(host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        host == "github.com"
            || host.ends_with(".github.com")
            || host.ends_with(".githubusercontent.com")
    }
}

#[cfg(test)]
#[path = "tests/redirects.rs"]
mod tests;
