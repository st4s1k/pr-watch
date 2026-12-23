use prw_pr::engine::PR;
use prw_pr::fact::{Fact, CALLED_FOR};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_store::door::{Kept, ParkedLine};
use prw_types::clock;

use crate::world::{picture, send_pass, Mocks, World, BRANCH, KEY, NOW};

use super::*;

#[test]
fn an_old_parked_line_is_unparked() {
    let mut world = World::new("old-park");
    world.pr(KEY, Pr::BehindMain, picture("old"));
    let line = "no move in 30 minutes: parked";
    ParkedLine {
        tbl: PR,
        key: KEY,
        line,
    }
    .park(&mut world.conn)
    .unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };
    reread.each(&mut world.ctx(NOW), KEY).unwrap();
    assert!(!Kept::read(&world.conn, PR, KEY).unwrap().unwrap().parked);
}

#[test]
fn reread_over_twenty_prs_takes_no_settings_stats() {
    let mut world = World::new("reread-stats");
    let mut found = Vec::new();
    for n in 1..=20 {
        let key = format!("orders#{n}");
        let mut pic = picture(&format!("head{n:02}"));
        pic.key = key.clone();
        world.pr(&key, Pr::BehindMain, pic.clone());
        found.push(pic);
    }
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };
    let mut ctx = world.ctx(NOW);
    let mut round = ctx.round(&[], &[], &mut found);

    let before = prw_core::configkept::ConfigKept::stats();
    reread.run(&mut round);
    assert_eq!(prw_core::configkept::ConfigKept::stats() - before, 0);
}

fn in_review_with_a_folder(name: &str, pass_events: &[(&str, &str)]) -> World {
    let mut world = World::new(name);
    world
        .reg
        .add(prw_core::state::table_of::<prw_store::pass::Pass>());
    world.pr(KEY, Pr::InReview, picture("old"));
    send_pass(&mut world.conn, KEY, pass_events, NOW);
    let pr_key: PrKey = KEY.parse().unwrap();
    std::fs::create_dir_all(world.state_dir.pr_worktree(&pr_key)).unwrap();
    world
}

fn reread_while_press_lands(
    name: &str,
    initial_pass: &[(&str, &str)],
    press: impl Fn(&mut prw_store::store::Db) + Send + Sync + 'static,
) -> (String, Option<String>) {
    let mut world = in_review_with_a_folder(name, initial_pass);
    let db_path = world.state_dir.db();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing_from().returning(move |_| {
        let mut other = prw_store::store::open(&db_path).unwrap();
        press(&mut other);
        None
    });
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };
    reread.each(&mut world.ctx(NOW + 15 * 60), KEY).unwrap();
    let pr_state = Kept::read(&world.conn, PR, KEY).unwrap().unwrap().state;
    let pass_state = Kept::read(&world.conn, prw_pr::engine::PASS, KEY)
        .unwrap()
        .map(|kept| kept.state);
    (pr_state, pass_state)
}

#[test]
fn a_pr_whose_review_runs_past_10_minutes_stays_in_review() {
    let running = [("queue", "app"), ("start", "app")];
    let mut world = in_review_with_a_folder("review-runs-long", &running);
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing_from().never();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };

    reread.each(&mut world.ctx(NOW + 15 * 60), KEY).unwrap();

    let kept = Kept::read(&world.conn, PR, KEY).unwrap().unwrap();
    assert_eq!(kept.state, "in_review");
    assert_eq!(Said::said(&world.conn, PR, KEY, kept.since), None);
}

#[test]
fn reread_leaves_pr_in_review_when_resume_lands_mid_check() {
    let (pr_state, pass_state) = reread_while_press_lands(
        "reread-resume-race",
        &[("queue", "app"), ("start", "app"), ("stop", "you")],
        |other| send_pass(other, KEY, &[("again", "app")], NOW + 15 * 60),
    );
    assert_eq!(pr_state, Pr::InReview.id());
    assert_eq!(pass_state.as_deref(), Some("running"));
}

#[test]
fn reread_leaves_pr_in_review_when_stop_lands_mid_check() {
    let (pr_state, pass_state) = reread_while_press_lands(
        "reread-stop-race",
        &[
            ("queue", "app"),
            ("start", "app"),
            ("end", "session:review"),
        ],
        |other| send_pass(other, KEY, &[("stop", "you")], NOW + 15 * 60),
    );
    assert_eq!(pr_state, Pr::InReview.id());
    assert_eq!(pass_state.as_deref(), Some("ended"));
}

