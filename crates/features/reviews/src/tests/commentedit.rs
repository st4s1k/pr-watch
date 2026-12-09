use prw_core::githost::{HostComment, HostReview, Why, Wrote};
use prw_core::prreads::MockPrReads;
use prw_core::prwrites::MockPrWrites;
use prw_pr::commentbefore::CommentBefore;
use prw_store::caller::Caller;
use prw_store::store;
use prw_types::footer::Footer;
use prw_types::statedir::StateDir;

use super::*;
use crate::lock::Lock;

fn folder(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("prw-commentedit-{name}-{}", std::process::id()))
}

fn db(name: &str) -> Connection {
    let dir = folder(name);
    let _ = std::fs::remove_dir_all(&dir);
    store::open(&dir.join("pr-watch.db")).unwrap()
}

fn show(conn: &mut Connection, name: &str, done: CommentDone) {
    done.show(conn, &StateDir::new(folder(name)), &Caller::You)
        .unwrap();
}

fn edited(conn: &mut Connection, from: &str, to: &str) -> CommentDone {
    let (repo, pr) = (repo(), pr());
    let writes = answering(Wrote::Done(String::new()));
    on(conn, (&repo, &pr, "55"), &comments(55, from), &writes)
        .edit(to)
        .unwrap()
}

fn token(done: &CommentDone) -> String {
    let changed = done.changed.as_ref().expect("a change");
    changed.undo.clone().expect("its undo")
}

fn mark(token: &str) -> u32 {
    let (_, mark) = token.rsplit_once(' ').expect("a mark");
    mark.parse().expect("a number")
}

fn bodies(conn: &Connection) -> Vec<String> {
    let pr = pr();
    let kept = CommentBefore { pr: &pr, id: "55" }.get(conn).unwrap();
    kept.edits.into_iter().map(|before| before.body).collect()
}

fn repo() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn pr() -> PrKey {
    PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(7))
}

fn on<'a>(
    conn: &'a mut Connection,
    (repo, pr, id): (&'a Repo, &'a PrKey, &'a str),
    reads: &'a MockPrReads,
    writes: &'a MockPrWrites,
) -> CommentEdit<'a> {
    CommentEdit {
        conn,
        repo,
        pr,
        id,
        reads,
        writes,
    }
}

fn said_by(login: &str, id: u64, body: &str) -> HostComment {
    HostComment {
        id,
        by: Some(login.into()),
        body: body.into(),
    }
}

fn comments(id: u64, body: &str) -> MockPrReads {
    listed(said_by("me", id, body))
}

fn listed(one: HostComment) -> MockPrReads {
    let found = vec![one];
    let mut reads = MockPrReads::new();
    reads
        .expect_conversation()
        .returning(move |_, _| Ok(found.clone()));
    reads.expect_reviews().returning(|_, _| Ok(Vec::new()));
    reads
}

#[test]
fn pr_watchs_comment_is_edited_and_undo_writes_it_back_byte_for_byte() {
    let mut conn = db("undo");
    let (repo, pr) = (repo(), pr());
    let old = Footer::Short.add("old\n\n- a");
    let reads = comments(55, &old);
    let mut writes = MockPrWrites::new();
    writes
        .expect_edit_comment()
        .withf(|_, id, body| id == "55" && body == "new")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let done = on(&mut conn, (&repo, &pr, "55"), &reads, &writes)
        .edit("new")
        .unwrap();
    assert_eq!(
        done.changed,
        Some(Changed {
            text: "PR Watch's comment 55 on orders#7 edited".into(),
            undo: Some("undo-comment orders#7 55 1".into()),
        })
    );

    let reads = comments(55, &Footer::Short.add("new"));
    let mut back = MockPrWrites::new();
    let expected = old.clone();
    back.expect_edit_comment()
        .withf(move |_, id, body| id == "55" && body == expected)
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let undone = on(&mut conn, (&repo, &pr, "55"), &reads, &back)
        .undo(1)
        .unwrap()
        .expect("a kept body");
    assert_eq!(undone.changed.and_then(|changed| changed.undo), None);
    assert_eq!(bodies(&conn), Vec::<String>::new());
}

#[test]
fn another_users_comment_writes_nothing() {
    let mut conn = db("not-ours");
    let (repo, pr) = (repo(), pr());
    let reads = comments(55, "written by hand");
    let why = on(&mut conn, (&repo, &pr, "55"), &reads, &MockPrWrites::new()).edit("new");
    let why = why.err().expect("refused").line;
    assert!(why.contains("is not PR Watch's comment"), "{why}");
}

#[test]
fn a_lock_edit_while_its_pass_runs_says_so_and_edits() {
    let mut conn = db("lock");
    let (repo, pr) = (repo(), pr());
    let lock = Lock {
        id: "55".into(),
        ..Lock::default()
    };
    lock.put(&mut conn, &pr.to_string()).unwrap();
    let body = Footer::Short.add("locked");
    let mut reads = MockPrReads::new();
    reads.expect_conversation().returning(|_, _| Ok(Vec::new()));
    reads.expect_reviews().returning(move |_, _| {
        Ok(vec![HostReview {
            id: 55,
            by: Some("me".into()),
            body: body.clone(),
            ..HostReview::default()
        }])
    });
    let mut writes = MockPrWrites::new();
    writes
        .expect_edit_review()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let done = on(&mut conn, (&repo, &pr, "55"), &reads, &writes)
        .edit("new")
        .unwrap();
    assert!(done.said.contains("within a minute"), "{}", done.said);
}

