use std::sync::{Arc, Mutex};

use prw_core::config::Settings;
use prw_core::githost::MockGitHost;
use prw_core::githost::{Summary, Wrote};
use prw_pr::engine::Ctx;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;
use prw_types::GitLogin;
use serde_json::json;

use super::ReviewersPress;

type Seen = Arc<Mutex<Vec<String>>>;

fn named(logins: &[GitLogin]) -> String {
    let logins: Vec<&str> = logins.iter().map(GitLogin::as_str).collect();
    logins.join(",")
}

fn reads(asked: &'static [&'static str]) -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads.expect_summary().returning(move |_, _| {
        Ok(Summary {
            requested: asked.iter().map(ToString::to_string).collect(),
            ..Summary::default()
        })
    });
    reads
}

fn writes_with(seen: &Seen, drop_reply: fn() -> Wrote) -> MockGitHost {
    let mut writes = MockGitHost::new();
    let kept = Arc::clone(seen);
    writes
        .expect_request_reviewers()
        .returning(move |_, _, logins| {
            kept.lock().unwrap().push(format!("ask {}", named(logins)));
            Wrote::Done(String::new())
        });
    let kept = Arc::clone(seen);
    writes
        .expect_remove_reviewers()
        .returning(move |_, _, logins| {
            kept.lock().unwrap().push(format!("drop {}", named(logins)));
            drop_reply()
        });
    writes
}

fn writes(seen: &Seen) -> MockGitHost {
    writes_with(seen, || Wrote::Done(String::new()))
}

fn run_press(
    name: &str,
    reads: &MockGitHost,
    writes: &MockGitHost,
    add: &[&str],
    remove: &[&str],
) -> (bool, String) {
    let path = std::env::temp_dir().join(format!("prw-serve-asks-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let dir = StateDir::new(&path);
    let config = json!({
        "repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}],
        "groups": {"team-api": ["mira-k", "dan", "me"]},
    });
    std::fs::write(dir.config(), config.to_string()).unwrap();
    let settings = Settings::of(&dir);
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let reg = Registry::default();
    let mut ctx = Ctx::new(&mut conn, &reg, &dir, &settings);
    let pressed = ReviewersPress {
        settings: &settings,
        account: None,
        reads,
        writes,
    };
    let pr = "orders#167".parse().unwrap();
    let planned = pressed.plan(&ctx, &pr, add, remove).unwrap();
    let applied = pressed.apply(&pr, &planned);
    let result = ReviewersPress::keep(&mut ctx, &planned, applied);
    std::fs::remove_dir_all(&path).unwrap();
    result
}

fn press(name: &str, reads: &MockGitHost, writes: &MockGitHost, add: &[&str], remove: &[&str]) {
    let (ok, message) = run_press(name, reads, writes, add, remove);
    assert!(ok, "{message}");
}

#[test]
fn reviewers_remove_then_undo() {
    let seen = Seen::default();
    let writes = writes(&seen);
    press("off", &reads(&["mira-k"]), &writes, &[], &["mira-k"]);
    press("undo", &reads(&[]), &writes, &["mira-k"], &[]);
    assert_eq!(*seen.lock().unwrap(), ["drop mira-k", "ask mira-k"]);
}

#[test]
fn reviewers_remove_refused_returns_note() {
    let seen = Seen::default();
    let writes = writes_with(&seen, || {
        Wrote::Refused(prw_core::githost::Why(
            "GitHub kept mira-k as a reviewer (CODEOWNERS or branch rules)".into(),
        ))
    });
    let (ok, message) = run_press("refused", &reads(&["mira-k"]), &writes, &[], &["mira-k"]);
    assert!(!ok);
    assert!(message.contains("mira-k"), "{message}");
    assert!(!message.contains("taken off"), "{message}");
}

#[test]
fn reviewers_group_asks_only_new() {
    let seen = Seen::default();
    press(
        "group",
        &reads(&["dan"]),
        &writes(&seen),
        &["team-api"],
        &[],
    );
    assert_eq!(*seen.lock().unwrap(), ["ask mira-k"]);
}
