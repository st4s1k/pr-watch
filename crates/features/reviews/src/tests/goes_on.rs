use super::*;
use prw_pr::event::PrEvent;
use prw_pr::pr::Pr;
use prw_store::door::MoveRow;

const OTHER: &str = "orders#302";
const OTHER_ID: &str = "orders-302-review";

fn world(name: &str, workers: u64) -> World {
    set_up(World::new(name), workers)
}

fn world_beside_other(name: &str, workers: u64) -> World {
    let mut w = World::new(name);
    w.other_runs();
    set_up(w, workers)
}

fn set_up(mut w: World, workers: u64) -> World {
    w.watched();
    Settings::put(
        &w.state_dir(),
        &["auto_review", "at_once", "prs"],
        json!(workers),
    )
    .unwrap();
    w.running(ID);
    w.live(ID, Kind::Review, "working", NOW - 60);
    let sid: prw_types::SessionId = ID.parse().unwrap();
    w.sessions
        .expect_press()
        .withf(move |id, keys| *id == sid && keys == b"\x1b")
        .times(1)
        .returning(|_, _| Ok(()));
    w
}

fn other_queued(w: &mut World, mine: bool) {
    w.picture(&Picture {
        key: OTHER.into(),
        head: "def4560".parse().ok(),
        mine,
        ..Picture::default()
    });
    w.ctx(|_, _, _, ctx| {
        PullRequest::first_seen(ctx, OTHER, PrEvent::SeenOpen, Pr::WaitsForApproval).unwrap();
        ReviewPass::of(OTHER).queue(ctx).unwrap();
        let entry = Entry {
            at: NOW,
            mine,
            ..Entry::default()
        };
        entry.put(ctx.conn, OTHER).unwrap();
    });
}

fn other_starts(w: &mut World) {
    w.sessions
        .expect_info()
        .returning(|_| Ok(json!({ "attached": false })));
    w.sessions
        .expect_start()
        .withf(|id, _, _, _| id.as_str() == OTHER_ID)
        .times(1)
        .returning(|_, _, _, _| Ok(()));
}

fn other_moves(w: &mut World, event: PassEvent, who: Who) {
    w.ctx(|_, _, _, ctx| {
        ReviewPass::of(OTHER).advance(ctx, event, who).unwrap();
    });
    if event != PassEvent::Pause {
        w.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'ended' WHERE id = ?1",
                    [OTHER_ID],
                )
            })
            .unwrap();
    }
}

pub(super) fn other_ends(w: &mut World) {
    other_moves(w, PassEvent::Stop, Who::You);
}

fn turn(w: &mut World) {
    let mocks = Mocks::default();
    w.ctx(|state_dir, sessions, programs, ctx| {
        mocks
            .reviews(state_dir, sessions, programs)
            .start()
            .next(ctx)
            .unwrap();
    });
}

fn state_of(w: &mut World, key: &str) -> String {
    w.ctx(|_, _, _, ctx| ReviewPass::of(key).state(ctx).unwrap().unwrap_or_default())
}

fn states(w: &mut World) -> [String; 2] {
    [KEY, OTHER].map(|key| state_of(w, key))
}

fn paused_by_hand(w: &mut World) {
    let said = pressed(w, "pause");
    assert!(said.ok, "{}", said.message);
}

fn goes_on_next_on_card(w: &World) -> serde_json::Value {
    let card = keep::Keep::on(&w.conn)
        .note_get(crate::view::CARD, KEY)
        .unwrap()
        .unwrap();
    let card: serde_json::Value = serde_json::from_str(&card).unwrap();
    assert!(card["background"]["paused"].is_string(), "{card}");
    assert_eq!(
        card["background"]["resume"],
        card["background"]["goesOnNext"]
    );
    card["background"]["goesOnNext"].clone()
}

#[test]
fn a_paused_review_goes_on_once_the_review_that_took_its_worker_ends() {
    let mut w = world("goes-on-after-taker", 1);
    other_queued(&mut w, false);
    other_starts(&mut w);
    paused_by_hand(&mut w);
    assert_eq!(states(&mut w), ["paused", "running"]);
    turn(&mut w);
    assert_eq!(states(&mut w), ["paused", "running"]);

    other_ends(&mut w);
    sent(&mut w, "continue");
    turn(&mut w);
    turn(&mut w);
    assert_eq!(states(&mut w), ["running", "ended"]);
}

#[test]
fn a_paused_review_goes_on_when_the_queued_one_needs_no_review() {
    let mut w = world("goes-on-after-drop", 1);
    other_queued(&mut w, false);
    w.sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(prw_core::session::StartError::EndedAtOnce("boom".into())));
    w.gone_on_end();
    paused_by_hand(&mut w);
    assert_eq!(states(&mut w), ["paused", "queued"]);

    other_moves(&mut w, PassEvent::Drop, Who::App);
    sent(&mut w, "continue");
    turn(&mut w);
    assert_eq!(states(&mut w), ["running", "ended"]);
}

#[test]
fn a_review_paused_with_nothing_queued_waits_for_the_next_review_of_its_queue_to_end() {
    let mut w = world("goes-on-after-next", 1);
    paused_by_hand(&mut w);
    turn(&mut w);
    turn(&mut w);
    assert_eq!(state_of(&mut w, KEY), "paused");

    other_queued(&mut w, false);
    other_starts(&mut w);
    turn(&mut w);
    assert_eq!(states(&mut w), ["paused", "running"]);

    other_ends(&mut w);
    sent(&mut w, "continue");
    turn(&mut w);
    assert_eq!(states(&mut w), ["running", "ended"]);
}

