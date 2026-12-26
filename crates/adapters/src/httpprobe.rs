use std::sync::OnceLock;
use std::time::Duration;

use crate::httpbody::HttpBody;
use prw_core::cli::providers::ServerProbe;

const PROBE: Duration = Duration::from_secs(10);

pub struct HttpProbe;

impl HttpProbe {
    fn build(https_only: bool) -> Option<reqwest::blocking::Client> {
        reqwest::blocking::Client::builder()
            .https_only(https_only)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(PROBE)
            .build()
            .ok()
    }

    fn client_for(url: &str) -> Option<&'static reqwest::blocking::Client> {
        static HTTPS: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
        static LOCAL: OnceLock<Option<reqwest::blocking::Client>> = OnceLock::new();
        if HttpBody::is_loopback_http(url) {
            LOCAL.get_or_init(|| Self::build(false)).as_ref()
        } else {
            HTTPS.get_or_init(|| Self::build(true)).as_ref()
        }
    }
}

impl ServerProbe for HttpProbe {
    fn answers(&self, url: &str) -> bool {
        let Some(client) = Self::client_for(url) else {
            return true;
        };
        match client.get(url).send() {
            Ok(_) => true,
            Err(failure) => {
                let mut chain = failure.to_string();
                let mut source = std::error::Error::source(&failure);
                while let Some(inner) = source {
                    chain = format!("{chain} {inner}");
                    source = inner.source();
                }
                let chain = chain.to_lowercase();
                !failure.is_timeout()
                    && ["certificate", "tls", "ssl"]
                        .iter()
                        .any(|w| chain.contains(w))
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/httpprobe.rs"]
mod tests;
