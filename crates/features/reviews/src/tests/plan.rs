use super::*;

fn at(text: &str) -> i64 {
    clock::parse(text).unwrap()
}

fn lines(words: &[&str]) -> Vec<String> {
    words.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn a_reset_of_the_hour_is_the_next_time_it_names_in_this_zone() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "120");
    let said = "You've hit your session limit · resets 9pm (Europe/Athens)";
    assert_eq!(
        PlanLimit::reset_at(said, at("2026-11-05T10:00:00Z")),
        at("2026-11-05T19:00:00Z")
    );
    assert_eq!(
        PlanLimit::reset_at(said, at("2026-11-05T20:00:00Z")),
        at("2026-11-06T19:00:00Z")
    );
}

#[test]
fn a_reset_with_a_date_and_minutes_reads_and_a_misread_one_is_an_hour_on() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let since = at("2026-10-08T10:00:00Z");
    assert_eq!(
        PlanLimit::reset_at(
            "You've hit your weekly limit · resets Oct 12 at 8:30am (UTC)",
            since
        ),
        at("2026-10-12T08:30:00Z")
    );
    assert_eq!(
        PlanLimit::reset_at("Claude AI usage limit reached|1791000000", since),
        since + NO_TIME,
        "an epoch past a week is misread"
    );
    assert_eq!(
        PlanLimit::reset_at(
            "Claude AI usage limit reached|1791000000",
            at("2026-10-03T00:00:00Z")
        ),
        1_791_000_000
    );
    assert_eq!(
        PlanLimit::reset_at("You've reached your Fable limit.", since),
        since + NO_TIME
    );
    assert_eq!(
        PlanLimit::reset_at("resets Feb 30 at 8am", since),
        since + NO_TIME
    );
}

#[test]
fn the_fable_limit_line_is_an_answer_that_names_fable() {
    let said = "You've reached your Fable limit";
    assert!(PlanLimit::says(said) && PlanLimit::starts(said));
    assert!(fable::is_fable(said));
    assert!(!fable::is_fable(
        "You've hit your session limit · resets 9pm (Europe/Athens)"
    ));
}

#[test]
fn the_screen_answer_is_claude_codes_own_line_near_the_end() {
    let shown = lines(&[
        "⏺ I will tell you: you've hit your limit is what it says",
        "  ⎿  You’ve hit your session limit · resets 9pm (Europe/Athens)",
        "",
        "> ",
    ]);
    assert_eq!(
        PlanLimit::on_screen(&shown).as_deref(),
        Some("You've hit your session limit · resets 9pm (Europe/Athens)")
    );
    assert_eq!(
        PlanLimit::on_screen(&lines(&["⏺ you've hit your limit, says the doc"])),
        None
    );
    assert!(PlanLimit::on_screen(&lines(&["Usage limit reached|1760000000"])).is_some());
}

