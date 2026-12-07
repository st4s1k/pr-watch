use prw_pr::items::{ItemRow, DETAIL};
use prw_pr::moves::WHAT;
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_store::keep;

use crate::world::{picture, Mocks, World, KEY, NOW};

use super::*;

const URL: &str = "https://github.com/acme/orders/pull/167#discussion_r1";
const OLD: &str = "Grants return GRANTED or ALREADY_GRANTED";
const NEW: &str = "Grants return a boolean";

fn thread(id: &str, body: &str) -> Thread {
    Thread {
        id: id.into(),
        by: "ann".into(),
        body: body.into(),
        url: URL.into(),
        ..Thread::default()
    }
}

fn holding(name: &str, threads: Vec<Thread>, resolved: Vec<Thread>) -> World {
    let picture = Picture {
        threads,
        resolved_threads: resolved,
        ..picture()
    };
    let world = World::holding(name, Pr::InReview, picture);
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    world
}

fn resolved_ask(name: &str) -> World {
    holding(
        name,
        Vec::new(),
        vec![thread("t-9", "Please fix the commit message")],
    )
}

fn head_says(message: &'static str) -> Mocks {
    let mut mocks = Mocks::default();
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks
        .git
        .expect_message()
        .withf(|_, rev| rev == "aaaa111")
        .returning(move |_, _| Ok(message.into()));
    mocks
}

fn never_read() -> Mocks {
    let mut mocks = Mocks::default();
    mocks.git.expect_fetch().never();
    mocks.git.expect_message().never();
    mocks
}

fn checked(world: &mut World, mocks: &Mocks) {
    let state_dir = world.state_dir.clone();
    let asks = MessageAsks {
        state_dir: &state_dir,
        git: &mocks.git,
        branches: &mocks.branches,
        sessions: &mocks.sessions,
    };
    asks.run(&mut world.ctx(NOW)).unwrap();
}

fn changes(world: &mut World) -> Vec<String> {
    ItemRow::list(&world.ctx(NOW), KEY)
        .unwrap()
        .into_iter()
        .filter(|row| row.kind == "change")
        .map(|row| row.item)
        .collect()
}

fn kept_head(world: &World, message: &str) {
    keep::Keep::on(&world.conn)
        .note_put(ASK_SEEN, &format!("{KEY}/t-9"), message)
        .unwrap();
}

#[test]
fn a_resolved_unmet_message_ask_hands_one_change_with_the_link_and_message() {
    let mut world = resolved_ask("unmet");
    kept_head(&world, OLD);
    checked(&mut world, &head_says(OLD));
    assert_eq!(changes(&mut world), ["h1"]);
    let what = world.note(WHAT, &format!("{KEY}/h1")).unwrap();
    assert!(
        what.contains(OLD) && what.contains("--message-file"),
        "{what}"
    );
    let detail = world.note(DETAIL, &format!("{KEY}/h1")).unwrap();
    assert!(detail.contains(URL), "{detail}");
}

#[test]
fn a_head_message_that_differs_hands_nothing() {
    let mut world = resolved_ask("met");
    kept_head(&world, OLD);
    checked(&mut world, &head_says(NEW));
    assert_eq!(changes(&mut world), Vec::<String>::new());
}

#[test]
fn a_second_check_hands_nothing_more() {
    let mut world = resolved_ask("twice");
    checked(&mut world, &head_says(OLD));
    checked(&mut world, &never_read());
    assert_eq!(changes(&mut world), ["h1"]);
}

#[test]
fn a_thread_with_no_such_ask_hands_nothing_and_reads_no_message() {
    let mut world = holding(
        "no-ask",
        Vec::new(),
        vec![thread("t-9", "Move the enum to its own file")],
    );
    checked(&mut world, &never_read());
    assert_eq!(changes(&mut world), Vec::<String>::new());
}

#[test]
fn a_resolved_ask_with_no_kept_message_counts_as_not_met() {
    let mut world = resolved_ask("no-kept");
    checked(&mut world, &head_says(OLD));
    assert_eq!(changes(&mut world), ["h1"]);
}

#[test]
fn an_open_ask_keeps_the_heads_message_and_hands_nothing() {
    let mut world = holding(
        "open",
        vec![thread("t-9", "Please fix the commit message")],
        Vec::new(),
    );
    checked(&mut world, &head_says(OLD));
    assert_eq!(changes(&mut world), Vec::<String>::new());
    let kept = world.note(ASK_SEEN, &format!("{KEY}/t-9"));
    assert_eq!(kept.as_deref(), Some(OLD));
    checked(&mut world, &never_read());
}

#[test]
fn an_ask_the_session_kept_as_is_hands_nothing() {
    let mut world = resolved_ask("kept-as-is");
    keep::Keep::on(&world.conn)
        .note_put("said", &format!("{KEY}/t-9"), "not changed: it stays")
        .unwrap();
    checked(&mut world, &never_read());
    assert_eq!(changes(&mut world), Vec::<String>::new());
}
