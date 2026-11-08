//! A Late moves row names the real fix of its state, says when checks are Manual, and says when the key is parked.
use std::collections::HashSet;

use crate::common::PRW;
use prw_core::table::Registry;
use serde_json::{json, Value};
use testkit::Sandbox;

const OLD_LINE: &str = "Open the card that stays in this state.";
const MANUAL: &str = "Checks are Manual: press Check now in the header.";
const DEBATING: &str = "Press Check now. The review reads your session's answer at the next check.";
const FIXING: &str = "Press Check now. If your own session holds the ticket, answer on the card, or wait for that session.";

fn sandbox(interval: u32) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(&format!(
        r#"{{"me": "me", "check_interval": {interval}, "repos": [{{"repo": "acme/orders", "name": "orders"}}]}}"#
    ));
    s
}

fn mv(s: &Sandbox, at: &str, args: &[&str]) {
    let mut all = vec!["state", "move"];
    all.extend(args);
    let run = s.prw_at(at, &all);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn debating(s: &Sandbox, at: &str) {
    mv(
        s,
        at,
        &["item", "payouts-146-f1", "found", "--by", "session"],
    );
    mv(
        s,
        at,
        &["item", "payouts-146-f1", "debate", "--by", "session"],
    );
}

/// The Late row of `key` in `prw health --json`: its `checks` entry.
fn late(s: &Sandbox, now: &str, key: &str) -> Value {
    let found = s.prw_at(now, &["health", "--json"]).json();
    let id = format!("late:{key}");
    found["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == id.as_str())
        .cloned()
        .unwrap_or_else(|| panic!("no Late row {id} in {found}"))
}

fn auto_fix_on(s: &Sandbox, key: &str) {
    let on = s.prw(&["switch", key, "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
}

fn fixing_pr(s: &Sandbox, at: &str) {
    let picture = json!({
        "key": "orders#182", "mine": true, "head": "h1", "base": "main", "main": "main", "findings": 1,
        "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}],
    });
    let body = json!({"pictures": [picture]}).to_string();
    let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn while_checks_are_manual_every_late_row_says_so() {
    let s = sandbox(0);
    debating(&s, "2026-11-08T09:00:00Z");
    let row = late(&s, "2026-11-08T09:31:00Z", "item:payouts-146-f1");
    assert_eq!(row["fix"], MANUAL);
}

#[test]
fn with_checks_on_a_late_row_names_its_states_own_action() {
    let s = sandbox(120);
    debating(&s, "2026-11-08T09:00:00Z");
    let row = late(&s, "2026-11-08T09:31:00Z", "item:payouts-146-f1");
    assert_eq!(row["fix"], DEBATING);
    assert_ne!(row["fix"], MANUAL);
    assert_ne!(row["fix"], OLD_LINE);
}

#[test]
fn a_fixing_pr_gets_the_fixing_line_not_the_debating_one() {
    let s = sandbox(120);
    fixing_pr(&s, "2026-11-08T09:00:00Z");
    auto_fix_on(&s, "orders#182");
    let row = late(&s, "2026-11-08T10:11:00Z", "pr:orders#182");
    assert_eq!(row["fix"], FIXING);
}

#[test]
fn with_auto_fix_off_a_fixing_pr_raises_no_late_row() {
    let s = sandbox(120);
    fixing_pr(&s, "2026-11-08T09:00:00Z");
    let found = s
        .prw_at("2026-11-08T10:11:00Z", &["health", "--json"])
        .json();
    let ids: Vec<_> = found["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap_or_default().to_string())
        .collect();
    assert!(!ids.iter().any(|id| id == "late:pr:orders#182"), "{ids:?}");
}

#[test]
fn every_state_with_a_limit_has_a_line_of_its_own() {
    let mut registry = Registry::default();
    prw_pr::register(&mut registry);
    prw_tickets::register(&mut registry);
    prw_sessions::register(&mut registry);
    prw_reviews::register(&mut registry);
    let s = sandbox(120);
    assert_eq!(s.prw(&["db"]).code, 0);
    let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
    let at = prw_core::clock::parse("2026-11-08T01:00:00Z").unwrap();
    let mut rows = Vec::new();
    for table in registry.tables() {
        for state in table.states.iter().filter(|state| state.limit.is_some()) {
            let key = format!("{}-{}", table.name, state.id);
            db.execute(
                "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused)
                 VALUES (?1, ?2, 'x', '', ?3, 'app', ?4, 'x', 1, 0)",
                rusqlite::params![table.name, key, state.id, at],
            )
            .unwrap();
            rows.push(format!("{}:{key}", table.name));
        }
    }
    assert!(rows.len() >= 19, "{rows:?}");
    db.execute(
        "INSERT INTO switches (key, name, value) VALUES ('pr-fixing', 'auto_fix', 1)",
        [],
    )
    .unwrap();
    let mut seen = HashSet::new();
    for id in rows {
        let fix = late(&s, "2026-11-08T08:00:00Z", &id)["fix"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(
            !fix.is_empty() && fix != OLD_LINE && fix != MANUAL,
            "{id}: {fix}"
        );
        assert!(seen.insert(fix.clone()), "{id} shares its line: {fix}");
    }
}

#[test]
fn a_parked_pr_says_parked_and_when() {
    let s = sandbox(120);
    fixing_pr(&s, "2026-11-08T09:00:00Z");
    auto_fix_on(&s, "orders#182");
    // 75 minutes in Fixing: the picture parks it at 10:15.
    fixing_pr(&s, "2026-11-08T10:15:00Z");
    let row = late(&s, "2026-11-08T10:30:00Z", "pr:orders#182");
    let text = row["text"].as_str().unwrap();
    assert!(
        text.ends_with("owner fix session, parked 10:15 UTC · app · late"),
        "{text}"
    );
    // An unparked key says nothing of it.
    let other = sandbox(120);
    fixing_pr(&other, "2026-11-08T09:00:00Z");
    auto_fix_on(&other, "orders#182");
    let row = late(&other, "2026-11-08T10:30:00Z", "pr:orders#182");
    assert!(!row["text"].as_str().unwrap().contains("parked"), "{row}");
}

#[test]
fn a_move_out_of_the_state_clears_the_park_time_with_the_flag() {
    let s = sandbox(120);
    fixing_pr(&s, "2026-11-08T09:00:00Z");
    auto_fix_on(&s, "orders#182");
    fixing_pr(&s, "2026-11-08T10:15:00Z");
    let read = || {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT parked, parked_at FROM states WHERE tbl = 'pr' AND key = 'orders#182'",
            [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )
        .unwrap()
    };
    let (parked, at) = read();
    assert_eq!((parked, at > 0), (1, true));
    mv(
        &s,
        "2026-11-08T10:20:00Z",
        &["pr", "orders#182", "your_call", "--by", "app"],
    );
    assert_eq!(read(), (0, 0));
}
