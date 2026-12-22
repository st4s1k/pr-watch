use super::paused::event;
use super::unread::round_at;
use crate::pass::ReviewPass;
use crate::queue::Entry;
use crate::rules::pass::ByHand;
use crate::sessionworld::{World, KEY, NOW};
use crate::textpass::CHANGED;
use crate::view::CARD;
use prw_core::config::Settings;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::PrivateHead;
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep::Keep;
use prw_store::pass::PassEvent;
use prw_store::prjob::{MockJobSpawning, PrWork};
use prw_store::testhelp::TestDb;
use std::sync::Arc;

const TEAMMATES: &str = "orders#302";
const HEAD: &str = "def4560";
const DAMAGED: &str = "UPDATE pictures SET facts = '{' WHERE tbl = 'pr' AND key = ?1";

fn with_a_teammates_pr_due(name: &str) -> World {
    let mut w = World::new(name);
    w.watched();
    w.opened();
    Settings::put(
        &w.state_dir(),
        &["auto_review", "on"],
        serde_json::json!(true),
    )
    .unwrap();
    w.picture(&Picture {
        key: TEAMMATES.into(),
        head: HEAD.parse().ok(),
        author: "ann".into(),
        ..Picture::default()
    });
    w.ctx(|_, _, _, ctx| {
        PullRequest::first_seen(ctx, TEAMMATES, PrEvent::SeenOpen, Pr::WaitsForApproval).unwrap();
    });
    w
}

fn starts_the_teammates_review(w: &mut World) {
    w.reg.run_jobs_on(Arc::new(MockJobSpawning::starts_once(
        TEAMMATES,
        PrWork::Review { resuming: false },
    )));
}

fn starts_nothing(w: &mut World) {
    w.reg
        .run_jobs_on(Arc::new(MockJobSpawning::runs("orders#399")));
}

fn state(w: &mut World, key: &str) -> Option<String> {
    w.ctx(|_, _, _, ctx| ReviewPass::of(key).state(ctx).unwrap())
}

fn card(w: &World, key: &str) -> Option<serde_json::Value> {
    let card = Keep::on(&w.conn).note_get(CARD, key).unwrap()?;
    Some(serde_json::from_str(&card).unwrap())
}

fn edited_since_its_review(w: &World, key: &str, head: &str) {
    let read = serde_json::json!({"head": head, "print": "before the edit"});
    Keep::on(&w.conn)
        .note_put("text-read", key, &read.to_string())
        .unwrap();
    PrivateHead::set(&w.conn, key, head).unwrap();
}

fn lines_with<'a>(said: &'a [String], start: &str) -> Vec<&'a String> {
    said.iter().filter(|line| line.starts_with(start)).collect()
}

#[test]
fn a_merged_pr_with_damaged_facts_holds_back_no_review_and_not_the_review_list() {
    let mut w = with_a_teammates_pr_due("merged-damaged");
    event(&mut w, "merged");
    w.pr_unread(DAMAGED);
    starts_the_teammates_review(&mut w);
    assert_eq!(state(&mut w, TEAMMATES), None);

    let said = round_at(&mut w, NOW);

    assert_eq!(state(&mut w, TEAMMATES).as_deref(), Some("queued"));
    let card = card(&w, TEAMMATES).expect("the review list names the teammate's PR");
    assert!(card["queued"].is_object(), "{card}");
    assert_eq!(lines_with(&said, &format!("{KEY}: ")).len(), 1, "{said:?}");
    assert!(lines_with(&said, "review: ").is_empty(), "{said:?}");
}

#[test]
fn a_side_part_that_fails_is_named_in_the_log_and_reviews_still_start() {
    let mut w = with_a_teammates_pr_due("side-part-fails");
    event(&mut w, "merged");
    edited_since_its_review(&w, KEY, "abc1230");
    TestDb::refuse_deletes_of(&w.state_dir().db(), "serve", &format!("%{KEY}"), "refused").unwrap();
    starts_the_teammates_review(&mut w);

    let said = round_at(&mut w, NOW);

    assert_eq!(state(&mut w, TEAMMATES).as_deref(), Some("queued"));
    assert!(card(&w, TEAMMATES).is_some());
    let failed = lines_with(&said, "review: ");
    assert_eq!(failed.len(), 1, "{said:?}");
    assert!(failed[0].starts_with("review: PR text: "), "{said:?}");
}

#[test]
fn a_round_that_could_not_put_reviews_in_line_starts_none_and_still_writes_the_review_list() {
    let mut w = with_a_teammates_pr_due("discover-fails");
    w.ctx(|_, _, _, ctx| ReviewPass::of(KEY).queue(ctx).unwrap());
    TestDb::refuse_inserts(&w.state_dir().db(), "states", "refused").unwrap();
    Entry {
        asked: Some(1),
        ..Entry::default()
    }
    .put(&mut w.conn, KEY)
    .unwrap();
    starts_nothing(&mut w);

    let said = round_at(&mut w, NOW);

    assert_eq!(state(&mut w, KEY).as_deref(), Some("queued"));
    assert_eq!(state(&mut w, TEAMMATES), None);
    assert_eq!(lines_with(&said, "review: ").len(), 1, "{said:?}");
    let card = card(&w, KEY).expect("the review list names the queued PR");
    assert!(card["queued"].is_object(), "{card}");
}

#[test]
fn a_round_that_could_not_settle_the_reviews_starts_none_and_still_sees_an_edited_text() {
    const ID: &str = "orders-301-review";
    let mut w = with_a_teammates_pr_due("settle-fails");
    w.ctx(|_, _, _, ctx| {
        let pass = ReviewPass::of(KEY);
        pass.queue(ctx).unwrap();
        pass.advance(ctx, PassEvent::Start, Who::App).unwrap();
        pass.started(ctx, ID, ByHand::No).unwrap();
    });
    w.live(ID, Kind::Review, "ended", NOW - 60);
    edited_since_its_review(&w, TEAMMATES, HEAD);
    TestDb::refuse_inserts(&w.state_dir().db(), "moves", "refused").unwrap();
    starts_nothing(&mut w);

    let said = round_at(&mut w, NOW);

    assert_eq!(state(&mut w, KEY).as_deref(), Some("running"));
    assert_eq!(state(&mut w, TEAMMATES), None);
    assert!(Keep::on(&w.conn)
        .note_get(CHANGED, TEAMMATES)
        .unwrap()
        .is_some());
    assert_eq!(lines_with(&said, "review: ").len(), 1, "{said:?}");
    let card = card(&w, KEY).expect("the review list names the running review");
    assert!(card["background"].is_object(), "{card}");
}
