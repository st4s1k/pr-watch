use reqwest::Url;

use super::redirects::Redirects;
use crate::testenv::TestEnv;
use prw_core::HostError as Error;

pub(super) struct AssetUrl;

impl AssetUrl {
    pub(super) fn check(host: &str, url: &str) -> Result<(), Error> {
        let Ok(parsed) = Url::parse(url) else {
            return Ok(());
        };
        if Self::trusted(host, &parsed) {
            return Ok(());
        }
        Err(Error::Said(format!(
            "the release asset's address {url} is not an HTTPS address on GitHub"
        )))
    }

    fn trusted(host: &str, url: &Url) -> bool {
        if let Some(base) = TestEnv::var("PRW_GITHUB_API") {
            if Url::parse(&base).is_ok_and(|base| base.origin() == url.origin()) {
                return true;
            }
        }
        let named = if host.is_empty() { "github.com" } else { host };
        url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|got| Redirects::github_host(got) || got.eq_ignore_ascii_case(named))
    }
}

#[cfg(test)]
#[path = "tests/asseturl.rs"]
mod tests;
