use crate::cmds::githubrelease::expected_assets;
use crate::reader::releases::NextRelease;
use prw_core::changelog::Changelog;
use prw_types::version::Version;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseCutError {
    #[error("CHANGELOG.md does not start with a \"## Unreleased\" section: add the changes there")]
    MissingUnreleased,
    #[error("the \"## Unreleased\" section of CHANGELOG.md is empty")]
    EmptyUnreleased,
    #[error("{0}: a release is named like v1.2.0")]
    BadVersion(String),
    #[error("{0} exists already")]
    TagExists(String),
    #[error("{version} is not newer than {newest}, the newest release")]
    NotNewer { version: String, newest: String },
    #[error("the build made no {0}, which the updater looks for")]
    MissingFile(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseCut {
    pub changelog: String,
    pub release_file: String,
    pub notes: String,
}

impl ReleaseCut {
    pub fn cut(changelog: &str, version: &str, day: &str) -> Result<Self, ReleaseCutError> {
        let first = changelog.lines().find(|line| line.starts_with("## "));
        if first.is_none_or(|line| line.trim_end() != "## Unreleased") {
            return Err(ReleaseCutError::MissingUnreleased);
        }
        let section = Changelog(changelog).unreleased();
        let body = section.split_once('\n').map_or("", |(_, rest)| rest);
        let note_lines: Vec<&str> = body.lines().skip_while(|line| line.is_empty()).collect();
        if note_lines.iter().all(|line| line.trim().is_empty()) {
            return Err(ReleaseCutError::EmptyUnreleased);
        }
        let notes = format!("{}\n", note_lines.join("\n"));
        let release_file = format!("## {version} · {day}\n{body}");
        let titles = NextRelease::unreleased_titles(changelog);
        let entry = if titles.is_empty() {
            format!("- [{version}](changelog/{version}.md) · {day}")
        } else {
            format!(
                "- [{version}](changelog/{version}.md) · {day} · {}",
                titles.join("; ")
            )
        };
        let month = day.rsplit_once('-').map_or(day, |(prefix, _)| prefix);
        let updated = Self::rewrite_index(changelog, month, &entry);
        Ok(Self {
            changelog: updated,
            release_file,
            notes,
        })
    }

    pub fn check_version(
        version: &str,
        remote_tags: &[impl AsRef<str>],
        merged_tags: &[impl AsRef<str>],
    ) -> Result<(), ReleaseCutError> {
        let valid = Version::is_release(version)
            && version
                .bytes()
                .skip(1)
                .all(|byte| byte.is_ascii_digit() || byte == b'.');
        if !valid {
            let shown = if version.is_empty() {
                "no version"
            } else {
                version
            };
            return Err(ReleaseCutError::BadVersion(shown.to_string()));
        }
        let exists = remote_tags
            .iter()
            .map(AsRef::as_ref)
            .chain(merged_tags.iter().map(AsRef::as_ref))
            .any(|tag| tag == version);
        if exists {
            return Err(ReleaseCutError::TagExists(version.to_string()));
        }
        let all = remote_tags
            .iter()
            .map(|tag| tag.as_ref().to_string())
            .chain(merged_tags.iter().map(|tag| tag.as_ref().to_string()));
        if let Some(newest) = Version::newest_first(all).into_iter().next() {
            if !Version::newer(version, &newest) {
                return Err(ReleaseCutError::NotNewer {
                    version: version.to_string(),
                    newest,
                });
            }
        }
        Ok(())
    }

    pub fn notes_from_release(text: &str) -> String {
        let mut lines = text.lines().peekable();
        if lines.peek().is_some_and(|line| line.starts_with("## ")) {
            lines.next();
        }
        let body: Vec<&str> = lines.skip_while(|line| line.is_empty()).collect();
        if body.is_empty() {
            String::new()
        } else {
            format!("{}\n", body.join("\n"))
        }
    }

    pub fn upload_files(dir: &Path, version: &str) -> Result<Vec<PathBuf>, ReleaseCutError> {
        let mut files = Vec::new();
        for name in expected_assets(version) {
            let path = dir.join(&name);
            if !Self::non_empty_file(&path) {
                return Err(ReleaseCutError::MissingFile(name));
            }
            files.push(path);
        }
        for name in [
            format!("pr-watch-{version}.dSYM.zip"),
            format!("ticket-workflow-{version}.dSYM.zip"),
        ] {
            let path = dir.join(name);
            if Self::non_empty_file(&path) {
                files.push(path);
            }
        }
        Ok(files)
    }

    fn non_empty_file(path: &Path) -> bool {
        fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() > 0)
    }

    fn rewrite_index(changelog: &str, month: &str, entry: &str) -> String {
        let month_heading = format!("## {month}");
        let mut out = Vec::new();
        let mut cut = false;
        let mut skipping = false;
        let mut placed = false;
        let mut after = false;
        for line in changelog.lines() {
            if !cut && line.trim_end() == "## Unreleased" {
                cut = true;
                skipping = true;
                continue;
            }
            if skipping && line.starts_with("## ") {
                skipping = false;
            }
            if skipping {
                continue;
            }
            if cut && !placed && line == month_heading {
                out.push(line);
                out.push("");
                out.push(entry);
                placed = true;
                after = true;
                continue;
            }
            if after && line.trim_matches([' ', '\t']).is_empty() {
                after = false;
                continue;
            }
            if cut && !placed && line.starts_with("## ") {
                out.push(&month_heading);
                out.push("");
                out.push(entry);
                out.push("");
                placed = true;
            }
            after = false;
            out.push(line);
        }
        if cut && !placed {
            out.push(&month_heading);
            out.push("");
            out.push(entry);
        }
        if out.is_empty() {
            String::new()
        } else {
            format!("{}\n", out.join("\n"))
        }
    }
}
