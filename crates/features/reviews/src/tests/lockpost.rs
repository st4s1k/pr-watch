use super::*;
use crate::lockbody::StopCause;
use prw_core::githost::{HostReview, ReviewEvent, Standing, Why, Wrote};
use prw_core::prreads::MockPrReads;
use prw_core::prwrites::MockPrWrites;
use prw_store::store;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static RUN: AtomicU32 = AtomicU32::new(0);

const KEY: &str = "orders#301";
const NOW: i64 = 1_000_000;

struct World {
    dir: PathBuf,
    conn: Connection,
    reads: MockPrReads,
    writes: MockPrWrites,
}

impl World {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-lockpost-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let conn = store::open(&StateDir::new(&dir).db()).unwrap();
        Self {
            dir,
            conn,
            reads: MockPrReads::new(),
            writes: MockPrWrites::new(),
        }
    }

    fn with_lock(mut self, id: &str) -> Self {
        Lock {
            id: id.into(),
            session: "s1".into(),
            head: "a000301".into(),
            step: 3,
            began: NOW - 600,
            at: NOW - 120,
            ..Lock::default()
        }
        .put(&mut self.conn, KEY)
        .unwrap();
        self
    }

    fn lock(&self) -> Option<Lock> {
        Lock::get(&self.conn, KEY).unwrap()
    }

    fn run<T>(&mut self, act: impl FnOnce(&LockPost, &mut Connection) -> T) -> T {
        let state_dir = StateDir::new(&self.dir);
        let post = LockPost::new(&state_dir, &self.reads, &self.writes);
        act(&post, &mut self.conn)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn repo() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: "github.com".into(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn pr() -> PrKey {
    KEY.parse().unwrap()
}

#[test]
fn a_lock_goes_up_as_one_change_request_at_the_head_and_keeps_its_id() {
    let mut w = World::new();
    w.writes
        .expect_review()
        .withf(|_, number, event, head, body, inline| {
            *number == prw_types::PrNumber::new(301)
                && *event == ReviewEvent::RequestChanges
                && head.as_str() == "a000301"
                && body.contains("**Reviewing** · step 2 of 6")
                && inline.is_empty()
        })
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Done("9001".into()));
    let head = "a000301".parse().unwrap();
    let lock = w
        .run(|post, conn| post.put_up(conn, &repo(), &pr(), "s1", &head, NOW))
        .unwrap();
    assert_eq!(lock.id, "9001");
    assert_eq!(w.lock().map(|lock| lock.id), Some("9001".into()));
}

#[test]
fn a_lock_github_refuses_keeps_no_row() {
    let mut w = World::new();
    w.writes
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Refused(Why("HTTP 422".into())));
    let head = "a000301".parse().unwrap();
    let put = w.run(|post, conn| post.put_up(conn, &repo(), &pr(), "s1", &head, NOW));
    assert!(put.is_err());
    assert!(w.lock().is_none());
}

#[test]
fn a_lock_post_github_may_have_taken_keeps_its_row_to_look_for_later() {
    let mut w = World::new();
    w.writes
        .expect_review()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Unsure(Why("timed out".into())));
    let head = "a000301".parse().unwrap();
    let put = w.run(|post, conn| post.put_up(conn, &repo(), &pr(), "s1", &head, NOW));
    assert!(put.is_err());
    assert_eq!(
        w.lock().map(|lock| (lock.id, lock.head)),
        Some((String::new(), "a000301".into()))
    );
}

#[test]
fn a_lock_that_is_active_is_edited_to_its_end_and_dismissed_once() {
    let mut w = World::new().with_lock("9001");
    w.reads.expect_review_off().returning(|_, _, _| false);
    w.writes
        .expect_edit_review()
        .withf(|_, number, id, body| {
            *number == prw_types::PrNumber::new(301) && id == "9001" && !body.is_empty()
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    w.writes
        .expect_dismiss()
        .withf(|_, number, id, message| {
            *number == prw_types::PrNumber::new(301) && id == "9001" && message == OFF
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let lock = w.lock().unwrap();
    w.run(|post, conn| {
        post.take_off(
            &lock,
            conn,
            &repo(),
            &pr(),
            NOW,
            Off::Early(StopCause::Unknown),
        )
    })
    .unwrap();
    assert!(w.lock().is_none());
}

#[test]
fn a_lock_already_off_is_dropped_and_nothing_is_written() {
    let mut w = World::new().with_lock("9001");
    w.reads.expect_review_off().returning(|_, _, _| true);
    let lock = w.lock().unwrap();
    w.run(|post, conn| post.take_off(&lock, conn, &repo(), &pr(), NOW, Off::Reviewed(None)))
        .unwrap();
    assert!(w.lock().is_none());
}

#[test]
fn a_lock_with_no_id_and_no_review_of_it_on_the_pr_is_dropped_and_nothing_is_dismissed() {
    let mut w = World::new().with_lock("");
    w.reads.expect_reviews().returning(|_, _| Ok(vec![]));
    let lock = w.lock().unwrap();
    w.run(|post, conn| {
        post.take_off(
            &lock,
            conn,
            &repo(),
            &pr(),
            NOW,
            Off::Early(StopCause::Unknown),
        )
    })
    .unwrap();
    assert!(w.lock().is_none());
}

#[test]
fn a_lock_post_that_timed_out_but_landed_is_found_and_taken_off() {
    let mut w = World::new().with_lock("");
    w.reads.expect_reviews().returning(|_, _| {
        let lock = |id: u64, login: &str| HostReview {
            id,
            by: Some(login.into()),
            state: "CHANGES_REQUESTED".into(),
            commit: "a000301".into(),
            body: "Reviewing: step 1 of 6".into(),
            ..HostReview::default()
        };
        Ok(vec![lock(9001, "me"), lock(9003, "me"), lock(9004, "vic")])
    });
    w.reads.expect_review_off().returning(|_, _, _| false);
    w.writes
        .expect_edit_review()
        .withf(|_, _, id, _| id == "9003")
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9003".into()));
    w.writes
        .expect_dismiss()
        .withf(|_, _, id, message| id == "9003" && message == OFF)
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let lock = w.lock().unwrap();
    w.run(|post, conn| {
        post.take_off(
            &lock,
            conn,
            &repo(),
            &pr(),
            NOW,
            Off::Early(StopCause::Unknown),
        )
    })
    .unwrap();
    assert!(w.lock().is_none());
}

#[test]
fn a_refresh_edits_the_lock_once_and_keeps_its_time() {
    let mut w = World::new().with_lock("9001");
    w.reads
        .expect_standing()
        .returning(|_, _, _| Ok(Standing::Active));
    w.writes
        .expect_edit_review()
        .withf(|_, number, id, body| {
            *number == prw_types::PrNumber::new(301) && id == "9001" && body.contains("step 3 of 6")
        })
        .times(1)
        .returning(|_, _, _, _| Wrote::Done("9001".into()));
    let mut lock = w.lock().unwrap();
    w.run(|post, conn| post.refresh(&mut lock, conn, &repo(), &pr(), NOW))
        .unwrap();
    assert_eq!(w.lock().map(|lock| lock.at), Some(NOW));
}

#[test]
fn a_lock_dismissed_by_hand_is_not_edited_on_a_refresh() {
    let mut w = World::new().with_lock("9001");
    w.reads
        .expect_standing()
        .returning(|_, _, _| Ok(Standing::Dismissed));
    let mut lock = w.lock().unwrap();
    w.run(|post, conn| post.refresh(&mut lock, conn, &repo(), &pr(), NOW))
        .unwrap();
    assert_eq!(w.lock().map(|lock| lock.at), Some(NOW));
}