#[test]
fn agy_plan_limit_detects_quota_errors_in_log_and_on_screen() {
    let dir = std::env::temp_dir().join(format!("prw-plan-agy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("transcript_full.jsonl");
    std::fs::write(
        &log,
        r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"ERROR","error":"RESOURCE_EXHAUSTED: quota exceeded","created_at":"2026-12-04T23:26:51Z","content":""}"#,
    )
    .unwrap();
    let found = PlanLimit::in_log_for(Cli::Agy, &log).expect("agy limit found");
    assert!(found.0.contains("RESOURCE_EXHAUSTED"), "{}", found.0);
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(PlanLimit::on_screen_for(
        Cli::Agy,
        &lines(&["Error: 429 Too Many Requests: quota exceeded"]),
    )
    .is_some());
    assert!(
        PlanLimit::on_screen_for(Cli::Claude, &lines(&["Error: 429 Too Many Requests"])).is_none()
    );
}

#[test]
fn plan_until_holds_each_provider_separately() {
    let dir = std::env::temp_dir().join(format!("prw-plan-until-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let conn = prw_store::store::open(&state_dir.db()).unwrap();
    keep::Keep::on(&conn)
        .note_put("plan-until", "agy", "2000")
        .unwrap();
    assert_eq!(PlanLimit::until(&conn, Cli::Agy, 1000).unwrap(), Some(2000));
    assert_eq!(PlanLimit::until(&conn, Cli::Claude, 1000).unwrap(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

mod handover_and_short {
    use super::*;
    #[cfg(unix)]
    use crate::claim::Claim;
    #[cfg(unix)]
    use crate::closes::Close;
    #[cfg(unix)]
    use crate::endpass::{Ask, EndPass};
    #[cfg(unix)]
    use crate::lock::Lock;
    #[cfg(unix)]
    use crate::session::{Beat, SessionWords};
    use crate::sessionworld::{Mocks, World, KEY, NOW};
    use crate::short;
    use prw_core::config::Settings;
    #[cfg(unix)]
    use prw_core::githost::Wrote;
    use prw_core::session::Kind as SessionKind;
    use prw_pr::engine::PASS_SHORT;
    #[cfg(unix)]
    use prw_types::prkey::PrKey;
    #[cfg(unix)]
    use prw_types::settings::Repo;

    const S1: &str = "orders-301-review";
    #[cfg(unix)]
    const S2: &str = "orders-301-review-agy";

    #[cfg(unix)]
    fn repo() -> Repo {
        let mut repo = Repo::at("github.com", "acme/orders".parse().unwrap());
        repo.name = "orders".parse().unwrap();
        repo.me = Some("me".parse().unwrap());
        repo
    }

    #[cfg(unix)]
    fn pr_key() -> PrKey {
        KEY.parse().unwrap()
    }

    #[cfg(unix)]
    fn seed_claim_and_lock(w: &mut World) {
        Claim::take(
            &mut w.conn,
            KEY,
            &Claim::new(S1, "abc1230", "ann", NOW),
            false,
        )
        .unwrap();
        Lock {
            id: "9001".into(),
            session: S1.into(),
            head: "abc1230".into(),
            step: 2,
            began: NOW - 600,
            at: NOW - 120,
            ..Lock::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
    }

    #[cfg(unix)]
    struct FakeAgy {
        prev_path: Option<std::ffi::OsString>,
        prev_places: Option<std::ffi::OsString>,
    }

    #[cfg(unix)]
    impl FakeAgy {
        fn on(dir: &std::path::Path) -> Self {
            use std::os::unix::fs::PermissionsExt;

            let bin = dir.join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            let fake_agy = bin.join("agy");
            std::fs::write(&fake_agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
            std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();
            let prev_path = std::env::var_os("PATH");
            let prev_places = std::env::var_os("PRW_PLACES");
            std::env::set_var("PATH", &bin);
            std::env::set_var("PRW_PLACES", &bin);
            Self {
                prev_path,
                prev_places,
            }
        }
    }

    #[cfg(unix)]
    impl Drop for FakeAgy {
        fn drop(&mut self) {
            match &self.prev_path {
                Some(v) => std::env::set_var("PATH", v),
                None => std::env::remove_var("PATH"),
            }
            match &self.prev_places {
                Some(v) => std::env::set_var("PRW_PLACES", v),
                None => std::env::remove_var("PRW_PLACES"),
            }
        }
    }

    #[cfg(unix)]
    fn handover_world(name: &str) -> (World, Mocks, FakeAgy) {
        let mut w = World::new(name);
        let agy = FakeAgy::on(&w.dir);
        w.watched();
        let state_dir = w.state_dir();
        Settings::put(
            &state_dir,
            &["sessions", "usage_fallback"],
            serde_json::json!(true),
        )
        .unwrap();
        w.running(S1);
        w.live(S1, SessionKind::Review, "working", NOW - 60);
        seed_claim_and_lock(&mut w);
        w.sessions.expect_screen().returning(|_| {
            Ok(serde_json::json!({
                "lines": ["  ⎿  You've hit your session limit · resets 9pm (UTC)"]
            }))
        });
        w.gone_on_end();
        w.sessions.expect_end().returning(|_| Ok(()));
        w.sessions.expect_start().returning(|_, _, _, _| Ok(()));
        let mocks = Mocks::default();
        (w, mocks, agy)
    }

    fn run_plan_limit(w: &mut World, mocks: &Mocks) {
        w.ctx(|state_dir, sessions, programs, ctx| {
            let screen = Screen::of(sessions);
            let hung = Hung::of(state_dir, sessions, programs);
            let launcher = Launcher::of(
                state_dir,
                sessions,
                programs,
                &mocks.claude,
                &mocks.notifier,
            );
            PlanLimit::run(ctx, state_dir, &screen, &hung, &launcher).unwrap();
        });
    }

    #[cfg(unix)]
    #[test]
    fn handover_rebinds_claim_lock_and_pass_session_to_new_session() {
        let (mut w, mocks, _agy) = handover_world("rebind");
        run_plan_limit(&mut w, &mocks);

        let claim = Claim::held(&w.conn, KEY, NOW).unwrap().expect("claim held");
        assert_eq!(claim.session, S2);
        let lock = Lock::get(&w.conn, KEY).unwrap().expect("lock kept");
        assert_eq!(lock.session, S2);
        w.ctx(|_, _, _, ctx| {
            assert_eq!(
                ReviewPass::of(KEY).session(ctx).unwrap().as_deref(),
                Some(S2)
            );
        });
    }

    #[cfg(unix)]
    #[test]
    fn handed_over_session_can_heartbeat_and_end_pass() {
        let (mut w, mut mocks, _agy) = handover_world("s2-words");
        run_plan_limit(&mut w, &mocks);

        std::env::set_var("PRW_ANSWER_MS", "1");
        #[allow(clippy::disallowed_methods)]
        w.programs
            .expect_prw()
            .returning(|_, _| std::process::Command::new("/usr/bin/true").spawn());

        mocks
            .host
            .expect_standing()
            .returning(|_, _, _| Ok(prw_core::githost::Standing::Active));
        mocks
            .host
            .expect_edit_review()
            .returning(|_, _, _, _| Wrote::Done("9001".into()));
        mocks.host.expect_review_off().returning(|_, _, _| false);
        mocks
            .host
            .expect_dismiss()
            .returning(|_, _, _, _| Wrote::Done(String::new()));
        let r = repo();
        let pr = pr_key();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let parts = mocks.reviews(state_dir, sessions, programs);
            let close = Close::of(state_dir, sessions, programs);
            let words = SessionWords::of(parts, &mocks.host, &close);
            let beat = Beat {
                session: S2,
                step: Some("3"),
                detail: Some("reading"),
                waiting: None,
                skips: Vec::new(),
            };
            let out = words.heartbeat(ctx, &r, &pr, &beat).unwrap();
            assert!(out.contains("step 3 of 6"), "{out}");

            let end = EndPass::of(
                mocks.reviews(state_dir, sessions, programs),
                &mocks.host,
                &close,
            );
            let ask = Ask {
                session: S2,
                verdict: "none",
                note: None,
                no_mark: true,
                head: "abc1230",
            };
            let end_out = end.run(ctx, &r, &pr, &ask).unwrap();
            assert!(end_out.contains(KEY), "{end_out}");
        });
    }

    #[cfg(unix)]
    #[test]
    fn old_session_late_heartbeat_and_end_pass_are_refused_without_touching_new_session() {
        let (mut w, mocks, _agy) = handover_world("s1-late");
        run_plan_limit(&mut w, &mocks);

        let r = repo();
        let pr = pr_key();
        w.ctx(|state_dir, sessions, programs, ctx| {
            let parts = mocks.reviews(state_dir, sessions, programs);
            let close = Close::of(state_dir, sessions, programs);
            let words = SessionWords::of(parts, &mocks.host, &close);
            let beat = Beat {
                session: S1,
                step: Some("4"),
                detail: Some("late"),
                waiting: None,
                skips: Vec::new(),
            };
            let beat_err = words.heartbeat(ctx, &r, &pr, &beat).unwrap_err();
            assert!(
                beat_err.to_string().contains("holds no claim"),
                "{beat_err}"
            );

            let end = EndPass::of(
                mocks.reviews(state_dir, sessions, programs),
                &mocks.host,
                &close,
            );
            let ask = Ask {
                session: S1,
                verdict: "none",
                note: None,
                no_mark: true,
                head: "abc1230",
            };
            let end_err = end.run(ctx, &r, &pr, &ask).unwrap_err();
            assert!(end_err.to_string().contains("holds no claim"), "{end_err}");

            assert_eq!(
                ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
                Some("running")
            );
            assert_eq!(
                ReviewPass::of(KEY).session(ctx).unwrap().as_deref(),
                Some(S2)
            );
        });
        assert_eq!(Claim::held(&w.conn, KEY, NOW).unwrap().unwrap().session, S2);
        assert_eq!(Lock::get(&w.conn, KEY).unwrap().unwrap().session, S2);
    }

    #[cfg(unix)]
    #[test]
    fn handed_over_session_hanging_releases_claim_so_retry_can_start() {
        let (mut w, mocks, _agy) = handover_world("s2-hangs");
        run_plan_limit(&mut w, &mocks);

        w.ctx(|state_dir, sessions, programs, ctx| {
            Hung::of(state_dir, sessions, programs)
                .end_running(ctx, KEY, PassEvent::Hung, Who::App, StopCause::NoAnswer)
                .unwrap();
        });
        assert_eq!(
            Claim::of_session(&w.conn, S2).unwrap(),
            Vec::<String>::new()
        );
        assert!(Claim::held(&w.conn, KEY, NOW).unwrap().is_none());
    }

    fn stop_world(
        name: &str,
        short_kind: Option<(&short::Kind, &str)>,
        by_hand: bool,
    ) -> (World, Mocks) {
        let mut w = World::new(name);
        w.watched();
        w.opened();
        Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(false),
        )
        .unwrap();
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            match short_kind {
                Some((kind, due)) => pass.queue_short(ctx, &kind.note(due)).unwrap(),
                None => pass.queue(ctx).unwrap(),
            }
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, S1, by_hand).unwrap();
        });
        w.live(S1, SessionKind::Review, "working", NOW - 60);
        w.sessions.expect_screen().returning(|_| {
            Ok(serde_json::json!({
                "lines": ["  ⎿  You've hit your session limit · resets 9pm (UTC)"]
            }))
        });
        w.gone_on_end();
        w.sessions.expect_end().returning(|_| Ok(()));
        let mocks = Mocks::default();
        (w, mocks)
    }

    #[test]
    fn checks_short_pass_at_usage_limit_stays_short_and_keeps_at_and_asked() {
        let due = "abc1230 build,lint";
        let (mut w, mocks) = stop_world("short-checks", Some((&short::CHECKS, due)), true);
        run_plan_limit(&mut w, &mocks);

        let (kind, kept_due) = short::Kind::of(&w.conn, KEY).expect("PASS_SHORT kept");
        assert_eq!(kind.key, "checks");
        assert_eq!(kept_due, due);
        let entry = Entry::get(&w.conn, KEY).unwrap().expect("entry written");
        assert!(entry.short);
        assert_eq!(entry.at, NOW);
        assert!(entry.asked.is_some());
    }

    #[test]
    fn conflict_short_pass_at_usage_limit_stays_short_and_keeps_at_and_asked() {
        let due = "abc1230";
        let (mut w, mocks) = stop_world("short-conflict", Some((&short::CONFLICT, due)), true);
        run_plan_limit(&mut w, &mocks);

        let (kind, kept_due) = short::Kind::of(&w.conn, KEY).expect("PASS_SHORT kept");
        assert_eq!(kind.key, "conflict");
        assert_eq!(kept_due, due);
        let entry = Entry::get(&w.conn, KEY).unwrap().expect("entry written");
        assert!(entry.short);
        assert_eq!(entry.at, NOW);
        assert!(entry.asked.is_some());
    }

    #[test]
    fn full_review_at_usage_limit_queues_full_without_short_flag() {
        let (mut w, mocks) = stop_world("full-review", None, false);
        run_plan_limit(&mut w, &mocks);

        assert!(short::Kind::of(&w.conn, KEY).is_none());
        assert!(keep::Keep::on(&w.conn)
            .note_get(PASS_SHORT, KEY)
            .unwrap()
            .is_none());
        let entry = Entry::get(&w.conn, KEY).unwrap().expect("entry written");
        assert!(!entry.short);
        assert_eq!(entry.at, NOW);
        assert!(entry.asked.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn failed_handover_logs_why_and_queues_review_again() {
        let mut w = World::new("handover-fail-log");
        let _agy = FakeAgy::on(&w.dir);
        w.watched();
        w.opened();
        Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(true),
        )
        .unwrap();
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.queue(ctx).unwrap();
            pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
            pass.started(ctx, S1, false).unwrap();
        });
        w.live(S1, SessionKind::Review, "working", NOW - 60);
        w.sessions.expect_screen().returning(|_| {
            Ok(serde_json::json!({
                "lines": ["  ⎿  You've hit your session limit · resets 9pm (UTC)"]
            }))
        });
        w.gone_on_end();
        w.sessions.expect_end().returning(|_| Ok(()));
        w.sessions.expect_start().returning(|_, _, _, _| {
            Err(prw_core::session::StartError::EndedAtOnce(
                "agy down".into(),
            ))
        });
        let mocks = Mocks::default();

        let ((), logged) = prw_core::log::captured(|| run_plan_limit(&mut w, &mocks));
        assert!(
            logged.iter().any(|line| line.contains(KEY)
                && line.contains("could not go on with")
                && line.contains("agy down")),
            "{logged:?}"
        );
        assert!(Entry::get(&w.conn, KEY).unwrap().is_some());
    }
}
