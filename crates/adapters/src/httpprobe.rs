use std::time::Duration;

use prw_core::cli::providers::ServerProbe;

const PROBE: Duration = Duration::from_secs(10);

pub struct HttpProbe;

impl ServerProbe for HttpProbe {
    fn answers(&self, url: &str) -> bool {
        let Ok(client) = reqwest::blocking::Client::builder().timeout(PROBE).build() else {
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
