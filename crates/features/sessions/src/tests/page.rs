use super::*;

fn settings() -> Settings {
    Settings::from(serde_json::json!({}))
}

fn record(id: &str, kind: Kind, key: &str, pr: &str, folder: &str) -> Record {
    let sid: prw_types::SessionId = id.parse().unwrap();
    Record {
        kind,
        key: crate::sessionkey::SessionKey::parse(key),
        pr: pr.into(),
        folder: folder.into(),
        host: Some(sid.clone()),
        since: 1_000_000,
        began: 1_000_000,
        state: "working".into(),
        ..Record::new(sid)
    }
}

#[test]
fn a_restarted_session_row_shows_its_latest_start() {
    let mut review = record("review-refunds-138", Kind::Review, "", "refunds#138", "");
    review.began = 1_200_000;
    let row = Page::of_record(&review, true, true, &settings());
    assert_eq!(row["startedAt"], clock::stamp(1_200_000), "{row}");
}

#[test]
fn a_plan_row_names_its_repo_from_its_folder_and_has_both_links() {
    let folder = "/h/.pr-watch/checkouts/tickets/refunds-ABC-8209";
    let plan = record("plan-ABC-8209-refunds", Kind::Plan, "ABC-8209", "", folder);
    let row = Page::of_record(&plan, true, true, &settings());
    assert_eq!(
        (
            row["repo"].as_str(),
            row["pr"].as_u64(),
            row["key"].as_str()
        ),
        (Some("refunds"), None, Some("ABC-8209")),
        "{row}"
    );
    assert_eq!(row["job"], "plan session");
    assert_eq!(row["can"]["term"], true, "{row}");
    assert_eq!(row["can"]["export"], true, "{row}");
    let ended = Page::of_record(&plan, false, false, &settings());
    assert_eq!(ended["can"]["term"], false, "an ended one opens no window");
    assert_eq!(ended["can"]["export"], true, "{ended}");
}

#[test]
fn a_build_row_takes_its_repo_from_the_folder_when_its_id_lacks_it() {
    let folder = "/h/.pr-watch/checkouts/tickets/refunds-ABC-8208";
    let build = record("plan-ABC-8208", Kind::Build, "ABC-8208", "", folder);
    assert_eq!(
        Page::of_record(&build, true, true, &settings())["repo"],
        "refunds"
    );
    let part = record(
        "build-ABC-8208-orders",
        Kind::Build,
        "ABC-8208@orders",
        "",
        folder,
    );
    assert_eq!(
        Page::of_record(&part, true, true, &settings())["repo"],
        "orders",
        "a part names its repo"
    );
}

#[test]
fn a_row_with_no_repo_to_find_stays_without_one_and_a_chat_gets_no_links() {
    let plan = record("plan-PRJ-1849", Kind::Plan, "PRJ-1849", "", "");
    let row = Page::of_record(&plan, true, true, &settings());
    assert_eq!(
        (&row["repo"], row["can"]["term"].as_bool()),
        (&Value::Null, Some(true))
    );
    let chat = record("chat-1", Kind::Chat, "", "", "");
    let row = Page::of_record(&chat, true, false, &settings());
    assert_eq!(
        (row["can"]["term"].as_bool(), row["can"]["export"].as_bool()),
        (Some(false), Some(false))
    );
}

fn at(stamp: &str) -> i64 {
    clock::parse(stamp).expect("a stamp")
}

fn worded(mut row: Value) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    Page::word(&mut row, at("2026-11-23T14:46:00Z"));
    row
}

fn said(row: &Value) -> (&str, &str, &str) {
    let text = |name: &str| row[name].as_str().unwrap_or("missing");
    (text("name"), text("facts"), text("tone"))
}

