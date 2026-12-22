use super::*;

#[test]
fn a_comment_of_the_same_run_is_posted_already_and_one_of_another_run_is_not() {
    let left = Left::read(r#"{"id":"7001","run":1700}"#);
    assert!(left.is_of(1700));
    assert!(!left.is_of(1800));
}

#[test]
fn a_bare_id_is_a_comment_of_no_run_and_a_pass_with_no_run_repeats_nothing() {
    let left = Left::read("7001");
    assert_eq!(left.id, "7001");
    assert!(!left.is_of(0) && !left.is_of(1700));
}

#[test]
fn the_record_reads_back_what_was_written() {
    let left = Left::read(
        &Left {
            id: "7002".into(),
            run: 42,
        }
        .text(),
    );
    assert_eq!((left.id.as_str(), left.run), ("7002", 42));
}

mod once_per_head_and_check {
    use super::*;
    use crate::prautoset::PrAutoSet;
    use crate::sessionworld::{World, KEY, RENAMED};
    use prw_core::table::Who;
    use prw_pr::picture::{Checks, FailedCheck, MainDiff};
    use prw_store::pass::PassEvent;

    const HEAD: &str = "abc1230";
    const NEXT_HEAD: &str = "def4560";

    fn world(name: &str) -> World {
        let mut world = World::new(name);
        world.watched();
        world.opened();
        world
    }

    fn failing(world: &World, head: &str, names: &[&str]) {
        failing_on(world, KEY, head, names);
    }

    fn failing_on(world: &World, key: &str, head: &str, names: &[&str]) {
        let rows: Vec<FailedCheck> = names
            .iter()
            .map(|name| FailedCheck {
                name: (*name).into(),
                ..FailedCheck::default()
            })
            .collect();
        world.picture(&Picture {
            key: key.into(),
            head: head.parse().ok(),
            checks: Checks {
                failing: u32::try_from(rows.len()).unwrap(),
                rows,
                total: 3,
                ..Checks::default()
            },
            ..Picture::default()
        });
    }

    fn conflicting(world: &World, conflicts: bool) {
        world.picture(&Picture {
            key: KEY.into(),
            head: HEAD.parse().ok(),
            main_diff: MainDiff {
                conflicts,
                ..MainDiff::default()
            },
            ..Picture::default()
        });
    }

    fn state(world: &mut World) -> Option<String> {
        state_of(world, KEY)
    }

    fn state_of(world: &mut World, key: &str) -> Option<String> {
        world.ctx(|_, _, _, ctx| ReviewPass::of(key).state(ctx).unwrap())
    }

    fn queues(world: &mut World) -> bool {
        queues_on(world, KEY)
    }

    fn queues_on(world: &mut World, key: &str) -> bool {
        world.ctx(|state_dir, _, _, ctx| Kind::look(ctx, state_dir).unwrap());
        state_of(world, key).as_deref() == Some("queued")
    }

    fn start(world: &mut World) {
        world.ctx(|_, _, _, ctx| {
            ReviewPass::of(KEY)
                .advance(ctx, PassEvent::Start, Who::App)
                .unwrap();
        });
    }

    fn runs(world: &mut World) {
        start(world);
        ends(world);
    }

    fn ends(world: &mut World) {
        world.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.advance(ctx, PassEvent::Done, Who::Session("s1"))
                .unwrap();
            pass.ended_on(ctx, HEAD).unwrap();
        });
    }

    fn drops(world: &mut World) {
        world.ctx(|_, _, _, ctx| Act::drop_queued(ctx, KEY).unwrap());
        assert_ne!(state(world).as_deref(), Some("queued"));
    }

    fn passes(world: &mut World, looks: &[&[&str]]) -> usize {
        looks
            .iter()
            .filter(|names| {
                failing(world, HEAD, names);
                let queued = queues(world);
                if queued {
                    runs(world);
                }
                queued
            })
            .count()
    }

    #[test]
    fn a_check_that_turns_green_and_red_again_beside_another_gets_no_second_pass() {
        let mut world = world("two-checks");
        let both: &[&str] = &["build", "unit tests"];
        assert_eq!(passes(&mut world, &[both, &["build"], both]), 1);
        assert_eq!(passes(&mut world, &[&[], &["unit tests"]]), 0);
    }

    #[test]
    fn a_new_failing_check_at_the_head_gets_one_pass_and_no_part_of_the_list_another() {
        let mut world = world("third-check");
        assert_eq!(
            passes(&mut world, &[&["build", "lint"], &["lint", "test"]]),
            2
        );
        let parts: [&[&str]; 7] = [
            &["build"],
            &["lint"],
            &["test"],
            &["build", "lint"],
            &["build", "test"],
            &["lint", "test"],
            &["build", "lint", "test"],
        ];
        assert_eq!(passes(&mut world, &parts), 0);
    }

    #[test]
    fn the_same_check_failing_at_a_new_head_gets_one_pass() {
        let mut world = world("new-head");
        failing(&world, HEAD, &["build"]);
        assert!(queues(&mut world));
        runs(&mut world);

        failing(&world, NEXT_HEAD, &["build"]);
        assert!(queues(&mut world));
        runs(&mut world);
        assert!(!queues(&mut world));
    }

    #[test]
    fn a_check_looked_into_gets_no_second_pass_after_its_repo_gets_a_new_short_name() {
        let mut world = world("renamed");
        failing(&world, HEAD, &["build"]);
        assert!(queues(&mut world));
        runs(&mut world);

        world.repo_gets_a_new_short_name();

        failing_on(&world, RENAMED, HEAD, &["build"]);
        assert!(!queues_on(&mut world, RENAMED));
        failing_on(&world, RENAMED, NEXT_HEAD, &["build"]);
        assert!(queues_on(&mut world, RENAMED));
    }

    #[test]
    fn a_check_name_with_a_comma_gets_one_pass() {
        let mut world = world("comma");
        failing(&world, HEAD, &["test (linux, stable)", "build"]);
        assert!(queues(&mut world));
        runs(&mut world);
        assert!(!queues(&mut world));
        failing(&world, HEAD, &["test (linux, stable)"]);
        assert!(!queues(&mut world));
    }

    #[test]
    fn a_checks_pass_dropped_before_it_started_is_queued_when_the_check_fails_again() {
        let mut world = world("dropped-checks");
        failing(&world, HEAD, &["build"]);
        assert!(queues(&mut world));
        failing(&world, HEAD, &[]);
        drops(&mut world);

        failing(&world, HEAD, &["build"]);
        assert!(queues(&mut world));
    }

    #[test]
    fn a_dropped_pass_leaves_the_checks_an_earlier_pass_looked_into() {
        let mut world = world("dropped-second");
        failing(&world, HEAD, &["build"]);
        assert!(queues(&mut world));
        runs(&mut world);
        failing(&world, HEAD, &["build", "lint"]);
        assert!(queues(&mut world));
        failing(&world, HEAD, &["build"]);
        drops(&mut world);

        assert!(!queues(&mut world));
        failing(&world, HEAD, &["build", "lint"]);
        assert!(queues(&mut world));
    }

    #[test]
    fn a_conflict_pass_dropped_before_it_started_is_queued_when_the_conflict_is_back() {
        let mut world = world("dropped-conflict");
        conflicting(&world, true);
        assert!(queues(&mut world));
        conflicting(&world, false);
        drops(&mut world);

        conflicting(&world, true);
        assert!(queues(&mut world));
        runs(&mut world);
        assert!(!queues(&mut world));
    }

    fn auto_review(world: &mut World, on: bool) {
        world.ctx(|state_dir, _, _, ctx| {
            PrAutoSet {
                key: KEY,
                author: "",
                mine: false,
            }
            .set(ctx, state_dir, on)
            .unwrap();
        });
    }

    fn follows_the_switch(world: &mut World) {
        assert!(queues(world));
        auto_review(world, false);
        assert_ne!(state(world).as_deref(), Some("queued"));
        assert!(!queues(world));
        auto_review(world, true);
        assert!(queues(world));
    }

    #[test]
    fn a_failing_check_gets_no_pass_while_auto_review_is_off_for_its_pr() {
        let mut world = world("off-checks");
        failing(&world, HEAD, &["build"]);
        follows_the_switch(&mut world);

        auto_review(&mut world, false);
        failing(&world, NEXT_HEAD, &["build"]);
        assert!(!queues(&mut world));
    }

    #[test]
    fn a_conflict_gets_no_pass_while_auto_review_is_off_for_its_pr() {
        let mut world = world("off-conflict");
        conflicting(&world, true);
        follows_the_switch(&mut world);
    }

    #[test]
    fn a_paused_pass_that_is_dropped_did_not_look_into_its_check() {
        let mut world = world("dropped-paused");
        failing(&world, HEAD, &["build"]);
        assert!(queues(&mut world));
        start(&mut world);
        world.ctx(|_, _, _, ctx| {
            ReviewPass::of(KEY)
                .advance(ctx, PassEvent::Pause, Who::App)
                .unwrap();
        });
        drops(&mut world);
        assert!(queues(&mut world));
    }

    #[test]
    fn a_pass_that_started_is_not_queued_again_when_its_check_turns_green_and_red() {
        let mut world = world("started");
        failing(&world, HEAD, &["build"]);
        assert!(queues(&mut world));
        start(&mut world);
        failing(&world, HEAD, &[]);
        assert!(!queues(&mut world));
        failing(&world, HEAD, &["build"]);
        assert!(!queues(&mut world));
        ends(&mut world);
        assert!(!queues(&mut world));
    }
}

#[test]
fn the_checks_words_say_when_a_check_is_flaky_or_slower_and_forbid_splitting_the_pr() {
    let words = (CHECKS.words)("orders", "167");
    for rule in [
        "flaky only when one commit went red, then green",
        "\"slower since <commit>\" with the numbers, never flaky",
        "Never suggest splitting the PR or moving a failing test out of the required job",
    ] {
        assert!(words.contains(rule), "{rule}: {words}");
    }
}
