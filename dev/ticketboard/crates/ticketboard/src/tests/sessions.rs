use std::collections::BTreeMap;

use chrono::{Local, TimeZone};
use serde_json::json;

use super::*;
use crate::board::Board;
use crate::clock;
use crate::fake::{Fake, CWD, STARTED, TICKETS};
use crate::locate::Story;
use crate::words::Words;

fn list(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

/// A process that started at `STARTED` and is in state `stat`.
fn proc(stat: &str) -> Proc {
    Proc {
        start: STARTED.into(),
        stat: stat.into(),
    }
}

/// A session file of the fixture's folder, as a path and its text, for `Fake::with`.
fn session_file(fake: &Fake, pid: i64, name: &str, more: Value) -> (String, Value) {
    let mut file = json!({"pid": pid, "sessionId": format!("s-{pid}"), "cwd": CWD, "kind": "interactive",
        "entrypoint": "cli", "name": name, "status": "idle"});
    for (key, value) in more.as_object().into_iter().flatten() {
        file[key] = value.clone();
    }
    let path = fake.sessions_dir().join(format!("{pid}.json"));
    let text = Value::String(file.to_string());
    (path.to_string_lossy().into_owned(), text)
}

/// The fixture's story of `key` ("" for the checked-out branch's), and its board.
fn locate(fake: &Fake, key: &str) -> (Story, Board) {
    let story = Story::locate(fake, Path::new(CWD), key, Path::new(TICKETS))
        .unwrap_or_else(|no| panic!("no board: {}", no.why));
    let board = Board::read(fake, &story, &[]);
    (story, board)
}

/// The repos of a story: its own and the ones its subtasks work in.
fn story_repos(board: &Board) -> BTreeSet<String> {
    let repos = board.subtasks.iter().filter_map(|s| s.repo.as_deref());
    let mut found: BTreeSet<String> = repos.map(Words::basename).collect();
    found.insert(board.service.clone());
    found
}

/// The Stories view as the board reads it: the rows, and the branches with no story folder.
fn stories(fake: &Fake, key: &str) -> (Story, Vec<StoryRow>, Vec<String>) {
    let (story, board) = locate(fake, key);
    let (sessions, _, _) = Sessions::list(fake, &story_repos(&board));
    let local = fake.local(&story.root);
    let (rows, loose) = story_list(
        fake,
        &story.tickets,
        &story.service,
        &story.head,
        &story.story_key,
        &local,
        &sessions,
    );
    (story, rows, loose)
}

#[test]
fn a_session_runs_while_its_process_is_there_not_stuck_exiting_nor_a_zombie_and_is_the_one_that_wrote_its_file(
) {
    let kept = |start: &str| json!({ "procStart": start });
    let started = clock::parse("2026-10-09T02:17:24Z").map(|secs| secs * 1000);
    assert_eq!(ps_time(STARTED), started);
    assert_eq!(ps_time("soon"), None);
    assert!(runs(&json!({}), Some(&proc("Ss+"))));
    assert!(!runs(&json!({}), None)); // gone
    assert!(!runs(&json!({}), Some(&proc("?Es")))); // its IntelliJ tab closed, never reaped
    assert!(!runs(&json!({}), Some(&proc("Z"))));
    let now = Some(proc("S+"));
    assert!(runs(&kept("Thu Oct  8 23:17:24 2026"), now.as_ref())); // the file's start in UTC
    assert!(runs(&kept("Thu Oct  8 23:47:24 2026"), now.as_ref())); // a half-hour zone
    assert!(!runs(&kept("Fri Oct  9 02:16:10 2026"), now.as_ref())); // the pid used again
    assert!(!runs(&kept("Tue Oct  6 02:17:24 2026"), now.as_ref())); // days apart
    assert!(runs(&kept(STARTED), Some(&Proc::default()))); // no ps: kill -0 said it is there
}

#[test]
fn a_name_that_repeats_gets_its_folders_part_and_with_the_folder_too_when_each_opened() {
    let opened = |hour, minute| {
        let at = Local.with_ymd_and_hms(2026, 10, 9, hour, minute, 0);
        at.unwrap().timestamp_millis()
    };
    let at = |name: &str, cwd: &str, started: i64| Session {
        name: name.into(),
        cwd: cwd.into(),
        started,
        ..Session::default()
    };
    let named = told(vec![
        at("BIL-013", "/work/acme-svc-billing", opened(2, 17)),
        at("BIL-013", "/work/acme-platform", opened(3, 5)),
        at("PRC-023", "/work/acme-pricing", opened(2, 17)),
        at("PRC-023", "/work/acme-pricing", opened(9, 40)),
        at("tools", "/work/tools", opened(1, 0)),
    ]);
    let names: Vec<&str> = named.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "BIL-013 · svc-billing",
            "BIL-013 · platform",
            "PRC-023 · opened 02:17",
            "PRC-023 · opened 09:40",
            "tools"
        ]
    );
}

