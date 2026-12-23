use prw_types::clock;
use serde_json::{json, Value};

use super::MineState;
use crate::pageheader::PageHeader;

const NOW: &str = "2026-11-02T10:00:00Z";
const REVIEWED: &str = "2026-11-02T09:22:00Z";

fn state(pr: &Value) -> Value {
    state_in(pr, &PageHeader::default())
}

fn state_in(pr: &Value, header: &PageHeader) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    MineState::of(pr, header, clock::parse(NOW).unwrap()).json()
}

fn card(more: Value) -> Value {
    let mut pr = json!({"repo": "orders", "number": 12});
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            pr[key] = value;
        }
    }
    pr
}

fn reviewed(findings: Value, more: Value) -> Value {
    let mut pr = card(more);
    pr["current"] = json!(true);
    pr["review"] = json!({"reviewedAt": REVIEWED});
    pr["review"]["findings"] = findings;
    pr
}

fn two_open() -> Value {
    json!([{"id": "f1", "severity": "critical"}, {"id": "f2"}, {"id": "f3", "mark": "done"}])
}

#[test]
fn a_running_review_is_blue_and_a_paused_one_amber() {
    let running = |more: Value| {
        let mut pr = card(
            json!({"background": {"phase": "reviewing", "startedAt": "2026-11-02T09:41:00Z"}}),
        );
        if let Value::Object(fields) = more {
            for (key, value) in fields {
                pr[key] = value;
            }
        }
        pr
    };
    let s = state(&running(json!({})));
    assert_eq!(
        (&s["kind"], &s["word"], &s["icon"], &s["colour"], &s["rank"]),
        (
            &json!("reviewing"),
            &json!("Reviewing"),
            &json!("spinner"),
            &json!("blue"),
            &json!(2)
        )
    );
    assert_eq!(s["when"], "#12 · since 09:41");
    assert_eq!(s["needs"], false);
    let mut asking = running(json!({}));
    asking["background"]["asking"] = json!(true);
    assert_eq!(state(&asking)["needs"], true, "it asks you");
    let behind = state(&running(json!({"behindMain": {"branch": "main"}})));
    assert_eq!(behind["needs"], true, "behind its base");

    let paused = |background: Value| state(&card(json!({"background": background})));
    let s = paused(json!({"phase": "reviewing", "paused": "2026-11-02T09:50:00Z"}));
    assert_eq!(
        (&s["kind"], &s["word"], &s["icon"], &s["colour"], &s["rank"]),
        (
            &json!("reviewing"),
            &json!("Paused · goes on next"),
            &json!("pause"),
            &json!("amber"),
            &json!(2)
        )
    );
    assert_eq!(
        s["when"],
        "#12 · paused at 09:50 · goes on next, in its own session"
    );
    let s = paused(
        json!({"phase": "reviewing", "paused": "2026-11-02T09:50:00Z", "resume": true,
    "asking": true}),
    );
    assert_eq!(s["word"], "Paused · goes on first");
    assert_eq!(s["needs"], false, "a paused review needs nobody");
}

#[test]
fn a_queued_pr_is_grey_and_needs_you_only_when_behind() {
    let s = state(&card(json!({"queued": {"place": 2}})));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["rank"], &s["icon"]),
        (
            &json!("queued"),
            &json!("Queued"),
            &json!("grey"),
            &json!(3),
            &Value::Null
        )
    );
    assert_eq!(s["when"], "#12 · 2nd");
    assert_eq!(s["needs"], false);
    let behind = state(&card(
        json!({"queued": {"place": 2}, "behindMain": {"branch": "main"}}),
    ));
    assert_eq!(behind["needs"], true);
    let moved = state(&card(
        json!({"queued": {"place": 2}, "behindMain": {"pr": 71, "branch": "feature/x"}}),
    ));
    assert_eq!(moved["needs"], false, "a moved base is not urgent");
}

