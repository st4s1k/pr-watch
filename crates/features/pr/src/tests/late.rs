use prw_core::table::{Limit, Mover};
use prw_store::door::Call;
use prw_store::keep;
use prw_store::power::{CHECK, ROW};
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::{clock, uncounted};

use crate::engine::{OWNER_BEAT, PASS};

use super::*;

const KEY: &str = "acme-orders#171";
const BEGAN: i64 = 1_000_000;
const MINUTE: i64 = 60;

fn settings() -> Settings {
    Settings::from(serde_json::json!({}))
}

fn late_for(
    name: &str,
    state: Pr,
    auto_fix: bool,
    scene: impl FnOnce(&mut Db),
    minutes_in: i64,
) -> Option<StateDef> {
    let path = std::env::temp_dir().join(format!("prw-late-{}-{name}", std::process::id()));
    let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let def = *reg.table(PR).unwrap().state(state.id()).unwrap();
    scene(&mut conn);
    let late = Late::of(&conn, auto_fix);
    let found = late
        .state(
            PR,
            KEY,
            BEGAN,
            def,
            &settings(),
            BEGAN + minutes_in * MINUTE,
        )
        .unwrap();
    drop(conn);
    drop(std::fs::remove_dir_all(path));
    found
}

fn hours() -> Settings {
    Settings::from(serde_json::json!({
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"}
    }))
}

fn read_at(
    name: &str,
    state: Pr,
    settings: &Settings,
    check: Option<&str>,
    began: &str,
    looked: &str,
) -> Result<bool, Failure> {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let path = std::env::temp_dir().join(format!("prw-late-{}-{name}", std::process::id()));
    let conn = store::open(&path.join("pr-watch.db")).unwrap();
    if let Some(check) = check {
        keep::Keep::on(&conn).serve_put(CHECK, check).unwrap();
    }
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let def = *reg.table(PR).unwrap().state(state.id()).unwrap();
    let at = |text: &str| clock::parse(text).unwrap();
    let found = Late::of(&conn, false).state(PR, KEY, at(began), def, settings, at(looked));
    drop(conn);
    drop(std::fs::remove_dir_all(path));
    found.map(|late| late.is_some())
}

fn late_in_hours(name: &str, state: Pr, began: &str, looked: &str) -> bool {
    read_at(name, state, &hours(), None, began, looked).unwrap()
}

fn late_in_a_row(
    name: &str,
    state: Pr,
    settings: &Settings,
    row_began: &str,
    looked: &str,
) -> bool {
    let check = serde_json::json!({ ROW: row_began }).to_string();
    let night = "2026-11-02T22:00:00Z";
    read_at(name, state, settings, Some(&check), night, looked).unwrap()
}

fn beat(conn: &mut Db, minutes: i64) {
    keep::Keep::on(conn)
        .note_put(OWNER_BEAT, KEY, &(BEGAN + minutes * MINUTE).to_string())
        .unwrap();
}

#[test]
fn a_state_past_its_limit_is_late_and_one_inside_it_is_not() {
    let none = |_: &mut Db| {};
    assert!(late_for("inside", Pr::BehindMain, false, none, 25).is_none());
    let found = late_for("past", Pr::BehindMain, false, none, 26).unwrap();
    assert_eq!(found.id, "behind_main");
}

#[test]
fn a_merge_that_waits_for_the_working_hours_counts_its_minutes_from_their_start() {
    let late = |looked| late_in_hours("merging-hours", Pr::Merging, "2026-11-02T18:55:00Z", looked);
    assert!(!late("2026-11-02T22:00:00Z"));
    assert!(!late("2026-11-03T08:05:00Z"));
    assert!(late("2026-11-03T08:11:00Z"));
}

#[test]
fn a_pr_behind_main_counts_its_minutes_from_the_start_of_the_working_hours() {
    let late = |looked| {
        late_in_hours(
            "behind-hours",
            Pr::BehindMain,
            "2026-11-02T18:55:00Z",
            looked,
        )
    };
    assert!(!late("2026-11-02T22:00:00Z"));
    assert!(!late("2026-11-03T08:20:00Z"));
    assert!(late("2026-11-03T08:26:00Z"));
}

