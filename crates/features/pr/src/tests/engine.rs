use super::*;
use crate::fact::Fact;
use crate::outcome::Outcome;
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;

fn repo(long: &str, name: &str) -> Repo {
    Repo {
        repo: long.parse().unwrap(),
        name: name.parse().unwrap(),
        host: String::new(),
        me: None,
        folder: String::new(),
    }
}

#[test]
fn a_long_name_folds_with_and_without_its_owner() {
    assert_eq!(
        Ctx::old_prefixes(&repo("acme/team-orders", "orders")),
        ["acme/team-orders#", "team-orders#"]
    );
}

#[test]
fn the_short_name_is_never_an_old_row() {
    assert_eq!(
        Ctx::old_prefixes(&repo("acme/orders", "orders")),
        ["acme/orders#"]
    );
}

#[test]
fn merge_facts_sets_rebase_lifts_from_switches_hours_and_last_move() {
    let now = 1_000_000;
    let mins = clock::local_minutes(now);
    let at = |offset: u32| {
        let total = (mins + offset) % 1440;
        format!("{:02}:{:02}", total / 60, total % 60)
    };
    let hours = |inside: bool| {
        if inside {
            json!({"on": true, "from": at(0), "to": at(60)})
        } else {
            json!({"on": true, "from": at(120), "to": at(180)})
        }
    };
    let key = "acme-orders#2";
    let read_lifts = |tag: &str,
                      auto_rebase: bool,
                      card_switch: Option<bool>,
                      inside_hours: bool,
                      events: &[(&str, &str)]| {
        let path = fresh_dir(&format!("prw-engine-{tag}"));
        let state_dir = StateDir::new(path.clone());
        std::fs::write(
            state_dir.config(),
            json!({
                "me": "me",
                "auto_rebase": {"on": auto_rebase},
                "working_hours": hours(inside_hours),
            })
            .to_string(),
        )
        .unwrap();
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        for (event, by) in events {
            door::Call {
                tbl: PR,
                key,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, now)
            .unwrap();
        }
        if let Some(on) = card_switch {
            keep::Keep::on(&conn)
                .put_switch(key, "auto_rebase", on)
                .unwrap();
        }
        let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
        ctx.auto_branch.rebase = auto_rebase;
        let lifts = ctx.picture(key).unwrap().merge_flags.rebase_lifts;
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        lifts
    };

    assert!(read_lifts(
        "all-met",
        true,
        None,
        true,
        &[
            ("seen_reviewed", "check"),
            ("findings", "app"),
            ("your_call", "session:fix-1"),
        ],
    ));
    assert!(read_lifts("no-move", true, Some(true), true, &[]));
    assert!(!read_lifts("global-off", false, None, true, &[]));
    assert!(!read_lifts("card-off", true, Some(false), true, &[]));
    assert!(!read_lifts("outside-hours", true, None, false, &[]));
    assert!(!read_lifts(
        "from-behind",
        true,
        None,
        true,
        &[
            ("seen_reviewed", "check"),
            ("main_moved", "app"),
            ("your_call", "app"),
        ],
    ));
    assert!(!read_lifts(
        "from-conflicts",
        true,
        None,
        true,
        &[
            ("seen_reviewed", "check"),
            ("conflicts", "app"),
            ("your_call", "session:conflict-1"),
        ],
    ));
}