#[test]
fn a_queued_pr_says_where_it_waits() {
    let when = |queued: Value, header: PageHeader| {
        state_in(&card(json!({"queued": queued})), &header)["when"].clone()
    };
    let mut busy = PageHeader::default();
    busy.background.runs.mine = vec!["orders#9".into()];
    assert_eq!(when(json!({"place": 2}), busy.clone()), "#12 · 2nd");
    assert_eq!(when(json!({"place": 1}), busy), "#12 · starts next");
    let mut two = PageHeader::default();
    two.background.at_once.mine = 2;
    two.background.runs.mine = vec!["orders#9".into(), "orders#8".into()];
    assert_eq!(
        when(json!({"place": 3}), two),
        "#12 · 3rd · 2 workers, both busy"
    );
    let mut three = PageHeader::default();
    three.background.at_once.mine = 3;
    three.background.runs.mine = vec!["orders#9".into()];
    assert_eq!(
        when(json!({"place": 2}), three.clone()),
        "#12 · starts next",
        "two workers are free"
    );
    assert_eq!(
        when(json!({"place": 11}), three),
        "#12 · 11th · 3 workers, 1 busy"
    );

    let mut hours = PageHeader::default();
    hours.auto_review.hours.from = "09:00".into();
    assert_eq!(
        when(json!({"place": 2, "why": "hours"}), hours),
        "#12 · starts at 09:00"
    );
    assert_eq!(
        when(json!({"why": "hours"}), PageHeader::default()),
        "#12 · starts at the start of the hours"
    );
    assert_eq!(
        when(
            json!({"place": 1, "planUntil": "2026-11-02T11:30:00Z"}),
            PageHeader::default()
        ),
        "#12 · waits: your plan's limit · goes on about 11:30"
    );
    let week = json!({"usageWait": {"limit": "week budget", "until": "2026-11-03T23:30:00Z"}});
    assert_eq!(
        when(week, PageHeader::default()),
        "#12 · Waits: week budget · tomorrow 23:30"
    );
    let blocked =
        json!({"session": "fix-x-1", "state": "waits_for_answer", "at": "2026-11-02T09:03:00Z"});
    assert_eq!(
        when(
            json!({"place": 1, "blockedBy": blocked}),
            PageHeader::default()
        ),
        "#12 · Review waits for fix-x-1 to close (waits for your answer, last heard 09:03)"
    );

    let pushing = |more: Value| {
        let mut queued = json!({"pushes": true, "quietUntil": "2026-11-02T10:07:00Z"});
        if let Value::Object(fields) = more {
            for (key, value) in fields {
                queued[key] = value;
            }
        }
        queued
    };
    assert_eq!(
        when(pushing(json!({})), PageHeader::default()),
        "#12 · waits until you stop pushing · starts 10:07"
    );
    let mut manual = PageHeader::calm();
    manual.watcher.manual = true;
    assert_eq!(
        when(pushing(json!({})), manual),
        "#12 · waits until you stop pushing · starts at a Check now from 10:07"
    );
    assert_eq!(
        when(
            pushing(json!({"quietUntil": "2026-11-02T09:59:00Z"})),
            PageHeader::default()
        ),
        "#12 · starts next",
        "the wait is over"
    );
    let mut after = PageHeader::default();
    after.watcher.after_hours = Some(prw_answers::watcher::WatcherAfterHours::default());
    assert_eq!(
        when(pushing(json!({})), after),
        "#12 · starts at the start of the hours"
    );
    assert_eq!(
        when(
            pushing(json!({"planUntil": "2026-11-02T11:30:00Z"})),
            PageHeader::default()
        ),
        "#12 · waits: your plan's limit · goes on about 11:30",
        "a limit holds every start"
    );

    let running = card(json!({"queued": {"place": 2},
    "background": {"phase": "reviewing", "startedAt": "2026-11-02T09:41:00Z"}}));
    assert_eq!(
        state(&running)["when"],
        "#12 · since 09:41",
        "a review that runs is not in line"
    );
    let mark = json!({"who": "Lena", "what": "an answer"});
    let held = state(&card(
        json!({"queued": {"place": 2}, "wait": {"mark": mark}}),
    ));
    assert_eq!(
        (&held["word"], &held["when"]),
        (&json!("Waits for Lena"), &json!("#12 · 2nd")),
        "under a wait mark too"
    );
}

