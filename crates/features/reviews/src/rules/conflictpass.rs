use prw_pr::readat::ReadAt;
use prw_store::decision::{Change, Decision};
use prw_types::failure::{refused, Failure};
use prw_types::PrNumber;
use std::collections::BTreeSet;
use std::fmt::Write as _;

pub const CONFLICT_FILES: &str = "conflict-files";
pub const CONFLICT_BASE: &str = "conflict-base";
const CONTEXT: usize = 6;
const MAX_PRINT: usize = 400;
const MARKER: &str = "<!-- pr-watch:conflict-suggestions -->";

pub struct ConflictFileDiff {
    pub name: String,
    pub theirs: String,
    pub ours: String,
    pub merged: String,
}

pub struct ConflictStartSnap {
    pub number: PrNumber,
    pub repo_slug: String,
    pub head_sha: String,
    pub onto: String,
    pub onto_sha: String,
    pub base_sha: String,
    pub head_short: String,
    pub base_short: String,
    pub file_path: String,
    pub files: Vec<ConflictFileDiff>,
}

pub struct ConflictPassRule;

impl ConflictPassRule {
    pub fn choose_base(base: &str, main: &str, base_merged: Option<bool>) -> String {
        if main.is_empty() || base == main {
            return base.into();
        }
        if base_merged == Some(true) {
            main.into()
        } else {
            base.into()
        }
    }

    pub fn hunks(text: &str) -> String {
        let lines: Vec<&str> = text.lines().collect();
        let mut keep = BTreeSet::new();
        for (at, line) in lines.iter().enumerate() {
            if line.starts_with("<<<<<<<") {
                let end = (at..lines.len())
                    .find(|n| lines[*n].starts_with(">>>>>>>"))
                    .unwrap_or(lines.len().saturating_sub(1));
                keep.extend(at.saturating_sub(CONTEXT)..(end + CONTEXT + 1).min(lines.len()));
            }
        }
        let mut shown: Vec<String> = Vec::new();
        let mut last: Option<usize> = None;
        for at in keep {
            if last.is_some_and(|before| at != before + 1) {
                shown.push("...".into());
            }
            shown.push(format!("{:>5}  {}", at + 1, lines[at]));
            last = Some(at);
        }
        shown.join("\n")
    }

    pub fn cut(text: &str) -> String {
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() <= MAX_PRINT {
            return text.trim_end().to_string();
        }
        format!(
            "{}\n... {} more lines",
            lines[..MAX_PRINT].join("\n"),
            lines.len() - MAX_PRINT
        )
    }

    pub fn or_none(text: String) -> String {
        if text.trim().is_empty() {
            "(none)".into()
        } else {
            text
        }
    }

    pub fn decide_start_notes(read: &ReadAt<Vec<String>>, key: &str, onto: &str) -> Decision<()> {
        Decision {
            changes: vec![
                Change::NoteText {
                    kind: CONFLICT_FILES,
                    key: key.into(),
                    value: read.value.join("\n"),
                },
                Change::NoteText {
                    kind: CONFLICT_BASE,
                    key: key.into(),
                    value: onto.into(),
                },
            ],
            actions: Vec::new(),
        }
    }

    pub fn format_start_output(snap: &ConflictStartSnap) -> String {
        let names: Vec<&str> = snap.files.iter().map(|f| f.name.as_str()).collect();
        let mut out = format!(
            "PR {} of {}: head {}, {} {}, the PR's base on {} {}.\nIn conflict: {}.\nWrite the suggestions to: {}\n\n",
            snap.number,
            snap.repo_slug,
            &snap.head_sha[..snap.head_sha.len().min(12)],
            snap.onto,
            &snap.onto_sha[..snap.onto_sha.len().min(12)],
            snap.onto,
            &snap.base_sha[..snap.base_sha.len().min(12)],
            names.join(", "),
            snap.file_path
        );
        for file in &snap.files {
            let hunk = Self::hunks(&file.merged);
            let merged_text = if hunk.is_empty() {
                "(the file itself conflicts: deleted on one side, or added on both)".into()
            } else {
                Self::cut(&hunk)
            };
            let _ = writeln!(
                out,
                "=== {}\n--- the PR's change (git diff {}..{})\n{}\n--- {}'s change since the PR's base (git diff {}..{})\n{}\n--- the merge's conflict hunks (line numbers of the merged file)\n{}\n",
                file.name,
                snap.base_short,
                snap.head_short,
                Self::or_none(Self::cut(&file.theirs)),
                snap.onto,
                snap.base_short,
                snap.onto,
                Self::or_none(Self::cut(&file.ours)),
                merged_text,
            );
        }
        out
    }

    pub fn decide_end_body(
        none: bool,
        files: Option<&str>,
        conflicts: bool,
        file_text: Result<&str, String>,
        onto: Option<&str>,
    ) -> Result<Result<String, String>, Failure> {
        if none {
            return Ok(Err("conflict pass ended; nothing posted\n".into()));
        }
        let Some(files) = files else {
            if conflicts {
                return Err(refused(
                    "no conflicting files recorded: run conflict-start first, or pass --none",
                ));
            }
            return Ok(Err(
                "no conflict with main any more: nothing posted\n".into()
            ));
        };
        let raw = file_text.map_err(refused)?;
        let text = raw.trim();
        if text.is_empty() {
            return Err(refused("the suggestions file is empty"));
        }
        let named: Vec<String> = text
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .map(|name| name.trim().trim_matches('`').to_string())
            .collect();
        let missing: Vec<&str> = files
            .lines()
            .filter(|name| !named.iter().any(|n| n == name))
            .collect();
        if !missing.is_empty() {
            return Err(refused(format!(
                "no \"## <path>\" section for {}",
                missing.join(", ")
            )));
        }
        let base = onto.unwrap_or("main");
        Ok(Ok(format!(
            "{MARKER}\n**Conflicts with {base}**: suggestions to resolve them; the author decides.\n\n{text}"
        )))
    }
}

#[cfg(test)]
#[path = "tests/conflictpass.rs"]
mod tests;