#[test]
fn a_merge_begun_inside_the_working_hours_counts_from_its_own_start() {
    let late = |looked| late_in_hours("merging-day", Pr::Merging, "2026-11-02T10:00:00Z", looked);
    assert!(!late("2026-11-02T10:10:00Z"));
    assert!(late("2026-11-02T10:11:00Z"));
}

#[test]
fn a_merge_counts_its_minutes_from_the_first_check_after_a_late_start() {
    let late = |looked| {
        let first = "2026-11-03T09:00:00Z";
        late_in_a_row("merging-start", Pr::Merging, &hours(), first, looked)
    };
    assert!(!late("2026-11-03T09:00:00Z"));
    assert!(!late("2026-11-03T09:10:00Z"));
    assert!(late("2026-11-03T09:11:00Z"));
}

#[test]
fn a_pr_behind_main_counts_its_minutes_from_the_first_check_after_a_late_start() {
    let late = |looked| {
        let first = "2026-11-03T09:00:00Z";
        late_in_a_row("behind-start", Pr::BehindMain, &hours(), first, looked)
    };
    assert!(!late("2026-11-03T09:00:00Z"));
    assert!(!late("2026-11-03T09:25:00Z"));
    assert!(late("2026-11-03T09:26:00Z"));
}

#[test]
fn a_late_start_with_no_working_hours_counts_from_its_first_check_too() {
    let late = |looked| {
        let first = "2026-11-03T09:00:00Z";
        late_in_a_row("merging-no-hours", Pr::Merging, &settings(), first, looked)
    };
    assert!(!late("2026-11-03T09:05:00Z"));
    assert!(late("2026-11-03T09:11:00Z"));
}

#[test]
fn a_merge_of_an_app_that_ran_all_night_counts_from_the_start_of_the_working_hours() {
    let late = |looked| {
        let first = "2026-11-02T07:30:00Z";
        late_in_a_row("merging-all-night", Pr::Merging, &hours(), first, looked)
    };
    assert!(!late("2026-11-03T08:05:00Z"));
    assert!(late("2026-11-03T08:11:00Z"));
}

#[test]
fn a_session_works_on_while_the_app_is_closed_so_its_limit_counts_that_time() {
    let first = "2026-11-03T09:00:00Z";
    for (name, state) in [
        ("row-conflicts", Pr::ConflictsWithMain),
        ("row-failing", Pr::CheckFailing),
        ("row-review", Pr::InReview),
    ] {
        assert!(late_in_a_row(name, state, &hours(), first, first), "{name}");
    }
}

#[test]
fn a_check_entry_that_cannot_be_read_is_an_error_not_a_late_merge() {
    let night = "2026-11-02T22:00:00Z";
    let morning = "2026-11-03T09:00:00Z";
    let read = read_at(
        "damaged-check",
        Pr::Merging,
        &hours(),
        Some("{"),
        night,
        morning,
    );
    assert!(read.is_err());
}

#[test]
fn a_push_is_late_at_night_as_by_day() {
    assert!(late_in_hours(
        "pushing-night",
        Pr::Pushing,
        "2026-11-02T21:04:00Z",
        "2026-11-02T22:00:00Z"
    ));
}

#[test]
fn a_merge_with_no_working_hours_is_late_after_10_minutes() {
    let none = |_: &mut Db| {};
    assert!(late_for("merging-in", Pr::Merging, false, none, 10).is_none());
    assert!(late_for("merging-out", Pr::Merging, false, none, 11).is_some());
}

fn merging(conn: &mut Db, key: &str, minutes: i64, left: Option<i64>) {
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let mut send = |event: &str, by: &str, minutes: i64| {
        Call {
            tbl: PR,
            key,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, &reg, BEGAN + minutes * MINUTE)
        .unwrap();
    };
    send("seen_open", "check", minutes);
    send("approved_and_green", "app", minutes);
    if let Some(left) = left {
        send("your_call", "app", left);
    }
}