#[test]
fn a_push_or_comments_need_you_only_when_their_point_is_yours() {
    let missing = |owner: &str, kind: &str| json!({"ready": {"missing": [{"point": 1, "kind": kind, "owner": owner}]}});
    let local = json!([{"id": "f1", "mark": "fixed locally"}]);
    let s = state(&reviewed(local, missing("you", "local")));
    assert_eq!(s["needs"], json!(true), "a push you must press");
    let mut more = missing("API-12", "comments");
    more["fromReviewers"] = json!({"threads": [{"id": "t1"}]});
    let s = state(&reviewed(json!([]), more));
    assert_eq!(s["needs"], json!(false), "a session answers the comments");
    let mut more = missing("API-12", "findings");
    more["fromReviewers"] = json!({"changesRequested": ["lena"]});
    let s = state(&reviewed(json!([]), more));
    assert_eq!(
        s["needs"],
        json!(true),
        "a teammate's change request is yours"
    );
}

#[test]
fn a_session_answering_comments_keeps_an_earlier_need() {
    let mut more = json!({"behindMain": {"conflicts": true}});
    more["ready"] = json!({"missing": [{"point": 2, "kind": "comments", "owner": "API-12"}]});
    more["fromReviewers"] = json!({"threads": [{"id": "t1"}]});
    let s = state(&reviewed(json!([]), more));
    assert_eq!(s["needs"], json!(true), "the conflict is still yours");
}

#[test]
fn an_approved_green_pr_with_merge_off_needs_you() {
    let line = |kind: &str| json!({"merge": {"kind": kind, "text": "x"}});
    let s = state(&reviewed(json!([]), line("merge-you")));
    assert_eq!(
        (&s["needs"], &s["rank"], &s["kind"]),
        (&json!(true), &json!(0), &json!("clean"))
    );
    let s = state(&reviewed(json!([]), line("ready")));
    assert_eq!(s["needs"], json!(false), "Merge on: it merges by itself");
}

#[test]
fn open_findings_are_amber_and_count_the_critical() {
    let yours = json!({"ready": {"missing": [{"point": 1, "kind": "findings", "owner": "you"}]}});
    let s = state(&reviewed(two_open(), yours));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("findings"),
            &json!("2 findings · 1 critical"),
            &json!("amber"),
            &json!(0),
            &json!(true)
        )
    );
    assert_eq!(s["when"], "#12 · 09:22");
    let one = state(&reviewed(json!([{"id": "f1"}]), json!({})));
    assert_eq!(one["word"], "1 finding");
    let debated = state(&reviewed(
        two_open(),
        json!({"settle": {"top": "1 agreed · 1 your call"}}),
    ));
    assert_eq!(debated["word"], "1 agreed · 1 your call");
    let unstaged = state(&reviewed(
        json!([{"id": "f1", "mark": "fixed locally"}]),
        json!({}),
    ));
    assert_eq!(unstaged["word"], "Not ready · 1 left");
    let local = state(&reviewed(
        json!([{"id": "f1", "mark": "fixed locally"}]),
        json!({"staged": true}),
    ));
    assert_eq!(
        (&local["kind"], &local["word"]),
        (&json!("findings"), &json!("all agreed · ready to push"))
    );
    let mut old = reviewed(two_open(), json!({}));
    old["current"] = json!(false);
    assert_eq!(
        state(&old)["kind"],
        "unreviewed",
        "findings of an older head"
    );
}