#[test]
fn a_row_is_worded_with_its_name_facts_and_tone() {
    let mut review = record("review-api-212", Kind::Review, "", "api#212", "");
    review.began = at("2026-11-23T14:41:00Z");
    let running = worded(Page::of_record(&review, true, true, &settings()));
    assert_eq!(
        said(&running),
        ("api #212 · review", "running · started 14:41", "blue")
    );
    let mut open = Page::of_record(&review, true, false, &settings());
    open["state"] = json!("open");
    open["until"] = json!("2026-11-23T18:27:00Z");
    assert_eq!(
        said(&worded(open.clone())),
        (
            "api #212 · review",
            "idle, open for questions until 18:27 · started 14:41",
            "green"
        )
    );
    open["owes"] = json!(true);
    assert_eq!(
        said(&worded(open)).1,
        "idle, open until it answers your session · started 14:41"
    );
    let mut ended = record("review-api-209", Kind::Review, "", "api#209", "");
    ended.began = at("2026-11-23T13:30:00Z");
    ended.event = "end".into();
    ended.event_at = at("2026-11-23T14:02:00Z");
    let mut row = Page::of_record(&ended, false, false, &settings());
    row["why"] = json!("finished: 2 findings");
    assert_eq!(
        said(&worded(row)),
        (
            "api #209 · review",
            "ended 14:02: finished: 2 findings · started 13:30",
            "grey"
        )
    );
}

#[test]
fn a_plan_with_no_pr_is_named_by_its_ticket_and_a_part_loses_its_repo_suffix() {
    let mut part = record(
        "build-ABC-8208-orders",
        Kind::Build,
        "ABC-8208@orders",
        "",
        "",
    );
    part.began = at("2026-11-23T14:41:00Z");
    let mut row = Page::of_record(&part, true, true, &settings());
    row["repo"] = json!("orders");
    assert_eq!(said(&worded(row)).0, "orders ABC-8208 · build session");
}

#[test]
fn a_rogue_host_is_red_and_says_why_and_yours_is_grey_with_its_process() {
    let host = json!({"id": "review-api-12", "job": "review", "pr": "api#12", "ticket": null,
        "since": "2026-11-23T14:30:00Z"});
    assert_eq!(
        said(&worded(Page::of_rogue(&host))),
        (
            "api #12 · review",
            "rogue: no session of PR Watch owns it · session review-api-12 · running · since 14:30",
            "red"
        )
    );
    let mine = Listed {
        pid: 4321,
        session: "s-1".into(),
        name: "my chat".into(),
        folder: "/work/api".into(),
        busy: false,
        waiting: false,
        socket: String::new(),
        started: at("2026-11-23T14:20:00Z"),
        updated: 0,
    };
    assert_eq!(
        said(&worded(Page::of_yours(&mine))),
        ("my chat · /work/api · process 4321", "since 14:20", "grey")
    );
}

fn presses(row: &Value) -> Vec<(&str, &str, bool)> {
    row["presses"]
        .as_array()
        .expect("worded rows carry presses")
        .iter()
        .map(|press| {
            (
                press["do"].as_str().unwrap_or("missing"),
                press["words"].as_str().unwrap_or("missing"),
                press["ask"].is_object(),
            )
        })
        .collect()
}

#[test]
fn a_row_carries_the_presses_its_can_gives() {
    let review = record("review-api-212", Kind::Review, "", "api#212", "");
    let running = worded(Page::of_record(&review, true, true, &settings()));
    assert_eq!(
        presses(&running),
        [("export", "Export", false), ("review-stop", "Stop", true)]
    );
    let stop = &running["presses"][1];
    assert_eq!(stop["ask"]["title"], "Stop the review of api #212?");
    assert_eq!(stop["ask"]["sub"], ButtonWord::REVIEW_STOP_THEIRS);
    let mut done = Page::of_record(&review, true, false, &settings());
    done["state"] = json!("open");
    done["can"]["end"] = json!("review-close");
    let done = worded(done);
    assert_eq!(
        presses(&done),
        [
            ("review-close", "End session", false),
            ("export", "Export", false)
        ]
    );
    assert!(done["presses"][0]["tip"]
        .as_str()
        .is_some_and(|tip| tip.ends_with("Nothing changes on GitHub.")));
    let ended = worded(Page::of_record(&review, false, false, &settings()));
    assert_eq!(presses(&ended), [("export", "Export", false)]);
}

