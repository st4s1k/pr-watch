use super::*;

#[test]
fn a_slot_gives_the_pictures_it_holds_to_change_and_any_other_thing_gives_none() {
    let mut read = vec![Picture::default()];
    Pictures::found(&mut read)[0].main_diff.behind_main = true;
    assert!(read[0].main_diff.behind_main);
    assert_eq!(Pictures::found(&mut ()), []);
}

mod your_call_rebase {
    use super::*;
    use prw_store::door::Call;
    use prw_store::registry::Registry;
    use prw_store::store;
    use prw_types::clock;
    use serde_json::json;

    pub(super) const KEY: &str = "acme-orders#1";
    pub(super) const NOW: i64 = 1_000_000;

    fn hours(inside: bool) -> serde_json::Value {
        let mins = clock::local_minutes(NOW);
        let at = |offset: u32| {
            let total = (mins + offset) % 1440;
            format!("{:02}:{:02}", total / 60, total % 60)
        };
        if inside {
            json!({"on": true, "from": at(0), "to": at(60)})
        } else {
            json!({"on": true, "from": at(120), "to": at(180)})
        }
    }

    pub(super) fn setup(
        name: &str,
        auto_rebase: bool,
        inside_hours: bool,
        events: &[(&str, &str, &str)],
    ) -> (
        std::path::PathBuf,
        prw_store::store::Db,
        Registry,
        prw_types::statedir::StateDir,
    ) {
        let path = prw_types::fresh_dir(&format!("prw-pictures-{name}"));
        let state_dir = prw_types::statedir::StateDir::new(path.clone());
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
        let mut conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        for (event, by, why) in events {
            Call {
                tbl: PR,
                key: KEY,
                event,
                by,
                version: None,
                why: Some(why),
                job_kind: None,
            }
            .send(&mut conn, &reg, NOW)
            .unwrap();
        }
        (path, conn, reg, state_dir)
    }

    fn pic(behind_main: bool) -> Picture {
        Picture {
            key: KEY.into(),
            ticket: Some("ORD-5".parse().unwrap()),
            mine: true,
            head: "aaaa001".parse().ok(),
            main_diff: crate::picture::MainDiff {
                behind_main,
                ..Default::default()
            },
            reviews: vec![crate::picture::Review {
                mine: true,
                head: "aaaa001".parse().ok(),
                ..Default::default()
            }],
            checks: crate::picture::Checks {
                passed: 2,
                total: 2,
                ..Default::default()
            },
            ..Picture::default()
        }
    }

    pub(super) fn check(
        conn: &mut prw_store::store::Db,
        state_dir: &prw_types::statedir::StateDir,
        reg: &Registry,
        now: i64,
        behind_main: bool,
    ) -> String {
        let mut ctx = Ctx::at(conn, reg, state_dir, now);
        ctx.auto_branch.rebase = prw_core::config::Settings::of(state_dir).auto_rebase();
        Pictures::of(&[pic(behind_main)]).apply(&mut ctx).unwrap();
        door::Kept::read(ctx.conn, PR, KEY).unwrap().unwrap().state
    }

    #[test]
    fn check_moves_your_call_whose_hold_is_gone() {
        let (path, mut conn, reg, state_dir) = setup(
            "check-gone",
            false,
            true,
            &[
                ("seen_reviewed", "check", "seen"),
                ("check_failed", "app", "failing"),
                ("your_call", "session:check-1", "check-1 asked"),
            ],
        );
        let state = check(&mut conn, &state_dir, &reg, NOW + 30, false);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        assert_eq!(state, "waits_for_approval");
    }