#[test]
fn reread_leaves_pr_in_review_when_review_now_lands_mid_check() {
    let (pr_state, pass_state) = reread_while_press_lands("reread-now-race", &[], |other| {
        send_pass(other, KEY, &[("queue", "app")], NOW + 15 * 60);
    });
    assert_eq!(pr_state, Pr::InReview.id());
    assert_eq!(pass_state.as_deref(), Some("queued"));
}

#[test]
fn a_conflict_past_its_limit_goes_to_your_call_and_notes_what_for() {
    let mut world = World::new("conflict-limit");
    let mut conflicted = picture("old");
    conflicted.main_diff.conflicts = true;
    world.pr(KEY, Pr::ConflictsWithMain, conflicted);
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };
    let late = NOW + 10 * 24 * 3600;

    reread.each(&mut world.ctx(late), KEY).unwrap();

    let kept = Kept::read(&world.conn, PR, KEY).unwrap().unwrap();
    assert_eq!(kept.state, Pr::YourCall.id());
    assert_eq!(
        Fact::noted(&world.conn, CALLED_FOR, KEY, kept.since),
        Ok(Some(Fact::Conflicts))
    );
}

#[test]
fn a_merge_that_waits_for_the_working_hours_is_not_read_again_before_its_limit_inside_them() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let mut world = World::new("merging-at-night");
    let config = serde_json::json!({
        "me": "me",
        "notifications": false,
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
    });
    std::fs::write(world.state_dir.config(), config.to_string()).unwrap();
    let approved = Picture {
        branch: BRANCH.into(),
        ..Picture::approved_at("a000167")
    };
    world.pr(KEY, Pr::Merging, approved);
    let since = Kept::read(&world.conn, PR, KEY).unwrap().unwrap().since;
    let midnight = NOW - NOW.rem_euclid(clock::DAY);
    let night = midnight + 22 * 3600;
    let morning = midnight + clock::DAY + 8 * 3600 + 5 * 60;
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };

    let states = [night, morning].map(|now| {
        let mut ctx = world.ctx(now);
        ctx.auto_branch.merge = true;
        reread.each(&mut ctx, KEY).unwrap();
        world.state(KEY)
    });

    assert_eq!(states, [Pr::Merging, Pr::Merging]);
    assert_eq!(Said::said(&world.conn, PR, KEY, since), None);
}

const LIMIT: i64 = 10 * 60;

fn cut_at(state: Pr, now: i64) -> (Pr, String) {
    let mut world = World::new("cut");
    world.pr(KEY, state, picture("old"));
    let pr: PrKey = KEY.parse().unwrap();
    CutRead {
        pr: pr.clone(),
        why: "100 of 2100 nodes".into(),
    }
    .keep(&world.conn)
    .unwrap();
    let mocks = Mocks::default();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };
    let mut ctx = world.ctx(now);
    let mut found = Vec::new();
    let cut_prs = [pr];
    let mut round = ctx.round(&[], &[], &mut found);
    round.cut_prs = &cut_prs;
    reread.run(&mut round);
    let why = Kept::read(&world.conn, PR, KEY).unwrap().unwrap().why;
    (world.state(KEY), why)
}

#[test]
fn a_merging_pr_never_read_whole_goes_to_your_call_past_its_limit_with_the_reason() {
    assert_eq!(cut_at(Pr::Merging, NOW + LIMIT).0, Pr::Merging);
    let (state, why) = cut_at(Pr::Merging, NOW + LIMIT + 60);
    assert_eq!(state, Pr::YourCall);
    assert_eq!(
        why,
        "GitHub's answer on this PR is never whole: 100 of 2100 nodes"
    );
}

#[test]
fn a_pr_not_read_whole_in_any_other_state_than_merging_is_not_moved() {
    let late = NOW + 10 * clock::DAY;
    for state in [Pr::InReview, Pr::BehindMain, Pr::CheckFailing, Pr::Pushing] {
        assert_eq!(cut_at(state, late), (state, "set up".to_string()));
    }
}

#[test]
fn a_pr_waiting_for_the_plans_reset_is_left_in_its_state_by_reread() {
    use prw_core::cli::reset::Reset;
    use prw_pr::planwait::PlanWait;

    let mut world = World::new("plan-wait-reread");
    world.pr(KEY, Pr::CheckFailing, picture("old"));
    PlanWait::keep(&world.conn, KEY, NOW + 60, Reset::Named(NOW + 4 * 3600)).unwrap();
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing_from().never();
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        parts: mocks.rebases(&state_dir),
    };

    reread.each(&mut world.ctx(NOW + 3 * 3600), KEY).unwrap();

    assert_eq!(world.state(KEY), Pr::CheckFailing);
}