#[test]
fn a_pr_behind_its_base_is_red_and_a_moved_base_grey() {
    let s = state(&card(json!({"behindMain": {"conflicts": true}})));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("behind"),
            &json!("Conflicts"),
            &json!("red"),
            &json!(1),
            &json!(true)
        )
    );
    assert_eq!(s["when"], "#12");
    let s = state(&reviewed(json!([]), json!({"behindMain": {}})));
    assert_eq!(
        (&s["word"], &s["title"], &s["when"]),
        (&json!("Behind main"), &json!(""), &json!("#12 · 09:22"))
    );
    let long = "feature/a-very-long-branch-name-here";
    let s = state(&card(json!({"behindMain": {"branch": long}})));
    assert_eq!(
        s["word"], "Behind feature/a-very-long-bra…",
        "cut at 24 characters"
    );
    assert_eq!(s["title"], format!("Behind {long}"));
    let exact = "feature/just-24-chars-ab";
    let s = state(&card(json!({"behindMain": {"branch": exact}})));
    assert_eq!(s["word"], format!("Behind {exact}"));

    let moved = json!({"pr": 71, "branch": "feature/x"});
    let s = state(&card(json!({"behindMain": moved})));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("basemoved"),
            &json!("Base moved"),
            &json!("grey"),
            &json!(3),
            &json!(false)
        )
    );
    let skipped = state(&card(
        json!({"behindMain": moved, "rebase": {"state": "skipped"}}),
    ));
    assert_eq!(
        skipped["word"], "Behind feature/x",
        "a skipped rebase is yours"
    );
    let clash = state(&card(
        json!({"behindMain": {"pr": 71, "branch": "feature/x", "conflicts": true}}),
    ));
    assert_eq!(clash["word"], "Conflicts");
}

#[test]
fn a_head_not_reviewed_says_so_or_starts_by_itself() {
    let s = state(&card(json!({})));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("unreviewed"),
            &json!("Not reviewed yet"),
            &json!("grey"),
            &json!(4),
            &json!(false)
        )
    );
    assert_eq!(s["when"], "#12");
    let s = state(&card(json!({"startsByItself": true})));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["rank"], &s["when"]),
        (
            &json!("queued"),
            &json!("Starts by itself"),
            &json!("grey"),
            &json!(3),
            &json!("#12")
        )
    );
}

#[test]
fn a_clean_review_says_all_handled_or_nothing_found() {
    let s = state(&reviewed(json!([]), json!({})));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("clean"),
            &json!("Nothing found"),
            &json!("green"),
            &json!(5),
            &json!(false)
        )
    );
    assert_eq!(s["when"], "#12 · 09:22");
    let settled = state(&reviewed(json!([{"id": "f1", "mark": "done"}]), json!({})));
    assert_eq!(
        (&settled["kind"], &settled["word"]),
        (&json!("clean"), &json!("All handled"))
    );
}

