use prw_dev::cmds::devsetup::hooks::SessionHooks;
use prw_dev::cmds::devsetup::Setup;
use serde_json::json;
use std::fs;
use std::path::PathBuf;

fn temp_setup(tag: &str) -> Setup {
    let repo = std::env::temp_dir().join(format!("prw-agy-hooks-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(repo.join(".git/info")).unwrap();
    fs::create_dir_all(repo.join("dev")).unwrap();
    Setup {
        t: repo.join("dev"),
        work: PathBuf::from(&repo).join("work"),
        repo,
        ran_before: false,
        missing: Vec::new(),
    }
}

#[test]
fn merge_agy_twice_yields_identical_json() {
    let mut v = json!({});
    SessionHooks::merge_agy(&mut v, "/t/dev");
    let first = serde_json::to_string_pretty(&v).unwrap();
    SessionHooks::merge_agy(&mut v, "/t/dev");
    let second = serde_json::to_string_pretty(&v).unwrap();
    assert_eq!(first, second);
    assert!(v["hooks"]["PreToolUse"].is_array());
    assert!(v["hooks"]["PreInvocation"].is_array());
    assert!(v["hooks"]["SessionStart"].is_array());
    assert!(v["hooks"]["Stop"].is_array());
    assert!(v["hooks"]["PreToolUse"][0]["hooks"].is_array());
    for event in ["PreInvocation", "SessionStart", "Stop"] {
        let entries = v["hooks"][event].as_array().unwrap();
        assert!(!entries.is_empty(), "{event}");
        for entry in entries {
            assert_eq!(entry["type"], "command", "{event}: {entry}");
            assert!(entry["command"].is_string(), "{event}: {entry}");
            assert!(entry.get("hooks").is_none(), "{event}: {entry}");
        }
    }
}

#[test]
fn ensure_writes_agy_hooks_and_excludes_it_idempotently() {
    let mut s = temp_setup("ensure");
    SessionHooks::ensure(&mut s);
    let file = s.repo.join(".agents/hooks.json");
    let first = fs::read_to_string(&file).unwrap();
    SessionHooks::ensure(&mut s);
    let second = fs::read_to_string(&file).unwrap();
    assert_eq!(first, second);
    let exclude = fs::read_to_string(s.repo.join(".git/info/exclude")).unwrap();
    assert_eq!(
        exclude
            .lines()
            .filter(|l| *l == "/.agents/hooks.json")
            .count(),
        1
    );
    let _ = fs::remove_dir_all(&s.repo);
}