#[test]
fn a_merge_behind_another_of_its_repo_counts_its_minutes_from_its_turn() {
    let ahead = "acme-orders#170";
    let waits = |conn: &mut Db| merging(conn, ahead, 0, None);
    assert!(late_for("turn-waits", Pr::Merging, false, waits, 60).is_none());
    let turn = |conn: &mut Db| merging(conn, ahead, 0, Some(30));
    assert!(late_for("turn-in", Pr::Merging, false, turn, 40).is_none());
    assert!(late_for("turn-out", Pr::Merging, false, turn, 41).is_some());
}

#[test]
fn a_merge_does_not_wait_for_a_later_pr_or_another_repos() {
    for (name, other) in [
        ("turn-later", "acme-orders#172"),
        ("turn-other-repo", "acme-billing#170"),
    ] {
        let merges = |conn: &mut Db| merging(conn, other, 0, None);
        assert!(late_for(name, Pr::Merging, false, merges, 11).is_some());
        let left = |conn: &mut Db| merging(conn, other, 0, Some(5));
        assert!(late_for(name, Pr::Merging, false, left, 11).is_some());
    }
}

#[test]
fn a_wait_of_yours_is_late_past_24_awake_hours() {
    let none = |_: &mut Db| {};
    for (name, state) in [
        ("yc", Pr::YourCall),
        ("st", Pr::Staged),
        ("mr", Pr::MergeRefused),
    ] {
        assert!(
            late_for(name, state, false, none, 24 * 60 + 1).is_some(),
            "{name}"
        );
        assert!(
            late_for(name, state, false, none, 23 * 60).is_none(),
            "{name}"
        );
    }
    for (name, state) in [("dr", Pr::Draft), ("he", Pr::Held)] {
        assert!(
            late_for(name, state, false, none, 30 * 60).is_none(),
            "{name}"
        );
    }
}

#[test]
fn in_review_with_a_beating_owner_is_not_late() {
    let found = late_for("beats", Pr::InReview, false, |conn| beat(conn, 23), 25);
    assert!(found.is_none(), "a beat 2 minutes ago");
    let silent = late_for("silent", Pr::InReview, false, |conn| beat(conn, 14), 25);
    assert!(silent.is_some(), "the last beat 11 minutes ago");
}

fn send_pass(conn: &mut Db, events: &[(&str, &str)], minutes: i64) {
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<Pass>());
    for &(event, by) in events {
        Call {
            tbl: PASS,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(conn, &reg, BEGAN + minutes * MINUTE)
        .unwrap();
    }
}

#[test]
fn in_review_with_a_queued_pass_is_not_late() {
    let queued = |conn: &mut Db| send_pass(conn, &[("queue", "app")], 0);
    assert!(late_for("queued", Pr::InReview, false, queued, 60).is_none());
}

#[test]
fn in_review_with_a_running_pass_is_not_late() {
    let running = |conn: &mut Db| send_pass(conn, &[("queue", "app"), ("start", "app")], 0);
    assert!(late_for("running", Pr::InReview, false, running, 60).is_none());
}

#[test]
fn in_review_with_a_paused_pass_is_not_late() {
    let paused = |conn: &mut Db| {
        send_pass(
            conn,
            &[("queue", "app"), ("start", "app"), ("pause", "you")],
            0,
        );
    };
    assert!(late_for("paused", Pr::InReview, false, paused, 11).is_none());
}

#[test]
fn in_review_is_late_10_minutes_after_its_long_pass_ended() {
    let ended = |conn: &mut Db| {
        send_pass(conn, &[("queue", "app"), ("start", "app")], 0);
        send_pass(conn, &[("stop", "you")], 40);
    };
    assert!(late_for("ended-in", Pr::InReview, false, ended, 49).is_none());
    assert!(late_for("ended-out", Pr::InReview, false, ended, 51).is_some());
}