#[test]
fn a_clean_card_with_a_gap_says_not_ready() {
    let gap = |missing: Value| state(&reviewed(json!([]), json!({"ready": {"missing": missing}})));
    for point in 1..=3 {
        let s = gap(json!([{"point": point, "owner": "you"}]));
        assert_eq!(
            (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
            (
                &json!("Not ready"),
                &json!("amber"),
                &json!(0),
                &json!(true)
            ),
            "point {point}"
        );
        assert_eq!(s["kind"], "clean");
    }
    for point in [4, 5, 6, 7] {
        let s = gap(json!([{"point": point, "owner": "you"}]));
        assert_eq!(
            (&s["word"], &s["colour"]),
            (&json!("Nothing found"), &json!("green")),
            "point {point}"
        );
    }
    let theirs = gap(json!([{"point": 2, "owner": "API-12"}]));
    assert_eq!(
        (&theirs["word"], &theirs["needs"]),
        (&json!("Not ready"), &json!(false)),
        "a session owns the gap"
    );
    let both = gap(json!([{"point": 2, "owner": "API-12"}, {"point": 6, "owner": "you"}]));
    assert_eq!(both["needs"], true, "another point is yours");
    let open = state(&reviewed(
        two_open(),
        json!({"ready": {"missing": [{"point": 1, "owner": "you"}]}}),
    ));
    assert_eq!(open["word"], "2 findings · 1 critical", "only a clean card");
}

#[test]
fn a_change_request_and_open_comments_turn_it_amber() {
    let threads = json!([{"id": "t1"}, {"id": "t2", "resolved": true}, {"id": "t3", "mark": "done"},
    {"id": "t4", "answered": true}, {"id": "t5", "noted": true}]);
    let asked = json!({"changesRequested": ["lena", "omar"], "threads": threads});
    let s = state(&reviewed(json!([]), json!({"fromReviewers": asked})));
    assert_eq!(
        (
            &s["kind"],
            &s["word"],
            &s["colour"],
            &s["rank"],
            &s["needs"]
        ),
        (
            &json!("findings"),
            &json!("Changes requested by lena, omar"),
            &json!("amber"),
            &json!(0),
            &json!(true)
        )
    );
    let said = json!({"threads": threads});
    let s = state(&reviewed(json!([]), json!({"fromReviewers": said})));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"]),
        (&json!("findings"), &json!("1 finding"), &json!("amber")),
        "only the open comment counts"
    );
    let s = state(&reviewed(two_open(), json!({"fromReviewers": said})));
    assert_eq!(
        s["word"], "3 findings · 1 critical",
        "with the review's own"
    );
    let s = state(&reviewed(
        two_open(),
        json!({"fromReviewers": said, "settle": {"top": "1 agreed · 1 your call"}}),
    ));
    assert_eq!(
        s["word"], "1 agreed · 1 your call · 1 from reviewers",
        "a debate's word stays"
    );
    let queued = state(&card(
        json!({"queued": {"place": 1}, "fromReviewers": asked}),
    ));
    assert_eq!(
        (&queued["kind"], &queued["word"], &queued["colour"]),
        (&json!("queued"), &json!("Queued"), &json!("grey")),
        "a queued card keeps its own"
    );
    let running = state(&card(
        json!({"background": {"phase": "reviewing"}, "fromReviewers": asked}),
    ));
    assert_eq!(
        (&running["kind"], &running["word"], &running["colour"]),
        (&json!("reviewing"), &json!("Reviewing"), &json!("blue")),
        "a running review keeps its own"
    );
    let quiet = json!({"threads": [{"id": "t2", "resolved": true}]});
    let s = state(&reviewed(json!([]), json!({"fromReviewers": quiet})));
    assert_eq!(s["word"], "Nothing found");
}

#[test]
fn a_failing_required_check_turns_it_red() {
    let failing = json!({"failing": [{"name": "lint", "required": false}, {"name": "test", "required": true}]});
    let s = state(&reviewed(json!([]), json!({"ci": failing})));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("Nothing found"),
            &json!("red"),
            &json!(1),
            &json!(true)
        )
    );
    let ready = json!({"missing": [{"point": 1, "kind": "findings", "owner": "you"}]});
    let s = state(&reviewed(
        two_open(),
        json!({"ci": failing, "ready": ready}),
    ));
    assert_eq!(
        (&s["colour"], &s["rank"]),
        (&json!("red"), &json!(0)),
        "a card that needs you keeps its place"
    );
    let optional = json!({"failing": [{"name": "lint", "required": false}]});
    let s = state(&reviewed(json!([]), json!({"ci": optional})));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("Nothing found"),
            &json!("green"),
            &json!(5),
            &json!(false)
        ),
        "an optional check changes nothing"
    );
    let running = state(&card(
        json!({"background": {"phase": "reviewing"}, "ci": failing}),
    ));
    assert_eq!(
        (&running["colour"], &running["needs"], &running["word"]),
        (&json!("red"), &json!(true), &json!("Reviewing")),
        "a running review keeps its word"
    );
}

