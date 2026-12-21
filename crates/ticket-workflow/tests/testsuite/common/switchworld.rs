use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use testkit::{Run, Sandbox};

pub const VERSION: &str = "v1.272.0";
pub const LABEL: &str = "local.pr-watch";
const OLD_APP: &str = "/Applications/PR Watch.app/Contents/Resources/pr-watch";

pub struct Old {
    pub s: Sandbox,
    env: Vec<(String, String)>,
}

pub fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

impl Old {
    pub fn new(config: &str) -> Old {
        let s = Sandbox::new(super::PRW);
        s.config(config);
        write(&s.state().join("actions.log"), "the old app ran here\n");
        s.install("fake-launchctl", "launchctl");
        s.install("fake-tmux", "tmux");
        let release = s.root().join("PR Watch.app/Contents/Resources/pr-watch");
        write(&release.join("VERSION"), &format!("{VERSION}\n"));
        for name in ["pr-fix", "pr-review"] {
            write(
                &release.join("skills-prw").join(name).join("SKILL.md"),
                &format!("{name} in prw's words\n"),
            );
        }
        let at = |name: &str| s.root().join(name).to_string_lossy().into_owned();
        let env = vec![
            (
                "PRW_RELEASE_DIR".into(),
                release.to_string_lossy().into_owned(),
            ),
            ("FAKE_LAUNCHCTL_LOG".into(), at("launchctl.log")),
            ("FAKE_LAUNCHCTL_LOADED".into(), at("launchctl-loaded")),
            ("FAKE_TMUX_LOG".into(), at("tmux.log")),
            ("FAKE_TMUX_SESSIONS".into(), at("tmux-sessions")),
        ];
        Old { s, env }
    }

    pub fn state(&self, name: &str) -> PathBuf {
        self.s.state().join(name)
    }

    pub fn home(&self, name: &str) -> PathBuf {
        self.s.home().join(name)
    }

    pub fn launch_agent(&self) {
        write(
            &self.home(&format!("Library/LaunchAgents/{LABEL}.plist")),
            "<plist/>\n",
        );
        write(&self.s.root().join("launchctl-loaded"), "");
    }

    pub fn tmux(&self, sessions: &[(&str, &str)]) {
        let rows: String = sessions
            .iter()
            .fold(String::new(), |mut out, (name, screen)| {
                let _ = writeln!(out, "{name}\t{screen}");
                out
            });
        write(&self.s.root().join("tmux-sessions"), &rows);
    }

    pub fn calls(&self, log: &str) -> Vec<Vec<String>> {
        fs::read_to_string(self.s.root().join(log))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    pub fn skill(&self, name: &str, files: &[(&str, &str)], mine: &[(&str, &str)]) {
        for (file, text) in files {
            write(&self.state("skills-base").join(name).join(file), text);
            write(&self.state("skills").join(name).join(file), text);
        }
        for (file, text) in mine {
            write(&self.state("skills").join(name).join(file), text);
        }
        let link = self.home(&format!(".claude/skills/{name}"));
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        prw_core::sessionskills::SessionSkills::symlink(&self.state("skills").join(name), &link)
            .unwrap();
    }

    pub fn claude_settings(&self, settings: &Value) {
        write(&self.home(".claude/settings.json"), &settings.to_string());
    }

    pub fn settings(&self) -> Value {
        let text = fs::read_to_string(self.home(".claude/settings.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    pub fn env(&self) -> Vec<(&str, &str)> {
        self.env
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect()
    }

    pub fn switch(&self) -> Run {
        self.s.prw_with(&self.env(), "", &["install", "--switch"])
    }

    pub fn db(&self) -> prw_store::store::Db {
        prw_store::store::open(&self.state("pr-watch.db")).unwrap()
    }

    pub fn memory(&self, key: &str) -> Option<String> {
        self.db()
            .rx()
            .query_row("SELECT value FROM memory WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .ok()
    }
}

pub fn old_settings() -> Value {
    let hook =
        |command: &str| serde_json::json!({"hooks": [{"type": "command", "command": command}]});
    let old = format!("\"{OLD_APP}/bin/session-start.sh\" --watched-only");
    serde_json::json!({
        "hooks": {"SessionStart": [hook(&old), hook("echo mine")], "UserPromptSubmit": [hook(&old)]},
        "permissions": {"allow": [
            format!("Bash({OLD_APP}/bin/pr-watch-ctl.sh:*)"), "Bash(launchctl:*)", "Bash(ls:*)",
        ]},
    })
}
