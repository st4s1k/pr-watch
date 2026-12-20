use std::path::Path;
use std::process::Command;

pub struct AddedDecisionFile {
    pub path: String,
    pub prose: String,
}

pub struct DecisionsWriting;

impl DecisionsWriting {
    pub fn added_prose(diff: &str) -> String {
        let mut out = String::new();
        let mut in_frontmatter = false;
        let mut seen_added = false;
        for line in diff.lines() {
            if line.starts_with("@@") {
                out.push('\n');
            } else if let Some(added) = line.strip_prefix('+').filter(|_| !line.starts_with("+++"))
            {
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
        }
        out
    }

    pub fn added_by_file(diff: &str) -> Vec<AddedDecisionFile> {
        let mut files = Vec::new();
        let mut current_path: Option<String> = None;
        let mut current_diff = String::new();
        for line in diff.lines() {
            if line.starts_with("diff --git ") {
                if let Some(path) = current_path.take() {
                    let prose = Self::added_prose(&current_diff);
                    if !prose.trim().is_empty() {
                        files.push(AddedDecisionFile { path, prose });
                    }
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
            let prose = Self::added_prose(&current_diff);
            if !prose.trim().is_empty() {
                files.push(AddedDecisionFile { path, prose });
            }
        }
        files
    }

    pub fn flagged(root: &Path) -> String {
        let diff = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "diff",
                "--cached",
                "-U0",
                "--no-color",
                "--",
                "DECISIONS.md",
                "decisions/",
            ])
            .output();
        let Ok(diff) = diff else { return String::new() };
        let by_file = Self::added_by_file(&String::from_utf8_lossy(&diff.stdout));
        if by_file.is_empty() {
            return String::new();
        }
        let mut flagged = Vec::new();
        for added in by_file {
            let (lines, over) = prw_writing::Check {
                path: &added.path,
                text: &added.prose,
            }
            .report();
            if over {
                flagged.push(lines.join("\n"));
            }
        }
        flagged.join("\n")
    }
}