#[test]
fn a_stuck_item_turns_it_red_with_its_minutes() {
    let owners = json!({"owners": {
    "f1": {"kind": "stuck", "who": "API-12", "since": "2026-11-02T09:38:00Z"},
    "f2": {"kind": "stuck", "who": "API-12", "since": "2026-11-02T09:55:00Z"},
    "f3": {"kind": "on it", "since": "2026-11-02T08:00:00Z"}}});
    let s = state(&reviewed(two_open(), json!({"thread": owners})));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("2 findings · stuck 22 min"),
            &json!("red"),
            &json!(0),
            &json!(true)
        )
    );
    let s = state(&reviewed(json!([]), json!({"thread": owners})));
    assert_eq!(
        (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
        (
            &json!("Stuck 22 min"),
            &json!("red"),
            &json!(1),
            &json!(true)
        )
    );
    let s = state(&card(json!({"thread": owners})));
    assert_eq!(
        (&s["word"], &s["colour"]),
        (&json!("Not reviewed yet"), &json!("red")),
        "another state keeps its word"
    );
    let ahead = json!({"owners": {"f1": {"kind": "stuck", "since": "2026-11-02T10:05:00Z"}}});
    let s = state(&reviewed(json!([]), json!({"thread": ahead})));
    assert_eq!(s["word"], "Stuck 0 min", "never under 0");
    let half = json!({"owners": {"f1": {"kind": "stuck", "since": "2026-11-02T09:38:30Z"}}});
    let s = state(&reviewed(json!([]), json!({"thread": half})));
    assert_eq!(s["word"], "Stuck 22 min", "21 and a half minutes round up");
    let busy = json!({"owners": {"f3": {"kind": "on it", "since": "2026-11-02T08:00:00Z"}}});
    let s = state(&reviewed(json!([]), json!({"thread": busy})));
    assert_eq!(s["colour"], "green");
}

#[test]
fn a_clean_card_waits_for_its_running_checks() {
    let one = json!({"runningChecks": [{"name": "test", "required": true}, {"name": "lint", "required": false}]});
    let s = state(&reviewed(json!([]), json!({"ci": one})));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["mark"]),
        (
            &json!("checks"),
            &json!("Waits for test"),
            &json!("blue"),
            &json!("chk")
        )
    );
    let two = json!([{"name": "test", "required": true}, {"name": "orchard", "required": true}]);
    let s = state(&reviewed(json!([]), json!({"ci": {"runningChecks": two}})));
    assert_eq!(s["word"], "Waits for 2 checks");

    let stays = |more: Value| {
        let s = state(&reviewed(json!([]), more));
        assert_ne!(s["kind"], "checks", "{s}");
        assert_eq!(s["mark"], Value::Null);
    };
    stays(json!({"ci": {"runningChecks": [{"name": "lint", "required": false}]}}));
    stays(json!({"ci": {"runningChecks": two, "failing": [{"name": "lint", "required": false}]}}));
    stays(json!({"ci": {"runningChecks": two}, "calls": [{"id": "f1"}]}));
    stays(
        json!({"ci": {"runningChecks": two}, "ready": {"missing": [{"point": 2, "owner": "you"}]}}),
    );
    let unreviewed = state(&card(json!({"ci": {"runningChecks": two}})));
    assert_eq!(unreviewed["word"], "Not reviewed yet");
}

#[test]
fn a_wait_mark_goes_over_every_other_state() {
    let what = "which orders count as gifts?";
    let mark = json!({"who": "Lena", "what": what, "link": "https://chat.example/1", "linkName": "Slack",
    "pr": "orders#403", "ticket": "API-12", "by": "you", "at": "2026-11-02T09:00:00Z"});
    let ready = json!({"missing": [{"point": 1, "kind": "findings", "owner": "you"}]});
    let s = state(&reviewed(
        two_open(),
        json!({"wait": {"mark": mark}, "ready": ready}),
    ));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"]),
        (&json!("waiting"), &json!("Waits for Lena"), &json!("amber"))
    );
    assert_eq!(
        (&s["needs"], &s["rank"]),
        (&json!(false), &json!(0)),
        "a teammate's wait is not yours to answer"
    );
    assert_eq!(
        s["line"],
        json!({"text": what, "link": "https://chat.example/1", "linkName": "Slack"})
    );
    assert_eq!(
    s["title"],
    format!("{what}\norders #403 and the PRs on it wait for Lena, set by you at 09:00. Merge holds them until it is cleared.")
);

    let long =
        "Ask the architect whether a cancelled order counts as lost or is returned\nand tell QA";
    let yours = json!({"who": "you", "yours": true, "what": long, "ticket": "API-12"});
    let s = state(&reviewed(json!([]), json!({"wait": {"mark": yours}})));
    assert_eq!(
        (&s["kind"], &s["word"]),
        (&json!("waiting"), &json!("Your go"))
    );
    assert_eq!(
        s["line"],
        json!({"text": long, "link": null, "linkName": null})
    );
    assert_eq!(
        s["title"],
        format!("{long}\nAPI-12 waits for you. Merge holds them until it is cleared.")
    );

    let running = json!({"background": {"phase": "reviewing"}, "wait": {"mark": mark},
    "ci": {"runningChecks": [{"name": "test", "required": true}]}});
    let s = state(&card(running));
    assert_eq!(
        (&s["word"], &s["icon"], &s["mark"]),
        (&json!("Waits for Lena"), &Value::Null, &Value::Null),
        "the mark's word has no icon"
    );
    let two_lines = json!({"who": "Lena", "what": "short\nmore", "ticket": "API-12"});
    let s = state(&card(json!({"wait": {"mark": two_lines}})));
    assert_eq!(
        s["line"]["text"], "short\nmore",
        "multi-line wait text is kept in full"
    );
    let whole = "x".repeat(60);
    let s = state(&card(
        json!({"wait": {"mark": {"who": "Lena", "what": whole}}}),
    ));
    assert_eq!(s["line"]["text"], whole, "60 characters fit");
    let spaced = format!("{} and more", "x".repeat(59));
    let s = state(&card(
        json!({"wait": {"mark": {"who": "Lena", "what": spaced}}}),
    ));
    assert_eq!(
        s["line"]["text"], spaced,
        "long wait text is kept in full without cutting"
    );
}

