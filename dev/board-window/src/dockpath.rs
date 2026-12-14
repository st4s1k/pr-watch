use std::fs;
use std::path::{Path, PathBuf};

pub struct DockPath;

#[derive(Eq, PartialEq, Ord, PartialOrd)]
struct NodeVersion {
    major: u64,
    minor: u64,
    patch: u64,
}

impl NodeVersion {
    fn parse(name: &str) -> Option<Self> {
        let trimmed = name.strip_prefix('v').unwrap_or(name);
        let mut nums = trimmed.split('.');
        let major = nums.next()?.parse().ok()?;
        let minor = nums.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let patch = nums.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        Some(Self {
            major,
            minor,
            patch,
        })
    }
}

impl DockPath {
    pub fn fixed(path: &str, home: &str, nvm_bin: Option<&str>) -> String {
        let mut parts: Vec<String> = path
            .split(':')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect();
        let needs_nvm = !Self::has_tool(&parts, "node") || !Self::has_tool(&parts, "tsc");
        let local = format!("{home}/.local/bin");
        let mut wanted = vec!["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"];
        if !home.is_empty() {
            wanted.push(&local);
        }
        for dir in wanted {
            if !parts.iter().any(|p| p == dir) {
                parts.push(dir.to_string());
            }
        }
        if needs_nvm {
            if let Some(dir) = Self::nvm_bin_dir(home, nvm_bin) {
                if !parts.iter().any(|p| p == &dir) {
                    parts.push(dir);
                }
            }
        }
        parts.join(":")
    }

    fn has_tool(dirs: &[String], name: &str) -> bool {
        dirs.iter().any(|dir| Path::new(dir).join(name).is_file())
    }

    fn nvm_bin_dir(home: &str, nvm_bin: Option<&str>) -> Option<String> {
        if let Some(dir) = nvm_bin.filter(|d| !d.is_empty() && Path::new(d).is_dir()) {
            return Some(dir.to_string());
        }
        if home.is_empty() {
            return None;
        }
        let versions_dir = PathBuf::from(home).join(".nvm/versions/node");
        let entries = fs::read_dir(versions_dir).ok()?;
        let mut best: Option<(NodeVersion, String)> = None;
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(name) = file_name.to_str() else {
                continue;
            };
            let Some(ver) = NodeVersion::parse(name) else {
                continue;
            };
            let bin = entry.path().join("bin");
            if !bin.is_dir() {
                continue;
            }
            let Some(bin_str) = bin.to_str().map(String::from) else {
                continue;
            };
            if best.as_ref().is_none_or(|(b, _)| ver > *b) {
                best = Some((ver, bin_str));
            }
        }
        best.map(|(_, dir)| dir)
    }
}