#[test]
fn a_review_whose_end_keeps_failing_to_post_is_late_10_minutes_after_that_end() {
    let refused = |conn: &mut Db| {
        send_pass(conn, &[("queue", "app"), ("start", "app")], 0);
        send_pass(conn, &[("end", "session:review")], 40);
        beat(conn, 40);
        for minutes in [45, 49] {
            send_pass(conn, &[("take", "app"), ("fail", "app")], minutes);
        }
    };
    assert!(late_for("refused-in", Pr::InReview, false, refused, 49).is_none());
    assert!(late_for("refused-out", Pr::InReview, false, refused, 51).is_some());
}

#[test]
fn fixing_that_waits_on_you_with_auto_fix_off_is_not_late() {
    let found = late_for("fix-off", Pr::Fixing, false, |_| {}, 300);
    assert!(
        found.is_none(),
        "it waits on you, and a reminder is its limit"
    );
}

#[test]
fn asleep_past_the_limit_is_not_late_then_late_once_awake_minutes_pass() {
    uncounted::paused(true, BEGAN + MINUTE);
    uncounted::paused(false, BEGAN + 21 * MINUTE);
    let none = |_: &mut Db| {};
    assert!(
        late_for("asleep", Pr::BehindMain, false, none, 30).is_none(),
        "30 minutes with 20 asleep are 10 awake"
    );
    assert!(
        late_for("awake", Pr::BehindMain, false, none, 46).is_some(),
        "26 awake minutes pass the 25"
    );
}

#[test]
fn a_sleep_before_the_take_does_not_stretch_fixings_limit_twice() {
    uncounted::paused(true, BEGAN + 5 * MINUTE);
    uncounted::paused(false, BEGAN + 840 * MINUTE);
    let taken = |conn: &mut Db| {
        keep::Keep::on(conn)
            .put_switch(KEY, crate::autofix::SWITCH, true)
            .unwrap();
        let at = (BEGAN + 841 * MINUTE).to_string();
        keep::Keep::on(conn)
            .note_put(crate::autofix::HELD_SINCE, KEY, &(BEGAN + 1).to_string())
            .unwrap();
        keep::Keep::on(conn)
            .note_put(crate::autofix::TAKEN, KEY, &at)
            .unwrap();
    };
    let limit = 70;
    assert!(late_for("take-in", Pr::Fixing, true, taken, 841 + limit).is_none());
    assert!(
        late_for("take-out", Pr::Fixing, true, taken, 841 + limit + 7).is_some(),
        "6 awake minutes waited plus the limit have passed"
    );
}

fn fixing_is_late(name: &str, notes: &[(&str, i64)], minutes_in: i64) -> bool {
    let scene = |conn: &mut Db| {
        let kept = keep::Keep::on(conn);
        kept.put_switch(KEY, crate::autofix::SWITCH, true).unwrap();
        for (kind, minutes) in notes {
            let at = (BEGAN + minutes * MINUTE).to_string();
            kept.note_put(kind, KEY, &at).unwrap();
        }
    };
    late_for(name, Pr::Fixing, true, scene, minutes_in).is_some()
}

#[test]
fn fixing_s_70_minutes_count_from_the_last_start_that_a_fault_of_the_whole_mac_stopped() {
    use crate::autofix::{MAC_FAULT, TAKEN};

    for (name, notes, counted_from) in [
        ("none", &[][..], 0),
        ("fault", &[(MAC_FAULT, 100)][..], 100),
        ("before this stay", &[(MAC_FAULT, -5)][..], 0),
        ("take first", &[(TAKEN, 10), (MAC_FAULT, 100)][..], 100),
        ("fault first", &[(MAC_FAULT, 10), (TAKEN, 100)][..], 100),
    ] {
        assert!(!fixing_is_late(name, notes, counted_from + 70), "{name}");
        assert!(fixing_is_late(name, notes, counted_from + 71), "{name}");
    }
}