    #[test]
    fn your_call_behind_main_moves_to_behind_main_after_two_checks_when_auto_rebase_allows() {
        let (path, mut conn, reg, state_dir) = setup(
            "moves",
            true,
            true,
            &[
                ("seen_reviewed", "check", "seen"),
                ("findings", "app", "fixing"),
                ("your_call", "session:fix-1", "fix-1 asked"),
            ],
        );
        assert_eq!(
            check(&mut conn, &state_dir, &reg, NOW + 30, true),
            "your_call"
        );
        assert_eq!(
            check(&mut conn, &state_dir, &reg, NOW + 60, true),
            "behind_main"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);

        for (tag, from_event, by) in [
            ("from-behind", "main_moved", "app"),
            ("from-conflicts", "conflicts", "session:conflict-1"),
        ] {
            let (path, mut conn, reg, state_dir) = setup(
                tag,
                true,
                true,
                &[
                    ("seen_reviewed", "check", "seen"),
                    (from_event, "app", from_event),
                    ("your_call", by, "asked"),
                ],
            );
            assert_eq!(
                check(&mut conn, &state_dir, &reg, NOW + 30, true),
                "your_call"
            );
            assert_eq!(
                check(&mut conn, &state_dir, &reg, NOW + 60, true),
                "your_call",
                "{tag}"
            );
            drop(conn);
            let _ = std::fs::remove_dir_all(path);
        }

        let (path, mut conn, reg, state_dir) = setup(
            "staged",
            true,
            true,
            &[
                ("seen_reviewed", "check", "seen"),
                ("findings", "app", "fixing"),
                ("your_call", "session:fix-1", "fix-1 asked"),
            ],
        );
        prw_store::keep::Keep::on(&conn)
            .put_staged(
                KEY,
                &prw_store::keep::Staged {
                    folder: "/w".into(),
                    head: "aaaa001".parse().ok(),
                    read: None,
                },
                NOW,
            )
            .unwrap();
        assert_eq!(
            check(&mut conn, &state_dir, &reg, NOW + 30, true),
            "your_call"
        );
        assert_eq!(
            check(&mut conn, &state_dir, &reg, NOW + 60, true),
            "your_call"
        );
        drop(conn);
        let _ = std::fs::remove_dir_all(path);

        for (tag, auto_rebase, card_switch, inside_hours) in [
            ("global-off", false, true, true),
            ("card-off", true, false, true),
            ("outside-hours", true, true, false),
        ] {
            let (path, mut conn, reg, state_dir) = setup(
                tag,
                auto_rebase,
                inside_hours,
                &[
                    ("seen_reviewed", "check", "seen"),
                    ("findings", "app", "fixing"),
                    ("your_call", "session:fix-1", "fix-1 asked"),
                ],
            );
            if !card_switch {
                keep::Keep::on(&conn)
                    .put_switch(KEY, "auto_rebase", false)
                    .unwrap();
            }
            assert_eq!(
                check(&mut conn, &state_dir, &reg, NOW + 30, true),
                "your_call"
            );
            assert_eq!(
                check(&mut conn, &state_dir, &reg, NOW + 60, true),
                "your_call",
                "{tag}"
            );
            drop(conn);
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

mod gone_owner {
    use super::your_call_rebase::{check, setup, KEY, NOW};

    fn run(name: &str, entering: &str, session: Option<(&str, &str, i64)>) -> [String; 2] {
        let (path, mut conn, reg, state_dir) = setup(
            name,
            false,
            true,
            &[("seen_reviewed", "check", "seen"), (entering, "app", "x")],
        );
        if let Some((kind, state, began)) = session {
            conn.write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
                     VALUES (?1, ?2, 'ORD-5', ?3, 'j-1', 'h', '', ?4, ?5, ?6)",
                    prw_store::store::params![format!("ORD-5-{kind}"), kind, KEY, NOW, state, began],
                )
            })
            .unwrap();
        }
        let first = check(&mut conn, &state_dir, &reg, NOW + 30, false);
        let second = check(&mut conn, &state_dir, &reg, NOW + 60, false);
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        [first, second]
    }

    #[test]
    fn fixing_with_an_ended_fix_session_moves_to_waits_for_github_at_the_second_check() {
        let ended = Some(("fix", "ended", NOW));
        assert_eq!(
            run("gone-ended", "findings", ended),
            ["fixing", "waits_for_approval"]
        );
    }

    #[test]
    fn fixing_with_a_live_fix_session_stays() {
        let live = Some(("fix", "working", NOW));
        assert_eq!(run("gone-live", "findings", live), ["fixing", "fixing"]);
    }

    #[test]
    fn fixing_whose_session_never_started_stays() {
        assert_eq!(run("gone-never", "findings", None), ["fixing", "fixing"]);
    }

    #[test]
    fn reworking_with_only_an_old_ended_build_stays() {
        let old = Some(("build", "ended", NOW - 500));
        assert_eq!(
            run("gone-old-build", "change_asked", old),
            ["reworking", "reworking"]
        );
    }
}

