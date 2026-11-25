// The writing check of a commit that adds DECISIONS.md lines (pre-commit): only the added lines, never the old ones. An index line
// (`- **[Title](file)** — date`) is skipped: other files cite its title. The check itself is `prw writing check`.
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct DecisionsWriting;

impl DecisionsWriting {
    /// The prose a staged diff of DECISIONS.md adds (made with -U0): its added lines, a blank line between two hunks, no index lines
    pub fn added_prose(diff: &str) -> String {
        let mut out = String::new();
        for line in diff.lines() {
            if line.starts_with("@@") {
                out.push('\n'); // a hunk ends the paragraph before it
            } else if let Some(added) = line.strip_prefix('+').filter(|_| !line.starts_with("+++"))
            {
                if !added.starts_with("- **[") {
                    out.push_str(added);
                    out.push('\n');
                }
            }
        }
        out
    }

    /// The `prw` program: the one on PATH, else the one in ~/.local/bin
    fn prw() -> Option<PathBuf> {
        let home = PathBuf::from(std::env::var_os("HOME")?).join(".local/bin/prw");
        Some(if Command::new("prw").arg("--help").output().is_ok() {
            PathBuf::from("prw")
        } else {
            home
        })
        .filter(|p| p.as_os_str() == "prw" || p.is_file())
    }

    /// Runs the check on the added lines of the staged DECISIONS.md at `root`; the lines it flags (empty when it passes, or when
    /// there is nothing to check or no `prw`)
    pub fn flagged(root: &Path, git_dir: &Path) -> String {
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
            ])
            .output();
        let Ok(diff) = diff else { return String::new() };
        let prose = Self::added_prose(&String::from_utf8_lossy(&diff.stdout));
        let Some(prw) = Self::prw().filter(|_| !prose.trim().is_empty()) else {
            return String::new();
        };
        let file = git_dir.join("decisions-added.md");
        if std::fs::write(&file, &prose).is_err() {
            return String::new();
        }
        let said = Command::new(prw)
            .args(["writing", "check"])
            .arg(&file)
            .output();
        let _ = std::fs::remove_file(&file);
        match said {
            Ok(o) if !o.status.success() => {
                let all = format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                );
                all.lines()
                    .map(|l| l.replace(&file.display().to_string(), "added DECISIONS.md lines"))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            _ => String::new(),
        }
    }
}