#[test]
fn a_stopped_pr_is_amber_and_overrides_findings_and_checks() {
    let cases = [
        ("fixing", "Fixing"),
        ("conflicts_with_main", "Conflicts with main"),
        ("reworking", "Reworking"),
    ];
    for (left_id, left_word) in cases {
        let mut pr = reviewed(
            two_open(),
            json!({
                "state": "stopped",
                "stopped": {"left": left_id, "leftWord": left_word},
                "ci": {"failing": [{"name": "test", "required": true}]},
            }),
        );
        pr["behindMain"] = json!({"branch": "main", "conflicts": true});
        let s = state(&pr);
        assert_eq!(
            (
                &s["kind"],
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"]
            ),
            (
                &json!("stopped"),
                &json!("Stopped by you"),
                &json!("amber"),
                &json!(0),
                &json!(true)
            ),
            "{left_id}"
        );
        assert_eq!(s["when"], format!("left at {left_word} · 2 findings open"));
    }
}

#[test]
fn the_state_and_the_row_say_the_stopped_word_the_status_sent() {
    let cases = [
        (
            json!({"left": "reworking", "leftWord": "Reworking"}),
            "Reworking",
        ),
        (json!({"left": "reworking"}), "Fixing"),
    ];
    for (stopped, word) in cases {
        let mut pr = card(json!({"state": "stopped", "stopped": stopped}));
        pr["mineState"] = state(&pr);
        assert_eq!(pr["mineState"]["when"], format!("left at {word}"));
        let row = crate::minerow::Row::of(&pr).card(&PageHeader::default(), 0, false);
        let stopped = row.stopped.as_ref().unwrap();
        assert_eq!(stopped.left, word);
        assert_eq!(stopped.stays, "Its branch, worktree and plan stay.");
    }
}

#[test]
fn a_stopped_pr_clears_a_waiting_line() {
    let pr = reviewed(
        two_open(),
        json!({
            "state": "stopped",
            "stopped": {"left": "fixing", "leftWord": "Fixing"},
            "wait": {"mark": {"who": "Lena", "what": "Ask architect"}},
        }),
    );
    let s = state(&pr);
    assert_eq!(s["kind"], "stopped");
    assert_eq!(s["line"], Value::Null);
}

#[test]
fn a_finding_that_holds_needs_you() {
    let watch =
        json!({"ready": {"missing": [{"point": 1, "kind": "findings", "owner": "PR Watch"}]}});
    let s = state(&reviewed(json!([{"id": "f1"}]), watch));
    assert_eq!(s["needs"], true);
}

#[test]
fn findings_already_there_are_named_and_need_nobody() {
    let old = json!([{"id": "f1", "existing": true}, {"id": "f2", "existing": true}]);
    let s = state(&reviewed(old, json!({})));
    assert_eq!(s["needs"], false);
    assert_eq!(s["word"], "2 findings · 2 already there");
}

