use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;

use crate::engine::PR;
use crate::event::PrEvent;
use crate::picture::Picture;

use super::*;

const KEY: &str = "acme-orders#171";
const HEAD: &str = "def5678abc";
const BEGAN: i64 = 1_000_000;

fn read_again(name: &str, state: Pr, scene: impl FnOnce(&mut Picture), world: &World) -> Found<Pr> {
    read_with(name, state, scene, |pr, ctx| world.reread(pr, ctx))
}

fn before_again(
    name: &str,
    state: Pr,
    scene: impl FnOnce(&mut Picture),
    world: &World,
) -> Found<Pr> {
    read_with(name, state, scene, |pr, ctx| {
        world.before_your_call(pr, ctx)
    })
}

fn read_with(
    name: &str,
    state: Pr,
    scene: impl FnOnce(&mut Picture),
    read: impl FnOnce(&PullRequest, &Ctx) -> Result<Found<Pr>, Failure>,
) -> Found<Pr> {
    let path = std::env::temp_dir().join(format!("prw-reread-{}-{name}", std::process::id()));
    let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let mut events = vec![("seen_draft", "check"), ("new_head", "app")];
    if state != Pr::InReview {
        events.push((PrEvent::entering(state).as_str(), "app"));
    }
    for (event, by) in events {
        let call = Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut conn, &reg, BEGAN).unwrap();
    }
    let mut picture = Picture {
        key: KEY.into(),
        mine: true,
        head: HEAD.parse().ok(),
        ..Picture::default()
    };
    scene(&mut picture);
    let facts = serde_json::to_string(&picture).unwrap();
    keep::Keep::on(&conn)
        .put_picture(PR, KEY, BEGAN, &facts)
        .unwrap();
    let state_dir = prw_types::statedir::StateDir::new(&path);
    let ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: BEGAN + 100 * 60,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: prw_store::check::AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: prw_store::check::AutoBranch {
            merge: false,
            rebase: false,
        },
        pictures: crate::pictureshelf::PictureShelf::new(),
    };
    let pr = PullRequest::load(&ctx, KEY).unwrap();
    let found = read(&pr, &ctx).unwrap();
    drop(std::fs::remove_dir_all(path));
    found
}

fn findings(picture: &mut Picture) {
    picture.findings = 1;
}

fn nothing_open(picture: &mut Picture) {
    picture.reviews.push(crate::picture::Review {
        mine: true,
        head: HEAD.parse().ok(),
        ..crate::picture::Review::default()
    });
}

fn alive() -> World {
    World {
        owner_alive: true,
        owner_began: true,
        folder_head: Some(HEAD.into()),
        ..World::default()
    }
}

fn died() -> World {
    World {
        owner_began: true,
        ..World::default()
    }
}

#[test]
fn fixing_whose_fix_session_never_began_goes_to_your_call_with_the_reason() {
    let found = read_again("never", Pr::Fixing, findings, &World::default());
    assert_eq!(found.to, Some(Pr::YourCall));
    assert!(found.words.contains("no fix session lives (none started)"));
}

#[test]
fn a_living_owner_at_limit_goes_to_your_call_not_githubs_pick() {
    let found = read_again("living", Pr::Fixing, nothing_open, &alive());
    assert_eq!(found.to, Some(Pr::YourCall));
    assert!(
        found.words.contains("GitHub says Waits for approval"),
        "{}",
        found.words
    );
}

#[test]
fn pushing_past_its_limit_takes_the_fresh_pick() {
    let found = read_again("pushing", Pr::Pushing, |_| {}, &World::default());
    assert_eq!(found.to, Some(Pr::InReview));
    assert!(found.words.contains("GitHub says In review"));
}

#[test]
fn case_2_behind_main_names_the_idle_fix_session_in_its_folder_and_moves_to_your_call() {
    let world = World {
        in_folder: Some("fix session f-3".into()),
        ..World::default()
    };
    let found = read_again(
        "case2",
        Pr::BehindMain,
        |p| p.main_diff.behind_main = true,
        &world,
    );
    assert_eq!(found.to, Some(Pr::YourCall));
    assert_eq!(found.words, "fix session f-3 is in its folder");
}

#[test]
fn case_3_fixing_with_only_the_conflict_session_says_no_fix_session_lives() {
    let world = World {
        in_folder: Some("conflict session c-12".into()),
        ..died()
    };
    let found = read_again("case3", Pr::Fixing, findings, &world);
    assert_eq!(found.to, Some(Pr::YourCall));
    assert!(found.words.starts_with("no fix session lives, "));
    assert!(found
        .words
        .contains("conflict session c-12 is in its folder"));
}

#[test]
fn case_4_names_the_stopped_rebase_head_and_github_s_head() {
    let world = World {
        stopped_from: Some("abc1234xyz".into()),
        unsaved: 2,
        ..World::default()
    };
    let found = read_again(
        "case4",
        Pr::BehindMain,
        |p| p.main_diff.behind_main = true,
        &world,
    );
    assert!(found
        .words
        .contains("a rebase is stopped there from abc1234, GitHub's head is def5678"));
    assert!(found.words.contains("2 unsaved files"));
}