#[test]
fn the_sessions_card_leaves_out_a_session_stuck_exiting_and_one_whose_pid_now_runs_another_process()
{
    let fake = Fake::new();
    let mut alive = fake.fact("alive");
    alive
        .as_array_mut()
        .expect("a list")
        .extend([json!(401), json!(403)]);
    let reused = json!({"procStart": "Thu Oct  8 11:00:00 2026"});
    let files: serde_json::Map<String, Value> = [
        session_file(&fake, 401, "acme-live", json!({})),
        session_file(&fake, 402, "acme-live", json!({})),
        session_file(&fake, 403, "acme-reused", reused),
    ]
    .into_iter()
    .collect();
    let facts = json!({"alive": alive, "exiting": [402], "starts": {"403": STARTED}});
    let fake = fake.with(facts, Value::Object(files));
    let (found, _, closed) = Sessions::list(&fake, &BTreeSet::new());
    let acme: Vec<&str> = found
        .iter()
        .map(|s| s.name.as_str())
        .filter(|name| name.starts_with("acme-"))
        .collect();
    assert_eq!(acme, ["acme-live"]); // no "opened" to tell it apart
    assert_eq!(closed, 1); // the exiting one; the reused pid is gone
}

#[test]
fn sessions_live_interactive_ones_this_storys_repos_first_a_resumed_sessions_old_file_is_not_another(
) {
    let fake = Fake::new();
    let (_, board) = locate(&fake, "");
    let (found, me, _) = Sessions::list(&fake, &story_repos(&board));
    let own = Me {
        name: "ABC-100".into(),
        session_id: "s-own".into(),
    };
    assert_eq!(me, Some(own));
    let shown: Vec<_> = found
        .iter()
        .map(|x| {
            let (repo, branch, status) = (&x.repo[..], &x.branch[..], &x.status[..]);
            (&x.name[..], repo, branch, status, x.for_s, x.story)
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                "ABC-103 tests",
                "acme-invoices",
                "feature/ABC-103",
                "busy",
                5,
                true
            ),
            (
                "platform-chat",
                "acme-platform",
                "feature/ABC-101",
                "idle",
                300,
                true
            ),
            ("tools", "tools", "main", "busy", 10, false)
        ]
    );
    assert_eq!(found[1].session_id, "s-platform");
    let names: Vec<&str> = found.iter().map(|x| x.name.as_str()).collect();
    assert!(!names.contains(&"ABC-100")); // this session is not another
    assert_eq!(names.iter().filter(|n| **n == "tools").count(), 1);
    assert!(!names.contains(&"tools-old")); // the resumed session's old file
    let (plain, _, _) = Sessions::list(&fake, &BTreeSet::new());
    let order: Vec<&str> = plain.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(order, ["ABC-103 tests", "tools", "platform-chat"]);
}

#[test]
fn slack_the_thread_links_in_the_story_notes_with_their_file() {
    let architect =
        "Asked the architect: https://acme.slack.com/archives/C0123/p1700000000123456\n";
    let fake = Fake::new()
        .with(
            Value::Null,
            json!({"/fixture/tickets/acme-invoices/ABC-100/SLACK-ARCHITECT.md": architect}),
        )
        .edit(crate::fake::WORK, |text| {
            format!(
                "{text}\n- QA thread (https://acme.slack.com/archives/C0999/p1700000000999999?thread_ts=1)\n\
                 - same again https://acme.slack.com/archives/C0123/p1700000000123456\n"
            )
        });
    let links = slack_links(&fake, Path::new(crate::fake::STORY));
    let seen: Vec<(&str, &str)> = links
        .iter()
        .map(|l| (l.file.as_str(), l.url.as_str()))
        .collect();
    let (first, second) = (
        "https://acme.slack.com/archives/C0123/p1700000000123456",
        "https://acme.slack.com/archives/C0999/p1700000000999999?thread_ts=1",
    );
    assert_eq!(seen, [("SLACK-ARCHITECT.md", first), ("WORK.md", second)]);
    assert_eq!(links[0].what, "Asked the architect");
    assert_eq!(links[1].what, "QA thread"); // a list item loses its dash
}