fn picture_of_mine(tag: &str, cfg: &serde_json::Value, own: Option<bool>) -> Picture {
    let now = 1_000_000;
    let key = "infra#12";
    let path = fresh_dir(&format!("prw-engine-review-{tag}"));
    let state_dir = StateDir::new(path.clone());
    std::fs::write(state_dir.config(), cfg.to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let stored = Picture {
        key: key.into(),
        ticket: Some("T-1".parse().unwrap()),
        head: "aaaa001".parse().ok(),
        base: "main".into(),
        main: "main".into(),
        mine: true,
        main_diff: crate::picture::MainDiff {
            behind_main: true,
            ..Default::default()
        },
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, key, now, &serde_json::to_string(&stored).unwrap())
        .unwrap();
    if let Some(on) = own {
        keep::Keep::on(&conn)
            .put_switch(key, keep::AUTO_REVIEW, on)
            .unwrap();
    }
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    ctx.auto_branch.rebase = true;
    let pic = ctx.picture(key).unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    pic
}

#[test]
fn picture_sets_pass_coming_for_own_pr_even_when_repo_auto_review_is_off() {
    let repo_off = picture_of_mine(
        "off",
        &json!({
            "me": "me",
            "repos": [{"repo": "acme/infra", "name": "infra", "auto_review": false}],
        }),
        None,
    );
    assert!(repo_off.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &repo_off),
        Some(Pr::InReview)
    );

    let repo_level_none = picture_of_mine(
        "repo-level-none",
        &json!({
            "me": "me",
            "repos": [{"repo": "acme/infra", "name": "infra", "review_level": "none"}],
        }),
        None,
    );
    assert!(repo_level_none.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &repo_level_none),
        Some(Pr::InReview)
    );

    let rule_level_none = picture_of_mine(
        "level-none",
        &json!({
            "me": "me",
            "repos": [{"repo": "acme/infra", "name": "infra", "auto_review": true}],
            "rules": [{"repo": "infra", "review_level": "none"}],
        }),
        None,
    );
    assert!(rule_level_none.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &rule_level_none),
        Some(Pr::InReview)
    );

    let on = picture_of_mine(
        "on",
        &json!({
            "me": "me",
            "repos": [{"repo": "acme/infra", "name": "infra", "auto_review": true}],
        }),
        None,
    );
    assert!(on.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &on),
        Some(Pr::InReview)
    );

    let now = 1_000_000;
    let key = "infra#12";
    let path = fresh_dir("prw-engine-review-too-big");
    let state_dir = StateDir::new(path.clone());
    std::fs::write(
        state_dir.config(),
        json!({
            "me": "me",
            "auto_review": {"max_lines": 100},
            "repos": [{"repo": "acme/infra", "name": "infra", "auto_review": false}],
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let stored = Picture {
        key: key.into(),
        head: "aaaa001".parse().ok(),
        mine: true,
        size: 101,
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, key, now, &serde_json::to_string(&stored).unwrap())
        .unwrap();
    let ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    let too_big = ctx.picture(key).unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert!(!too_big.pass.coming);
}

#[test]
fn picture_sets_pass_coming_from_the_prs_own_auto_review() {
    let repo = |on: bool| {
        json!({
            "me": "me",
            "repos": [{"repo": "acme/infra", "name": "infra", "auto_review": on}],
        })
    };

    let set_off = picture_of_mine("own-off", &repo(true), Some(false));
    assert!(!set_off.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &set_off),
        Some(Pr::WaitsForApproval)
    );

    let set_on = picture_of_mine("own-on", &repo(false), Some(true));
    assert!(set_on.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &set_on),
        Some(Pr::InReview)
    );
}

#[test]
fn a_pr_of_mine_waits_for_a_private_review_only_while_private_review_is_on() {
    let config = |review: serde_json::Value| {
        json!({
            "me": "me",
            "repos": [{"repo": "acme/infra", "name": "infra", "auto_review": true}],
            "auto_review": review,
        })
    };
    let private_off = json!({"on": true, "mine": {"on": false}});

    let off = picture_of_mine("private-off", &config(private_off.clone()), None);
    assert!(!off.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &off),
        Some(Pr::WaitsForApproval)
    );

    let own_on = picture_of_mine("private-off-own-on", &config(private_off), Some(true));
    assert!(own_on.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &own_on),
        Some(Pr::InReview)
    );

    let not_named = picture_of_mine("private-not-named", &config(json!({"on": true})), None);
    assert!(not_named.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &not_named),
        Some(Pr::InReview)
    );
}

