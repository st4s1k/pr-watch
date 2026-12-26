use std::io::Read;

use reqwest::blocking::Response;

pub(crate) const OAUTH_LIMIT: u64 = 1024 * 1024;
pub(crate) const API_LIMIT: u64 = 16 * 1024 * 1024;
pub(crate) const DOWNLOAD_LIMIT: u64 = 256 * 1024 * 1024;

#[derive(Debug)]
pub(crate) enum BodyError {
    TooLarge { limit: u64 },
    Read(std::io::Error),
}

impl BodyError {
    pub(crate) fn is_timeout(&self) -> bool {
        match self {
            Self::TooLarge { .. } => false,
            Self::Read(err) => {
                err.kind() == std::io::ErrorKind::TimedOut
                    || err
                        .get_ref()
                        .and_then(|inner| inner.downcast_ref::<reqwest::Error>())
                        .is_some_and(reqwest::Error::is_timeout)
            }
        }
    }
}

impl std::fmt::Display for BodyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { limit } => write!(f, "response body exceeded {limit} bytes"),
            Self::Read(err) => write!(f, "{err}"),
        }
    }
}

pub(crate) struct HttpBody;

impl HttpBody {
    pub(crate) fn is_loopback_host(host: Option<&str>) -> bool {
        let Some(host) = host else {
            return false;
        };
        if host.eq_ignore_ascii_case("localhost") {
            return true;
        }
        let bare = host
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(host);
        bare.parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
    }

    pub(crate) fn is_loopback_http(url: &str) -> bool {
        reqwest::Url::parse(url).is_ok_and(|parsed| {
            parsed.scheme() == "http" && Self::is_loopback_host(parsed.host_str())
        })
    }

    pub(crate) fn read_bytes(response: Response, limit: u64) -> Result<Vec<u8>, BodyError> {
        if response.content_length().is_some_and(|len| len > limit) {
            return Err(BodyError::TooLarge { limit });
        }
        Self::read_from(response, limit)
    }

    pub(crate) fn read_from(reader: impl Read, limit: u64) -> Result<Vec<u8>, BodyError> {
        let mut buf = Vec::new();
        reader
            .take(limit.saturating_add(1))
            .read_to_end(&mut buf)
            .map_err(BodyError::Read)?;
        if u64::try_from(buf.len()).unwrap_or(u64::MAX) > limit {
            return Err(BodyError::TooLarge { limit });
        }
        Ok(buf)
    }

    pub(crate) fn read_text(response: Response, limit: u64) -> Result<String, BodyError> {
        let bytes = Self::read_bytes(response, limit)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[cfg(test)]
#[path = "tests/httpbody.rs"]
mod tests;