fn step_late_after(name: &str, scene: impl FnOnce(&mut Db), minutes: &[i64]) -> Vec<bool> {
    let path = std::env::temp_dir().join(format!("prw-late-{}-{name}", std::process::id()));
    let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
    scene(&mut conn);
    let testing = StateDef::waits(
        "test",
        "Testing",
        Mover::Session {
            kind: prw_core::session::Kind::Build,
            limit: Limit::reread(60, "again"),
            to: "stopped",
        },
    );
    let late = Late::of(&conn, false);
    let found = minutes
        .iter()
        .map(|minutes| {
            let now = BEGAN + minutes * MINUTE;
            late.state("step", "PRJ-1", BEGAN, testing, &settings(), now)
                .unwrap()
                .is_some()
        })
        .collect();
    drop(std::fs::remove_dir_all(path));
    found
}

fn question(conn: &mut Db, state: &str, minutes: i64) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why) VALUES ('question', 'PRJ-1', ?1, 1, ?2, 'app', '')",
            store::params![state, BEGAN + minutes * MINUTE],
        )
    })
    .unwrap();
}

#[test]
fn a_step_whose_question_waits_for_you_is_not_late() {
    let asked = |conn: &mut Db| question(conn, "asked", 20);
    assert_eq!(step_late_after("asked", asked, &[61, 300]), [false, false]);
    let at_once = |conn: &mut Db| question(conn, "asked", 0);
    assert_eq!(step_late_after("asked-at-once", at_once, &[300]), [false]);
}

#[test]
fn a_step_whose_question_you_answered_counts_from_the_answer() {
    let answered = |conn: &mut Db| question(conn, "answered", 100);
    assert_eq!(
        step_late_after("answered", answered, &[159, 161]),
        [false, true]
    );
}

#[test]
fn a_question_from_before_the_step_leaves_its_limit_alone() {
    for state in ["asked", "answered"] {
        let before = |conn: &mut Db| question(conn, state, -5);
        assert_eq!(
            step_late_after(&format!("before-{state}"), before, &[60, 61]),
            [false, true],
            "{state}"
        );
    }
}

