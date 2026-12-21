use super::*;
use crate::door::MoveRow;
use crate::say::table;
use crate::store;
use std::path::Path;

const KEY: &str = "orders#167";

struct World {
    conn: store::Db,
    reg: Registry,
}

impl World {
    fn new() -> World {
        let conn = store::open(Path::new(":memory:")).unwrap();
        let mut reg = Registry::default();
        reg.add(table());
        World { conn, reg }
    }

    fn replies(&self) -> Replies<'_> {
        Replies::on(&self.conn)
    }

    fn written(&self, thread: &str) -> i64 {
        let replies = self.replies();
        replies.put(&self.reg, KEY, thread, "Done.", 100).unwrap();
        replies.draft(KEY, thread).unwrap().unwrap().id
    }

    fn moved(&self, id: i64, event: SayEvent) -> bool {
        let say = SayMove {
            event,
            who: Who::App,
            why: "a test",
        };
        self.replies().move_to(&self.reg, id, &say, 200).unwrap()
    }

    fn sending(&self, thread: &str) -> i64 {
        let id = self.written(thread);
        assert!(self.moved(id, SayEvent::Due));
        assert!(self.replies().claim(&self.reg, id, 200).unwrap());
        id
    }

    fn state(&self, id: i64) -> Say {
        self.replies().state(id).unwrap().unwrap()
    }
}

#[test]
fn two_claims_on_one_due_reply_move_it_once() {
    let world = World::new();
    let id = world.written("t-1");
    world.moved(id, SayEvent::Due);
    let claim = || world.replies().claim(&world.reg, id, 300).unwrap();

    assert_eq!((claim(), claim()), (true, false));
    assert_eq!(world.state(id), Say::Sending);
}

#[test]
fn a_written_reply_waits_until_the_push_makes_it_due() {
    let world = World::new();
    let id = world.written("t-1");

    assert!(!world.replies().claim(&world.reg, id, 300).unwrap());
    assert!(world.replies().due(KEY).unwrap().is_empty());
    world.moved(id, SayEvent::Due);

    assert_eq!(world.replies().due(KEY).unwrap().len(), 1);
}

#[test]
fn each_answer_moves_sending_as_the_table_says() {
    let answers = [
        (SayEvent::Done, Say::Posted),
        (SayEvent::Already, Say::Posted),
        (SayEvent::Unsure, Say::Unsure),
        (SayEvent::Unreached, Say::Due),
        (SayEvent::Held, Say::Due),
        (SayEvent::Refused, Say::Dropped),
    ];
    let world = World::new();
    for (n, (answer, then)) in answers.into_iter().enumerate() {
        let id = world.sending(&format!("t-{n}"));
        world.moved(id, answer);

        assert_eq!(world.state(id), then, "{answer:?}");
    }
}

#[test]
fn a_reply_sending_past_its_limit_moves_to_unsure() {
    let world = World::new();
    let id = world.sending("t-1");
    let settings = Settings::from(serde_json::json!({}));
    let after = |now| world.replies().stuck(&world.reg, now, &settings).unwrap();

    after(200 + 9 * 60);
    assert_eq!(world.state(id), Say::Sending);
    after(200 + 11 * 60);

    assert_eq!(world.state(id), Say::Unsure);
}

#[test]
fn a_newer_reply_drops_the_open_one_and_keeps_its_row() {
    let world = World::new();
    let first = world.written("t-1");
    let second = world.written("t-1");

    assert_eq!(world.state(first), Say::Dropped);
    assert_eq!(world.state(second), Say::Written);
}

#[test]
fn a_pr_end_drops_its_open_replies_and_keeps_the_posted() {
    let world = World::new();
    let posted = world.sending("t-1");
    world.moved(posted, SayEvent::Done);
    let open = world.written("t-2");

    world.replies().ended(&world.reg, KEY, 400).unwrap();

    assert_eq!(world.state(posted), Say::Posted);
    assert_eq!(world.state(open), Say::Dropped);
    let last = MoveRow::last(&world.conn, "say", &Say::reply_key(KEY, open));
    assert_eq!(last.unwrap().unwrap().event, "pr_ended");
}

#[test]
fn a_prune_keeps_the_posted_reply_of_a_pr_that_is_still_open() {
    let mut world = World::new();
    let id = world.sending("t-1");
    world.moved(id, SayEvent::Done);

    crate::door::Kept::prune(&mut world.conn, &world.reg, 400 * 86_400, 30).unwrap();

    assert_eq!(world.state(id), Say::Posted);
}

#[test]
fn the_last_standing_reply_of_each_thread_skips_dropped_ones_and_keeps_threads_apart() {
    let world = World::new();
    let posted = world.sending("t-1");
    world.moved(posted, SayEvent::Done);
    world.written("t-1");
    world
        .replies()
        .drop_draft(&world.reg, KEY, "t-1", 300)
        .unwrap();
    world.written("t-2");
    world
        .replies()
        .drop_draft(&world.reg, KEY, "t-2", 300)
        .unwrap();
    let open = world.written("t-3");

    let lasts = world.replies().lasts(KEY).unwrap();

    let ids: std::collections::BTreeMap<&str, i64> = lasts
        .iter()
        .map(|(thread, one)| (thread.as_str(), one.reply.id))
        .collect();
    assert_eq!(ids, [("t-1", posted), ("t-3", open)].into());
    assert!(lasts
        .iter()
        .all(|(thread, one)| &one.reply.thread == thread));
    for thread in ["t-1", "t-2", "t-3"] {
        let last = world.replies().last(KEY, thread).unwrap();
        assert_eq!(
            last.map(|one| one.reply.id),
            lasts.get(thread).map(|one| one.reply.id),
            "{thread}"
        );
    }
}
