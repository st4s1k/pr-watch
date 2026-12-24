use prw_types::version::Version;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildVersion {
    pub full: String,
    pub short: String,
}

impl BuildVersion {
    fn short_of(version: &str) -> String {
        let with_v = if version.starts_with('v') {
            version.to_string()
        } else {
            format!("v{version}")
        };
        match Version::lead(&with_v) {
            Some(lead) => {
                let tail = &with_v[lead.len()..];
                if tail.is_empty() || tail.starts_with('+') {
                    lead.strip_prefix('v').unwrap_or("0.0.0").to_string()
                } else {
                    "0.0.0".to_string()
                }
            }
            None => "0.0.0".to_string(),
        }
    }

    fn format_describe(described: &str) -> String {
        let trimmed = described.trim();
        if let Some((before_g, hex)) = trimmed.rsplit_once("-g") {
            let valid_hex =
                !hex.is_empty() && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            if valid_hex {
                if let Some((prefix, count)) = before_g.rsplit_once('-') {
                    let valid_count =
                        !count.is_empty() && count.bytes().all(|b| b.is_ascii_digit());
                    if valid_count {
                        return format!("{prefix}+{count}");
                    }
                }
            }
        }
        trimmed.to_string()
    }

    pub fn from_raw(version: &str) -> Self {
        Self {
            full: version.to_string(),
            short: Self::short_of(version),
        }
    }

    pub fn from_describe(described: &str) -> Self {
        let full = Self::format_describe(described);
        Self::from_raw(&full)
    }

    pub fn resolve(explicit: Option<&str>, repo_dir: &Path) -> Self {
        if let Some(version) = explicit.filter(|s| !s.is_empty()) {
            return Self::from_raw(version);
        }
        let Ok(out) = Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args(["describe", "--tags", "--match", "v[0-9]*", "--always"])
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
        else {
            return Self::from_raw("v0.0.0");
        };
        if !out.status.success() {
            return Self::from_raw("v0.0.0");
        }
        let described = String::from_utf8_lossy(&out.stdout);
        let trimmed = described.trim();
        if trimmed.is_empty() {
            Self::from_raw("v0.0.0")
        } else {
            Self::from_describe(trimmed)
        }
    }
}
