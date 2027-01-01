use std::fmt;
use std::path::Path;
use std::process::Command;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use prw_core::git::Failed;
use prw_types::redact::Redact;
use prw_types::statedir::StateDir;

use crate::keychain::Keychain;
use crate::testenv::TestEnv;

const TEST_GLOBAL_CONFIG: &str = "PRW_TEST_GIT_CONFIG_GLOBAL";
const TEST_ALLOW_PROTOCOL: &str = "PRW_TEST_GIT_ALLOW_PROTOCOL";

#[cfg(windows)]
const SYSTEM_PATH: &str =
    r"C:\Program Files\Git\cmd;C:\Program Files\Git\usr\bin;C:\Windows\System32;C:\Windows";
#[cfg(not(windows))]
const SYSTEM_PATH: &str =
    "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/home/linuxbrew/.linuxbrew/bin";

#[cfg(windows)]
const NULL_CONFIG: &str = "NUL";
#[cfg(not(windows))]
const NULL_CONFIG: &str = "/dev/null";

struct Header {
    key: String,
    value: String,
    encoded: String,
    token: String,
}

pub(super) struct HttpsAuth {
    header: Option<Header>,
    pub(super) urls: Vec<String>,
    remote: Option<String>,
}

impl fmt::Debug for HttpsAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpsAuth")
            .field("configured", &self.header.is_some())
            .finish_non_exhaustive()
    }
}

impl HttpsAuth {
    pub(super) fn none() -> Self {
        Self {
            header: None,
            urls: Vec::new(),
            remote: None,
        }
    }

    pub(super) fn pinned_urls(url: &str) -> Vec<String> {
        let trimmed = url.trim();
        if trimmed.is_empty() || trimmed.contains(['\n', '\r']) {
            return Vec::new();
        }
        let base = trimmed.trim_end_matches('/');
        if base.is_empty() {
            return Vec::new();
        }
        let trailing = (trimmed.len() - base.len()).max(1);
        (0..=trailing + 1)
            .map(|slashes| format!("{base}{}", "/".repeat(slashes)))
            .collect()
    }

    pub(super) fn is_blocked_ssl_config_key(key: &str) -> bool {
        let Some((section, rest)) = key.split_once('.') else {
            return false;
        };
        if !section.eq_ignore_ascii_case("http") {
            return false;
        }
        let var = rest.rsplit('.').next().unwrap_or(rest);
        var.eq_ignore_ascii_case("sslCAInfo")
            || var.eq_ignore_ascii_case("sslCAPath")
            || var.eq_ignore_ascii_case("proxySSLCAInfo")
            || var.eq_ignore_ascii_case("sslBackend")
    }

    pub(super) fn is_blocked_proxy_config_key(key: &str) -> bool {
        let Some((section, rest)) = key.split_once('.') else {
            return false;
        };
        let var = rest.rsplit('.').next().unwrap_or(rest);
        var.eq_ignore_ascii_case("proxy")
            && (section.eq_ignore_ascii_case("http") || section.eq_ignore_ascii_case("remote"))
    }

    pub(super) fn in_managed_checkout(state_dir: Option<&StateDir>, dir: &Path) -> bool {
        let canon = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        state_dir.is_some_and(|state| canon(dir).starts_with(canon(&state.checkouts())))
    }