#[test]
fn a_rogue_host_asks_before_it_ends_and_a_session_of_yours_has_no_press() {
    let host = json!({"id": "review-api-12", "job": "review", "pr": "api#12", "ticket": null,
        "since": "2026-11-23T14:30:00Z"});
    let rogue = worded(Page::of_rogue(&host));
    assert_eq!(presses(&rogue), [("end-rogue", "End it", true)]);
    assert_eq!(rogue["presses"][0]["ask"]["title"], "End api #12 · review?");
    let mine = Listed {
        pid: 4321,
        session: "s-1".into(),
        name: "my chat".into(),
        folder: "/work/api".into(),
        busy: false,
        waiting: false,
        socket: String::new(),
        started: at("2026-11-23T14:20:00Z"),
        updated: 0,
    };
    assert_eq!(presses(&worded(Page::of_yours(&mine))), []);
    let chat = record("chat-1", Kind::Chat, "", "", "");
    assert_eq!(
        presses(&worded(Page::of_record(&chat, true, false, &settings()))),
        []
    );
}

#[test]
fn open_fix_conflict_and_check_rows_put_stop_last_with_their_dialog_words() {
    let fix = record("fix-orders-14", Kind::Fix, "", "orders#14", "");
    let fix_row = worded(Page::of_record(&fix, true, true, &settings()));
    assert_eq!(
        presses(&fix_row),
        [("export", "Export", false), ("pr-stop", "Stop", true)]
    );
    assert_eq!(
        fix_row["presses"][1]["ask"]["title"],
        "Stop the fix session of orders #14?"
    );
    assert_eq!(fix_row["presses"][1]["ask"]["sub"], FIX_STOP_SUB);

    let conflict = record("conflict-orders-14", Kind::Conflict, "", "orders#14", "");
    let conflict_row = worded(Page::of_record(&conflict, true, true, &settings()));
    assert_eq!(
        conflict_row["presses"][1]["ask"]["title"],
        "Stop the conflict session of orders #14?"
    );
    assert_eq!(conflict_row["presses"][1]["ask"]["sub"], CONFLICT_STOP_SUB);

    let check = record("check-orders-14", Kind::Check, "", "orders#14", "");
    let check_row = worded(Page::of_record(&check, true, true, &settings()));
    assert_eq!(
        check_row["presses"][1]["ask"]["title"],
        "Stop the check session of orders #14?"
    );
    assert_eq!(check_row["presses"][1]["ask"]["sub"], FIX_STOP_SUB);
}

#[test]
fn a_done_fix_row_shows_end_session_before_export_without_asking() {
    let fix = record("fix-billing-9", Kind::Fix, "", "billing#9", "");
    let row = worded(Page::of_record(&fix, true, false, &settings()));
    assert_eq!(
        presses(&row),
        [
            ("session-end", "End session", false),
            ("export", "Export", false)
        ]
    );
    assert_eq!(row["presses"][0]["tip"], JOB_DONE_END_TIP);
}

#[test]
fn a_watch_row_shows_only_end_session_with_no_terminal_or_export() {
    let watch = record("watch-payments-31", Kind::Watch, "", "payments#31", "");
    let row = worded(Page::of_record(&watch, true, false, &settings()));
    assert_eq!(row["can"]["term"], false);
    assert_eq!(row["can"]["export"], false);
    assert_eq!(presses(&row), [("session-end", "End session", false)]);
    assert_eq!(row["presses"][0]["tip"], WATCH_END_TIP);
}

#[test]
fn a_plan_or_build_row_shows_stop_wired_to_ticket_stop_and_shared_words() {
    let plan = record("plan-ORD-12", Kind::Plan, "ORD-12", "", "");
    let row = worded(Page::of_record(&plan, true, true, &settings()));
    assert_eq!(
        presses(&row),
        [("export", "Export", false), ("ticket-stop", "Stop", true)]
    );
    assert_eq!(
        row["presses"][1]["ask"]["title"],
        "Stop the session on ORD-12?"
    );
    assert_eq!(row["presses"][1]["ask"]["sub"], ButtonWord::TICKET_STOP_ONE);
}