#[test]
fn stories_one_row_per_story_of_a_local_branch_the_branchs_story_first_the_branches_with_no_story_folder(
) {
    let (_, rows, loose) = stories(&Fake::new(), "");
    let shown: Vec<_> = rows
        .iter()
        .map(|s| {
            let key = (&s.key[..], &s.status[..]);
            let this = (s.this, s.shown, s.closed);
            (key, s.branches.clone(), s.sessions.clone(), this)
        })
        .collect();
    let expected = vec![
        (
            ("ABC-100", "In Progress"),
            list(&["feature/ABC-102"]),
            list(&["ABC-103 tests"]), // named after its subtask
            (true, true, false),
        ),
        (
            ("ABC-110", "Blocked"), // under its epic; a subtask's branch
            list(&["feature/ABC-111"]),
            list(&[]),
            (false, false, false),
        ),
        (
            ("ABC-140", "To Do"), // no branch yet; the epic ABC-90 is no story
            list(&[]),
            list(&[]),
            (false, false, false),
        ),
        (
            ("ABC-130", "Closed"),
            list(&[]),
            list(&[]),
            (false, false, true),
        ),
    ];
    assert_eq!(shown, expected);
    assert_eq!(loose, ["feature/ABC-99", "feature/ABC-98"]); // their keys have no story folder
    assert_eq!(
        rows[0].title,
        "INV-7: InvoiceIssued Reports the Revision It Reflects"
    );
    assert_eq!(rows[1].subtasks, 2);
    let local = [
        "feature/ABC-103",
        "feature/ABC-130-fix",
        "feature/ABC-120",
        "feature/ABC-102",
        "main",
    ];
    let fake = Fake::new().with(json!({ "local": local }), Value::Null);
    let (_, several, loose) = stories(&fake, "");
    let shown: Vec<_> = several
        .iter()
        .map(|s| (&s.key[..], s.branches.clone(), s.closed))
        .collect();
    assert_eq!(
        shown,
        [
            (
                "ABC-100",
                list(&["feature/ABC-103", "feature/ABC-102"]),
                false
            ),
            ("ABC-140", list(&[]), false),
            ("ABC-110", list(&[]), false),
            ("ABC-130", list(&["feature/ABC-130-fix"]), true)
        ]
    );
    assert_eq!(loose, ["feature/ABC-120"]); // only a WORK.md, no Jira export: no board to show
}

#[test]
fn stories_a_session_named_after_a_story_is_on_it_whatever_the_folders_branch_a_pick_is_shown() {
    // Two sessions in one folder share its branch: the name tells which story each works on
    let fake = Fake::new();
    let tickets = Tickets::read(&fake, Path::new(TICKETS));
    let on = |name: &str| Session {
        name: name.into(),
        repo: "acme-invoices".into(),
        branch: "feature/ABC-102".into(),
        ..Session::default()
    };
    let (rows, _) = story_list(
        &fake,
        &tickets,
        "acme-invoices",
        "feature/ABC-102",
        "",
        &list(&["feature/ABC-102", "feature/ABC-111"]),
        &[on("INV-8 credit notes"), on("helper")],
    );
    let by_key: BTreeMap<&str, Vec<String>> = rows
        .iter()
        .map(|r| (&r.key[..], r.sessions.clone()))
        .collect();
    let expected = BTreeMap::from([
        ("ABC-100", list(&["helper"])),
        ("ABC-110", list(&["INV-8 credit notes"])),
        ("ABC-140", list(&[])),
        ("ABC-130", list(&[])),
    ]);
    assert_eq!(by_key, expected);
    let (story, picked, _) = stories(&fake, "ABC-110");
    let keys = |wanted: fn(&StoryRow) -> bool| -> Vec<&str> {
        picked
            .iter()
            .filter(|r| wanted(r))
            .map(|r| &r.key[..])
            .collect()
    };
    assert_eq!((story.story_key.as_str(), story.pinned), ("ABC-110", true));
    assert_eq!(keys(|r| r.shown), ["ABC-110"]);
    assert_eq!(keys(|r| r.this), ["ABC-100"]);
    let (_, last, _) = stories(&fake, "ABC-130");
    let last = last.last().expect("a row");
    assert_eq!(
        (&last.key[..], last.branches.len(), last.shown),
        ("ABC-130", 0, true)
    );
}