fn state_after_made_draft(name: &str, mine: bool, held: bool) -> String {
    let (path, mut conn, reg, state_dir) =
        your_call_rebase::setup(name, false, true, &[("seen_open", "check", "seen")]);
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, your_call_rebase::NOW + 30);
    let mut apply = |draft: bool| {
        let pic = Picture {
            key: your_call_rebase::KEY.into(),
            mine,
            flags: crate::picture::PrFlags {
                draft,
                ..Default::default()
            },
            ..Picture::default()
        };
        Pictures::of(&[pic]).apply(&mut ctx).unwrap();
        if held && !draft {
            PullRequest::load(&ctx, your_call_rebase::KEY)
                .unwrap()
                .move_to_quiet(&mut ctx)
                .unwrap();
        }
        door::Kept::read(ctx.conn, PR, your_call_rebase::KEY)
            .unwrap()
            .unwrap()
            .state
    };
    apply(false);
    let state = apply(true);
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    state
}

#[test]
fn your_own_pr_made_draft_keeps_its_state() {
    assert_ne!(state_after_made_draft("own-draft", true, false), "draft");
}

#[test]
fn a_moved_pr_made_draft_stays_moved() {
    assert_eq!(state_after_made_draft("held-draft", false, true), "held");
}

#[test]
fn an_open_pr_made_draft_moves_to_draft() {
    let (path, mut conn, reg, state_dir) =
        your_call_rebase::setup("made-draft", false, true, &[("seen_open", "check", "seen")]);
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, your_call_rebase::NOW + 30);
    let pic = Picture {
        key: your_call_rebase::KEY.into(),
        head: "aaaa001".parse().ok(),
        flags: crate::picture::PrFlags {
            draft: true,
            ..Default::default()
        },
        ..Picture::default()
    };
    Pictures::of(&[pic]).apply(&mut ctx).unwrap();
    let kept = door::Kept::read(ctx.conn, PR, your_call_rebase::KEY)
        .unwrap()
        .unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert_eq!(kept.state, "draft");
}

#[test]
fn a_moved_pr_stays_until_asked_again() {
    let (path, mut conn, reg, state_dir) = your_call_rebase::setup(
        "moved-stays",
        false,
        true,
        &[("seen_open", "check", "seen")],
    );
    let apply = |conn: &mut prw_store::store::Db, head: &str, conflicts: bool, requested: bool| {
        let mut ctx = Ctx::at(conn, &reg, &state_dir, your_call_rebase::NOW + 30);
        let pic = Picture {
            key: your_call_rebase::KEY.into(),
            head: head.parse().ok(),
            main_diff: crate::picture::MainDiff {
                conflicts,
                ..Default::default()
            },
            flags: crate::picture::PrFlags {
                review_requested: requested,
                ..Default::default()
            },
            ..Picture::default()
        };
        Pictures::of(&[pic]).apply(&mut ctx).unwrap();
        door::Kept::read(ctx.conn, PR, your_call_rebase::KEY)
            .unwrap()
            .unwrap()
            .state
    };
    assert_eq!(
        apply(&mut conn, "aaaa001", false, true),
        "waits_for_approval"
    );
    {
        let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, your_call_rebase::NOW + 40);
        PullRequest::load(&ctx, your_call_rebase::KEY)
            .unwrap()
            .move_to_quiet(&mut ctx)
            .unwrap();
    }
    assert_eq!(
        apply(&mut conn, "aaaa001", false, true),
        "held",
        "stays held while the same request stands"
    );
    assert_eq!(
        apply(&mut conn, "bbbb002", true, true),
        "held",
        "new commit or conflict while the same request stands keeps it held"
    );
    assert_eq!(
        apply(&mut conn, "bbbb002", false, false),
        "held",
        "request cleared keeps it held"
    );
    assert_eq!(
        apply(&mut conn, "bbbb002", false, true),
        "in_review",
        "GitHub asking you again after clearing brings it back"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

fn moved_before_the_note(name: &str, asks: &[bool]) -> Vec<String> {
    let (path, mut conn, reg, state_dir) =
        your_call_rebase::setup(name, false, true, &[("seen_open", "check", "seen")]);
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, your_call_rebase::NOW + 30);
    let apply = |ctx: &mut Ctx, requested: bool| {
        let pic = Picture {
            key: your_call_rebase::KEY.into(),
            flags: crate::picture::PrFlags {
                review_requested: requested,
                ..Default::default()
            },
            ..Picture::default()
        };
        Pictures::of(&[pic]).apply(ctx).unwrap();
        door::Kept::read(ctx.conn, PR, your_call_rebase::KEY)
            .unwrap()
            .unwrap()
            .state
    };
    apply(&mut ctx, true);
    PullRequest::load(&ctx, your_call_rebase::KEY)
        .unwrap()
        .move_to_quiet(&mut ctx)
        .unwrap();
    prw_store::keep::Keep::on(ctx.conn)
        .note_del(crate::engine::HELD_ASKED, your_call_rebase::KEY)
        .unwrap();
    let states = asks.iter().map(|&ask| apply(&mut ctx, ask)).collect();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    states
}

