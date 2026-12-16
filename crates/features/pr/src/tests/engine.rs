use super::*;
use crate::outcome::Outcome;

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
        let path = std::env::temp_dir().join(format!("prw-engine-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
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
        let ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now,
            auto_work: prw_store::check::AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: false,
                rebase: auto_rebase,
            },
        };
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
    let path = std::env::temp_dir().join(format!("prw-engine-review-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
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
    let ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now,
        auto_work: prw_store::check::AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: true,
        },
    };
    let pic = ctx.picture(key).unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    pic
}

#[test]
fn picture_sets_pass_coming_from_repo_auto_review() {
    let off = picture_of_mine(
        "off",
        &json!({
            "me": "me",
            "repos": [{"repo": "acme/infra", "name": "infra", "auto_review": false}],
        }),
        None,
    );
    assert!(!off.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &off),
        Some(Pr::WaitsForApproval)
    );

    let level_none = picture_of_mine(
        "level-none",
        &json!({
            "me": "me",
            "repos": [{"repo": "acme/infra", "name": "infra", "auto_review": true}],
            "rules": [{"repo": "infra", "review_level": "none"}],
        }),
        None,
    );
    assert!(!level_none.pass.coming);
    assert_eq!(
        Pr::BehindMain.next(Outcome::Rebased, &level_none),
        Some(Pr::WaitsForApproval)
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
fn your_call_over_fix_work_with_no_note_leaves_once_nothing_is_open() {
    let now = 1_000_000;
    let key = "acme-orders#197";
    let left_after_two_checks = |tag: &str, why: &str| {
        let path =
            std::env::temp_dir().join(format!("prw-engine-call-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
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
        let stored = Picture {
            key: key.into(),
            head: "aaaa001".parse().ok(),
            base: "main".into(),
            main: "main".into(),
            mine: true,
            approvals: 1,
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, key, now, &serde_json::to_string(&stored).unwrap())
            .unwrap();
        PrivateHead::set(&conn, key, "aaaa001").unwrap();
        let ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now,
            auto_work: prw_store::check::AutoWork {
                fix: true,
                push: true,
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: true,
                rebase: false,
            },
        };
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
fn catching_up_moves_a_stale_now_by_the_time_spent() {
    let path = std::env::temp_dir().join(format!("prw-engine-refresh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    let state_dir = StateDir::new(path.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let reg = Registry::default();
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: 1_000_000,
        auto_work: prw_store::check::AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
    let began = clock::begin();
    std::thread::sleep(std::time::Duration::from_millis(1000));
    ctx.catch_up(began);
    assert_eq!(ctx.now, 1_000_001);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn private_head_owner_reads_writes_and_clears() {
    let path = std::env::temp_dir().join(format!("prw-engine-priv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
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

    let ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: 1_000_000,
        auto_work: prw_store::check::AutoWork {
            fix: false,
            push: false,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
    };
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
