//! A session of yours that holds a PR is told each new comment once, by the messenger (a `claude -p` run to the
//! session's socket), with the words to answer. With no ack, reply or not-mine in 10 minutes PR Watch's fix session
//! takes the PR, never while your session waits at a prompt. The card says who holds it, since when, and when it was told.
use crate::common;

use crate::claimed_ticket::{actions, story_read};
use crate::fix::pr_fix::{github, prw, CONFIG, FIX, T0, T10, T9};
use common::gitworld::{remote, Remote};
use common::server::Server;
use common::{tag_env, World};
use serde_json::{json, Value};
use std::path::PathBuf;
use testkit::Run;

const HELD: &str = "ORD-5 void flag";
const SOCKET: &str = "/run/claude/mine-1.sock";

fn thread(id: &str, body: &str) -> Value {
    json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 3,
        "comments": {"nodes": [{"author": {"login": "cy", "name": "CY"}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
}

/// The same thread with GitHub's id on its comment, so the thread's mark is `<id>@<comment>`.
fn thread_with_comment(id: &str, comment: u64, body: &str) -> Value {
    let mut one = thread(id, body);
    one["comments"]["nodes"][0]["databaseId"] = json!(comment);
    one
}

/// Your session of the ticket, as Claude Code lists it with `status` ("idle", "busy" or "waiting").
fn holder(w: &World, status: &str) -> PathBuf {
    let listed = w.s.home().join(".claude/sessions");
    std::fs::create_dir_all(&listed).unwrap();
    let file = listed.join(format!("{}.json", std::process::id()));
    let one = json!({"pid": std::process::id(), "sessionId": "mine-1", "name": HELD, "status": status,
        "cwd": w.folder("elsewhere"), "messagingSocketPath": SOCKET,
        "startedAt": 1_793_000_000_000u64, "updatedAt": 1_793_000_100_000u64});
    std::fs::write(&file, one.to_string()).unwrap();
    file
}

/// `prw <words>` at `now`; the messenger's run answers SENT.
fn at(w: &World, now: &str, words: &[&str]) -> Run {
    let answer = w.log("messenger-answer");
    std::fs::write(&answer, "SENT\n").unwrap();
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("fix-args"), w.log("fix"));
    let mut env = tag_env(&args, &log).to_vec();
    env.push(("FAKE_CLAUDE_ANSWER", answer.to_str().unwrap()));
    w.run(&env, "", words)
}

fn check(w: &World, now: &str) {
    let run = at(w, now, &["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

/// PR 167 in Fixing with Auto-fix on, your session holding the ticket; the comments t-1 "why?" and t-2 "and this?".
fn held(status: &str) -> (World, Remote, PathBuf) {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    check(&w, T0);
    let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    let file = holder(&w, status);
    (w, remote, file)
}

/// The texts the messenger was asked to send, oldest first.
fn sent(w: &World) -> Vec<String> {
    std::fs::read_to_string(w.log("fix-args"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|run| run["args"][0] == "-p")
        .map(|run| run["args"][1].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn each_new_comment_goes_to_the_session_that_holds_the_pr_once_with_the_words_to_answer() {
    let (w, remote, _) = held("idle");
    check(&w, T0);
    check(&w, T9);
    let first = sent(&w);
    assert_eq!(first.len(), 1, "told once, not twice: {first:?}");
    for want in [
        format!("uds:{SOCKET}"),
        "why?".into(),
        "and this?".into(),
        "prw ack".into(),
        "prw settled".into(),
    ] {
        assert!(first[0].contains(&want), "{want}: {}", first[0]);
    }
    let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?"), thread("t-3", "new one?")]});
    github(&w, &remote, json!({"reviewThreads": threads}));
    check(&w, T9);
    check(&w, T9);
    let all = sent(&w);
    assert_eq!(all.len(), 2, "the new comment alone, once: {all:?}");
    assert!(
        all[1].contains("new one?") && !all[1].contains("why?"),
        "{}",
        all[1]
    );
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
}

#[test]
fn ten_minutes_with_no_answer_the_fix_session_takes_the_pr() {
    let (w, _, _) = held("idle");
    check(&w, T0);
    check(&w, T9);
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    check(&w, T10);
    assert!(w.session(FIX).is_some(), "{:?}", w.sessions());
}

/// The words your session says on a PR after the fix session took it.
const YOURS: [&[&str]; 4] = [
    &["ack", "orders", "167", "t-1"],
    &[
        "settled",
        "orders",
        "167",
        "t-1",
        "no-change",
        "fine as it is",
    ],
    &["reply", "orders", "167", "t-1", "thanks"],
    &["claim", "orders", "167"],
];

#[test]
fn after_the_take_your_session_is_refused_ack_settled_reply_and_claim_and_nothing_is_written() {
    let (w, _, _) = held("idle");
    check(&w, T0);
    check(&w, T9);
    check(&w, T10);
    assert!(w.session(FIX).is_some(), "{:?}", w.sessions());
    for words in YOURS {
        let run = at(&w, T10, words);
        assert_ne!(run.code, 0, "{words:?}: {}", run.out);
        assert!(
            run.err
                .contains("orders #167 is taken: PR Watch's own session fixes it now"),
            "{words:?}: {}",
            run.err
        );
    }
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let kept: i64 = db
        .query_row(
            "SELECT count(*) FROM serve WHERE name LIKE 'note:read:%' OR name LIKE 'note:claim:%' OR name LIKE 'note:draft%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 0, "nothing was written");
}

#[test]
fn before_the_take_your_session_still_reads() {
    let (w, _, _) = held("idle");
    check(&w, T0);
    let ack = at(&w, T9, &["ack", "orders", "167", "t-1"]);
    assert_eq!(ack.code, 0, "{}", ack.err);
}

#[test]
fn the_fix_session_never_takes_the_pr_while_your_session_waits_at_a_prompt() {
    let (w, _, file) = held("waiting");
    check(&w, T0);
    check(&w, T10);
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    std::fs::remove_file(file).unwrap();
    holder(&w, "idle");
    check(&w, T10);
    // the session starts in a host of its own: under load its record shows a moment after the check
    assert!(
        common::wait(|| w.session(FIX).is_some()),
        "it takes the PR once the prompt is answered"
    );
}

#[test]
fn an_ack_and_a_not_mine_stop_the_clock() {
    let (w, _, _) = held("idle");
    check(&w, T0);
    let ack = at(&w, T9, &["ack", "orders", "167", "t-1"]);
    assert_eq!(ack.code, 0, "{}", ack.err);
    let no = at(
        &w,
        T9,
        &[
            "settled",
            "orders",
            "167",
            "t-2",
            "not-mine",
            "the board has it",
        ],
    );
    assert_eq!(no.code, 0, "{}", no.err);
    check(&w, T10);
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
}

#[test]
fn an_ack_of_a_comment_with_ids_stops_the_clock_and_the_card_reads_it_answered() {
    let (w, remote, _) = held("idle");
    let threads = json!({"nodes": [thread_with_comment("t-1", 101, "why?"), thread_with_comment("t-2", 102, "and this?")]});
    github(&w, &remote, json!({"reviewThreads": threads}));
    check(&w, T0);
    for id in ["t-1", "t-2"] {
        let ack = at(&w, T9, &["ack", "orders", "167", id]);
        assert_eq!(ack.code, 0, "{}", ack.err);
    }
    check(&w, T10);
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    let shown = card(&w, T10);
    let owner = &shown["thread"]["owners"]["c1"];
    assert_eq!(owner["answered"], true, "{owner}");
}

#[test]
fn the_card_says_who_holds_the_pr_since_when_and_when_it_was_told() {
    let (w, _, _) = held("idle");
    check(&w, T0);
    let server = Server::start(&w.s, &[("PRW_NOW", T9)]);
    let said = server.api("GET", "/api/status", &json!({}));
    server.stop();
    let card = said.json()["myPrs"]
        .as_array()
        .and_then(|cards| cards.iter().find(|one| one["number"] == 167).cloned())
        .unwrap();
    let owner = &card["thread"]["owners"]["c1"];
    assert_eq!(owner["kind"], "holds", "{owner}");
    assert_eq!(owner["who"], HELD, "{owner}");
    for field in ["since", "told"] {
        assert!(
            owner[field].as_str().is_some_and(|at| at.contains("10:00")),
            "{field}: {owner}"
        );
    }
}

const T11: &str = "2026-11-02T10:11:00Z";
const T80: &str = "2026-11-02T11:20:00Z";
const T79: &str = "2026-11-02T11:19:00Z";
const T81: &str = "2026-11-02T11:21:00Z";

fn card(w: &World, now: &str) -> Value {
    let server = Server::start(&w.s, &[("PRW_NOW", now)]);
    let said = server.api("GET", "/api/status", &json!({}));
    server.stop();
    said.json()["myPrs"]
        .as_array()
        .and_then(|cards| cards.iter().find(|one| one["number"] == 167).cloned())
        .unwrap()
}

fn parked(w: &World) -> bool {
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    db.query_row(
        "SELECT parked FROM states WHERE tbl = 'pr' AND key = 'orders#167'",
        [],
        |row| row.get::<_, i64>(0),
    )
    .unwrap()
        == 1
}

fn late(w: &World, now: &str) -> bool {
    let found = at(w, now, &["health", "--json"]).json();
    found["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|one| one["id"] == "late:pr:orders#167")
}

fn name_of(card: &Value) -> String {
    card["stateName"].as_str().unwrap_or_default().to_string()
}

#[test]
fn a_pr_in_fixing_held_by_your_session_is_its_session_s_not_parked_and_raises_no_alarm() {
    let (w, _, _) = held("waiting");
    check(&w, T0);
    check(&w, T80);
    check(&w, T80);
    assert!(!parked(&w), "no park at 80 minutes");
    assert!(!late(&w, T80), "no flow alarm at 80 minutes");
    assert_eq!(name_of(&card(&w, T80)), format!("Fixing · {HELD}"));
}

#[test]
fn without_the_holder_the_card_says_the_fix_session_and_the_park_comes() {
    let (w, _, file) = held("waiting");
    check(&w, T0);
    std::fs::remove_file(file).unwrap();
    check(&w, T80);
    check(&w, T80);
    assert!(parked(&w), "parked at 80 minutes");
    assert!(late(&w, T80), "the flow alarm");
    assert_eq!(name_of(&card(&w, T80)), "Fixing · fix session");
}

#[test]
fn after_the_take_the_fix_session_owns_it_and_the_70_minutes_count_from_the_take() {
    let (w, _, _) = held("idle");
    check(&w, T0);
    check(&w, T10);
    assert!(w.session(FIX).is_some(), "{:?}", w.sessions());
    assert_eq!(name_of(&card(&w, T10)), "Fixing · fix session");
    check(&w, T79);
    assert!(!parked(&w), "70 minutes from the take at 10:10 is 11:20");
    check(&w, T81);
    assert!(parked(&w));
}

#[test]
fn the_messenger_starts_claude_with_telemetry_off() {
    let (w, _, _) = held("idle");
    check(&w, T0);
    assert_eq!(sent(&w).len(), 1, "the messenger ran");
    assert!(common::quiet_starts(&w.s) >= 1);
}

const BOARD: &str = "UPL-018-orders";

/// PR 167 in Fixing with Auto-fix on, ORD-5 claimed as an own task by its plan session, and the session the ticket
/// board named for its story ("UPL-018: Upload") running.
fn claimed() -> World {
    let (w, _, file) = held("idle");
    story_read(&w);
    let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
    let claim = json!({"at": "2026-11-01T21:44:07Z", "by": "ORD-5-orders-plan", "own": "a walk by hand, no code"});
    db.execute(
        "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:ticket-claim:ORD-5', ?1)",
        [claim.to_string()],
    )
    .unwrap();
    let mut one: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    one["name"] = json!(BOARD);
    std::fs::write(&file, one.to_string()).unwrap();
    w
}

#[test]
fn under_a_claim_your_session_is_told_once_with_no_takeover_and_the_fix_session_never_starts() {
    let w = claimed();
    check(&w, T0);
    check(&w, T0);
    let told = sent(&w);
    assert_eq!(told.len(), 1, "told once, not twice: {told:?}");
    for want in ["why?", "and this?", "prw ack", "prw settled"] {
        assert!(told[0].contains(want), "{want}: {}", told[0]);
    }
    for never in ["10 minutes", "takes the PR"] {
        assert!(!told[0].contains(never), "{never}: {}", told[0]);
    }
    check(&w, T11);
    assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    let log = actions(&w.s);
    assert!(
        log.contains("orders#167: left alone: ORD-5 is claimed by ORD-5-orders-plan"),
        "{log}"
    );
    assert_eq!(sent(&w).len(), 1, "nothing more was sent");
    assert_eq!(name_of(&card(&w, T11)), format!("Fixing · {BOARD}"));
    let ack = at(&w, T11, &["ack", "orders", "167", "t-1"]);
    assert_eq!(ack.code, 0, "{}", ack.err);
    let settled = at(
        &w,
        T11,
        &[
            "settled",
            "orders",
            "167",
            "t-2",
            "not-mine",
            "the board has it",
        ],
    );
    assert_eq!(settled.code, 0, "{}", settled.err);
}

#[test]
fn with_no_claim_the_session_the_board_named_is_told_of_the_takeover() {
    let (w, _, file) = held("idle");
    story_read(&w);
    let mut one: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    one["name"] = json!(BOARD);
    std::fs::write(&file, one.to_string()).unwrap();
    check(&w, T0);
    check(&w, T0);
    let told = sent(&w);
    assert_eq!(told.len(), 1, "told once, not twice: {told:?}");
    for want in ["why?", "and this?", "10 minutes", "takes the PR"] {
        assert!(told[0].contains(want), "{want}: {}", told[0]);
    }
    check(&w, T11);
    assert!(w.session(FIX).is_some(), "{:?}", w.sessions());
}