#[test]
fn a_hold_from_before_the_note_stays_while_asked() {
    assert_eq!(
        moved_before_the_note("old-hold", &[true, true]),
        ["held", "held"]
    );
}

#[test]
fn a_hold_from_before_the_note_returns_on_a_new_ask() {
    assert_eq!(
        moved_before_the_note("old-hold-asked", &[false, true]),
        ["held", "in_review"]
    );
}

fn first_read(name: &str, draft: bool, marked: bool) -> (String, bool) {
    let (path, mut conn, reg, state_dir) = your_call_rebase::setup(name, false, true, &[]);
    if marked {
        keep::Keep::on(&conn)
            .note_put(crate::engine::APP_DRAFT, your_call_rebase::KEY, "1")
            .unwrap();
    }
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, your_call_rebase::NOW);
    let mut pic = Picture {
        key: your_call_rebase::KEY.into(),
        mine: true,
        flags: crate::picture::PrFlags {
            draft,
            ..Default::default()
        },
        ..Picture::default()
    };
    pic.read_app_draft(ctx.conn);
    Pictures::of(&[pic]).apply(&mut ctx).unwrap();
    let state = door::Kept::read(ctx.conn, PR, your_call_rebase::KEY)
        .unwrap()
        .unwrap()
        .state;
    let kept = keep::Keep::on(ctx.conn)
        .note_get(crate::engine::APP_DRAFT, your_call_rebase::KEY)
        .unwrap()
        .is_some();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    (state, kept)
}

#[test]
fn a_ready_pr_of_ours_is_first_seen_as_ready_to_merge() {
    let (path, mut conn, reg, state_dir) = your_call_rebase::setup("first-ready", false, true, &[]);
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, your_call_rebase::NOW);
    let pic = crate::picture::tests::approved(Picture {
        key: your_call_rebase::KEY.into(),
        mine: true,
        head: "aaaa001".parse().ok(),
        base: "main".into(),
        main: "main".into(),
        reviews: vec![crate::picture::Review {
            mine: true,
            head: "aaaa001".parse().ok(),
            ..Default::default()
        }],
        ..Picture::default()
    });
    Pictures::of(&[pic]).apply(&mut ctx).unwrap();
    let kept = door::Kept::read(ctx.conn, PR, your_call_rebase::KEY)
        .unwrap()
        .unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert_eq!(kept.state, "ready_to_merge");
    assert_eq!(kept.version, 1);
}

#[test]
fn a_marked_draft_is_first_seen_as_waiting_for_approval() {
    assert_eq!(
        first_read("marked-draft", true, true),
        ("waits_for_approval".to_string(), true)
    );
}

#[test]
fn legacy_waits_for_github_rows_migrate_cleanly_on_next_check() {
    for (tag, pending, given, expected) in [
        ("legacy-checks", 2, false, "checks_running"),
        ("legacy-approval", 0, false, "waits_for_approval"),
        ("legacy-ready", 0, true, "ready_to_merge"),
    ] {
        let (path, mut conn, reg, state_dir) = your_call_rebase::setup(tag, false, true, &[]);
        conn.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job, parked)
                 VALUES ('pr', ?1, 'waits_for_github', 1, ?2, 'check', 'seen', '', 0)",
                prw_store::store::params![your_call_rebase::KEY, your_call_rebase::NOW],
            )
        })
        .unwrap();
        let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, your_call_rebase::NOW + 30);
        let pic = Picture {
            key: your_call_rebase::KEY.into(),
            mine: true,
            head: "aaaa001".parse().ok(),
            base: "main".into(),
            main: "main".into(),
            checks: crate::picture::Checks {
                pending,
                ..Default::default()
            },
            reviews: vec![crate::picture::Review {
                mine: true,
                head: "aaaa001".parse().ok(),
                ..Default::default()
            }],
            ..Picture::default()
        };
        let pic = if given {
            crate::picture::tests::approved(pic)
        } else {
            pic
        };
        Pictures::of(&[pic]).apply(&mut ctx).unwrap();
        let kept = door::Kept::read(ctx.conn, PR, your_call_rebase::KEY)
            .unwrap()
            .unwrap();
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
        assert_eq!(kept.state, expected, "{tag}");
        assert!(!kept.parked, "{tag}");
    }
}