    pub(super) fn with_remote(mut self, remote: &str) -> Self {
        let trimmed = remote.trim();
        if !trimmed.is_empty()
            && !trimmed.contains("://")
            && !trimmed.starts_with('-')
            && !trimmed.contains(['\n', '\r'])
        {
            self.remote = Some(trimmed.to_string());
        }
        self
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

    pub(super) fn for_urls(urls: &[String], state_dir: Option<&StateDir>) -> Result<Self, Failed> {
        Self::for_urls_with(urls, |authority| {
            match Keychain::for_optional(state_dir).get_github(authority) {
                Ok(token) => token,
                Err(why) => {
                    tracing::debug!(%why, "could not read git HTTPS token");
                    None
                }
            }
        })
    }

    pub(super) fn for_urls_with(
        urls: &[String],
        lookup: impl FnOnce(&str) -> Option<String>,
    ) -> Result<Self, Failed> {
        let Some((primary, rest)) = urls.split_first() else {
            return Ok(Self::none());
        };
        let mut auth = Self::for_url_with(primary, lookup);
        if auth.header.is_some() {
            let authority = Self::https_authority(primary);
            if rest
                .iter()
                .any(|url| Self::https_authority(url) != authority)
            {
                return Err(Failed::Said(
                    "refused secondary git URL off the signed HTTPS authority".to_string(),
                ));
            }
        }
        for url in rest {
            for pinned in Self::pinned_urls(url) {
                if !auth.urls.contains(&pinned) {
                    auth.urls.push(pinned);
                }
            }
        }
        Ok(auth)
    }

    pub(super) fn for_url_with(url: &str, lookup: impl FnOnce(&str) -> Option<String>) -> Self {
        let urls = Self::pinned_urls(url);
        let Some(authority) = Self::https_authority(url) else {
            return Self {
                header: None,
                urls,
                remote: None,
            };
        };
        let Some(token) = lookup(&authority).filter(|token| !token.is_empty()) else {
            return Self {
                header: None,
                urls,
                remote: None,
            };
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
            urls,
            remote: None,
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

    fn is_blocked_env(name: &str, in_agent: bool) -> bool {
        let upper = name.to_ascii_uppercase();
        let always = matches!(
            upper.as_str(),
            "GIT_CONFIG_COUNT"
                | "GIT_CONFIG_PARAMETERS"
                | "GIT_CURL_VERBOSE"
                | "GIT_EXEC_PATH"
                | "GIT_TEMPLATE_DIR"
                | "GIT_CONFIG"
                | "GIT_CONFIG_GLOBAL"
                | "GIT_CONFIG_SYSTEM"
                | "GIT_CONFIG_NOSYSTEM"
                | "GIT_COMMON_DIR"
                | "GIT_OBJECT_DIRECTORY"
                | "GIT_ALTERNATE_OBJECT_DIRECTORIES"
                | "GIT_ALLOW_PROTOCOL"
                | "GIT_PROTOCOL_FROM_USER"
                | "GIT_SHELL_PATH"
                | "GIT_PROXY_COMMAND"
                | "GIT_ASKPASS"
                | "SSH_ASKPASS"
                | "GIT_EXTERNAL_DIFF"
                | "CURL_CA_BUNDLE"
                | "OPENSSL_CONF"
                | "OPENSSL_MODULES"
                | "OPENSSL_ENGINES"
                | "SSLKEYLOGFILE"
        ) || upper.starts_with("GIT_CONFIG_KEY_")
            || upper.starts_with("GIT_CONFIG_VALUE_")
            || upper.starts_with("GIT_TRACE")
            || upper.starts_with("GIT_SSH")
            || upper.starts_with("GIT_SSL_")
            || upper.starts_with("GIT_PROXY_SSL_")
            || upper.starts_with("SSL_CERT_")
            || upper.starts_with("DYLD_")
            || upper.starts_with("LD_");
        if always {
            return true;
        }
        in_agent
            && matches!(
                upper.as_str(),
                "HTTP_PROXY" | "HTTPS_PROXY" | "ALL_PROXY" | "NO_PROXY" | "PATH"
            )
    }

    pub(super) fn scrub_env(command: &mut Command) {
        let in_agent = prw_core::session::env::in_agent_session();
        for (name, _) in std::env::vars_os() {
            if name
                .to_str()
                .is_some_and(|text| Self::is_blocked_env(text, in_agent))
            {
                command.env_remove(name);
            }
        }
        if let Some(protocol) = TestEnv::var(TEST_ALLOW_PROTOCOL).filter(|value| !value.is_empty())
        {
            command.env("GIT_ALLOW_PROTOCOL", protocol);
        }
        if in_agent {
            command.env("PATH", SYSTEM_PATH);
            command.env("GIT_CONFIG_NOSYSTEM", "1");
            let global = TestEnv::var(TEST_GLOBAL_CONFIG).filter(|path| !path.is_empty());
            command.env(
                "GIT_CONFIG_GLOBAL",
                global.as_deref().unwrap_or(NULL_CONFIG),
            );
        }
    }

    pub(super) fn scrub_env_local_only(command: &mut Command) {
        Self::scrub_env(command);
        command.env("GIT_CONFIG_NOSYSTEM", "1");
        command.env("GIT_CONFIG_GLOBAL", NULL_CONFIG);
    }

    pub(super) fn apply(&self, command: &mut Command) {
        Self::scrub_env(command);
        let in_agent = prw_core::session::env::in_agent_session();
        let mut configs: Vec<(String, String)> = Vec::new();
        configs.push(("credential.helper".to_string(), String::new()));
        if let Some(header) = &self.header {
            configs.push((header.key.clone(), header.value.clone()));
            configs.push(("http.sslVerify".to_string(), "true".to_string()));
        }
        configs.push(("core.askPass".to_string(), String::new()));
        configs.push(("core.alternateRefsCommand".to_string(), String::new()));
        if self.header.is_some() {
            configs.push(("core.sshCommand".to_string(), String::new()));
            configs.push(("core.gitProxy".to_string(), String::new()));
            configs.push(("fetch.recurseSubmodules".to_string(), "false".to_string()));
            configs.push(("push.recurseSubmodules".to_string(), "no".to_string()));
            configs.push(("transfer.bundleURI".to_string(), "false".to_string()));
            for url in &self.urls {
                configs.push((format!("http.{url}.sslVerify"), "true".to_string()));
            }
        }
        if self.header.is_some() || in_agent {
            configs.push(("http.curloptResolve".to_string(), String::new()));
            for url in &self.urls {
                configs.push((format!("http.{url}.curloptResolve"), String::new()));
            }
        }
        if in_agent {
            configs.push(("http.proxy".to_string(), String::new()));
            for url in &self.urls {
                configs.push((format!("http.{url}.proxy"), String::new()));
            }
            if let Some(remote) = &self.remote {
                configs.push((format!("remote.{remote}.proxy"), String::new()));
            }
        }
        command.env("GIT_CONFIG_COUNT", configs.len().to_string());
        for (index, (key, value)) in configs.into_iter().enumerate() {
            command.env(format!("GIT_CONFIG_KEY_{index}"), key);
            command.env(format!("GIT_CONFIG_VALUE_{index}"), value);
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
