use prw_core::config::Settings;
use prw_core::git::{Failed, MockGit};
use prw_core::log;
use prw_pr::autofix::{self, FixOwner};
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::testhelp::TestSessions;
use prw_store::claimed;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;

use super::Held;
use crate::world::{World, KEY, NOW};

fn asked_once_for_a_folder_of_orders() -> MockGit {
    let mut git = MockGit::new();
    git.expect_expanded_url()
        .times(1)
        .return_const(Some("git@github.com:acme/orders.git".to_string()));
    git
}

#[test]
fn marked_reuses_one_session_scan_across_open_prs() {
    let root = std::env::temp_dir().join(format!("prw-holder-mark-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let claude = root.join("claude");
    let dir = StateDir::from(root.join("state"));
    std::fs::create_dir_all(&*dir).unwrap();
    std::fs::write(
        dir.config(),
        r#"{"repos":[{"name":"orders","repo":"acme/orders"}]}"#,
    )
    .unwrap();
    TestSessions::yours(&claude, "hand").unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);

    let mut conn = store::open(&dir.db()).unwrap();
    let mut registry = Registry::default();
    prw_pr::register(&mut registry);
    let settings = Settings::of(&dir);

    for (key, branch) in [("orders#1", "feat"), ("orders#2", "other")] {
        let picture = Picture {
            key: key.to_string(),
            branch: branch.to_string(),
            ..Picture::default()
        };
        let facts = serde_json::to_string(&picture).unwrap();
        keep::Keep::on(&conn)
            .put_picture(PR, key, 100, &facts)
            .unwrap();
        let mut ctx = Ctx::new(&mut conn, &registry, &dir, &settings);
        PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    }

    let mut git = asked_once_for_a_folder_of_orders();
    git.expect_current_branch()
        .times(1)
        .return_const(Some("feat".to_string()));

    let mut ctx = Ctx::new(&mut conn, &registry, &dir, &settings);
    Held::marked(&mut ctx, &dir, Some(&git)).unwrap();

    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(autofix::HELD_BY, "orders#1")
            .unwrap()
            .as_deref(),
        Some("hand")
    );
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(autofix::HELD_BY, "orders#2")
            .unwrap(),
        None
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_fixing_pr_whose_tickets_claim_cannot_be_read_waits_on_someone() {
    let picture = Picture {
        ticket: "ORD-5".parse().ok(),
        ..crate::world::picture()
    };
    let mut world = World::holding("holder-unread-claim", Pr::Fixing, picture);
    world.auto_fix();
    let kept = keep::Keep::on(&world.conn);
    kept.note_put(claimed::NOTE, "ORD-5", "{").unwrap();
    kept.note_put(autofix::HELD_SINCE, KEY, &NOW.to_string())
        .unwrap();
    let state_dir = world.state_dir.clone();

    Held::marked(&mut world.ctx(NOW), &state_dir, None).unwrap();

    assert_eq!(
        world.note(autofix::HELD_BY, KEY).as_deref(),
        Some("someone")
    );
    assert_eq!(
        FixOwner::of(&world.conn, true)
            .waits_on(KEY, "fixing", NOW)
            .as_deref(),
        Some("someone")
    );
}

mod unreached {
    use prw_core::cli::provider::Provider;
    use prw_core::config::Settings;
    use prw_core::process::Failed;
    use prw_pr::autofix;
    use prw_pr::picture::Thread;
    use prw_pr::pr::Pr;
    use prw_sessions::listed::Listed;
    use prw_sessions::once::{Once, UNREACHED};
    use prw_store::keep;
    use prw_types::uncounted;

    use crate::message::Open;
    use crate::nudge::NUDGED;
    use crate::world::{Mocks, World, KEY, NOW};

    use super::super::{Held, SINCE, TOLD, WAIT};

    const TEN_MINUTES: i64 = 10 * 60;

    fn session(id: &str, socket: &str) -> Listed {
        Listed {
            pid: 7,
            session: id.into(),
            name: "orders".into(),
            folder: "/work/orders".into(),
            busy: false,
            waiting: false,
            socket: socket.into(),
            started: 0,
            updated: 0,
        }
    }

    fn yours() -> Listed {
        session("c-1", "/s/1.sock")
    }

    fn send(world: &mut World, one: &Listed, link: &dyn Provider, id: &str, now: i64) -> bool {
        let state_dir = world.state_dir.clone();
        let ids = [id.to_string()];
        Once {
            state_dir: &state_dir,
            key: KEY,
            ids: &ids,
            one,
            link,
        }
        .send(&mut world.ctx(now), "PR Watch: f-1 is open")
    }

    fn unreached(world: &World, one: &Listed) -> Option<(i64, i64)> {
        Once::unreached(&world.conn, KEY, one).map(|kept| (kept.first, kept.last))
    }

    fn failing(runs: usize) -> Mocks {
        let mut mocks = Mocks::default();
        mocks
            .claude
            .expect_message()
            .times(runs)
            .returning(|_, _, _| Err(Failed::Said("no session listens there".into())));
        mocks
    }

    fn open(world: &mut World) -> Open {
        let picture = world.picture();
        Open::read(&world.ctx(NOW), KEY, &picture).unwrap()
    }

    fn check(world: &mut World, link: &dyn Provider, now: i64) {
        let picture = world.picture();
        let open = open(world);
        let state_dir = world.state_dir.clone();
        let ctx = &mut world.ctx(now);
        Held::hold(ctx, KEY, true, NOW).unwrap();
        Held::tell(ctx, &state_dir, KEY, &picture, &open, &yours(), link);
        Held::remind(ctx, &state_dir, KEY, None, &open.marks(), &yours(), link);
    }

    fn remind(world: &mut World, link: &dyn Provider, now: i64) {
        let marks = open(world).marks();
        let state_dir = world.state_dir.clone();
        Held::remind(
            &mut world.ctx(now),
            &state_dir,
            KEY,
            None,
            &marks,
            &yours(),
            link,
        );
    }

    #[test]
    fn three_checks_a_minute_apart_try_an_unreachable_session_once() {
        let mut world = World::holding("unreached-checks", Pr::Fixing, crate::world::picture());
        world.found("f-1");
        let mocks = failing(1);

        for minute in 0..3 {
            check(&mut world, &mocks.claude, NOW + 60 * minute);
        }

        let mark = open(&mut world).marks().remove(0);
        assert_eq!(world.note(TOLD, &format!("{KEY}/{mark}")), None);
    }

    #[test]
    fn a_reminder_waits_after_a_failed_try_and_writes_no_nudged_note() {
        let mut world = World::holding("unreached-remind", Pr::Fixing, crate::world::picture());
        world.found("f-1");
        let mark = open(&mut world).marks().remove(0);
        keep::Keep::on(&world.conn)
            .note_put(SINCE, KEY, &NOW.to_string())
            .unwrap();
        keep::Keep::on(&world.conn)
            .note_put(TOLD, &format!("{KEY}/{mark}"), &NOW.to_string())
            .unwrap();
        keep::Keep::on(&world.conn)
            .note_put(autofix::CLAIMED, KEY, "you")
            .unwrap();
        let mocks = failing(1);

        remind(&mut world, &mocks.claude, NOW + WAIT);
        remind(&mut world, &mocks.claude, NOW + WAIT + 60);

        assert_eq!(world.note(NUDGED, &format!("{KEY}/{mark}")), None);
    }

    #[test]
    fn a_session_that_could_not_be_told_is_not_tried_again_a_minute_later() {
        let mut world = World::new("once-minute");
        let mocks = failing(1);

        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW));
        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW + 60));

        assert_eq!(world.note(TOLD, &format!("{KEY}/f-1")), None);
    }

    #[test]
    fn ten_awake_minutes_after_a_failed_try_the_session_is_tried_again_and_a_delivery_clears_the_failure(
    ) {
        let mut world = World::new("once-ten");
        let mut mocks = Mocks::default();
        let mut tries = 0;
        mocks
            .claude
            .expect_message()
            .times(2)
            .returning(move |_, _, _| {
                tries += 1;
                if tries == 1 {
                    Err(Failed::TimedOut)
                } else {
                    Ok("SENT\n".into())
                }
            });
        let later = NOW + TEN_MINUTES + 1;

        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW));
        assert_eq!(unreached(&world, &yours()), Some((NOW, NOW)));
        assert!(send(&mut world, &yours(), &mocks.claude, "f-1", later));

        assert_eq!(
            world.note(TOLD, &format!("{KEY}/f-1")),
            Some(later.to_string())
        );
        assert_eq!(world.note(UNREACHED, KEY), None);
    }

    #[test]
    fn a_failed_try_to_another_session_does_not_stop_a_try_and_is_replaced() {
        let mut world = World::new("once-other");
        let mocks = failing(2);
        let before = session("c-0", "/s/0.sock");

        assert!(!send(&mut world, &before, &mocks.claude, "f-1", NOW));
        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW + 60));

        assert_eq!(unreached(&world, &yours()), Some((NOW + 60, NOW + 60)));
        assert_eq!(unreached(&world, &before), None);
    }

    #[test]
    fn a_failed_try_older_than_the_hold_does_not_stop_a_try_and_is_replaced() {
        let mut world = World::new("once-hold");
        let mocks = failing(2);

        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW));
        keep::Keep::on(&world.conn)
            .note_put(SINCE, KEY, &(NOW + 30).to_string())
            .unwrap();
        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW + 60));

        assert_eq!(unreached(&world, &yours()), Some((NOW + 60, NOW + 60)));
    }

    #[test]
    fn failed_tries_keep_the_first_failure_and_move_the_last() {
        let mut world = World::new("once-first");
        let mocks = failing(2);
        let later = NOW + TEN_MINUTES + 1;

        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW));
        assert!(!send(&mut world, &yours(), &mocks.claude, "f-2", later));

        assert_eq!(unreached(&world, &yours()), Some((NOW, later)));
    }

    #[test]
    fn a_session_with_no_socket_starts_no_run_and_counts_as_a_failed_delivery() {
        let mut world = World::new("once-socket");
        let mocks = failing(0);
        let quiet = session("c-1", "");

        assert!(!send(&mut world, &quiet, &mocks.claude, "f-1", NOW));

        assert_eq!(unreached(&world, &quiet), Some((NOW, NOW)));
    }

    #[test]
    fn a_sleep_after_a_failed_try_does_not_count_toward_the_wait() {
        uncounted::reset();
        let eight_hours = 8 * 3600;
        uncounted::tick_at(NOW, std::time::Duration::from_secs(0));
        uncounted::tick_at(NOW + eight_hours, std::time::Duration::from_secs(0));
        let mut world = World::new("once-sleep");
        let mocks = failing(1);

        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW));
        assert!(!send(
            &mut world,
            &yours(),
            &mocks.claude,
            "f-1",
            NOW + eight_hours + 60
        ));
        uncounted::reset();
    }

    #[test]
    fn a_failure_twenty_awake_minutes_after_the_last_one_starts_a_new_first_failure() {
        let mut world = World::new("once-stale");
        let mocks = failing(2);
        let stale = NOW + 2 * TEN_MINUTES + 60;

        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW));
        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", stale));

        assert_eq!(unreached(&world, &yours()), Some((stale, stale)));
    }

    #[test]
    fn an_answer_after_a_failed_try_ends_the_wait() {
        let mut world = World::new("once-answer");
        let mocks = failing(2);

        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW));
        keep::Keep::on(&world.conn)
            .note_put(Thread::READ, &format!("{KEY}/f-0"), &(NOW + 60).to_string())
            .unwrap();
        assert_eq!(unreached(&world, &yours()), None);
        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW + 120));

        assert_eq!(unreached(&world, &yours()), Some((NOW + 120, NOW + 120)));
    }

    #[test]
    fn an_answer_before_the_failed_try_does_not_end_the_wait() {
        let mut world = World::new("once-answer-before");
        let mocks = failing(1);
        keep::Keep::on(&world.conn)
            .note_put(Thread::READ, &format!("{KEY}/f-0"), &NOW.to_string())
            .unwrap();

        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW + 60));
        assert!(!send(&mut world, &yours(), &mocks.claude, "f-1", NOW + 120));
    }

    fn unreachable_with_checks_every(name: &str, secs: i64) -> World {
        let mut world = World::holding(name, Pr::Fixing, crate::world::picture());
        world.found("f-1");
        Settings::put(&world.state_dir, &["check_interval"], secs.into()).unwrap();
        world
    }

    fn silent(world: &mut World, holder: &Listed, now: i64) -> bool {
        let marks = open(world).marks();
        Held {
            conn: &world.conn,
            key: KEY,
            ticket: None,
        }
        .silent(Some(holder), &marks, now)
    }

    #[test]
    fn a_holder_that_could_not_be_told_for_ten_awake_minutes_is_silent() {
        let mut world = World::holding("unreached-silent", Pr::Fixing, crate::world::picture());
        world.found("f-1");
        let mocks = failing(2);

        check(&mut world, &mocks.claude, NOW);
        assert!(!silent(&mut world, &yours(), NOW + WAIT));
        check(&mut world, &mocks.claude, NOW + WAIT);

        assert!(silent(&mut world, &yours(), NOW + WAIT));
        let other = Listed {
            session: "c-2".into(),
            ..yours()
        };
        assert!(!silent(&mut world, &other, NOW + WAIT));
    }

    #[test]
    fn with_checks_every_30_minutes_two_failed_tries_in_a_row_are_silent() {
        let mut world = unreachable_with_checks_every("unreached-half-hour", 1800);
        let mocks = failing(2);
        let next = NOW + 1800;

        check(&mut world, &mocks.claude, NOW);
        assert!(!silent(&mut world, &yours(), NOW));
        check(&mut world, &mocks.claude, next);

        assert_eq!(unreached(&world, &yours()), Some((NOW, next)));
        assert!(silent(&mut world, &yours(), next));
    }

    #[test]
    fn with_checks_every_hour_two_failed_tries_in_a_row_are_silent() {
        let mut world = unreachable_with_checks_every("unreached-hour", 3600);
        let mocks = failing(2);
        let next = NOW + 3600;

        check(&mut world, &mocks.claude, NOW);
        assert!(!silent(&mut world, &yours(), NOW));
        check(&mut world, &mocks.claude, next);

        assert_eq!(unreached(&world, &yours()), Some((NOW, next)));
        assert!(silent(&mut world, &yours(), next));
    }

    #[test]
    fn with_checks_every_30_minutes_a_failure_older_than_two_checks_starts_a_new_wait() {
        let mut world = unreachable_with_checks_every("unreached-half-hour-stale", 1800);
        let mocks = failing(2);
        let stale = NOW + 2 * 1800 + 60;

        check(&mut world, &mocks.claude, NOW);
        check(&mut world, &mocks.claude, stale);

        assert_eq!(unreached(&world, &yours()), Some((stale, stale)));
        assert!(!silent(&mut world, &yours(), stale));
    }

    #[test]
    fn a_holder_whose_one_failed_try_is_never_followed_by_another_is_not_taken_over() {
        let mut world = World::holding("unreached-once", Pr::Fixing, crate::world::picture());
        world.found("f-1");
        let mocks = failing(1);

        check(&mut world, &mocks.claude, NOW);

        assert!(!silent(&mut world, &yours(), NOW + WAIT + 3600));
    }

    #[test]
    fn a_stale_failure_and_one_new_failure_are_not_taken_over() {
        let mut world = World::holding("unreached-stale", Pr::Fixing, crate::world::picture());
        world.found("f-1");
        let mocks = failing(3);
        let stale = NOW + 2 * WAIT + 60;

        check(&mut world, &mocks.claude, NOW);
        check(&mut world, &mocks.claude, stale);
        assert!(!silent(&mut world, &yours(), stale));
        check(&mut world, &mocks.claude, stale + WAIT);

        assert!(silent(&mut world, &yours(), stale + WAIT));
    }
}