#[test]
fn a_review_of_the_other_queue_that_ends_leaves_the_paused_one_waiting() {
    let mut w = world("goes-on-other-queue", 1);
    paused_by_hand(&mut w);
    other_queued(&mut w, true);
    other_starts(&mut w);
    turn(&mut w);
    assert_eq!(states(&mut w), ["paused", "running"]);

    other_ends(&mut w);
    turn(&mut w);
    assert_eq!(states(&mut w), ["paused", "ended"]);
}

#[test]
fn a_review_paused_beside_a_running_one_goes_on_when_that_one_ends() {
    let mut w = world_beside_other("goes-on-beside", 2);
    paused_by_hand(&mut w);
    turn(&mut w);
    assert_eq!(states(&mut w), ["paused", "running"]);

    other_ends(&mut w);
    sent(&mut w, "continue");
    turn(&mut w);
    assert_eq!(states(&mut w), ["running", "ended"]);
}

#[test]
fn a_second_pause_is_no_end_for_the_review_paused_before_it() {
    let mut w = world_beside_other("goes-on-second-pause", 2);
    paused_by_hand(&mut w);
    other_moves(&mut w, PassEvent::Pause, Who::You);
    turn(&mut w);
    assert_eq!(states(&mut w), ["paused", "paused"]);

    other_ends(&mut w);
    turn(&mut w);
    assert_eq!(states(&mut w), ["paused", "ended"]);
}

#[test]
fn a_paused_review_goes_on_when_the_other_one_is_stopped_because_it_hung() {
    let mut w = world_beside_other("goes-on-hung", 2);
    paused_by_hand(&mut w);
    other_moves(&mut w, PassEvent::Hung, Who::App);
    sent(&mut w, "continue");
    turn(&mut w);
    assert_eq!(states(&mut w), ["running", "ended"]);
}

#[test]
fn a_paused_review_goes_on_when_the_other_one_ends_with_its_merged_pr() {
    let mut w = world_beside_other("goes-on-merged", 2);
    paused_by_hand(&mut w);
    prw_store::door::Call {
        tbl: "pr",
        key: OTHER,
        event: "merged",
        by: "check",
        version: None,
        why: Some("merged"),
        job_kind: None,
    }
    .send(&mut w.conn, &w.reg, NOW)
    .unwrap();
    w.gone_on_end();
    w.ends(OTHER_ID, 1);
    w.ctx(|state_dir, sessions, programs, ctx| {
        Hung::of(state_dir, sessions, programs)
            .end_with_pr(ctx, OTHER)
            .unwrap();
    });
    sent(&mut w, "continue");
    turn(&mut w);
    assert_eq!(states(&mut w), ["running", "ended"]);
}

#[test]
fn a_review_that_ended_before_the_pause_does_not_count() {
    let mut w = world_beside_other("goes-on-ended-before", 2);
    other_ends(&mut w);
    paused_by_hand(&mut w);
    let ended = MoveRow::last(&w.conn, crate::pass::PASS, OTHER).unwrap();
    let paused = MoveRow::last(&w.conn, crate::pass::PASS, KEY).unwrap();
    assert_eq!(ended.unwrap().at, paused.unwrap().at, "the same second");
    turn(&mut w);
    assert_eq!(states(&mut w), ["paused", "ended"]);
}

fn stays_paused_when_the_queued_one_leaves(w: &mut World) {
    turn(w);
    paused_by_hand(w);
    turn(w);
    assert_eq!(states(w), ["paused", "queued"]);
    other_moves(w, PassEvent::Drop, Who::App);
    turn(w);
    assert_eq!(states(w), ["paused", "ended"]);
}

#[test]
fn a_held_review_in_the_queue_counts_as_nothing_queued() {
    let mut w = world("goes-on-held", 1);
    other_queued(&mut w, false);
    let quiet = Entry {
        at: NOW,
        event_at: NOW,
        waiting: crate::queue::Waiting {
            unanswered: true,
            ..Default::default()
        },
        ..Entry::default()
    };
    quiet.put(&mut w.conn, OTHER).unwrap();
    stays_paused_when_the_queued_one_leaves(&mut w);
}

#[test]
fn a_queued_review_that_waits_for_your_press_counts_as_nothing_queued() {
    let mut w = world("goes-on-by-hand-only", 1);
    Settings::put(&w.state_dir(), &["auto_review", "background"], json!(false)).unwrap();
    other_queued(&mut w, false);
    stays_paused_when_the_queued_one_leaves(&mut w);
}

#[test]
fn only_resume_puts_a_paused_review_first_on_its_card() {
    let mut w = world_beside_other("card-by-hand", 1);
    paused_by_hand(&mut w);
    assert_eq!(goes_on_next_on_card(&w), json!(false));
    let said = pressed(&mut w, "resume");
    assert!(said
        .message
        .ends_with("goes on first at the next free worker"));
    assert_eq!(goes_on_next_on_card(&w), json!(true));

    let mut w = world("card-for-another", 1);
    other_queued(&mut w, false);
    other_starts(&mut w);
    paused_by_hand(&mut w);
    assert_eq!(goes_on_next_on_card(&w), json!(false));
}
