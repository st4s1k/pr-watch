//! The switch, part 8 end to end: `prw install --switch` run as a program in a temp HOME with the old app's leavings,
//! a fake launchctl and a fake tmux. It boots the LaunchAgent out, ends the old tmux server, puts the release's skills
//! over the old copies (your edits stay), writes the hook and the rules in prw's words, takes in what you set per PR
//! (waits, Auto-fix, Auto-push, your final marks) and not the locks and timers, and records the release that ran it.
//! The first check after it starts no review, a held PR stays held, and a second run changes nothing.
use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::ghworld::{answer, mine, node, open_prs_with};
use common::gitworld::BRANCH;
use common::server::Server;
use common::switchworld::{old_settings, write, Old, LABEL, VERSION};
use common::PRW;
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;

/// What you set per PR, as the old app kept it, and the files that must not come over.
fn old_state(old: &Old) {
    let state = |name: &str, text: Value| write(&old.state(name), &text.to_string());
    state(
        "waits.json",
        json!({"ORD-5": {"who": "Lena", "what": "which markets count as void?", "link": "", "by": "you",
            "at": "2026-10-20T10:00:00Z"}}),
    );
    state(
        "after.json",
        json!({"orders#168": {"after": "orders#167", "key": "ORD-5", "at": "2026-10-20T10:00:00Z", "since": ""},
            "orders#169": {"after": "web", "key": "ORD-7", "at": "2026-10-20T10:00:00Z", "since": ""}}),
    );
    state("autofix.json", json!({"orders#167": false, "met": true}));
    state(
        "fixpush.json",
        json!({"orders#167": {"stay": true}, "orders#168": {"offered": "abc"}}),
    );
    state(
        "self-review/orders/167.json",
        json!({"repo": "orders", "pr": 167, "head": "h167", "findings": [
            {"id": "f1", "file": "a.txt", "line": 3, "title": "A null case", "problem": "It breaks.", "fix": "Check it.",
                "severity": "minor", "mark": "not relevant", "markBy": "you", "why": "on purpose"},
            {"id": "f2", "title": "A wrong total", "problem": "It adds twice.", "severity": "critical",
                "mark": "done", "markBy": "you"},
            {"id": "f3", "title": "A long name", "problem": "Too long.", "severity": "minor",
                "mark": "left as is", "markBy": "you"},
            {"id": "f4", "title": "Still open", "problem": "Not marked.", "severity": "minor", "mark": ""},
            {"id": "f5", "title": "Fixed locally", "problem": "Not final.", "severity": "minor",
                "mark": "fixed locally", "markBy": "you"},
        ]}),
    );
    state(
        "settle.json",
        json!({"orders#167": {"f6": {"state": "left as is", "by": "you", "round": 1}}}),
    );
    // a lock that lapses, a timer, and the marks of sessions that wait for the Mac: none of them comes over
    state(
        "branchhold.json",
        json!({"orders#167": {"job": "fix-1", "at": "2026-10-20T10:00:00Z"}}),
    );
    state("claimwait.json", json!({"ORD-5": "2026-10-20T10:00:00Z"}));
    write(&old.state("macwait/fix-1"), "waits for the Mac\n");
    write(&old.state("machold/fix-1"), "held\n");
}

fn skills(old: &Old) {
    old.skill(
        "pr-fix",
        &[
            ("SKILL.md", "pr-fix as it was\n"),
            ("config.sh", "#!/bin/sh\n"),
        ],
        &[],
    );
    old.skill(
        "pr-review",
        &[
            ("SKILL.md", "pr-review as it was\n"),
            ("config.sh", "#!/bin/sh\n"),
        ],
        &[("config.sh", "#!/bin/sh\necho yours\n")],
    );
}

