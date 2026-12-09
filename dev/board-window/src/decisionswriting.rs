use std::path::Path;
use std::process::Command;

pub struct DecisionsWriting;

impl DecisionsWriting {
    pub fn added_prose(diff: &str) -> String {
        let mut out = String::new();
        for line in diff.lines() {
            if line.starts_with("@@") {
                out.push('\n');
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
        if prose.trim().is_empty() {
            return String::new();
        }
        let prw = crate::ship::prw::Prw::fallback_program();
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