#[test]
fn a_step_is_late_by_its_tables_overdue() {
    let path = std::env::temp_dir().join(format!("prw-late-{}-step", std::process::id()));
    let conn = store::open(&path.join("pr-watch.db")).unwrap();
    let building = StateDef::waits(
        "build",
        "Building",
        Mover::Session {
            kind: prw_core::session::Kind::Build,
            limit: Limit::reread(75, "again"),
            to: "stopped",
        },
    );
    let late = Late::of(&conn, false);
    let at = |minutes: i64| {
        late.state(
            "step",
            "PRJ-1",
            BEGAN,
            building,
            &settings(),
            BEGAN + minutes * MINUTE,
        )
        .unwrap()
    };
    assert!(at(75).is_none());
    assert_eq!(at(76).map(|state| state.id), Some("build"));
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn a_pr_waiting_for_the_plans_reset_is_not_late_until_its_limit_passes_after_the_reset() {
    use crate::planwait::PlanWait;
    use prw_core::cli::reset::Reset;

    for (name, pr, limit) in [
        ("check", Pr::CheckFailing, 60),
        ("conflict", Pr::ConflictsWithMain, 200),
        ("fix", Pr::Fixing, 70),
    ] {
        let reset = BEGAN + 4 * 60 * MINUTE;
        let with_wait = |conn: &mut Db| {
            keep::Keep::on(conn)
                .put_switch(KEY, crate::autofix::SWITCH, true)
                .unwrap();
            PlanWait::keep(conn, KEY, BEGAN + 5 * MINUTE, Reset::Named(reset)).unwrap();
        };
        assert!(
            late_for(&format!("{name}-during"), pr, true, with_wait, 3 * 60).is_none(),
            "{name} during wait"
        );
        assert!(
            late_for(
                &format!("{name}-before-limit"),
                pr,
                true,
                with_wait,
                4 * 60 + limit - 1
            )
            .is_none(),
            "{name} one minute before limit after reset"
        );
        assert!(
            late_for(
                &format!("{name}-after-limit"),
                pr,
                true,
                with_wait,
                4 * 60 + limit + 1
            )
            .is_some(),
            "{name} one minute after limit after reset"
        );
        let older_wait = |conn: &mut Db| {
            keep::Keep::on(conn)
                .put_switch(KEY, crate::autofix::SWITCH, true)
                .unwrap();
            PlanWait::keep(conn, KEY, BEGAN - 5 * MINUTE, Reset::Named(reset)).unwrap();
        };
        assert!(
            late_for(&format!("{name}-older"), pr, true, older_wait, limit + 1).is_some(),
            "{name} note from before state began"
        );
    }
}

#[test]
fn an_unreadable_plan_wait_note_is_an_error() {
    let path = std::env::temp_dir().join(format!("prw-late-{}-bad-plan-wait", std::process::id()));
    let conn = store::open(&path.join("pr-watch.db")).unwrap();
    keep::Keep::on(&conn)
        .note_put(crate::planwait::NOTE, KEY, "not-a-valid-note")
        .unwrap();
    let result = Late::of(&conn, true).state(
        PR,
        KEY,
        BEGAN,
        Pr::CheckFailing.def(),
        &settings(),
        BEGAN + 120 * MINUTE,
    );
    drop(std::fs::remove_dir_all(path));
    assert!(result.is_err());
}

#[test]
fn pr_gate_hold_pauses_late_clock_auto_resumes_and_handles_overrides() {
    use prw_core::table::Who;
    use prw_store::registry::Registry;

    let path = prw_types::fresh_dir("prw-late-gate");
    let state_dir = prw_types::statedir::StateDir::new(&path);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::pr::register(&mut reg);

    for (index, state) in [
        Pr::InReview,
        Pr::Fixing,
        Pr::ConflictsWithMain,
        Pr::CheckFailing,
    ]
    .into_iter()
    .enumerate()
    {
        let key = format!("orders#{}", 200 + index);
        let mut ctx = crate::engine::Ctx::at(&mut conn, &reg, &state_dir, BEGAN);
        crate::request::PullRequest::first_seen(
            &mut ctx,
            &key,
            crate::event::PrEvent::SeenOpen,
            Pr::WaitsForApproval,
        )
        .unwrap();
        let pr = crate::request::PullRequest::load(&ctx, &key).unwrap();
        pr.enter(&mut ctx, state, Who::App, "enter").unwrap();
        let pr = crate::request::PullRequest::load(&ctx, &key).unwrap();
        pr.hold_for_gate(&mut ctx, state, "5 h stop", BEGAN + 3600)
            .unwrap();
        let gated = crate::request::PullRequest::load(&ctx, &key).unwrap();
        assert_eq!(gated.state(), Pr::WaitingForGate);
        let note = gated.gate(&ctx).unwrap().expect("pr-gate kept");
        assert_eq!(note.resume_state(), Some(state));
        assert_eq!(note.limit, "5 h stop");
        assert_eq!(note.until, BEGAN + 3600);

        let late = Late::of(ctx.conn, true)
            .state(
                PR,
                &key,
                BEGAN,
                Pr::WaitingForGate.def(),
                &settings(),
                BEGAN + 48 * 3600,
            )
            .unwrap();
        assert!(late.is_none(), "{state:?}: stuck clock pauses");

        let resumed = gated.resume(&mut ctx).unwrap();
        assert_eq!(resumed, state);
        assert_eq!(
            crate::request::PullRequest::load(&ctx, &key)
                .unwrap()
                .gate(&ctx)
                .unwrap(),
            None
        );

        let pr = crate::request::PullRequest::load(&ctx, &key).unwrap();
        pr.hold_for_gate(&mut ctx, state, "week stop", BEGAN + 7200)
            .unwrap();
        let gated = crate::request::PullRequest::load(&ctx, &key).unwrap();
        let end = if index % 2 == 0 {
            Pr::Merged
        } else {
            Pr::Closed
        };
        gated.enter(&mut ctx, end, Who::Check, "ended").unwrap();
        let ended = crate::request::PullRequest::load(&ctx, &key).unwrap();
        assert_eq!(ended.state(), end);
        assert_eq!(ended.gate(&ctx).unwrap(), None);
    }

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