#[test]
fn case_5_a_world_that_agrees_at_limit_moves_to_your_call() {
    let found = read_again("case5", Pr::Fixing, findings, &alive());
    assert_eq!(found.to, Some(Pr::YourCall));
    assert_eq!(found.words, "the world agrees");
}

#[test]
fn case_6_a_clean_folder_at_the_pushed_head_with_a_finding_open_says_github_still_says_fixing() {
    let world = World {
        folder_head: Some(HEAD.into()),
        ..died()
    };
    let found = read_again("case6", Pr::Fixing, findings, &world);
    assert_eq!(found.to, Some(Pr::YourCall));
    assert_eq!(
        found.words,
        "no fix session lives, GitHub still says Fixing"
    );
}

#[test]
fn case_1_and_7_a_stopped_rebase_on_the_way_to_your_call_is_its_reason() {
    let world = World {
        stopped_from: Some("abc0000111".into()),
        owner_began: true,
        ..World::default()
    };
    let found = before_again("before-stopped", Pr::Fixing, findings, &world);
    assert_eq!(found.to, Some(Pr::YourCall));
    assert!(
        found
            .words
            .contains("a rebase is stopped there from abc0000"),
        "{}",
        found.words
    );
}

#[test]
fn before_your_call_a_living_owner_keeps_the_pr() {
    let found = before_again("before-alive", Pr::Fixing, findings, &alive());
    assert_eq!(found.to, None);
}

#[test]
fn before_your_call_github_s_other_state_is_taken_instead() {
    let found = before_again(
        "before-other",
        Pr::Fixing,
        |p| p.main_diff.behind_main = true,
        &died(),
    );
    assert_eq!(found.to, Some(Pr::BehindMain));
}

#[test]
fn what_the_read_found_is_kept_for_the_stay_it_was_read_in_alone() {
    let path = std::env::temp_dir().join(format!("prw-reread-note-{}", std::process::id()));
    let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
    assert_eq!(Reread::said(&conn, PR, KEY, BEGAN), None);
    Reread::keep(&mut conn, PR, KEY, BEGAN, "the world agrees").unwrap();
    assert_eq!(
        Reread::said(&conn, PR, KEY, BEGAN).as_deref(),
        Some("the world agrees")
    );
    assert_eq!(Reread::said(&conn, PR, KEY, BEGAN + 1), None);
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn the_note_of_one_table_is_not_the_note_of_another() {
    let path = std::env::temp_dir().join(format!("prw-reread-tables-{}", std::process::id()));
    let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
    Reread::keep(&mut conn, "pass", KEY, BEGAN, "its session ended").unwrap();
    Reread::keep(&mut conn, PR, KEY, BEGAN, "the world agrees").unwrap();
    assert_eq!(
        Reread::said(&conn, "pass", KEY, BEGAN).as_deref(),
        Some("its session ended")
    );
    assert_eq!(
        Reread::said(&conn, PR, KEY, BEGAN).as_deref(),
        Some("the world agrees")
    );
    assert_eq!(Reread::said(&conn, "step", KEY, BEGAN), None);
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn a_read_that_led_to_a_look_says_so_and_says_its_words_alone() {
    let path = std::env::temp_dir().join(format!("prw-reread-looking-{}", std::process::id()));
    let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
    Reread::keep(&mut conn, PR, KEY, BEGAN, "the world agrees").unwrap();
    assert_eq!(
        Reread::read(&conn, PR, KEY, BEGAN),
        Some(("the world agrees".into(), false))
    );
    Reread::keep_looking(&mut conn, PR, KEY, BEGAN, "no fix session lives").unwrap();
    assert_eq!(
        Reread::read(&conn, PR, KEY, BEGAN),
        Some(("no fix session lives".into(), true))
    );
    assert_eq!(
        Reread::said(&conn, PR, KEY, BEGAN).as_deref(),
        Some("no fix session lives")
    );
    drop(std::fs::remove_dir_all(path));
}

#[test]
fn behind_main_on_an_unsure_read_takes_no_pick() {
    let found = read_again(
        "unsure",
        Pr::BehindMain,
        |p| {
            nothing_open(p);
            p.flags.unsure = true;
        },
        &died(),
    );
    assert_eq!(found.to, Some(Pr::YourCall));
    assert!(found
        .words
        .contains("GitHub has not answered on conflicts yet"));
}

#[test]
fn a_change_whose_session_is_gone_is_your_call_at_the_limit() {
    let gone = World {
        owner_began: true,
        ..World::default()
    };
    let found = read_again("lost-change", Pr::Reworking, |_| {}, &gone);
    assert_eq!(found.to, Some(Pr::YourCall));
}

#[test]
fn without_a_head_reread_and_before_your_call_still_move() {
    let before = before_again(
        "no-head-before",
        Pr::Fixing,
        |p| {
            p.head = None;
            findings(p);
        },
        &died(),
    );
    assert_eq!(before.to, Some(Pr::YourCall));

    let never = read_again(
        "no-head-never",
        Pr::Fixing,
        |p| {
            p.head = None;
            findings(p);
        },
        &World::default(),
    );
    assert_eq!(never.to, Some(Pr::YourCall));

    let picked = read_again(
        "no-head-pick",
        Pr::Fixing,
        |p| {
            p.head = None;
            p.main_diff.behind_main = true;
        },
        &died(),
    );
    assert_eq!(picked.to, Some(Pr::BehindMain));
}