#[test]
fn a_teammates_pr_watch_comment_writes_nothing() {
    let mut conn = db("teammate");
    let (repo, pr) = (repo(), pr());
    let reads = listed(said_by("bob", 55, &Footer::Short.add("theirs")));
    let why = on(&mut conn, (&repo, &pr, "55"), &reads, &MockPrWrites::new()).edit("new");
    let why = why.err().expect("refused").line;
    assert!(why.contains("is not PR Watch's comment"), "{why}");
}

fn answering(wrote: Wrote) -> MockPrWrites {
    let mut writes = MockPrWrites::new();
    writes
        .expect_edit_comment()
        .times(1)
        .return_once(move |_, _, _| wrote);
    writes
}

#[test]
fn a_lost_answer_keeps_the_old_body_and_a_second_run_offers_its_undo_once() {
    let mut conn = db("lost");
    let (repo, pr) = (repo(), pr());
    let old = Footer::Short.add("old");
    let lost = answering(Wrote::Unsure(Why("timed out".into())));
    let reads = comments(55, &old);
    let first = on(&mut conn, (&repo, &pr, "55"), &reads, &lost).edit("new");
    assert!(first.is_err());
    assert_eq!(bodies(&conn), [old]);

    let reads = comments(55, &Footer::Short.add("new"));
    let again = on(&mut conn, (&repo, &pr, "55"), &reads, &MockPrWrites::new())
        .edit("new")
        .unwrap();
    assert_eq!(token(&again), "undo-comment orders#7 55 1");
    show(&mut conn, "lost", again);
    let third = on(&mut conn, (&repo, &pr, "55"), &reads, &MockPrWrites::new())
        .edit("new")
        .unwrap();
    assert_eq!(third.changed, None);
}

#[test]
fn a_second_run_after_a_shown_edit_offers_nothing() {
    let mut conn = db("twice");
    let (repo, pr) = (repo(), pr());
    let done = edited(&mut conn, &Footer::Short.add("old"), "new");
    show(&mut conn, "twice", done);
    let reads = comments(55, &Footer::Short.add("new"));
    let again = on(&mut conn, (&repo, &pr, "55"), &reads, &MockPrWrites::new())
        .edit("new")
        .unwrap();
    assert_eq!(again.changed, None);
}

#[test]
fn each_lines_undo_takes_back_its_own_edit_or_says_it_cannot() {
    let mut conn = db("two-edits");
    let (repo, pr) = (repo(), pr());
    let [old, a, b] = ["old", "a", "b"].map(|words| Footer::Short.add(words));
    let first = token(&edited(&mut conn, &old, "a"));
    let second = token(&edited(&mut conn, &a, "b"));
    assert_ne!(first, second);

    let reads = comments(55, &b);
    let why = on(&mut conn, (&repo, &pr, "55"), &reads, &MockPrWrites::new()).undo(mark(&first));
    let why = why.err().expect("refused").line;
    assert!(why.contains("changed since"), "{why}");

    for (now, back, line) in [(&b, &a, &second), (&a, &old, &first)] {
        let mut writes = MockPrWrites::new();
        let expected = back.clone();
        writes
            .expect_edit_comment()
            .withf(move |_, _, body| body == expected)
            .times(1)
            .returning(|_, _, _| Wrote::Done(String::new()));
        on(&mut conn, (&repo, &pr, "55"), &comments(55, now), &writes)
            .undo(mark(line))
            .unwrap()
            .expect("a kept body");
    }
}

#[test]
fn a_comment_found_nowhere_is_answered_with_what_this_word_leaves_out() {
    let mut conn = db("inline");
    let (repo, pr) = (repo(), pr());
    let reads = comments(55, "another");
    let why = on(&mut conn, (&repo, &pr, "99"), &reads, &MockPrWrites::new()).edit("new");
    let why = why.err().expect("refused").line;
    assert!(why.contains("edits no inline comment"), "{why}");
}

#[test]
fn a_refused_edit_leaves_the_earlier_undo() {
    let mut conn = db("refused");
    let (repo, pr) = (repo(), pr());
    let first = Footer::Short.add("first");
    let second = Footer::Short.add("second");
    let done = answering(Wrote::Done(String::new()));
    on(&mut conn, (&repo, &pr, "55"), &comments(55, &first), &done)
        .edit("second")
        .unwrap();
    let refusal = answering(Wrote::Refused(Why("no".into())));
    let tried = on(
        &mut conn,
        (&repo, &pr, "55"),
        &comments(55, &second),
        &refusal,
    )
    .edit("third");
    assert!(tried.is_err());
    assert_eq!(bodies(&conn), [first]);
}

#[test]
fn undo_writes_nothing_over_a_later_change() {
    let mut conn = db("moved");
    let (repo, pr) = (repo(), pr());
    let done = answering(Wrote::Done(String::new()));
    let reads = comments(55, &Footer::Short.add("pass runs"));
    on(&mut conn, (&repo, &pr, "55"), &reads, &done)
        .edit("chat's words")
        .unwrap();
    let reads = comments(55, &Footer::Short.add("pass ended"));
    let why = on(&mut conn, (&repo, &pr, "55"), &reads, &MockPrWrites::new()).undo(1);
    let why = why.err().expect("refused").line;
    assert!(why.contains("changed since"), "{why}");
}