#[test]
fn a_damaged_picture_keeps_its_prs_mark_and_the_other_prs_get_theirs() {
    let mut world = World::new("mark-damaged");
    TestSessions::yours(&world.folder, "ORD-1 and ORD-3").unwrap();
    for (key, ticket) in [
        ("orders#1", "ORD-1"),
        ("orders#2", "ORD-2"),
        ("orders#3", "ORD-3"),
    ] {
        let picture = Picture {
            key: key.into(),
            ticket: ticket.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(&world.conn)
            .put_picture(PR, key, NOW, &serde_json::to_string(&picture).unwrap())
            .unwrap();
        PullRequest::first_seen(&mut world.ctx(NOW), key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    }
    keep::Keep::on(&world.conn)
        .note_put(autofix::HELD_BY, "orders#2", "you before")
        .unwrap();
    world
        .conn
        .write(|tx| tx.exec("UPDATE pictures SET facts = '{' WHERE key = 'orders#2'", []))
        .unwrap();
    let state_dir = world.state_dir.clone();

    let (marked, said) =
        log::captured(|| Held::marked(&mut world.ctx(NOW), &state_dir, None).map_err(|w| w.line));

    let mark = |key: &str| world.note(autofix::HELD_BY, key);
    assert_eq!(mark("orders#1").as_deref(), Some("ORD-1 and ORD-3"));
    assert_eq!(mark("orders#2").as_deref(), Some("you before"));
    assert_eq!(mark("orders#3").as_deref(), Some("ORD-1 and ORD-3"));
    assert_eq!(marked, Ok(()));
    assert!(
        said.len() == 1 && said[0].starts_with("orders#2: "),
        "{said:?}"
    );
}

#[test]
fn marks_stay_as_they_are_while_the_sessions_cannot_be_read() {
    let picture = Picture {
        ticket: "ORD-5".parse().ok(),
        ..crate::world::picture()
    };
    let mut world = World::holding("mark-unread", Pr::Fixing, picture);
    keep::Keep::on(&world.conn)
        .note_put(autofix::HELD_BY, KEY, "you before")
        .unwrap();
    TestSessions::damaged_running(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();
    let state_dir = world.state_dir.clone();

    assert!(Held::marked(&mut world.ctx(NOW), &state_dir, None).is_err());

    assert_eq!(
        world.note(autofix::HELD_BY, KEY).as_deref(),
        Some("you before")
    );
}

#[test]
fn a_folder_that_cannot_be_read_leaves_the_marks_of_other_repos_to_be_made() {
    let other = "shop#9";
    let mut world = World::holding("mark-folder-unread", Pr::Fixing, crate::world::picture());
    world.pr_at(other, Pr::Fixing, crate::world::picture());
    let kept = keep::Keep::on(&world.conn);
    kept.note_put(autofix::HELD_BY, KEY, "you before").unwrap();
    kept.note_put(autofix::CLAIMED, other, "a terminal")
        .unwrap();
    TestSessions::yours(&world.folder, "hand").unwrap();
    let mut git = asked_once_for_a_folder_of_orders();
    git.expect_current_branch().return_const(None);
    git.expect_rebasing_branches()
        .returning(|_| Err(Failed::Said("Permission denied".into())));
    let state_dir = world.state_dir.clone();

    Held::marked(&mut world.ctx(NOW), &state_dir, Some(&git)).unwrap();

    assert_eq!(
        world.note(autofix::HELD_BY, KEY).as_deref(),
        Some("you before")
    );
    assert_eq!(
        world.note(autofix::HELD_BY, other).as_deref(),
        Some("a terminal")
    );
}

#[test]
fn a_claim_of_a_damaged_session_that_ended_is_cleared_also_while_its_program_still_closes() {
    let mut world = World::holding("claim-ended-unread", Pr::Fixing, crate::world::picture());
    keep::Keep::on(&world.conn)
        .note_put(autofix::CLAIMED, KEY, "fix-shop-9")
        .unwrap();
    TestSessions::yours(&world.folder, "fix-shop-9").unwrap();
    TestSessions::damaged_ended(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();
    let state_dir = world.state_dir.clone();

    Held::marked(&mut world.ctx(NOW), &state_dir, None).unwrap();

    assert_eq!(world.note(autofix::CLAIMED, KEY), None);
}

#[test]
fn a_claim_of_a_damaged_session_that_runs_stays() {
    let mut world = World::holding("claim-unread", Pr::Fixing, crate::world::picture());
    keep::Keep::on(&world.conn)
        .note_put(autofix::CLAIMED, KEY, "fix-shop-9")
        .unwrap();
    TestSessions::damaged_running(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();
    let state_dir = world.state_dir.clone();

    assert!(Held::marked(&mut world.ctx(NOW), &state_dir, None).is_err());

    assert_eq!(
        world.note(autofix::CLAIMED, KEY).as_deref(),
        Some("fix-shop-9")
    );
}
