use std::fs;
use std::path::{Path, PathBuf};

use crate::changelog::Changelog;
use crate::changelogkept::ChangelogKept;
use crate::git::{self, Git};
use crate::{GitError, HereError};
use prw_types::loads::{Load, Loads};

pub const BUILT_FOR: Option<&str> = option_env!("PRW_BUILT_FOR");

pub struct Here {
    pub dir: PathBuf,
    pub app: Option<PathBuf>,
}

impl Here {
    pub fn find() -> Result<Here, HereError> {
        let start = match std::env::var_os("PRW_RELEASE_DIR").filter(|dir| !dir.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => std::env::current_exe().map_err(HereError::NoOwnPlace)?,
        };
        Here::find_from(&start)
    }

    fn find_from(start: &Path) -> Result<Here, HereError> {
        let start = prw_types::hostpath::HostPath::canonical_or(start);
        for dir in start.ancestors() {
            let inside = dir.join("Resources/pr-watch");
            let dir = if inside.join("VERSION").is_file() {
                inside.as_path()
            } else {
                dir
            };
            if dir.join("VERSION").is_file() {
                let app = dir
                    .ancestors()
                    .find(|up| up.extension().is_some_and(|ext| ext == "app"))
                    .unwrap_or(dir);
                return Ok(Here {
                    dir: dir.into(),
                    app: Some(app.into()),
                });
            }
            if dir.join(".git").exists() {
                return Ok(Here {
                    dir: dir.into(),
                    app: None,
                });
            }
        }
        Err(HereError::NotHere)
    }

    pub fn program(&self) -> Result<Option<PathBuf>, HereError> {
        self.app.as_deref().map(Here::program_of).transpose()
    }

    pub fn program_of(app: &Path) -> Result<PathBuf, HereError> {
        let folder = app.join("Contents/MacOS");
        let paths = fs::read_dir(&folder)
            .and_then(|entries| {
                entries
                    .map(|entry| entry.map(|entry| entry.path()))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|why| HereError::ProgramUnread {
                folder: folder.clone(),
                why,
            })?;
        let mut files: Vec<PathBuf> = paths.into_iter().filter(|path| path.is_file()).collect();
        match (files.len(), files.pop()) {
            (1, Some(only)) => Ok(only),
            (files, _) => Err(HereError::NotOneProgram { folder, files }),
        }
    }

    fn file(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join(name))
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    }

    pub fn running_version(git: Option<&dyn Git>) -> String {
        if let Some(fixed) = std::env::var("PRW_VERSION").ok().filter(|v| !v.is_empty()) {
            return fixed;
        }
        Here::find().map_or_else(|_| "unknown".into(), |here| here.version(git))
    }

    pub fn version(&self, git: Option<&dyn Git>) -> String {
        if self.app.is_some() {
            return Some(self.file("VERSION"))
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "unknown".into());
        }
        BUILT_FOR
            .filter(|built| !built.is_empty())
            .map(str::to_string)
            .or_else(|| git.and_then(|git| git.newest_tag(&self.dir)))
            .filter(|tag| prw_types::version::Version::is_release(tag))
            .unwrap_or_else(|| "unknown".into())
    }

    pub fn upstream(&self, git: Option<&dyn Git>) -> Option<(String, String)> {
        if self.app.is_some() {
            let (host, repo) = self
                .file("UPSTREAM")
                .split_once('/')
                .map(|(h, r)| (h.to_string(), r.to_string()))?;
            return (!host.is_empty() && repo.matches('/').count() == 1).then_some((host, repo));
        }
        place(&git?.expanded_url(&self.dir)?)
    }

    pub fn track(
        &self,
        git: &dyn Git,
        wanted: &str,
    ) -> Result<(String, String, String), HereError> {
        let failed = |failed| HereError::from(GitError::Git(said(failed)));
        let remotes = git.remotes(&self.dir).map_err(failed)?;
        let wanted = if wanted.is_empty() {
            git.upstream_branch(&self.dir)
                .map_err(|_| HereError::NoUpstream)?
        } else {
            wanted.to_string()
        };
        if let Some((head, rest)) = wanted.split_once('/') {
            if !rest.is_empty() && remotes.iter().any(|remote| remote == head) {
                return Ok((head.into(), rest.into(), wanted.clone()));
            }
        }
        let remote = git
            .head_remote(&self.dir)
            .unwrap_or_else(|| "origin".into());
        Ok((remote.clone(), wanted.clone(), format!("{remote}/{wanted}")))
    }

    pub fn changelog(&self) -> String {
        ChangelogKept::text(&self.dir, || self.read_changelog())
    }

    fn read_changelog(&self) -> String {
        Loads::note(Load::Changelog);
        let index = fs::read_to_string(self.dir.join("CHANGELOG.md")).unwrap_or_default();
        Changelog(&index).text(None, |name| {
            Loads::note(Load::Changelog);
            fs::read_to_string(self.dir.join("changelog").join(format!("{name}.md"))).ok()
        })
    }
}

pub fn place(url: &str) -> Option<(String, String)> {
    let (authority, path) = match url.split_once("://") {
        Some((_, after)) => after.split_once('/')?,
        None => url
            .split_once(':')
            .filter(|(_, path)| !path.starts_with('/'))?,
    };
    let host = authority.rsplit('@').next()?.split(':').next()?;
    let repo = path.trim_matches('/').trim_end_matches(".git");
    (!host.is_empty() && repo.matches('/').count() == 1)
        .then(|| (host.to_string(), repo.to_string()))
}

pub fn said(failed: git::Failed) -> String {
    git::said(failed)
}

pub fn beside(app: &Path, tail: &str) -> PathBuf {
    let name = app
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    app.with_file_name(format!(".{name}.{tail}"))
}

#[cfg(test)]
#[path = "tests/here.rs"]
mod tests;
