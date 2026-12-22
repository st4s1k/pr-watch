use super::*;
use crate::claim::EndAsk;
use crate::lockbody::{Next, Stop, StopCause};
use crate::lockpost::LockPost;
use crate::sessionworld::repo_on_github as repo;
use prw_core::githost::{Facts, MockGitHost, Why};
use prw_core::HostError;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static RUN: AtomicU32 = AtomicU32::new(0);

const KEY: &str = "orders#301";
const HEAD: &str = "a000301";
const NOW: i64 = 1_000_000;
const LOCK: u64 = 9001;

struct World {
    dir: PathBuf,
    conn: Db,
    host: MockGitHost,
}

impl World {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-approvalback-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut conn = prw_store::store::open(&StateDir::new(&dir).db()).unwrap();
        Lock {
            id: LOCK.to_string(),
            session: "s1".into(),
            head: HEAD.into(),
            step: 4,
            began: NOW - 600,
            at: NOW - 60,
            ..Lock::default()
        }
        .put(&mut conn, KEY)
        .unwrap();
        let mut w = Self {
            dir,
            conn,
            host: MockGitHost::new(),
        };
        w.host.expect_review_off().returning(|_, _, _| false);
        w.host
            .expect_edit_review()
            .returning(|_, _, _, _| Wrote::Done(LOCK.to_string()));
        w.host
            .expect_dismiss()
            .returning(|_, _, _, _| Wrote::Done(String::new()));
        w
    }

    fn facts(&mut self, open: bool, head: &str) {
        let head = head.to_string();
        self.host.expect_facts().returning(move |_, _| {
            Ok(Facts {
                open,
                head: head.parse().unwrap(),
                author: "ann".parse().unwrap(),
                base: "main".into(),
                default_branch: "main".into(),
            })
        });
    }

    fn reviews(&mut self, list: Vec<HostReview>) {
        self.host
            .expect_reviews()
            .returning(move |_, _| Ok(list.clone()));
    }

    fn dropped_at_head(&mut self) {
        self.facts(true, HEAD);
        self.reviews(vec![approval(1, HEAD), lock(LOCK, "DISMISSED")]);
    }

    fn threads(&mut self, list: &[(&str, bool)]) {
        let list: Vec<(String, bool)> = list
            .iter()
            .map(|(said, open)| ((*said).into(), *open))
            .collect();
        self.host.expect_threads().returning(move |_, _| {
            Ok(list
                .iter()
                .map(|(said, open)| thread(said, *open))
                .collect())
        });
    }

    fn posted(&mut self, count: usize) {
        prw_store::keep::Keep::on(&self.conn)
            .note_put("review-comments", KEY, &count.to_string())
            .unwrap();
    }

    fn approves(&mut self, times: usize) {
        self.host
            .expect_approve()
            .withf(|_, number, head| {
                *number == prw_types::PrNumber::new(301) && head.as_str() == HEAD
            })
            .times(times)
            .returning(|_, _, _| Wrote::Done("7001".into()));
    }

    fn off(&mut self, off: &Off) -> Tried {
        let state_dir = StateDir::new(&self.dir);
        let lock = Lock::get(&self.conn, KEY).unwrap().unwrap();
        LockPost::new(&state_dir, &self.host)
            .take_off(&lock, &mut self.conn, &repo(), &pr(), NOW, off)
            .unwrap()
    }

    fn due(&self) -> bool {
        ApprovalBack::due(&self.conn, KEY).unwrap().is_some()
    }

    fn dropped(&self) -> Option<String> {
        Claim::dropped(&self.conn, KEY).unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn pr() -> PrKey {
    KEY.parse().unwrap()
}

fn review(id: u64, state: &str, commit: &str, body: &str) -> HostReview {
    HostReview {
        id,
        by: Some("me".into()),
        state: state.into(),
        commit: commit.into(),
        submitted: String::new(),
        body: body.into(),
    }
}

fn approval(id: u64, commit: &str) -> HostReview {
    review(id, "APPROVED", commit, "")
}

fn lock(id: u64, state: &str) -> HostReview {
    review(
        id,
        state,
        HEAD,
        "**Reviewed** · a000301 · finished 10:00 UTC\n\nsteps",
    )
}

fn stopped(id: u64) -> HostReview {
    review(
        id,
        "DISMISSED",
        HEAD,
        "**Stopped at step 3** · a000301 · stopped 10:00 UTC  \nStop pressed\n\nsteps",
    )
}

fn thread(said: &str, open: bool) -> Thread {
    Thread {
        id: "t1".into(),
        resolved_by: (!open).then(|| "ann".parse().unwrap()),
        outdated: false,
        place: "src/a.rs:4".into(),
        link: String::new(),
        urls: Vec::new(),
        comments: vec![("me".into(), said.into())],
    }
}

fn ended(verdict: &str, note: Option<&str>) -> Off {
    Off::Reviewed {
        no_approval: None,
        ask: EndAsk {
            verdict: verdict.into(),
            note: note.map(String::from),
            ..EndAsk::default()
        },
    }
}

fn stop() -> Off {
    Off::Early(Stop {
        cause: StopCause::StopPressed,
        next: Next::AfterAPush,
    })
}

fn failed() -> HostError {
    HostError::from_line("HTTP 502".into())
}

#[test]
fn an_approval_the_lock_dropped_comes_back_once_at_its_head() {
    let mut w = World::new();
    w.dropped_at_head();
    w.approves(1);
    assert_eq!(w.off(&ended("comment", None)), Tried::Back);
    assert!(!w.due());
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
}

#[test]
fn an_approval_comes_back_when_github_writes_your_login_in_another_case() {
    let mut w = World::new();
    w.facts(true, HEAD);
    let mut list = vec![approval(1, HEAD), lock(LOCK, "DISMISSED")];
    for one in &mut list {
        one.by = Some("Me".into());
    }
    w.reviews(list);
    w.approves(1);
    assert_eq!(w.off(&ended("comment", None)), Tried::Back);
    assert!(!w.due());
}

#[test]
fn no_approval_comes_back_when_the_head_moved_since_it() {
    let mut w = World::new();
    w.facts(true, "a000302");
    w.reviews(vec![approval(1, HEAD), lock(LOCK, "DISMISSED")]);
    w.approves(0);
    assert_eq!(w.off(&ended("comment", None)), Tried::Nothing);
    assert!(!w.due());
}

#[test]
fn no_approval_comes_back_on_a_closed_or_merged_pr() {
    let mut w = World::new();
    w.facts(false, HEAD);
    w.reviews(vec![approval(1, HEAD), lock(LOCK, "DISMISSED")]);
    w.approves(0);
    assert_eq!(w.off(&ended("comment", None)), Tried::Nothing);
    assert!(!w.due());
}

#[test]
fn a_request_keeps_the_dropped_approval_gone_and_marks_it() {
    let mut w = World::new();
    w.dropped_at_head();
    w.approves(0);
    assert_eq!(w.off(&ended("request", None)), Tried::Kept);
    assert_eq!(w.dropped(), Some(HEAD.into()));
    assert!(!w.due());
}

#[test]
fn a_note_with_an_open_ask_keeps_the_dropped_approval_gone() {
    for note in [
        "**Spec**\n- the ticket asks for a guard",
        "Still open:\n- a test",
    ] {
        let mut w = World::new();
        w.dropped_at_head();
        w.threads(&[]);
        w.approves(0);
        assert_eq!(w.off(&ended("comment", Some(note))), Tried::Kept, "{note}");
        assert_eq!(w.dropped(), Some(HEAD.into()));
    }
}

#[test]
fn a_posted_finding_still_open_keeps_the_dropped_approval_gone_on_comments_only() {
    let mut w = World::new();
    w.dropped_at_head();
    w.posted(1);
    w.threads(&[("Check the empty list.", true)]);
    w.approves(0);
    assert_eq!(w.off(&ended("comment", None)), Tried::Kept);
}

#[test]
fn a_stop_after_a_posted_finding_keeps_the_dropped_approval_gone() {
    let mut w = World::new();
    w.dropped_at_head();
    w.posted(1);
    w.threads(&[("Check the empty list.", true)]);
    w.approves(0);
    assert_eq!(w.off(&stop()), Tried::Kept);
}

#[test]
fn a_stop_whose_findings_are_all_already_there_gives_the_approval_back() {
    let mut w = World::new();
    w.dropped_at_head();
    w.posted(1);
    let existing = format!("{}Main has it too.", Thread::EXISTING);
    w.threads(&[(existing.as_str(), true)]);
    w.approves(1);
    assert_eq!(w.off(&stop()), Tried::Back);
}

#[test]
fn an_approval_dismissed_by_hand_during_the_review_stays_gone() {
    let mut w = World::new();
    w.facts(true, HEAD);
    w.reviews(vec![
        review(1, "DISMISSED", HEAD, ""),
        lock(LOCK, "DISMISSED"),
    ]);
    w.approves(0);
    assert_eq!(w.off(&ended("comment", None)), Tried::Nothing);
}

#[test]
fn an_own_change_request_between_approval_and_lock_stays() {
    let mut w = World::new();
    w.facts(true, HEAD);
    w.reviews(vec![
        approval(1, HEAD),
        review(2, "CHANGES_REQUESTED", HEAD, "Please add a test."),
        lock(LOCK, "DISMISSED"),
    ]);
    w.approves(0);
    assert_eq!(w.off(&ended("comment", None)), Tried::Nothing);
}

#[test]
fn another_own_lock_still_on_waits_and_keeps_the_note() {
    let mut w = World::new();
    w.facts(true, HEAD);
    w.reviews(vec![
        approval(1, HEAD),
        lock(LOCK, "DISMISSED"),
        review(
            9002,
            "CHANGES_REQUESTED",
            HEAD,
            "**Reviewing** · step 2 of 6 · Ticket\n\nUpdated 10:00 UTC",
        ),
    ]);
    w.approves(0);
    assert!(matches!(w.off(&ended("comment", None)), Tried::Due(_)));
    assert!(w.due());
}

#[test]
fn an_approval_of_an_older_commit_or_none_at_all_is_not_posted() {
    for list in [
        vec![approval(1, "a000300"), lock(LOCK, "DISMISSED")],
        vec![lock(LOCK, "DISMISSED")],
    ] {
        let mut w = World::new();
        w.facts(true, HEAD);
        w.reviews(list);
        w.approves(0);
        assert_eq!(w.off(&ended("comment", None)), Tried::Nothing);
        assert!(!w.due());
    }
}

#[test]
fn an_approval_given_again_after_the_lock_is_not_posted_twice() {
    let mut w = World::new();
    w.facts(true, HEAD);
    w.reviews(vec![
        approval(1, HEAD),
        lock(LOCK, "DISMISSED"),
        approval(9100, HEAD),
    ]);
    w.approves(0);
    assert_eq!(w.off(&ended("comment", None)), Tried::Back);
    assert!(!w.due());
}

#[test]
fn an_earlier_passes_findings_at_this_head_keep_it_gone_after_a_stop() {
    let mut w = World::new();
    Claim::drop_approval(&mut w.conn, KEY, Some(HEAD)).unwrap();
    w.facts(true, HEAD);
    w.reviews(vec![
        approval(1, HEAD),
        lock(8000, "DISMISSED"),
        lock(LOCK, "DISMISSED"),
    ]);
    w.approves(0);
    assert_eq!(w.off(&stop()), Tried::Kept);
}

#[test]
fn an_earlier_request_at_this_head_then_a_clean_finished_pass_gives_it_back() {
    let mut w = World::new();
    Claim::drop_approval(&mut w.conn, KEY, Some(HEAD)).unwrap();
    w.facts(true, HEAD);
    w.reviews(vec![
        approval(1, HEAD),
        lock(8000, "DISMISSED"),
        lock(LOCK, "DISMISSED"),
    ]);
    w.approves(1);
    assert_eq!(w.off(&ended("comment", None)), Tried::Back);
    assert_eq!(w.dropped(), None);
}

#[test]
fn an_approval_under_a_stopped_lock_and_a_second_lock_comes_back() {
    let mut w = World::new();
    w.facts(true, HEAD);
    w.reviews(vec![
        approval(1, HEAD),
        stopped(8000),
        lock(LOCK, "DISMISSED"),
    ]);
    w.approves(1);
    assert_eq!(w.off(&ended("comment", None)), Tried::Back);
}

#[test]
fn a_read_that_fails_posts_nothing_and_keeps_the_note() {
    let mut w = World::new();
    w.host.expect_facts().returning(|_, _| Err(failed()));
    w.approves(0);
    assert!(matches!(w.off(&ended("comment", None)), Tried::Due(_)));
    assert!(w.due());

    let mut w = World::new();
    w.facts(true, HEAD);
    w.host.expect_reviews().returning(|_, _| Err(failed()));
    w.approves(0);
    assert!(matches!(w.off(&ended("comment", None)), Tried::Due(_)));
    assert!(w.due());

    let mut w = World::new();
    w.dropped_at_head();
    w.posted(1);
    w.host.expect_threads().returning(|_, _| Err(failed()));
    w.approves(0);
    assert!(matches!(w.off(&stop()), Tried::Due(_)));
    assert!(w.due());
}

#[test]
fn an_approval_github_did_not_reach_stays_due_and_the_lock_is_off() {
    let mut w = World::new();
    w.dropped_at_head();
    w.host
        .expect_approve()
        .times(1)
        .returning(|_, _, _| Wrote::Unreached(Why("offline".into())));
    assert!(matches!(w.off(&ended("comment", None)), Tried::Due(_)));
    assert!(w.due());
    assert!(Lock::get(&w.conn, KEY).unwrap().is_none());
}

#[test]
fn an_approval_stays_due_and_github_is_not_asked_while_your_login_is_not_known() {
    let mut w = World::new();
    ApprovalBack {
        lock: LOCK.to_string(),
        head: HEAD.into(),
        ..ApprovalBack::default()
    }
    .keep(&mut w.conn, KEY)
    .unwrap();
    let nobody = Repo { me: None, ..repo() };
    let state_dir = StateDir::new(&w.dir);
    let tried = ApprovalBack::settle(&mut w.conn, &state_dir, &w.host, &nobody, &pr());
    assert_eq!(tried, Tried::Due("your login is not known".into()));
    assert!(w.due());
}

#[test]
fn an_unsure_approval_stays_due_and_one_found_standing_is_not_posted_again() {
    let mut w = World::new();
    w.facts(true, HEAD);
    let reads = AtomicU32::new(0);
    w.host.expect_reviews().returning(move |_, _| {
        let mut list = vec![approval(1, HEAD), lock(LOCK, "DISMISSED")];
        if reads.fetch_add(1, Ordering::SeqCst) > 0 {
            list.push(approval(LOCK + 1, HEAD));
        }
        Ok(list)
    });
    let why = "Bad Gateway (HTTP 502)";
    w.host
        .expect_approve()
        .times(1)
        .returning(move |_, _, _| Wrote::Unsure(Why(why.into())));
    assert_eq!(w.off(&ended("comment", None)), Tried::Due(why.into()));
    assert!(w.due());
    let state_dir = StateDir::new(&w.dir);
    let again = ApprovalBack::settle(&mut w.conn, &state_dir, &w.host, &repo(), &pr());
    assert_eq!(again, Tried::Back);
    assert!(!w.due());
}

#[test]
fn a_verdict_approve_leaves_the_approval_to_the_verdict() {
    let mut w = World::new();
    w.approves(0);
    assert_eq!(w.off(&ended("approve", None)), Tried::Nothing);
    assert!(!w.due());
}

#[test]
fn a_sweeps_take_off_keeps_the_note_the_end_wrote_for_the_same_lock() {
    let mut w = World::new();
    w.host.expect_facts().returning(|_, _| Err(failed()));
    assert!(matches!(w.off(&ended("request", None)), Tried::Due(_)));
    let mut kept = ApprovalBack::due(&w.conn, KEY).unwrap().unwrap();
    kept.verdict = String::new();
    kept.keep(&mut w.conn, KEY).unwrap();
    assert_eq!(
        ApprovalBack::due(&w.conn, KEY)
            .unwrap()
            .map(|due| due.verdict),
        Some("request".into())
    );
}
