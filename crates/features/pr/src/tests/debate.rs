use super::*;
use crate::engine::PR;
use crate::item::Item;
use crate::request::PullRequest;
use prw_core::session::Kind;
use prw_core::state::State;
use prw_store::door;
use prw_store::registry::Registry;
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

fn answer(ctx: &mut Ctx) -> Option<Item> {
    let job = PullRequest::load(ctx, KEY).unwrap().into_kept().job;
    let finding = PrItem::of(KEY, "f1");
    let from = finding.machine(ctx.conn).unwrap().state().unwrap();
    Debate::of(KEY)
        .answered(ctx, "f1", from.def().id, Who::Session(&job), &job)
        .unwrap();
    finding.machine(ctx.conn).unwrap().state()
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
