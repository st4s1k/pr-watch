//! What the switch's tests share: the old app as `~/.pr-watch` left it (its LaunchAgent, its tmux server, its skill
//! copies, its hook and rules in Claude's settings, its per-PR files), a release folder that holds the new skills
//! (`skills-prw/`) and a `VERSION`, and the fake launchctl and tmux that write their calls down.
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use testkit::{Run, Sandbox};

pub const VERSION: &str = "v1.272.0";
pub const LABEL: &str = "local.pr-watch";
const OLD_APP: &str = "/Applications/PR Watch.app/Contents/Resources/pr-watch";

/// A sandbox with the old app's leavings and the fakes on its PATH.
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

    /// The LaunchAgent the old install made, loaded.
    pub fn launch_agent(&self) {
        write(
            &self.home(&format!("Library/LaunchAgents/{LABEL}.plist")),
            "<plist/>\n",
        );
        write(&self.s.root().join("launchctl-loaded"), "");
    }

    /// The old app's tmux server with these sessions: (name, what the window shows).
    pub fn tmux(&self, sessions: &[(&str, &str)]) {
        let rows: String = sessions
            .iter()
            .map(|(name, screen)| format!("{name}\t{screen}\n"))
            .collect();
        write(&self.s.root().join("tmux-sessions"), &rows);
    }

    pub fn calls(&self, log: &str) -> Vec<Vec<String>> {
        fs::read_to_string(self.s.root().join(log))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// An installed skill the old app made: the copy, the release's files it came from, and the link.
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
        #[cfg(unix)]
        std::os::unix::fs::symlink(self.state("skills").join(name), link).unwrap();
    }

    /// Claude's settings as the old app left them.
    pub fn claude_settings(&self, settings: &Value) {
        write(&self.home(".claude/settings.json"), &settings.to_string());
    }

    pub fn settings(&self) -> Value {
        let text = fs::read_to_string(self.home(".claude/settings.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// The environment the fakes and the release folder are found by.
    pub fn env(&self) -> Vec<(&str, &str)> {
        self.env
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect()
    }

    pub fn switch(&self) -> Run {
        self.s.prw_with(&self.env(), "", &["install", "--switch"])
    }

    pub fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.state("pr-watch.db")).unwrap()
    }

    /// The text of one row of the memory table.
    pub fn memory(&self, key: &str) -> Option<String> {
        self.db()
            .query_row("SELECT value FROM memory WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .ok()
    }
}

/// The old app's hook and rules in Claude's settings, with a rule and a hook that are not its.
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
