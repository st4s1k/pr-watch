use super::*;

#[test]
fn a_review_is_told_its_folder_is_no_checkout_and_which_repo_to_name() {
    let words = Start::first_words(
        "api",
        "ghe.acme.test/acme/api",
        "7",
        "abcdef0123",
        false,
        &[],
    );
    assert!(words.contains("not a git repo"));
    assert!(words.contains("-R ghe.acme.test/acme/api"));
    assert!(words.contains("prw read pr api 7 file <path>"));
    assert!(!words.contains("{repo}"));
}

#[test]
fn a_pass_is_reported_after_ten_minutes_once() {
    assert!(!Start::fault_due(0, FAULT_WAIT - 60, None), "9 minutes");
    assert!(Start::fault_due(0, FAULT_WAIT + 60, None), "11 minutes");
    assert!(
        !Start::fault_due(0, FAULT_WAIT + 180, Some(0)),
        "reported already"
    );
    assert!(
        Start::fault_due(1000, 1000 + FAULT_WAIT + 60, Some(0)),
        "a newer pass"
    );
}

#[test]
fn a_pass_is_chosen_from_what_was_seen() {
    let others = |ended, by_hand| Seen::Others { ended, by_hand };
    let mine = |text_only, recheck| Seen::Mine { text_only, recheck };
    let cases = [
        (others(false, false), Pass::Full),
        (others(true, false), Pass::Recheck),
        (others(true, true), Pass::Full),
        (mine(false, false), Pass::MineFirst),
        (mine(false, true), Pass::MineRecheck),
        (mine(true, true), Pass::Description),
        (Seen::Short, Pass::Full),
    ];
    for (number, (seen, pass)) in cases.into_iter().enumerate() {
        assert_eq!(seen.pass(), pass, "case {number}");
    }
}