#[test]
fn a_pr_of_mine_in_review_leaves_it_at_the_next_check_once_private_review_is_off() {
    let in_review = |tag: &str, private_review: bool| Picture {
        main_diff: crate::picture::MainDiff::default(),
        ..picture_of_mine(
            tag,
            &json!({
                "me": "me",
                "repos": [{"repo": "acme/infra", "name": "infra"}],
                "auto_review": {"mine": {"on": private_review}},
            }),
            None,
        )
    };
    assert_eq!(Pr::InReview.moved_by(&in_review("stands-on", true)), None);
    assert_eq!(
        Pr::InReview.moved_by(&in_review("stands-off", false)),
        Some(Pr::WaitsForApproval)
    );
}

#[test]
fn your_call_over_fix_work_with_no_note_leaves_once_nothing_is_open() {
    let now = 1_000_000;
    let key = "acme-orders#197";
    let left_after_two_checks = |tag: &str, why: &str| {
        let path = fresh_dir(&format!("prw-engine-call-{tag}"));
        let state_dir = StateDir::new(path.clone());
        std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        let moves = [
            ("seen_reviewed", "check", "seen"),
            ("findings", "app", "found"),
            ("your_call", "app", why),
        ];
        for (event, by, why) in moves {
            door::Call {
                tbl: PR,
                key,
                event,
                by,
                version: None,
                why: Some(why),
                job_kind: None,
            }
            .send(&mut conn, &reg, now)
            .unwrap();
        }
        let stored = crate::picture::tests::approved(Picture {
            key: key.into(),
            head: "aaaa001".parse().ok(),
            base: "main".into(),
            main: "main".into(),
            mine: true,
            ..Picture::default()
        });
        keep::Keep::on(&conn)
            .put_picture(PR, key, now, &serde_json::to_string(&stored).unwrap())
            .unwrap();
        PrivateHead::set(&conn, key, "aaaa001").unwrap();
        let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        ctx.auto_branch.merge = true;
        let picture = ctx.picture(key).unwrap();
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        let checked_before = Picture {
            last_fact: Some(crate::fact::Fact::first(&picture)),
            ..picture
        };
        Pr::YourCall.moved_by(&checked_before)
    };

    for (tag, why) in [
        (
            "reread",
            "read again at its limit: no fix session lives (none started), GitHub still says Fixing",
        ),
        (
            "ended",
            "2 fix sessions ended with work waiting; the read found: the world agrees",
        ),
        (
            "waiting",
            "the open work waits for your call; the read found: the world agrees",
        ),
        ("session", "fix-1 done: your_call"),
        (
            "stopped",
            "The fix session did not start 3 times: boom; the read found: the world agrees",
        ),
    ] {
        assert_eq!(left_after_two_checks(tag, why), Some(Pr::Merging), "{why}");
    }
    for (tag, why) in [
        (
            "unsaved",
            "read again at its limit: no fix session lives (none started), 2 unsaved files",
        ),
        (
            "left",
            "The fix session did not start 3 times: Unsaved changes left from an earlier session",
        ),
        ("build", "build-1 done: your_call"),
        (
            "review",
            "read again at its limit: no review session lives (none started)",
        ),
    ] {
        assert_eq!(left_after_two_checks(tag, why), None, "{why}");
    }
}

