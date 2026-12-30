use crate::tree::FileTree;
use crate::BundleError;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeakHit {
    pub relative_path: String,
}

impl LeakHit {
    pub fn message(&self) -> String {
        format!("{} holds a home folder path", self.relative_path)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeakCheck {
    user: Option<String>,
    home: Option<String>,
}

impl LeakCheck {
    fn non_empty_var(key: &str) -> Option<String> {
        std::env::var(key).ok().filter(|val| !val.is_empty())
    }

    fn current_user() -> Option<String> {
        if let Ok(out) = Command::new("id").arg("-un").output() {
            if out.status.success() {
                let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !name.is_empty() {
                    return Some(name);
                }
            }
        }
        Self::non_empty_var("USERNAME")
    }

    pub fn for_process() -> Self {
        let home = if cfg!(windows) {
            Self::non_empty_var("USERPROFILE").or_else(|| Self::non_empty_var("HOME"))
        } else {
            Self::non_empty_var("HOME").or_else(|| Self::non_empty_var("USERPROFILE"))
        };
        Self {
            user: Self::current_user(),
            home,
        }
    }

    pub fn with_user_and_home(user: Option<String>, home: Option<String>) -> Self {
        Self { user, home }
    }

    pub fn needles(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(user) = self.user.as_deref().filter(|s| !s.is_empty()) {
            out.push(format!("/Users/{user}"));
        }
        if let Some(home) = self.home.as_deref().filter(|s| !s.is_empty() && *s != "/") {
            if !out.iter().any(|existing| existing == home) {
                out.push(home.to_string());
            }
        }
        out
    }

    fn contains_any(haystack: &[u8], needles: &[&[u8]]) -> bool {
        needles.iter().any(|needle| {
            !needle.is_empty()
                && haystack
                    .windows(needle.len())
                    .any(|window| window == *needle)
        })
    }

    fn scan_root(
        work: &Path,
        root: &Path,
        needles: &[&[u8]],
    ) -> Result<Option<LeakHit>, BundleError> {
        FileTree::skipping_symlinks().find(root, &mut |path| {
            let bytes = fs::read(path)
                .map_err(|err| BundleError::Failed(format!("read {}: {err}", path.display())))?;
            if Self::contains_any(&bytes, needles) {
                let rel = path.strip_prefix(work).unwrap_or(path);
                return Ok(Some(LeakHit {
                    relative_path: FileTree::slash_path(rel),
                }));
            }
            Ok(None)
        })
    }

    pub fn scan(&self, work: &Path, app_dir_name: &str) -> Result<Option<LeakHit>, BundleError> {
        let owned = self.needles();
        if owned.is_empty() {
            return Ok(None);
        }
        let needles: Vec<&[u8]> = owned.iter().map(String::as_bytes).collect();

        let mut roots = Vec::new();
        let app = work.join(app_dir_name);
        match fs::symlink_metadata(&app) {
            Ok(meta) if meta.file_type().is_dir() => roots.push(app),
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(BundleError::Failed(format!(
                    "stat {}: {err}",
                    app.display()
                )));
            }
        }

        let mut dsyms = Vec::new();
        for entry in fs::read_dir(work)
            .map_err(|err| BundleError::Failed(format!("read {}: {err}", work.display())))?
        {
            let entry = entry
                .map_err(|err| BundleError::Failed(format!("read {}: {err}", work.display())))?;
            if !entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with("dSYM-"))
            {
                continue;
            }
            let path = entry.path();
            let ft = entry
                .file_type()
                .map_err(|err| BundleError::Failed(format!("stat {}: {err}", path.display())))?;
            if ft.is_dir() && !ft.is_symlink() {
                dsyms.push(path);
            }
        }
        dsyms.sort();
        roots.extend(dsyms);

        for root in roots {
            if let Some(hit) = Self::scan_root(work, &root, &needles)? {
                return Ok(Some(hit));
            }
        }
        Ok(None)
    }
}
