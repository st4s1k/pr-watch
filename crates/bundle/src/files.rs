use crate::BundleError;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseFiles {
    paths: Vec<String>,
}

impl ReleaseFiles {
    pub const PATHS: [&'static str; 6] = [
        "skills-prw",
        "config.example.json",
        "CHANGELOG.md",
        "changelog",
        "LICENSE-MIT",
        "LICENSE-APACHE",
    ];

    pub fn in_repo(repo_dir: &Path) -> Result<Self, BundleError> {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo_dir)
            .args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
                "--",
            ])
            .args(Self::PATHS)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .map_err(|err| BundleError::Failed(format!("git ls-files failed: {err}")))?;
        if !out.status.success() {
            return Err(BundleError::Failed(format!(
                "git ls-files failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        let listed = out
            .stdout
            .split(|byte| *byte == 0)
            .filter(|slice| !slice.is_empty())
            .map(|slice| String::from_utf8_lossy(slice).into_owned());
        Ok(Self::filter(repo_dir, listed))
    }

    pub fn filter(repo_dir: &Path, paths: impl IntoIterator<Item = String>) -> Self {
        let kept = paths
            .into_iter()
            .filter(|path| {
                !path.is_empty() && Self::is_included(path) && repo_dir.join(path).exists()
            })
            .collect();
        Self { paths: kept }
    }

    pub fn is_included(path: &str) -> bool {
        if path.starts_with("skills-prw/prw-tests/") {
            return true;
        }
        if path.contains("/tests/") || path.as_bytes().ends_with(b".sh") {
            return false;
        }
        true
    }

    pub fn paths(&self) -> &[String] {
        &self.paths
    }
}