#[test]
fn only_a_new_text_at_the_head_read_is_text_only() {
    let dir = std::env::temp_dir().join(format!("prw-rv-text-only-{}", std::process::id()));
    let conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
    let notes = prw_core::keep::Keep::on(&conn);
    let only = |head, other| TextPass::text_only(&conn, "orders#7", head, other);
    notes
        .note_put("text-read", "orders#7", r#"{"head":"abc","print":"p"}"#)
        .unwrap();
    assert!(!only("abc", false), "the text did not change");
    notes
        .note_put(crate::textpass::CHANGED, "orders#7", "edited")
        .unwrap();
    assert!(only("abc", false));
    assert!(!only("def", false), "another head");
    assert!(!only("abc", true), "something else changed too");
    std::fs::remove_dir_all(dir).unwrap();
}

mod parts {
    use super::*;
    use crate::queue::Waiting;
    use crate::sessionworld::{World, KEY, NOW};
    use mockall::predicate::eq;
    use prw_core::claudelink::MockClaudeLink;
    use prw_core::notifier::MockNotifier;
    use prw_core::PlanError;
    use prw_pr::picture::Picture;

    const ID: &str = "orders-301-review";

    fn quiet_entry() -> Entry {
        Entry {
            at: NOW - 100,
            event_at: NOW - 10,
            waiting: Waiting {
                pushes: true,
                ..Waiting::default()
            },
            ..Entry::default()
        }
    }

    #[test]
    fn a_paused_pass_goes_on_once_when_a_worker_is_free() {
        let mut w = World::new("goes-on");
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Pause, Who::You).unwrap();
            pass.resume_next(ctx, Some("")).unwrap();
        });
        w.sessions
            .expect_send()
            .with(eq(ID), eq("continue"))
            .times(1)
            .returning(|_, _| Ok(()));
        let (link, notifier) = (MockClaudeLink::new(), MockNotifier::new());
        w.ctx(|state_dir, sessions, programs, ctx| {
            Start::of(state_dir, sessions, programs, &link, &notifier)
                .next(ctx)
                .unwrap();
            assert_eq!(
                ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
                Some("running")
            );
        });
        assert_eq!(Hold::kept(&w.conn, KEY).unwrap(), Vec::<Hold>::new());
    }

    #[test]
    fn a_pass_tells_its_live_session_once_and_a_pass_with_no_session_tells_nothing() {
        let mut w = World::new("tell");
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.sessions
            .expect_send()
            .with(eq(ID), eq("continue"))
            .times(1)
            .returning(|_, _| Ok(()));
        let (link, notifier) = (MockClaudeLink::new(), MockNotifier::new());
        w.ctx(|state_dir, sessions, programs, ctx| {
            let start = Start::of(state_dir, sessions, programs, &link, &notifier);
            start.tell(ctx, KEY, "continue");
            start.tell(ctx, "orders#999", "continue");
        });
    }

    #[test]
    fn a_pass_inside_its_quiet_time_is_held_and_the_plan_is_not_read() {
        let mut w = World::new("quiet");
        let (link, notifier) = (MockClaudeLink::new(), MockNotifier::new());
        let holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            Start::of(state_dir, sessions, programs, &link, &notifier)
                .holds_for(ctx, &rules, &quiet_entry())
                .unwrap()
        });
        let reasons: Vec<_> = holds.iter().map(|hold| hold.reason.as_str()).collect();
        assert_eq!(reasons, ["quiet"]);
    }

    #[test]
    fn a_plan_that_cannot_be_read_holds_no_pass() {
        let mut w = World::new("noplan");
        std::env::set_var("CLAUDE_CONFIG_DIR", w.dir.join("claude"));
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["usage", "read"],
            serde_json::json!(true),
        )
        .unwrap();
        let mut link = MockClaudeLink::new();
        link.expect_plan().returning(|| Err(PlanError::NoNetwork));
        let notifier = MockNotifier::new();
        let holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            Start::of(state_dir, sessions, programs, &link, &notifier)
                .holds_for(ctx, &rules, &Entry::default())
                .unwrap()
        });
        assert!(
            holds.iter().all(|hold| hold.reason != "usage"),
            "{:?}",
            holds.iter().map(|hold| &hold.reason).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_pass_not_reviewed_by_itself_is_dropped_and_starts_no_session() {
        let mut w = World::new("drop");
        w.queued();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["auto_review", "on"],
            serde_json::json!(false),
        )
        .unwrap();
        w.picture(&Picture {
            key: KEY.into(),
            head: "abc123".into(),
            ..Picture::default()
        });
        Entry {
            at: NOW - 100,
            ..Entry::default()
        }
        .put(&mut w.conn, KEY)
        .unwrap();
        let (link, notifier) = (MockClaudeLink::new(), MockNotifier::new());
        let began = w.ctx(|state_dir, sessions, programs, ctx| {
            let began = Start::of(state_dir, sessions, programs, &link, &notifier)
                .begin(ctx, KEY)
                .unwrap();
            assert_ne!(
                ReviewPass::of(KEY).state(ctx).unwrap().as_deref(),
                Some("queued")
            );
            began
        });
        assert_eq!(began, None);
        assert!(Entry::get(&w.conn, KEY).unwrap().is_none());
    }

    #[test]
    fn holds_for_pr_checks_plan_limit_for_only_signed_in_provider() {
        use std::os::unix::fs::PermissionsExt;

        let mut w = World::new("agy-only-hold");
        let bin = w.dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake_agy = bin.join("agy");
        std::fs::write(&fake_agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
        std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();

        let prev_path = std::env::var_os("PATH");
        let prev_places = std::env::var_os("PRW_PLACES");
        std::env::set_var("PATH", &bin);
        std::env::set_var("PRW_PLACES", &bin);
        prw_core::claudenet::ClaudeNet::clear_cache();

        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(false),
        )
        .unwrap();
        prw_core::keep::Keep::on(&w.conn)
            .note_put("plan-until", "agy", &(NOW + 3600).to_string())
            .unwrap();

        let (link, notifier) = (MockClaudeLink::new(), MockNotifier::new());
        let holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            Start::of(state_dir, sessions, programs, &link, &notifier)
                .holds_for_pr(ctx, &rules, &Entry::default(), "orders", "alice")
                .unwrap()
        });

        match prev_path {
            Some(v) => std::env::set_var("PATH", v),
            None => std::env::remove_var("PATH"),
        }
        match prev_places {
            Some(v) => std::env::set_var("PRW_PLACES", v),
            None => std::env::remove_var("PRW_PLACES"),
        }
        prw_core::claudenet::ClaudeNet::clear_cache();

        assert!(
            holds.iter().any(|hold| hold.reason == "plan"),
            "{:?}",
            holds.iter().map(|hold| &hold.reason).collect::<Vec<_>>()
        );
    }

    #[test]
    fn holds_for_pr_puts_plan_hold_when_agy_5h_bucket_is_zero_and_blocks_fallback_to_exhausted_agy()
    {
        use std::os::unix::fs::PermissionsExt;

        let mut w = World::new("agy-5h-zero-hold");
        let bin = w.dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake_agy = bin.join("agy");
        std::fs::write(
            &fake_agy,
            "#!/bin/sh\nif [ \"$1\" = \"usage\" ]; then\n  echo '{\"command\":{\"data\":{\"groups\":[{\"name\":\"Gemini Models\",\"description\":\"\",\"buckets\":[{\"id\":\"g-5h\",\"name\":\"5h\",\"window\":\"5h\",\"remaining_fraction\":0.0,\"reset_time\":\"2026-12-05T15:00:00Z\"},{\"id\":\"g-7d\",\"name\":\"Weekly\",\"window\":\"7d\",\"remaining_fraction\":0.8,\"reset_time\":\"2026-12-10T00:00:00Z\"}]},{\"name\":\"Claude and GPT models\",\"description\":\"\",\"buckets\":[{\"id\":\"c-5h\",\"name\":\"5h\",\"window\":\"5h\",\"remaining_fraction\":1.0,\"reset_time\":\"\"}]}]}}}'\nelse\n  echo 'gemini-4-neon  Gemini 4 Neon'\nfi\n",
        )
        .unwrap();
        std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();
        let fake_claude = bin.join("claude");
        std::fs::write(&fake_claude, "#!/bin/sh\necho '{\"loggedIn\":true}'\n").unwrap();
        std::fs::set_permissions(&fake_claude, std::fs::Permissions::from_mode(0o755)).unwrap();

        let prev_path = std::env::var_os("PATH");
        let prev_places = std::env::var_os("PRW_PLACES");
        std::env::set_var("PATH", &bin);
        std::env::set_var("PRW_PLACES", &bin);
        prw_core::claudenet::ClaudeNet::clear_cache();

        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "cli"],
            serde_json::json!("agy"),
        )
        .unwrap();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(false),
        )
        .unwrap();
        let (link, notifier) = (MockClaudeLink::new(), MockNotifier::new());
        let agy_holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            Start::of(state_dir, sessions, programs, &link, &notifier)
                .holds_for_pr(ctx, &rules, &Entry::default(), "orders", "alice")
                .unwrap()
        });

        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "cli"],
            serde_json::json!("claude"),
        )
        .unwrap();
        prw_core::config::Settings::put(
            &w.state_dir(),
            &["sessions", "usage_fallback"],
            serde_json::json!(true),
        )
        .unwrap();
        prw_core::keep::Keep::on(&w.conn)
            .note_put("plan-until", "claude", &(NOW + 3600).to_string())
            .unwrap();
        let claude_holds = w.ctx(|state_dir, sessions, programs, ctx| {
            let rules = Rules::read(state_dir);
            Start::of(state_dir, sessions, programs, &link, &notifier)
                .holds_for_pr(ctx, &rules, &Entry::default(), "orders", "alice")
                .unwrap()
        });

        match prev_path {
            Some(v) => std::env::set_var("PATH", v),
            None => std::env::remove_var("PATH"),
        }
        match prev_places {
            Some(v) => std::env::set_var("PRW_PLACES", v),
            None => std::env::remove_var("PRW_PLACES"),
        }
        prw_core::claudenet::ClaudeNet::clear_cache();

        assert!(
            agy_holds.iter().any(|hold| hold.reason == "plan"),
            "agy 5h=0 must place a plan hold: {:?}",
            agy_holds
                .iter()
                .map(|hold| &hold.reason)
                .collect::<Vec<_>>()
        );
        assert!(
            claude_holds.iter().any(|hold| hold.reason == "plan"),
            "exhausted agy must not clear claude plan hold: {:?}",
            claude_holds
                .iter()
                .map(|hold| &hold.reason)
                .collect::<Vec<_>>()
        );
    }
}
