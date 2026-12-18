use std::path::{Path, PathBuf};
use std::process::Command;

use crate::which::Which;

pub struct Node;

impl Node {
    pub fn newest_first(mut paths: Vec<String>) -> Vec<String> {
        let number = |path: &str| -> Vec<u64> {
            let version = path
                .trim_end_matches("/bin/node")
                .rsplit("/v")
                .next()
                .unwrap_or("");
            version.split('.').map(|n| n.parse().unwrap_or(0)).collect()
        };
        paths.sort_by_key(|p| std::cmp::Reverse(number(p)));
        paths
    }

    fn runs_ts(node: &Path) -> bool {
        let out = Command::new(node)
            .args(["-p", "process.features.typescript"])
            .output();
        out.is_ok_and(|o| {
            matches!(
                String::from_utf8_lossy(&o.stdout).trim(),
                "strip" | "transform"
            )
        })
    }

    fn nvm_nodes() -> Vec<String> {
        let Some(home) = std::env::var_os("HOME") else {
            return Vec::new();
        };
        let Ok(versions) = std::fs::read_dir(PathBuf::from(home).join(".nvm/versions/node")) else {
            return Vec::new();
        };
        let found = versions
            .flatten()
            .map(|v| v.path().join("bin/node"))
            .filter(|p| p.is_file());
        Self::newest_first(found.map(|p| p.to_string_lossy().into_owned()).collect())
    }

    pub fn find() -> Option<PathBuf> {
        let fixed = ["/opt/homebrew/bin/node", "/usr/local/bin/node"].map(PathBuf::from);
        let found = Which::on_path("node")
            .into_iter()
            .chain(fixed)
            .chain(Self::nvm_nodes().into_iter().map(PathBuf::from));
        found
            .filter(|p| p.is_file())
            .find(|p| Self::runs_ts(p))
            .map(|p| std::fs::canonicalize(&p).unwrap_or(p))
    }
}

#[cfg(test)]
#[path = "tests/node.rs"]
mod tests;