/// GitHub's world for the first check: your PR 167, approved and clean, never reviewed by you, and a teammate's PR 170
/// that you reviewed at its head.
fn github(old: &Old) {
    let (_, mut yours) = mine(167, ("h167", BRANCH, "main"), "clean");
    yours["reviews"] = json!({"nodes": [
        {"author": {"login": "ann"}, "state": "APPROVED", "commit": {"oid": "h167"}}]});
    let mut theirs = node(
        170,
        "ann",
        "ORD-9 Their thing",
        json!({"headRefOid": "h170"}),
    );
    theirs["reviews"] = json!({"nodes": [
        {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h170"}}]});
    open_prs_with(
        &old.s,
        &[(167, yours), (170, theirs)],
        vec![answer(&["pr", "merge"], &[], String::new())],
    );
}

/// Every file of the state folder (but its logs and db) and of HOME with its bytes, a link with its target.
fn snapshot(old: &Old) -> BTreeMap<String, String> {
    fn walk(root: &Path, at: &Path, found: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if name.starts_with("state/logs") || name.starts_with("state/pr-watch.db") {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if kind.is_symlink() {
                found.insert(
                    name,
                    format!("-> {}", fs::read_link(&path).unwrap().display()),
                );
            } else if kind.is_dir() {
                found.insert(name.clone(), "dir".into());
                walk(root, &path, found);
            } else {
                found.insert(name, fs::read_to_string(&path).unwrap_or_default());
            }
        }
    }
    let mut found = BTreeMap::new();
    for folder in [old.s.state(), old.s.home()] {
        walk(old.s.root(), &folder, &mut found);
    }
    found
}

fn names(old: &Old, sql: &str) -> Vec<String> {
    let db = old.db();
    let mut query = db.prepare(sql).unwrap();
    let rows = query.query_map([], |row| row.get::<_, String>(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

fn merges(old: &Old) -> usize {
    old.s
        .gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("pr merge"))
        .count()
}

#[test]
fn the_switch_takes_over_from_the_old_app_once() {
    let old = Old::new(CONFIG);
    old.launch_agent();
    old.tmux(&[("review-1", "❯ waiting for you")]);
    skills(&old);
    old.claude_settings(&old_settings());
    old_state(&old);

    let run = old.switch();
    assert_eq!(run.code, 0, "{}", run.err);

    // the old LaunchAgent is booted out and its plist is gone; the old tmux server ended
    let plist = old.home(&format!("Library/LaunchAgents/{LABEL}.plist"));
    assert!(!plist.exists(), "{}", run.out);
    let launched = old.calls("launchctl.log");
    assert_eq!(launched.len(), 1, "{launched:?}");
    assert_eq!(launched[0][0], "bootout");
    assert!(
        launched[0][1].ends_with(&format!("/{LABEL}")),
        "{launched:?}"
    );
    assert!(old
        .calls("tmux.log")
        .iter()
        .any(|call| call.contains(&"kill-server".to_string())));

    // the release's skills over the old copies; the helper you did not edit goes, the one you edited stays
    let copy =
        |skill: &str, file: &str| fs::read_to_string(old.state("skills").join(skill).join(file));
    assert_eq!(
        copy("pr-fix", "SKILL.md").unwrap(),
        "pr-fix in prw's words\n"
    );
    assert!(
        copy("pr-fix", "config.sh").is_err(),
        "an untouched helper goes"
    );
    assert_eq!(
        copy("pr-review", "config.sh").unwrap(),
        "#!/bin/sh\necho yours\n"
    );
    let base = |skill: &str| {
        fs::read_to_string(old.state("skills-base").join(skill).join("SKILL.md")).unwrap()
    };
    assert_eq!(base("pr-fix"), "pr-fix in prw's words\n");
    let link = old.home(".claude/skills/pr-fix");
    assert_eq!(
        fs::read_link(&link).unwrap(),
        old.state("skills").join("pr-fix")
    );

    // Claude's settings: the hook and the rule in prw's words; what is not PR Watch's stays
    let settings = old.settings();
    let prw = fs::canonicalize(PRW)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    for event in ["SessionStart", "UserPromptSubmit"] {
        let commands: Vec<&str> = settings["hooks"][event]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|group| group["hooks"].as_array().unwrap())
            .map(|hook| hook["command"].as_str().unwrap())
            .collect();
        let ours: Vec<&&str> = commands
            .iter()
            .filter(|line| line.contains("session-start"))
            .collect();
        assert_eq!(ours.len(), 1, "{event}: {commands:?}");
        assert!(
            ours[0].contains(&prw) && !ours[0].contains(".sh"),
            "{ours:?}"
        );
    }
    assert!(settings["hooks"]["SessionStart"]
        .to_string()
        .contains("echo mine"));
    let allow: Vec<&str> = settings["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule.as_str().unwrap())
        .collect();
    assert_eq!(
        allow,
        ["Bash(launchctl:*)", "Bash(ls:*)", &format!("Bash({prw}:*)")]
    );

    // the release that ran it, and when
    assert_eq!(old.memory("switch-version").as_deref(), Some(VERSION));
    let time = old.memory("switch-time").expect("switch-time");

    // what you set per PR came over; the lock, the timer and the Mac marks did not
    let notes = names(&old, "SELECT name FROM serve WHERE name LIKE 'note:%' AND name NOT LIKE 'note:finding:%' ORDER BY name");
    assert_eq!(
        notes,
        ["note:after:orders#168", "note:wait:ORD-5"],
        "{notes:?}"
    );
    let switches = names(
        &old,
        "SELECT key || ' ' || name || ' ' || value FROM switches ORDER BY key, name",
    );
    assert_eq!(
        switches,
        ["orders#167 auto_fix 0", "orders#167 auto_push 0"]
    );
    let items = names(
        &old,
        "SELECT substr(key, 12) || ' ' || state FROM states WHERE tbl = 'item' ORDER BY key",
    );
    assert_eq!(
        items,
        [
            "f1 not_relevant",
            "f2 done",
            "f3 left_as_is",
            "f6 left_as_is"
        ]
    );
    for left in [
        "branchhold.json",
        "claimwait.json",
        "macwait/fix-1",
        "machold/fix-1",
        "waits.json",
    ] {
        assert!(old.state(left).exists(), "{left} stays where it is");
    }

    // the first check: no review starts, and the held PR is not merged
    github(&old);
    let check = old.s.prw(&["check", "--once"]);
    assert_eq!(check.code, 0, "{}", check.err);
    let states = names(
        &old,
        "SELECT key || ' ' || state FROM states WHERE tbl = 'pr' ORDER BY key",
    );
    assert_eq!(
        states,
        ["orders#167 waits_for_github", "orders#170 waits_for_github"]
    );
    assert_eq!(
        old.db()
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(merges(&old), 0, "{:?}", old.s.gh_calls());
    let cards = old.s.prw(&["cards", "--json"]).json();
    assert_eq!(cards["cards"][0]["merge"]["text"], "held: waits for Lena");
    let items_after = names(
        &old,
        "SELECT substr(key, 12) || ' ' || state FROM states WHERE tbl = 'item' ORDER BY key",
    );
    assert_eq!(items_after, items, "a final mark stays final");

    // a second run changes nothing, not even a wait you cleared since
    let cleared = old.s.prw(&["unwait", "orders", "167"]);
    assert_eq!(cleared.code, 0, "{}", cleared.err);
    let before = snapshot(&old);
    let again = old.switch();
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(snapshot(&old), before);
    assert_eq!(old.memory("switch-version").as_deref(), Some(VERSION));
    assert_eq!(old.memory("switch-time").as_deref(), Some(time.as_str()));
    let waits = names(&old, "SELECT name FROM serve WHERE name LIKE 'note:wait:%'");
    assert!(
        waits.is_empty(),
        "the second run copies nothing twice: {waits:?}"
    );
    assert_eq!(old.calls("launchctl.log").len(), 1, "no second bootout");
}

#[test]
fn prw_serve_makes_the_switch_at_its_first_start_and_not_again() {
    let old = Old::new(CONFIG);
    old.launch_agent();
    write(
        &old.state("waits.json"),
        r#"{"ORD-5": {"who": "Lena", "what": "a question"}}"#,
    );
    let plist = old.home(&format!("Library/LaunchAgents/{LABEL}.plist"));

    let server = Server::start(&old.s, &old.env());
    server.stop();
    assert!(
        !plist.exists(),
        "the old LaunchAgent went at the first start"
    );
    assert_eq!(old.memory("switch-version").as_deref(), Some(VERSION));
    let time = old.memory("switch-time").expect("switch-time");
    assert_eq!(
        names(&old, "SELECT name FROM serve WHERE name LIKE 'note:wait:%'"),
        ["note:wait:ORD-5"]
    );

    // the switch is made: a next start does not make it again, but a plist the old release's Install wrote back goes
    Server::start(&old.s, &old.env()).stop();
    assert_eq!(old.calls("launchctl.log").len(), 1, "no plist, no bootout");
    write(&plist, "<plist/>\n");
    Server::start(&old.s, &old.env()).stop();
    assert!(!plist.exists());
    assert_eq!(old.calls("launchctl.log").len(), 2);
    assert_eq!(old.memory("switch-time").as_deref(), Some(time.as_str()));
}