#[test]
fn job_open_matches_each_pr_session_to_its_own_state_and_ticket_sessions_to_stoppable_steps() {
    let path = std::env::temp_dir().join(format!("prw-page-job-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let conn = prw_store::store::open(&path.join("pr-watch.db")).unwrap();
    for (pr, state) in [
        ("orders#1", "fixing"),
        ("orders#2", "conflicts_with_main"),
        ("orders#3", "check_failing"),
        ("orders#4", "reworking"),
        ("orders#5", "stopped"),
    ] {
        conn.write(|tx| tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES ('pr', ?1, ?2, 1, 100, 'app', 'test')",
            [pr, state],
        ))
        .unwrap();
    }
    let pr_pairs = [
        (Kind::Fix, "orders#1", true),
        (Kind::Conflict, "orders#2", true),
        (Kind::Check, "orders#3", true),
        (Kind::Fix, "orders#2", false),
        (Kind::Fix, "orders#3", false),
        (Kind::Fix, "orders#4", false),
        (Kind::Fix, "orders#5", false),
        (Kind::Conflict, "orders#1", false),
        (Kind::Check, "orders#1", false),
    ];
    for (kind, pr, want) in pr_pairs {
        let rec = record("id", kind, "", pr, "");
        assert_eq!(
            Page::job_open(&conn, &rec).map_err(String::from),
            Ok(want),
            "{kind:?} on {pr}"
        );
    }
    for (ticket, step) in [
        ("PRJ-1", "read"),
        ("PRJ-2", "plan"),
        ("PRJ-3", "build"),
        ("PRJ-4", "test"),
        ("PRJ-5", "waits"),
        ("PRJ-6", "plan_ready"),
        ("PRJ-7", "pr"),
        ("PRJ-8", "finishing"),
        ("PRJ-9", "stopped"),
        ("PRJ-10", "done"),
    ] {
        conn.write(|tx| tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES ('step', ?1, ?2, 1, 100, 'app', 'test')",
            [ticket, step],
        ))
        .unwrap();
    }
    for (kind, key, want) in [
        (Kind::Plan, "PRJ-1", true),
        (Kind::Plan, "PRJ-2", true),
        (Kind::Build, "PRJ-3@orders", true),
        (Kind::Build, "PRJ-4", true),
        (Kind::Plan, "PRJ-5", false),
        (Kind::Plan, "PRJ-6", false),
        (Kind::Build, "PRJ-7", false),
        (Kind::Build, "PRJ-8", false),
        (Kind::Build, "PRJ-9", false),
        (Kind::Build, "PRJ-10", false),
    ] {
        let rec = record("id", kind, key, "", "");
        assert_eq!(
            Page::job_open(&conn, &rec).map_err(String::from),
            Ok(want),
            "{kind:?} on {key}"
        );
    }
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_build_row_with_a_pr_still_routes_to_ticket_stop_and_checks_step() {
    let build = record(
        "build-PRJ-3-orders",
        Kind::Build,
        "PRJ-3@orders",
        "orders#4",
        "",
    );
    let row = Page::of_record(&build, true, true, &settings());
    assert_eq!(row["can"]["end"], "ticket-stop", "{row}");
    let worded = worded(row);
    assert_eq!(
        presses(&worded),
        [("export", "Export", false), ("ticket-stop", "Stop", true)]
    );
    assert_eq!(
        worded["presses"][1]["ask"]["title"],
        "Stop the session on PRJ-3?"
    );
    assert_eq!(
        worded["presses"][1]["ask"]["sub"],
        ButtonWord::TICKET_STOP_ONE
    );

    let path = std::env::temp_dir().join(format!("prw-page-build-pr-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let conn = prw_store::store::open(&path.join("pr-watch.db")).unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES ('pr', 'orders#4', 'reworking', 1, 100, 'app', 'test')",
        [],
    ))
    .unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES ('step', 'PRJ-3', 'build', 1, 100, 'app', 'test')",
        [],
    ))
    .unwrap();
    assert_eq!(
        Page::job_open(&conn, &build).map_err(String::from),
        Ok(true)
    );
    conn.write(|tx| {
        tx.exec(
            "UPDATE states SET state = 'stopped' WHERE tbl = 'step' AND key = 'PRJ-3'",
            [],
        )
    })
    .unwrap();
    assert_eq!(
        Page::job_open(&conn, &build).map_err(String::from),
        Ok(false)
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn broken_states(name: &str) -> (std::path::PathBuf, Db) {
    let path = std::env::temp_dir().join(format!("prw-page-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let conn = prw_store::store::open(&path.join("pr-watch.db")).unwrap();
    conn.write(|tx| tx.exec(
        "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES ('pr', 'orders#1', 'fixing', 1, 100, 'app', 'test')",
        [],
    ))
    .unwrap();
    (path, conn)
}

#[test]
fn job_open_is_an_error_when_the_kept_state_cannot_be_read() {
    let (path, conn) = broken_states("job-open-broken");
    prw_store::testhelp::TestDb::rename_table(&path.join("pr-watch.db"), "states", "states_gone")
        .unwrap();
    for (kind, key, pr) in [
        (Kind::Fix, "", "orders#1"),
        (Kind::Conflict, "", "orders#1"),
        (Kind::Check, "", "orders#1"),
        (Kind::Build, "PRJ-3@orders", ""),
        (Kind::Plan, "PRJ-3", ""),
        (Kind::Review, "", "orders#1"),
    ] {
        let rec = record("id", kind, key, pr, "");
        assert!(
            Page::job_open(&conn, &rec).is_err(),
            "{kind:?}: a failed read is no answer"
        );
    }
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_live_fix_row_whose_state_cannot_be_read_offers_stop_and_never_end() {
    let (path, mut conn) = broken_states("row-broken");
    for (id, pr) in [("fix-orders-1", "orders#1"), ("fix-orders-2", "orders#2")] {
        Record::claim(&mut conn, &record(id, Kind::Fix, "", pr, ""), false).unwrap();
    }
    prw_store::testhelp::TestDb::rename_table(&path.join("pr-watch.db"), "states", "states_gone")
        .unwrap();
    let sessions = crate::view::tests::hosts(&["fix-orders-1", "fix-orders-2"]);
    let state_dir = StateDir::new(&path);

    let (sheet, lines) =
        prw_core::log::captured(|| Page::sheet(&state_dir, &sessions, &conn, 1).unwrap());

    for id in ["fix-orders-1", "fix-orders-2"] {
        let row = sheet["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
            .expect("each fix session has its row");
        assert_eq!(
            presses(row),
            [("export", "Export", false), ("pr-stop", "Stop", true)],
            "{row}"
        );
    }
    let told: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("not read"))
        .collect();
    assert_eq!(told.len(), 1, "one line per read of the page: {lines:?}");
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

struct Waiting {
    state_dir: StateDir,
    conn: Db,
    _held: prw_core::macwait::Held,
}

fn waiting_fix(name: &str) -> Waiting {
    use prw_core::macwait::{Macwait, Wait};

    let state_dir = StateDir::new(prw_types::fresh_dir(name));
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut fix = record("fix-1", Kind::Fix, "", "orders#12", "/work/orders-12");
    fix.tool = "Running the orders tests".into();
    Record::claim(&mut conn, &fix, false).unwrap();
    let wait = Wait::Build {
        of: Some("API-7-orders".into()),
        waiter: Some("fix-1".into()),
    };
    let held = Macwait::new(&state_dir).begin("/work/orders-12", wait);
    Record::set_state(&mut conn, &fix.id, Session::Idle).unwrap();
    Waiting {
        state_dir,
        conn,
        _held: held,
    }
}

const WAITS: &str = "Waits for the build of API-7-orders, 0 min";

#[test]
fn the_row_of_a_session_that_waits_for_a_build_runs_and_says_so() {
    let w = waiting_fix("row-waits");
    let sessions = crate::view::tests::hosts(&["fix-1"]);
    let sheet = Page::sheet(&w.state_dir, &sessions, &w.conn, 1).unwrap();
    let row = &sheet["rows"][0];
    assert_eq!(row["id"], "fix-1");
    assert_eq!(row["state"], "running");
    assert_eq!(row["detail"], WAITS);
}

#[test]
fn the_card_line_of_a_session_that_waits_for_a_build_is_busy_and_says_only_that() {
    let w = waiting_fix("card-waits");
    let mut state = json!({"myPrs": [{"repo": "orders", "number": 12}]});
    let marks = WaitMarks::live(&w.state_dir);
    Page::on_cards(&w.conn, &marks, &mut state).unwrap();
    let line = &state["myPrs"][0]["live"][0];
    assert_eq!(line["busy"], true);
    assert_eq!(line["doing"], WAITS);
    assert_eq!(line["now"], "");
}