#[test]
fn a_test_context_keeps_its_now_and_every_flag_off_whatever_the_config_says() {
    let path = fresh_dir("prw-engine-at");
    let state_dir = StateDir::new(path.clone());
    std::fs::write(
        state_dir.config(),
        json!({
            "me": "me",
            "auto_fix": {"on": true},
            "auto_push": {"on": true},
            "auto_merge": {"on": true},
            "auto_rebase": {"on": true},
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let reg = Registry::default();

    let ctx = Ctx::at(&mut conn, &reg, &state_dir, 1_234_567);

    assert_eq!(ctx.now, 1_234_567);
    assert_eq!(
        ctx.auto_work,
        AutoWork {
            fix: false,
            push: false
        }
    );
    assert_eq!(
        ctx.auto_branch,
        AutoBranch {
            merge: false,
            rebase: false
        }
    );
    assert!(ctx.settings.auto_merge());
    drop(ctx);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn catching_up_moves_a_stale_now_by_the_time_spent() {
    let path = fresh_dir("prw-engine-refresh");
    let state_dir = StateDir::new(path.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let reg = Registry::default();
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 1_000_000);
    let began = clock::begin()
        .checked_sub(std::time::Duration::from_millis(1000))
        .unwrap();
    ctx.catch_up(began);
    assert_eq!(ctx.now, 1_000_001);
    let half_plus = clock::begin()
        .checked_sub(std::time::Duration::from_millis(600))
        .unwrap();
    ctx.catch_up(half_plus);
    assert_eq!(ctx.now, 1_000_002);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn private_head_owner_reads_writes_and_clears() {
    let path = fresh_dir("prw-engine-priv");
    let state_dir = StateDir::new(path.clone());
    std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let key = "acme-orders#42";

    assert_eq!(PrivateHead::get(&conn, key).unwrap(), None);
    PrivateHead::set(&conn, key, "aaaa111").unwrap();
    assert_eq!(
        PrivateHead::get(&conn, key).unwrap().as_deref(),
        Some("aaaa111")
    );

    let ctx = Ctx::at(&mut conn, &reg, &state_dir, 1_000_000);
    let pic = ctx.picture(key).unwrap();
    assert_eq!(
        pic.private_head.as_ref().map(prw_types::CommitSha::as_str),
        Some("aaaa111")
    );

    PrivateHead::clear(ctx.conn, key).unwrap();
    assert_eq!(PrivateHead::get(ctx.conn, key).unwrap(), None);
    let pic = ctx.picture(key).unwrap();
    assert_eq!(pic.private_head, None);

    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn a_reviewed_head_keeps_the_head_of_the_pr_below_it_that_its_review_read() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let keep_picture = |number: u32, branch: &str, base: &str, head: &str| {
        let picture = Picture {
            key: format!("orders#{number}"),
            mine: true,
            branch: branch.into(),
            base: base.into(),
            main: "main".into(),
            head: head.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(
                PR,
                &picture.key,
                0,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
    };
    let (below, above) = ("orders#167", "orders#168");
    let on = |key: &str| PrivateHead::on(&conn, key).unwrap();
    keep_picture(167, "ORD-5", "main", "aaaa001");
    keep_picture(168, "ORD-6", "ORD-5", "bbbb001");

    PrivateHead::set(&conn, above, "bbbb001").unwrap();
    assert_eq!(on(above).as_deref(), Some("aaaa001"));

    keep_picture(167, "ORD-5", "main", "aaaa002");
    PrivateHead::set(&conn, above, "bbbb001").unwrap();
    assert_eq!(on(above).as_deref(), Some("aaaa001"));

    PrivateHead::set(&conn, above, "bbbb002").unwrap();
    assert_eq!(on(above).as_deref(), Some("aaaa002"));

    PrivateHead::clear(&conn, above).unwrap();
    assert_eq!(PrivateHead::get(&conn, above).unwrap(), None);
    assert_eq!(on(above), None);

    PrivateHead::set(&conn, below, "aaaa002").unwrap();
    assert_eq!(on(below), None);

    PrivateHead::set(&conn, above, "bbbb002").unwrap();
    keep_picture(168, "ORD-6", "main", "bbbb003");
    PrivateHead::set(&conn, above, "bbbb003").unwrap();
    assert_eq!(on(above), None);
}

fn fact_of_mine(tag: &str, stored: &[Picture], notes: &[(&str, &str, &str)]) -> Fact {
    let now = 1_000_000;
    let path = fresh_dir(&format!("prw-engine-hunt-{tag}"));
    let state_dir = StateDir::new(path.clone());
    std::fs::write(state_dir.config(), json!({"me": "me"}).to_string()).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    for picture in stored {
        door::Call {
            tbl: PR,
            key: &picture.key,
            event: "seen_reviewed",
            by: "check",
            version: None,
            why: Some("seen"),
            job_kind: None,
        }
        .send(&mut conn, &reg, now)
        .unwrap();
        keep::Keep::on(&conn)
            .put_picture(
                PR,
                &picture.key,
                now,
                &serde_json::to_string(picture).unwrap(),
            )
            .unwrap();
        PrivateHead::set(&conn, &picture.key, picture.head_str()).unwrap();
    }
    for (kind, key, text) in notes {
        keep::Keep::on(&conn).note_put(kind, key, text).unwrap();
    }
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    ctx.auto_branch.merge = true;
    ctx.auto_branch.rebase = true;
    let fact = Fact::first(&ctx.picture(&stored[0].key).unwrap());
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    fact
}

fn approved_by_ann(number: u32, head: &str, approved_at: &str) -> Picture {
    Picture {
        key: format!("orders#{number}"),
        mine: true,
        head: head.parse().ok(),
        branch: format!("ORD-{number}-the-thing"),
        base: "main".into(),
        main: "main".into(),
        approvals: 1,
        reviews: vec![crate::picture::Review {
            by: "ann".into(),
            state: "APPROVED".into(),
            head: approved_at.parse().ok(),
            by_a_person: true,
            ..Default::default()
        }],
        merge_facts: crate::picture::MergeFacts {
            review_decision: "APPROVED".into(),
            ..Default::default()
        },
        checks: crate::picture::Checks {
            total: 3,
            ..Default::default()
        },
        ..Picture::default()
    }
}

#[test]
fn an_approval_of_an_older_head_does_not_merge_the_new_code() {
    let at_head = approved_by_ann(167, "bbbb002", "bbbb002");
    assert_eq!(fact_of_mine("at-head", &[at_head], &[]), Fact::ReadyToMerge);
    let only_rebased = approved_by_ann(167, "bbbb002", "aaaa001");
    let same = [(REBASED_SAME, "orders#167/bbbb002", "aaaa001")];
    assert_eq!(
        fact_of_mine("rebased", &[only_rebased], &same),
        Fact::ReadyToMerge
    );
    let new_code = approved_by_ann(167, "bbbb002", "aaaa001");
    assert_eq!(
        fact_of_mine("new-code", &[new_code], &[]),
        Fact::WaitsForApproval
    );
}

#[test]
fn an_open_pr_from_the_main_branch_holds_no_merge_into_main() {
    let mine = || approved_by_ann(167, "bbbb002", "bbbb002");
    assert_eq!(fact_of_mine("alone", &[mine()], &[]), Fact::ReadyToMerge);
    let release = Picture {
        branch: "main".into(),
        base: "production".into(),
        ..approved_by_ann(200, "cccc003", "cccc003")
    };
    assert_eq!(
        fact_of_mine("release", &[mine(), release], &[]),
        Fact::ReadyToMerge,
        "a release PR main -> production"
    );
}

#[test]
fn an_open_pr_from_a_forks_main_holds_no_merge_into_main() {
    let mut forked = Picture {
        mine: false,
        author: "ann".into(),
        branch: "main".into(),
        ..approved_by_ann(201, "dddd004", "dddd004")
    };
    forked.branch_state.fork = true;
    assert_eq!(
        fact_of_mine(
            "fork",
            &[approved_by_ann(167, "bbbb002", "bbbb002"), forked],
            &[]
        ),
        Fact::ReadyToMerge
    );
}

#[test]
fn a_head_with_no_check_yet_waits_thirty_minutes_where_the_repo_has_checks() {
    let unchecked = |head_at| {
        let mut picture = approved_by_ann(167, "bbbb002", "bbbb002");
        picture.checks = crate::picture::Checks::default();
        picture.merge_facts.head_at = head_at;
        picture
    };
    let checked = || approved_by_ann(200, "cccc003", "cccc003");
    let of_another_repo = || Picture {
        key: "stock#7".into(),
        ..checked()
    };
    let fact = |tag: &str, stored: &[Picture]| fact_of_mine(tag, stored, &[]);
    let just_read = 1_000_000 - 1799;
    let half_an_hour = 1_000_000 - 1800;
    assert_eq!(
        fact("first-wait", &[unchecked(just_read), checked()]),
        Fact::ChecksRunning
    );
    assert_eq!(
        fact("first-end", &[unchecked(half_an_hour), checked()]),
        Fact::ReadyToMerge
    );
    assert_eq!(
        fact("first-no-ci", &[unchecked(just_read), of_another_repo()]),
        Fact::ReadyToMerge
    );
}

const TICKET: &str = "ORD-5";

fn asked_in(conn: &Db, title: &str) -> Result<String, Failure> {
    TicketQuestions::change(conn, TICKET, |all| {
        Ok(TicketQuestions::add(all, json!({"title": title})))
    })
}

fn titles(all: &[Value]) -> Vec<&str> {
    all.iter().filter_map(|one| one["title"].as_str()).collect()
}

#[test]
fn a_question_added_while_the_list_cannot_be_read_is_an_error_and_loses_none() {
    let dir = fresh_dir("prw-questions-hidden");
    let db = dir.join("pr-watch.db");
    let conn = prw_store::store::open(&db).unwrap();
    assert_eq!(
        TicketQuestions::all(&conn, TICKET).unwrap(),
        Vec::<Value>::new()
    );
    asked_in(&conn, "one").unwrap();
    asked_in(&conn, "two").unwrap();

    TestDb::hide_note(&conn, QUESTIONS, TICKET).unwrap();
    let why = asked_in(&conn, "three").unwrap_err();
    TestDb::show_note(&conn, QUESTIONS, TICKET).unwrap();

    assert!(why.line.contains("ORD-5's questions"), "{why}");
    assert!(why.store, "{why}");
    let kept = TicketQuestions::all(&conn, TICKET).unwrap();
    assert_eq!(titles(&kept), ["one", "two"]);
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_note_that_is_no_list_of_questions_is_an_error_and_its_text_stays() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    for text in ["not JSON", r#"{"id": "q1"}"#] {
        keep::Keep::on(&conn)
            .note_put(QUESTIONS, TICKET, text)
            .unwrap();
        let why = asked_in(&conn, "one").unwrap_err();
        assert!(why.line.contains("ORD-5's questions"), "{why}");
        let kept = keep::Keep::on(&conn).note_get(QUESTIONS, TICKET).unwrap();
        assert_eq!(kept.as_deref(), Some(text));
    }
}

#[test]
fn a_question_asked_during_another_change_waits_for_it_and_both_are_kept() {
    use std::sync::mpsc::sync_channel;
    let dir = fresh_dir("prw-questions-two");
    let db = dir.join("pr-watch.db");
    let answers = prw_store::store::open(&db).unwrap();
    let asks = prw_store::store::open(&db).unwrap();
    let (has_read, wait_for_read) = sync_channel(1);
    let (asking, wait_for_ask) = sync_channel(1);

    let asked = std::thread::spawn(move || {
        wait_for_read.recv().unwrap();
        let seen = TicketQuestions::all(&asks, TICKET).unwrap().len();
        asking.send(()).unwrap();
        (seen, asked_in(&asks, "asked").unwrap())
    });
    TicketQuestions::change(&answers, TICKET, |all| {
        has_read.send(()).unwrap();
        wait_for_ask.recv().unwrap();
        TicketQuestions::add(all, json!({"title": "first"}));
        Ok::<_, Failure>(())
    })
    .unwrap();

    assert_eq!(asked.join().unwrap(), (0, "q2".to_string()));
    let kept = TicketQuestions::all(&answers, TICKET).unwrap();
    assert_eq!(titles(&kept), ["first", "asked"]);
    drop(answers);
    std::fs::remove_dir_all(dir).unwrap();
}
