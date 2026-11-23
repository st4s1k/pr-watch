use super::*;

fn settings() -> Settings {
    Settings::from(serde_json::json!({}))
}

fn record(id: &str, kind: Kind, key: &str, pr: &str, folder: &str) -> Record {
    Record {
        id: id.into(),
        kind,
        key: key.into(),
        pr: pr.into(),
        folder: folder.into(),
        host: id.into(),
        since: 1_000_000,
        began: 1_000_000,
        state: "working".into(),
        ..Record::default()
    }
}

#[test]
fn a_restarted_session_row_shows_its_latest_start() {
    let mut review = record("review-payouts-138", Kind::Review, "", "payouts#138", "");
    review.began = 1_200_000;
    let row = Page::of_record(&review, true, &settings());
    assert_eq!(row["startedAt"], clock::stamp(1_200_000), "{row}");
}

#[test]
fn a_plan_row_names_its_repo_from_its_folder_and_has_both_links() {
    let folder = "/h/.pr-watch/checkouts/tickets/payouts-ABC-5012";
    let plan = record("plan-ABC-5012-payouts", Kind::Plan, "ABC-5012", "", folder);
    let row = Page::of_record(&plan, true, &settings());
    assert_eq!(
        (
            row["repo"].as_str(),
            row["pr"].as_u64(),
            row["key"].as_str()
        ),
        (Some("payouts"), None, Some("ABC-5012")),
        "{row}"
    );
    assert_eq!(row["job"], "plan session");
    assert_eq!(row["can"]["term"], true, "{row}");
    assert_eq!(row["can"]["export"], true, "{row}");
    let ended = Page::of_record(&plan, false, &settings());
    assert_eq!(ended["can"]["term"], false, "an ended one opens no window");
    assert_eq!(ended["can"]["export"], true, "{ended}");
}

#[test]
fn a_build_row_takes_its_repo_from_the_folder_when_its_id_lacks_it() {
    let folder = "/h/.pr-watch/checkouts/tickets/payouts-ABC-5011";
    let build = record("plan-ABC-5011", Kind::Build, "ABC-5011", "", folder);
    assert_eq!(
        Page::of_record(&build, true, &settings())["repo"],
        "payouts"
    );
    let part = record(
        "build-ABC-5011-orders",
        Kind::Build,
        "ABC-5011@orders",
        "",
        folder,
    );
    assert_eq!(
        Page::of_record(&part, true, &settings())["repo"],
        "orders",
        "a part names its repo"
    );
}

#[test]
fn a_row_with_no_repo_to_find_stays_without_one_and_a_chat_gets_no_links() {
    let plan = record("plan-PRJ-1849", Kind::Plan, "PRJ-1849", "", "");
    let row = Page::of_record(&plan, true, &settings());
    assert_eq!(
        (&row["repo"], row["can"]["term"].as_bool()),
        (&Value::Null, Some(true))
    );
    let chat = record("chat-1", Kind::Chat, "", "", "");
    let row = Page::of_record(&chat, true, &settings());
    assert_eq!(
        (row["can"]["term"].as_bool(), row["can"]["export"].as_bool()),
        (Some(false), Some(false))
    );
}

fn at(stamp: &str) -> i64 {
    clock::parse(stamp).expect("a stamp")
}

/// A row as the sheet words it at 14:46 on 23 November 2026, in a zone on UTC.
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
    let running = worded(Page::of_record(&review, true, &settings()));
    assert_eq!(
        said(&running),
        ("api #212 · review", "running · started 14:41", "blue")
    );
    // open for questions until a time, then until it answers your session: green
    let mut open = Page::of_record(&review, true, &settings());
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
    // ended, with the time and why: grey
    let mut ended = record("review-api-209", Kind::Review, "", "api#209", "");
    ended.began = at("2026-11-23T13:30:00Z");
    ended.event = "end".into();
    ended.event_at = at("2026-11-23T14:02:00Z");
    let mut row = Page::of_record(&ended, false, &settings());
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
        "build-ABC-5011-orders",
        Kind::Build,
        "ABC-5011@orders",
        "",
        "",
    );
    part.began = at("2026-11-23T14:41:00Z");
    let mut row = Page::of_record(&part, true, &settings());
    row["repo"] = json!("orders");
    assert_eq!(said(&worded(row)).0, "orders ABC-5011 · build session");
}

#[test]
fn a_rogue_host_is_red_and_says_why_and_yours_is_grey_with_its_process() {
    let host = json!({"id": "review-api-12", "job": "review", "pr": "api#12", "ticket": null,
        "since": "2026-11-23T14:30:00Z"});
    assert_eq!(
        said(&worded(Page::of_rogue(&host))),
        (
            "api #12 · review",
            "rogue: no session of PR Watch owns it · tmux review-api-12 · running · since 14:30",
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

/// What each press of a worded row says: its button word, its words, whether it asks first.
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
    // a review that runs: Stop, which asks first, and Export
    let running = worded(Page::of_record(&review, true, &settings()));
    assert_eq!(
        presses(&running),
        [("review-stop", "Stop", true), ("export", "Export", false)]
    );
    let stop = &running["presses"][0];
    assert_eq!(stop["ask"]["title"], "Stop the review of api #212?");
    assert_eq!(stop["ask"]["sub"], ButtonWord::REVIEW_STOP_THEIRS);
    // one that is done and open: End session, which does not ask
    let mut done = Page::of_record(&review, true, &settings());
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
    // an ended one can only be exported
    let ended = worded(Page::of_record(&review, false, &settings()));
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
        presses(&worded(Page::of_record(&chat, true, &settings()))),
        []
    );
}
