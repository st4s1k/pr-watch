use std::fmt;
use std::process::Command;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use prw_core::git::Failed;
use prw_types::redact::Redact;
use prw_types::statedir::StateDir;

use crate::keychain::Keychain;

struct Header {
    key: String,
    value: String,
    encoded: String,
    token: String,
}

pub(super) struct HttpsAuth {
    header: Option<Header>,
}

impl fmt::Debug for HttpsAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpsAuth")
            .field("configured", &self.header.is_some())
            .finish()
    }
}

impl HttpsAuth {
    pub(super) fn none() -> Self {
        Self { header: None }
    }

    pub(super) fn for_url(url: &str, state_dir: Option<&StateDir>) -> Self {
        Self::for_url_with(url, |authority| {
            match Keychain::for_optional(state_dir).get_github(authority) {
                Ok(token) => token,
                Err(why) => {
                    tracing::debug!(%why, "could not read git HTTPS token");
                    None
                }
            }
        })
    }

    pub(super) fn for_url_with(url: &str, lookup: impl FnOnce(&str) -> Option<String>) -> Self {
        let Some(authority) = Self::https_authority(url) else {
            return Self::none();
        };
        let Some(token) = lookup(&authority).filter(|token| !token.is_empty()) else {
            return Self::none();
        };
        let encoded = STANDARD.encode(format!("x-access-token:{token}"));
        let key = format!("http.https://{authority}/.extraHeader");
        let value = format!("Authorization: Basic {encoded}");
        Self {
            header: Some(Header {
                key,
                value,
                encoded,
                token,
            }),
        }
    }

    pub(super) fn https_authority(url: &str) -> Option<String> {
        let Ok(parsed) = reqwest::Url::parse(url.trim()) else {
            return None;
        };
        if parsed.scheme() != "https" {
            return None;
        }
        let host = parsed.host_str().filter(|host| !host.is_empty())?;
        Some(match parsed.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_string(),
        })
    }

    fn is_git_config_env(name: &str) -> bool {
        let upper = name.to_ascii_uppercase();
        matches!(upper.as_str(), "GIT_CONFIG_COUNT" | "GIT_CONFIG_PARAMETERS")
            || upper.starts_with("GIT_CONFIG_KEY_")
            || upper.starts_with("GIT_CONFIG_VALUE_")
    }

    pub(super) fn apply(&self, command: &mut Command) {
        for (name, _) in std::env::vars_os() {
            if name.to_str().is_some_and(Self::is_git_config_env) {
                command.env_remove(name);
            }
        }
        command.env("GIT_CONFIG_KEY_0", "credential.helper");
        command.env("GIT_CONFIG_VALUE_0", "");
        match &self.header {
            Some(header) => {
                command.env("GIT_CONFIG_COUNT", "2");
                command.env("GIT_CONFIG_KEY_1", &header.key);
                command.env("GIT_CONFIG_VALUE_1", &header.value);
            }
            None => {
                command.env("GIT_CONFIG_COUNT", "1");
            }
        }
    }

    pub(super) fn scrub(&self, text: &str) -> String {
        let mut out = text.to_string();
        if let Some(header) = &self.header {
            out = out.replace(
                &header.value,
                &format!("Authorization: Basic {}", Redact::BLANK),
            );
            out = out.replace(&header.encoded, Redact::BLANK);
            out = out.replace(&header.token, Redact::BLANK);
        }
        Redact::redact(&out)
    }

    pub(super) fn scrub_failed(&self, failed: Failed) -> Failed {
        match failed {
            Failed::TimedOut => Failed::TimedOut,
            Failed::Halted(why) => Failed::Halted(self.scrub(&why)),
            Failed::Reach { reach, why } => Failed::Reach {
                reach,
                why: self.scrub(&why),
            },
            Failed::Said(why) => Failed::Said(self.scrub(&why)),
        }
    }
}
