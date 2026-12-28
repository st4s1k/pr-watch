use super::paused::{discover, discover_at, open_picture, paused, read_on_github};
use super::paused::{reviewed_by_itself, session_ended, settle, Away, ID};
use crate::lock::Lock;
use crate::lockbody::StopCause;
use crate::parts::ReviewParts;
use crate::pass::ReviewPass;
use crate::sessionworld::{repo, Mocks, World, KEY, NOW};
use prw_core::config::Settings;
use prw_core::githost::{Facts, Wrote};
use prw_core::table::Who;
use prw_pr::picture::Review;
use prw_settings::prauto::PrAuto;
use prw_store::keep::Keep;
use prw_store::pass::PassEvent;

const WAITS_FOR_ITS_PR: &str =
    "The PR is a draft or on hold. The review goes on when the PR is ready.";
const PR_OVER: &str = "The PR was merged or closed during the review.";
const WAITS_FOR_A_PUSH: &str = "The review stopped early. A new push starts another review.";

fn words_of(away: Away) -> &'static str {
    match away {
        Away::Draft | Away::Held => WAITS_FOR_ITS_PR,
        Away::Closed => PR_OVER,
    }
}

fn paused_with_a_lock(mut w: World) -> World {
    paused(&mut w);
    w.locked_by(ID);
    w
}

fn second_try_queued() -> World {
    let mut w = paused_with_a_lock(reviewed_by_itself("aside-second-try"));
    session_ended(&mut w);
    settle(&mut w, NOW);
    let lock = Lock::get(&w.conn, KEY).unwrap().unwrap();
    assert_eq!(
        (lock.stop, lock.again),
        (Some(StopCause::Interrupted), true)
    );
    w
}

fn says_on_github(w: &mut World, words: &str, why: &str) {
    let bodies = w.swept_bodies();
    assert_eq!(bodies.len(), 1, "{why}: {bodies:?}");
    assert_eq!(bodies[0].lines().nth(1), Some(words), "{why}");
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none(), "{why}");
}

#[test]
fn a_paused_review_whose_pr_went_away_says_on_github_when_it_goes_on() {
    for away in Away::ALL {
        let mut w = paused_with_a_lock(reviewed_by_itself("aside-paused"));
        away.leaves(&mut w);
        w.gone_on_end();
        w.ends(ID, 1);
        discover(&mut w);
        says_on_github(&mut w, words_of(away), &format!("{away:?}"));
    }
}

#[test]
fn a_paused_review_whose_session_died_while_its_pr_was_away_says_on_github_when_it_goes_on() {
    for away in Away::ALL {
        let mut w = paused_with_a_lock(reviewed_by_itself("aside-died"));
        away.leaves(&mut w);
        session_ended(&mut w);
        settle(&mut w, NOW);
        says_on_github(&mut w, words_of(away), &format!("{away:?}"));
    }
}

#[test]
fn a_queued_second_try_whose_pr_went_away_says_on_github_when_it_goes_on() {
    for away in Away::ALL {
        let mut w = second_try_queued();
        away.leaves(&mut w);
        discover(&mut w);
        says_on_github(&mut w, words_of(away), &format!("{away:?}"));
    }
}

#[test]
fn a_review_that_nothing_starts_again_does_not_promise_to_go_on() {
    for away in [Away::Draft, Away::Held] {
        let mut w = World::new("aside-auto-off");
        w.watched();
        Keep::on(&w.conn)
            .put_switch(KEY, PrAuto::SWITCH, false)
            .unwrap();
        let mut w = paused_with_a_lock(w);
        away.leaves(&mut w);
        w.gone_on_end();
        w.ends(ID, 1);
        discover(&mut w);
        says_on_github(&mut w, WAITS_FOR_A_PUSH, &format!("{away:?}"));

        away.comes_back(&mut w);
        assert_eq!(discover_at(&mut w, NOW + 60), "ended", "{away:?}");
    }
}

#[test]
fn a_review_that_would_wait_for_your_press_does_not_promise_to_go_on() {
    let mut w = second_try_queued();
    Settings::put(
        &w.state_dir(),
        &["auto_review", "background"],
        serde_json::json!(false),
    )
    .unwrap();
    Away::Draft.leaves(&mut w);
    discover(&mut w);
    says_on_github(
        &mut w,
        "The review runner quit mid-review. A new push starts another review.",
        "background off",
    );
}

#[test]
fn a_review_of_a_commit_you_reviewed_yourself_does_not_promise_to_go_on() {
    let reviewed = |draft: bool| {
        let mut picture = open_picture();
        picture.flags.draft = draft;
        picture.reviews = vec![Review {
            by: "me".into(),
            state: "COMMENTED".into(),
            head: picture.head.clone(),
            mine: true,
            ..Review::default()
        }];
        picture
    };
    let mut w = paused_with_a_lock(reviewed_by_itself("aside-reviewed-by-you"));
    read_on_github(&mut w, reviewed(true));
    w.gone_on_end();
    w.ends(ID, 1);
    discover(&mut w);
    says_on_github(&mut w, WAITS_FOR_A_PUSH, "reviewed by you");

    read_on_github(&mut w, reviewed(false));
    assert_eq!(discover_at(&mut w, NOW + 60), "ended");
}

fn starts_with_its_lock(w: &mut World) {
    let mut mocks = Mocks::default();
    mocks.host.expect_facts().returning(|_, _| {
        Ok(Facts {
            open: true,
            head: "abc1230".parse().unwrap(),
            author: "ann".parse().unwrap(),
            base: "main".into(),
            default_branch: "main".into(),
        })
    });
    mocks
        .host
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("new-lock".into()));
    mocks
        .host
        .expect_fold_old_reviews()
        .returning(|_, _, _| Ok(()));
    w.ctx(|state_dir, sessions, programs, ctx| {
        ReviewPass::of(KEY)
            .advance(ctx, PassEvent::Start, Who::App)
            .unwrap();
        let parts = ReviewParts {
            host: Some(&mocks.host),
            ..mocks.reviews(state_dir, sessions, programs)
        };
        parts
            .session_words(&mocks.host, &parts.close())
            .start_pass(ctx, &repo(), &KEY.parse().unwrap(), ID, false)
            .unwrap();
    });
}

#[test]
fn a_review_set_aside_runs_with_a_new_lock_once_its_pr_is_ready_at_the_same_commit() {
    for away in [Away::Draft, Away::Held] {
        let mut w = second_try_queued();
        away.leaves(&mut w);
        discover(&mut w);
        assert_eq!(w.swept_bodies().len(), 1, "{away:?}");
        away.comes_back(&mut w);
        assert_eq!(discover_at(&mut w, NOW + 60), "queued", "{away:?}");

        starts_with_its_lock(&mut w);
        let lock = Lock::get(&w.conn, KEY).unwrap().unwrap();
        assert_eq!((lock.id.as_str(), lock.stop), ("new-lock", None));
        assert_eq!(lock.head, "abc1230");
    }
}
