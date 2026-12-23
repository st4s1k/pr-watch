use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;

pub struct AddedDecisionFile {
    pub path: String,
    pub prose: String,
}

pub struct DecisionsWriting;

impl DecisionsWriting {
    fn parse_hunk_start(line: &str) -> Option<usize> {
        let after_plus = line.split_once(" +")?.1;
        let num = after_plus.split([',', ' ']).next().unwrap_or_default();
        num.parse().ok()
    }

    pub(crate) fn each_file(diff: &str, mut f: impl FnMut(&str, &str)) {
        let mut current_path: Option<String> = None;
        let mut current_diff = String::new();
        for line in diff.lines() {
            if line.starts_with("diff --git ") {
                if let Some(path) = current_path.take() {
                    f(&path, &current_diff);
                }
                current_diff.clear();
            } else if let Some(path) = line.strip_prefix("+++ b/") {
                current_path = Some(path.to_string());
            } else {
                current_diff.push_str(line);
                current_diff.push('\n');
            }
        }
        if let Some(path) = current_path {
            f(&path, &current_diff);
        }
    }

    pub(crate) fn each_added_hunk(diff: &str, mut f: impl FnMut(usize, &str)) {
        let mut next_line: usize = 1;
        let mut block_start: usize = 1;
        let mut block = String::new();
        for line in diff.lines() {
            if line.starts_with("@@") {
                if !block.is_empty() {
                    f(block_start, &block);
                    block.clear();
                }
                if let Some(start) = Self::parse_hunk_start(line) {
                    next_line = start;
                }
            } else if let Some(added) = line.strip_prefix('+').filter(|_| !line.starts_with("+++"))
            {
                if block.is_empty() {
                    block_start = next_line;
                }
                block.push_str(added);
                block.push('\n');
                next_line += 1;
            } else if line.starts_with(' ') {
                if !block.is_empty() {
                    f(block_start, &block);
                    block.clear();
                }
                next_line += 1;
            } else if line.starts_with('-') && !line.starts_with("---") && !block.is_empty() {
                f(block_start, &block);
                block.clear();
            }
        }
        if !block.is_empty() {
            f(block_start, &block);
        }
    }

    pub fn added_prose(diff: &str) -> String {
        let mut out = String::new();
        let mut in_frontmatter = false;
        let mut seen_added = false;
        Self::each_added_hunk(diff, |_, hunk| {
            out.push('\n');
            for added in hunk.lines() {
                if !seen_added && added.trim() == "---" {
                    in_frontmatter = true;
                    seen_added = true;
                    continue;
                }
                seen_added = true;
                if in_frontmatter {
                    if added.trim() == "---" {
                        in_frontmatter = false;
                    }
                    continue;
                }
                if !added.starts_with("- **[") {
                    out.push_str(added);
                    out.push('\n');
                }
            }
        });
        out
    }

    pub fn added_by_file(diff: &str) -> Vec<AddedDecisionFile> {
        let mut files = Vec::new();
        Self::each_file(diff, |path, file_diff| {
            let prose = Self::added_prose(file_diff);
            if !prose.trim().is_empty() {
                files.push(AddedDecisionFile {
                    path: path.to_string(),
                    prose,
                });
            }
        });
        files
    }

    pub fn own_in_merge(to_head: &str, to_other: &str) -> String {
        let mut other_added: HashMap<String, HashSet<String>> = HashMap::new();
        Self::each_file(to_other, |path, file_diff| {
            let lines = other_added.entry(path.to_string()).or_default();
            Self::each_added_hunk(file_diff, |_, hunk| {
                for line in hunk.lines() {
                    lines.insert(line.to_string());
                }
            });
        });

        let mut out = String::new();
        let mut current_path: Option<&str> = None;
        for line in to_head.lines() {
            if line.starts_with("diff --git ") {
                current_path = None;
                out.push_str(line);
                out.push('\n');
            } else if let Some(path) = line.strip_prefix("+++ b/") {
                current_path = Some(path);
                out.push_str(line);
                out.push('\n');
            } else if let Some(added) = line.strip_prefix('+').filter(|_| !line.starts_with("+++"))
            {
                let in_other = current_path
                    .and_then(|path| other_added.get(path))
                    .is_some_and(|lines| lines.contains(added));
                if in_other {
                    out.push_str(line);
                    out.push('\n');
                }
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        out
    }

    fn staged_diff(root: &Path, base: Option<&str>) -> Option<String> {
        let mut cmd = Command::new("git");
        cmd.arg("-C")
            .arg(root)
            .args(["diff", "--cached", "-U0", "--no-color"]);
        if let Some(rev) = base {
            cmd.arg(rev);
        }
        let output = cmd
            .args(["--", "DECISIONS.md", "decisions/"])
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn has_merge_head(root: &Path) -> bool {
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["rev-parse", "-q", "--verify", "MERGE_HEAD"])
            .output()
            .is_ok_and(|out| out.status.success())
    }

    pub fn flagged(root: &Path) -> String {
        let Some(to_head) = Self::staged_diff(root, None) else {
            return String::new();
        };
        let diff = if Self::has_merge_head(root) {
            match Self::staged_diff(root, Some("MERGE_HEAD")) {
                Some(to_other) => Self::own_in_merge(&to_head, &to_other),
                None => to_head,
            }
        } else {
            to_head
        };
        let by_file = Self::added_by_file(&diff);
        if by_file.is_empty() {
            return String::new();
        }
        let mut flagged = Vec::new();
        for added in by_file {
            let (lines, faults) = prw_writing::Check {
                path: &added.path,
                text: &added.prose,
            }
            .report();
            if faults.any() {
                flagged.push(lines.join("\n"));
            }
        }
        flagged.join("\n")
    }
}
