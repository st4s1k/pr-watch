use super::*;
use crate::engine::PR;
use crate::item::Item;
use crate::request::PullRequest;
use prw_core::session::Kind;
use prw_core::state::State;
use prw_store::door;
use prw_store::registry::Registry;
use prw_store::testhelp::TestDb;
use prw_types::statedir::StateDir;

const KEY: &str = "orders#167";

fn fixing_with_one_finding(conn: &mut Db, reg: &Registry) {
    for (event, by, job_kind) in [
        ("seen_reviewed", "check", None),
        ("findings", "app", Some(Kind::Fix.word())),
    ] {
        door::Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: None,
            job_kind,
        }
        .send(conn, reg, 1)
        .unwrap();
    }
    keep::Keep::on(conn).put_item(KEY, "f1", "finding").unwrap();
    PrItem::of(KEY, "f1")
        .machine(conn)
        .unwrap()
        .advance(ItemEvent::Found, Who::App)
        .send(conn, reg, 1)
        .unwrap();
}

fn state(ctx: &Ctx) -> Option<Item> {
    PrItem::of(KEY, "f1").machine(ctx.conn).unwrap().state()
}

fn try_answer(ctx: &mut Ctx) -> Result<Option<String>, Failure> {
    let job = PullRequest::load(ctx, KEY).unwrap().into_kept().job;
    answer_of(ctx, &job)
}

fn answer_of(ctx: &mut Ctx, job: &str) -> Result<Option<String>, Failure> {
    let from = state(ctx).unwrap();
    Debate::of(KEY).answered(ctx, "f1", from.def().id, Who::Session(job), job)
}

fn answer(ctx: &mut Ctx) -> Option<Item> {
    try_answer(ctx).unwrap();
    state(ctx)
}

#[test]
fn three_rounds_after_the_answer_that_opens_the_debate_make_the_finding_your_call() {
    let state_dir = StateDir::new("/no/such/state");
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    fixing_with_one_finding(&mut conn, &reg);
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 2);

    let opening = answer(&mut ctx);
    let first_round = answer(&mut ctx);
    let second_round = answer(&mut ctx);
    assert_eq!(
        [opening, first_round, second_round],
        [Some(Item::Debating); 3]
    );

    let third_round = answer(&mut ctx);
    assert_eq!(third_round, Some(Item::YourCall));
    assert_eq!(
        PrItem::of(KEY, "f1").said(ctx.conn).unwrap().as_deref(),
        Some("3 rounds without agreement")
    );
}

#[test]
fn a_debate_whose_round_cannot_be_read_for_a_moment_goes_on_from_that_round() {
    let state_dir = StateDir::new("/no/such/state");
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    fixing_with_one_finding(&mut conn, &reg);
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 2);
    for _ in ["opening", "first round", "second round"] {
        answer(&mut ctx);
    }
    let at = format!("{KEY}/f1");

    TestDb::hide_note(ctx.conn, ROUNDS_KEPT, &at).unwrap();
    let refused = try_answer(&mut ctx);
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(state(&ctx), Some(Item::Debating));

    TestDb::show_note(ctx.conn, ROUNDS_KEPT, &at).unwrap();
    let kept = keep::Keep::on(ctx.conn).note_get(ROUNDS_KEPT, &at).unwrap();
    assert_eq!(kept.as_deref(), Some("2"));
    assert_eq!(answer(&mut ctx), Some(Item::YourCall));
}

#[test]
fn an_answer_that_is_not_taken_counts_no_round() {
    let state_dir = StateDir::new("/no/such/state");
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    fixing_with_one_finding(&mut conn, &reg);
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 2);
    let at = format!("{KEY}/f1");
    answer(&mut ctx);

    for counted in ["0", "1", "2"] {
        answer_of(&mut ctx, "another-job").unwrap_err();
        let kept = keep::Keep::on(ctx.conn).note_get(ROUNDS_KEPT, &at).unwrap();
        assert_eq!(kept.as_deref(), Some(counted));
        assert_eq!(state(&ctx), Some(Item::Debating));
        answer(&mut ctx);
    }

    assert_eq!(state(&ctx), Some(Item::YourCall));
}