#[test]
fn rerequested_reviewer_without_open_threads_on_new_head_clears_changes_requested() {
    use prw_pr::picture::{Picture, Review, Thread};
    use prw_pr::pr::Pr;

    let cr = |head: &str| Review {
        by: "lena".into(),
        state: "CHANGES_REQUESTED".into(),
        head: head.parse().ok(),
        ..Review::default()
    };
    let pic = Picture {
        head: "abc1234".parse().ok(),
        reviews: vec![cr("01d1234")],
        requested: vec!["Lena".into()],
        ..Picture::default()
    };
    let team = crate::team::Team::new(&crate::onecard::card(Pr::InReview, "", pic.clone())).json();
    assert_eq!(team["changesRequested"], json!([]));
    let s = state(&reviewed(json!([]), json!({"fromReviewers": team})));
    assert_eq!(
        (&s["kind"], &s["word"], &s["colour"], &s["needs"]),
        (
            &json!("clean"),
            &json!("Nothing found"),
            &json!("green"),
            &json!(false)
        )
    );

    let same_head = Picture {
        head: "01d1234".parse().ok(),
        ..pic.clone()
    };
    let team = crate::team::Team::new(&crate::onecard::card(Pr::InReview, "", same_head)).json();
    assert_eq!(team["changesRequested"], json!(["lena"]));

    let with_thread = Picture {
        threads: vec![Thread {
            id: "t1".into(),
            by: "Lena".into(),
            ..Thread::default()
        }],
        ..pic.clone()
    };
    let team = crate::team::Team::new(&crate::onecard::card(Pr::InReview, "", with_thread)).json();
    assert_eq!(team["changesRequested"], json!(["lena"]));

    let not_requested = Picture {
        requested: Vec::new(),
        ..pic
    };
    let team =
        crate::team::Team::new(&crate::onecard::card(Pr::InReview, "", not_requested)).json();
    assert_eq!(team["changesRequested"], json!(["lena"]));
}

#[test]
fn a_wait_mark_counts_for_you_only_when_it_is_yours() {
    let mark = |yours: bool, extra: Value| {
        let mut mark =
            json!({"who": "Lena", "what": "which orders count as gifts?", "yours": yours});
        for (key, value) in extra.as_object().into_iter().flatten() {
            mark[key] = value.clone();
        }
        mark
    };
    let failing = json!({"ci": {"failing": [{"name": "build", "required": true}]}});
    for extra in [json!({}), json!({"met": 1, "of": 3})] {
        let own = state(&reviewed(
            json!([]),
            json!({"wait": {"mark": mark(true, extra.clone())}}),
        ));
        assert_eq!(
            (&own["kind"], &own["needs"]),
            (&json!("waiting"), &json!(true))
        );
        assert!(own["word"].as_str().unwrap().starts_with("Your go"));
        let mut red = reviewed(json!([]), json!({"wait": {"mark": mark(false, extra)}}));
        red["ci"] = failing["ci"].clone();
        let theirs = state(&red);
        assert_eq!(
            (&theirs["kind"], &theirs["needs"]),
            (&json!("waiting"), &json!(false))
        );
        assert!(theirs["word"]
            .as_str()
            .unwrap()
            .starts_with("Waits for Lena"));
    }
}

#[test]
fn a_long_stuck_item_reads_in_hours_days_and_weeks() {
    for (since, words) in [
        ("2026-11-02T09:31:00Z", "29 min"),
        ("2026-11-02T09:00:00Z", "1 h"),
        ("2026-10-30T10:00:00Z", "3 d"),
        ("2026-10-24T10:00:00Z", "1 w"),
    ] {
        let owners = json!({"owners": {"f1": {"kind": "stuck", "since": since}}});
        let found = state(&reviewed(two_open(), json!({"thread": owners})));
        assert_eq!(found["word"], format!("2 findings · stuck {words}"));
        let clean = state(&reviewed(json!([]), json!({"thread": owners})));
        assert_eq!(clean["word"], format!("Stuck {words}"));
    }
}
