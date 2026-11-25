// `prw-dev run mode [normal|away]` (src/cmds/mode.rs): the one dev mode file ~/.pr-watch/dev-mode.json. Each test runs the
// binary with its own HOME and tools folder; nothing reads the real mode.
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct World(PathBuf);

impl World {
    fn new(name: &str) -> World {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("mode-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".pr-watch")).unwrap();
        fs::create_dir_all(dir.join("dev/topics")).unwrap();
        World(dir)
    }
    fn file(&self) -> PathBuf {
        self.0.join(".pr-watch/dev-mode.json")
    }
    fn write(&self, v: Value) {
        fs::write(self.file(), v.to_string()).unwrap();
    }
    fn read(&self) -> Option<Value> {
        serde_json::from_str(&fs::read_to_string(self.file()).ok()?).ok()
    }
    fn mode(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["run", "mode"])
            .args(args)
            .env("HOME", &self.0)
            .env("PR_WATCH_TOOLS", self.0.join("dev"))
            .output()
            .unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn mode_away_writes_away_and_drops_the_backpack_keys() {
    let w = World::new("away");
    w.write(json!({"mode": "backpack", "paused": "queue bugs", "hotspot_routers": "10.0.0.1", "other": 1}));
    let out = w.mode(&["away"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(w.read().unwrap(), json!({"mode": "away", "other": 1}));
}

#[test]
fn mode_normal_writes_normal_and_makes_the_file_when_there_is_none() {
    let w = World::new("normal");
    assert_eq!(w.mode(&["normal"]).status.code(), Some(0));
    assert_eq!(w.read().unwrap(), json!({"mode": "normal"}));
}

#[test]
fn a_mode_that_is_none_exits_2_with_the_usage_and_writes_nothing() {
    let w = World::new("night");
    w.write(json!({"mode": "normal"}));
    for word in ["night", "remote", "backpack", "off"] {
        let out = w.mode(&[word]);
        assert_eq!(out.status.code(), Some(2), "{word}");
        assert!(
            String::from_utf8_lossy(&out.stderr).starts_with("usage: mode [normal|away]"),
            "{word}"
        );
        assert_eq!(w.read().unwrap(), json!({"mode": "normal"}), "{word}");
    }
    let none = World::new("night-none");
    none.mode(&["night"]);
    assert!(none.read().is_none());
}

#[test]
fn no_word_prints_the_mode_and_while_away_the_notes_file_and_its_lines() {
    let w = World::new("show");
    assert_eq!(said(&w.mode(&[])).trim(), "mode: normal");
    w.write(json!({"mode": "off"}));
    assert_eq!(said(&w.mode(&[])).trim(), "mode: normal");
    fs::write(
        w.0.join("dev/topics/away.md"),
        "## 2026-11-14 03:00\n- a\n- b\n",
    )
    .unwrap();
    for old in ["away", "night", "remote", "backpack"] {
        w.write(json!({"mode": old}));
        let text = said(&w.mode(&[]));
        assert!(text.starts_with("mode: away"), "{old}: {text}");
        assert!(
            text.contains("dev/topics/away.md") && text.contains("3 lines"),
            "{old}: {text}"
        );
    }
}