#[test]
fn a_draft_without_the_mark_is_first_seen_as_a_draft() {
    assert_eq!(
        first_read("unmarked-draft", true, false),
        ("draft".to_string(), false)
    );
}

#[test]
fn a_read_that_is_no_longer_a_draft_clears_the_mark() {
    assert!(!first_read("left-draft", false, true).1);
}

#[test]
fn a_marked_draft_made_ready_on_github_leaves_the_ready_word_owed() {
    let (path, conn, _, _) = your_call_rebase::setup("ready-owed", false, true, &[]);
    let kept = keep::Keep::on(&conn);
    kept.note_put(crate::engine::APP_DRAFT, your_call_rebase::KEY, "1")
        .unwrap();
    Picture::end_app_draft(&conn, your_call_rebase::KEY, true).unwrap();
    let owed = kept
        .note_get(crate::engine::APP_READY, your_call_rebase::KEY)
        .unwrap();
    Picture::end_app_draft(&conn, "orders#7", true).unwrap();
    let hand = kept.note_get(crate::engine::APP_READY, "orders#7").unwrap();
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
    assert!(owed.is_some());
    assert!(hand.is_none());
}

#[test]
fn waiting_for_gate_moves_when_github_resolves_or_supersedes_it() {
    use crate::engine::{PrGate, RERUN};
    use crate::picture::tests::approved;

    let key = your_call_rebase::KEY;
    let now = your_call_rebase::NOW;
    let base_green = || {
        let mut pic = approved(Picture {
            key: key.into(),
            mine: true,
            head: "aaaa001".parse().ok(),
            base: "main".into(),
            main: "main".into(),
            checks: crate::picture::Checks {
                passed: 2,
                total: 2,
                ..Default::default()
            },
            reviews: vec![crate::picture::Review {
                mine: true,
                head: "aaaa001".parse().ok(),
                ..Default::default()
            }],
            ..Picture::default()
        });
        pic.merge_flags.hold = false;
        pic
    };

    for (tag, resume_to, still, resolved, expected) in [
        (
            "checks-green",
            Pr::CheckFailing,
            {
                let mut p = base_green();
                p.checks.failing = 1;
                p
            },
            base_green(),
            Pr::Merging,
        ),
        (
            "conflicts-resolved",
            Pr::ConflictsWithMain,
            {
                let mut p = base_green();
                p.main_diff.conflicts = true;
                p
            },
            base_green(),
            Pr::Merging,
        ),
        (
            "findings-closed",
            Pr::Fixing,
            {
                let mut p = base_green();
                p.findings = 1;
                p
            },
            base_green(),
            Pr::Merging,
        ),
        (
            "fixing-superseded-by-red-check",
            Pr::Fixing,
            {
                let mut p = base_green();
                p.findings = 1;
                p
            },
            {
                let mut p = base_green();
                p.findings = 1;
                p.checks.failing = 1;
                p
            },
            Pr::CheckFailing,
        ),
    ] {
        let (path, mut conn, reg, state_dir) = your_call_rebase::setup(
            &format!("gate-ext-{tag}"),
            true,
            true,
            &[("seen_reviewed", "check", "seen")],
        );
        keep::Keep::on(&conn)
            .note_put(RERUN, key, "aaaa001")
            .unwrap();
        {
            let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
            ctx.auto_branch.merge = true;
            let pr = PullRequest::load(&ctx, key).unwrap();
            pr.enter(&mut ctx, resume_to, Who::App, "enter").unwrap();
            let pr = PullRequest::load(&ctx, key).unwrap();
            pr.hold_for_gate(&mut ctx, resume_to, "5 h stop", now + 3600)
                .unwrap();
        }
        {
            let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now + 30);
            ctx.auto_branch.merge = true;
            Pictures::of(&[still]).apply(&mut ctx).unwrap();
            let kept = PullRequest::load(&ctx, key).unwrap();
            assert_eq!(kept.state(), Pr::WaitingForGate, "{tag} still gated");
            assert!(PrGate::read(ctx.conn, key).unwrap().is_some(), "{tag}");
        }
        {
            let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now + 60);
            ctx.auto_branch.merge = true;
            Pictures::of(&[resolved]).apply(&mut ctx).unwrap();
            let kept = PullRequest::load(&ctx, key).unwrap();
            assert_eq!(kept.state(), expected, "{tag} moved");
            assert_eq!(PrGate::read(ctx.conn, key).unwrap(), None, "{tag} cleared");
        }
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn waiting_for_gate_stop_preserves_resume_to_and_resumes_back() {
    use crate::engine::PrGate;

    let key = your_call_rebase::KEY;
    let now = your_call_rebase::NOW;
    for resume_to in [
        Pr::InReview,
        Pr::Fixing,
        Pr::ConflictsWithMain,
        Pr::CheckFailing,
    ] {
        let (path, mut conn, reg, state_dir) = your_call_rebase::setup(
            &format!("gate-stop-{}", resume_to.id()),
            true,
            true,
            &[("seen_draft", "check", "seen"), ("new_head", "app", "new")],
        );
        {
            let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
            if resume_to != Pr::InReview {
                let pr = PullRequest::load(&ctx, key).unwrap();
                pr.enter(&mut ctx, resume_to, Who::App, "enter").unwrap();
            }
            let pr = PullRequest::load(&ctx, key).unwrap();
            pr.hold_for_gate(&mut ctx, resume_to, "5 h stop", now + 3600)
                .unwrap();
        }
        {
            let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now + 30);
            let gated = PullRequest::load(&ctx, key).unwrap();
            assert_eq!(gated.state(), Pr::WaitingForGate, "{resume_to:?}");
            assert_eq!(gated.stop(&mut ctx).unwrap(), Pr::Stopped, "{resume_to:?}");
            let stopped = PullRequest::load(&ctx, key).unwrap();
            assert_eq!(stopped.state(), Pr::Stopped, "{resume_to:?}");
            assert_eq!(
                stopped.left(&ctx).unwrap(),
                Some(resume_to),
                "{resume_to:?}"
            );
            assert_eq!(PrGate::read(ctx.conn, key).unwrap(), None, "{resume_to:?}");
            let back = stopped.resume(&mut ctx).unwrap();
            assert_eq!(back, resume_to, "{resume_to:?}");
            assert_eq!(
                PullRequest::load(&ctx, key).unwrap().state(),
                resume_to,
                "{resume_to:?}"
            );
        }
        drop(conn);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn picture_merged_marks_stored_picture_and_clears_draft_and_sign() {
    let (path, mut conn, reg, state_dir) =
        your_call_rebase::setup("picture-merged", false, true, &[]);
    let key = your_call_rebase::KEY;
    let now = your_call_rebase::NOW;
    let initial = Picture {
        key: key.into(),
        mine: true,
        branch: "feat/1".into(),
        branch_state: crate::picture::BranchState {
            branch_there: true,
            branch_tip: "aaaa001".parse().ok(),
            ..Default::default()
        },
        ..Picture::default()
    };
    let facts = serde_json::to_string(&initial).unwrap();
    keep::Keep::on(&conn)
        .put_picture(PR, key, now - 60, &facts)
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(crate::engine::APP_DRAFT, key, "1")
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(crate::read::PR_SIGN, key, "fp-1")
        .unwrap();

    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    let _ = ctx.picture(key).unwrap();
    Picture::merged(&mut ctx, key, "alice").unwrap();

    let cached = ctx.picture(key).unwrap();
    assert!(cached.merged);
    assert_eq!(cached.merged_at, prw_types::clock::stamp(now));
    assert_eq!(cached.merged_by, "alice");
    assert_eq!(cached.branch_state, initial.branch_state);

    let stored = Picture::kept(ctx.conn, key).expect("stored picture");
    assert!(stored.merged);
    assert_eq!(stored.merged_at, prw_types::clock::stamp(now));
    assert_eq!(stored.merged_by, "alice");
    assert_eq!(stored.branch_state, initial.branch_state);
    assert!(keep::Keep::on(ctx.conn)
        .note_get(crate::engine::APP_DRAFT, key)
        .unwrap()
        .is_none());
    assert!(keep::Keep::on(ctx.conn)
        .note_get(crate::engine::APP_READY, key)
        .unwrap()
        .is_none());
    assert!(keep::Keep::on(ctx.conn)
        .note_get(crate::read::PR_SIGN, key)
        .unwrap()
        .is_none());

    Picture::merged(&mut ctx, key, "bob").unwrap();
    assert_eq!(
        Picture::kept(ctx.conn, key).unwrap().merged_by,
        "alice",
        "existing merged_by is preserved"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}
