use prw_core::githost::MockGitHost;
use prw_core::githost::{HostComment, HostReview, Why, Wrote};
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

fn db(name: &str) -> Db {
    let dir = folder(name);
    let _ = std::fs::remove_dir_all(&dir);
    store::open(&dir.join("pr-watch.db")).unwrap()
}

fn show(conn: &mut Db, name: &str, done: CommentDone) {
    done.show(conn, &StateDir::new(folder(name)), &Caller::You)
        .unwrap();
}

fn edited(conn: &mut Db, from: &str, to: &str) -> CommentDone {
    let (repo, pr) = (repo(), pr());
    let mut host = comments(55, from);
    expect_edit(&mut host, Wrote::Done(String::new()));
    on(conn, (&repo, &pr, "55"), &host).edit(to).unwrap()
}

fn token(done: &CommentDone) -> String {
    let changed = done.changed.as_ref().expect("a change");
    changed.undo.clone().expect("its undo")
}

fn mark(token: &str) -> u32 {
    let (_, mark) = token.rsplit_once(' ').expect("a mark");
    mark.parse().expect("a number")
}

fn bodies(conn: &Db) -> Vec<String> {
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
    conn: &'a mut Db,
    (repo, pr, id): (&'a Repo, &'a PrKey, &'a str),
    host: &'a MockGitHost,
) -> CommentEdit<'a> {
    CommentEdit {
        conn,
        repo,
        pr,
        id,
        host,
    }
}

fn said_by(login: &str, id: u64, body: &str) -> HostComment {
    HostComment {
        id,
        by: Some(login.into()),
        body: body.into(),
    }
}

fn comments(id: u64, body: &str) -> MockGitHost {
    listed(said_by("me", id, body))
}

fn listed(one: HostComment) -> MockGitHost {
    let found = vec![one];
    let mut reads = MockGitHost::new();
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
    let mut host = comments(55, &old);
    host.expect_edit_comment()
        .withf(|_, id, body| id == "55" && body == "new")
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let done = on(&mut conn, (&repo, &pr, "55"), &host)
        .edit("new")
        .unwrap();
    assert_eq!(
        done.changed,
        Some(Changed {
            text: "PR Watch's comment 55 on orders#7 edited".into(),
            undo: Some("undo-comment orders#7 55 1".into()),
        })
    );

    let mut back = comments(55, &Footer::Short.add("new"));
    let expected = old.clone();
    back.expect_edit_comment()
        .withf(move |_, id, body| id == "55" && body == expected)
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let undone = on(&mut conn, (&repo, &pr, "55"), &back)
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
    let host = comments(55, "written by hand");
    let why = on(&mut conn, (&repo, &pr, "55"), &host).edit("new");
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
    let mut host = MockGitHost::new();
    host.expect_conversation().returning(|_, _| Ok(Vec::new()));
    host.expect_reviews().returning(move |_, _| {
        Ok(vec![HostReview {
            id: 55,
            by: Some("me".into()),
            body: body.clone(),
            ..HostReview::default()
        }])
    });
    host.expect_edit_review()
        .times(1)
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    let done = on(&mut conn, (&repo, &pr, "55"), &host)
        .edit("new")
        .unwrap();
    assert!(done.said.contains("within a minute"), "{}", done.said);
}

#[test]
fn a_teammates_pr_watch_comment_writes_nothing() {
    let mut conn = db("teammate");
    let (repo, pr) = (repo(), pr());
    let host = listed(said_by("bob", 55, &Footer::Short.add("theirs")));
    let why = on(&mut conn, (&repo, &pr, "55"), &host).edit("new");
    let why = why.err().expect("refused").line;
    assert!(why.contains("is not PR Watch's comment"), "{why}");
}

fn expect_edit(host: &mut MockGitHost, wrote: Wrote) {
    host.expect_edit_comment()
        .times(1)
        .return_once(move |_, _, _| wrote);
}

#[test]
fn a_lost_answer_keeps_the_old_body_and_a_second_run_offers_its_undo_once() {
    let mut conn = db("lost");
    let (repo, pr) = (repo(), pr());
    let old = Footer::Short.add("old");
    let mut host = comments(55, &old);
    expect_edit(&mut host, Wrote::Unsure(Why("timed out".into())));
    let first = on(&mut conn, (&repo, &pr, "55"), &host).edit("new");
    assert!(first.is_err());
    assert_eq!(bodies(&conn), [old]);

    let host = comments(55, &Footer::Short.add("new"));
    let again = on(&mut conn, (&repo, &pr, "55"), &host)
        .edit("new")
        .unwrap();
    assert_eq!(token(&again), "undo-comment orders#7 55 1");
    show(&mut conn, "lost", again);
    let third = on(&mut conn, (&repo, &pr, "55"), &host)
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
    let host = comments(55, &Footer::Short.add("new"));
    let again = on(&mut conn, (&repo, &pr, "55"), &host)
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

    let host = comments(55, &b);
    let why = on(&mut conn, (&repo, &pr, "55"), &host).undo(mark(&first));
    let why = why.err().expect("refused").line;
    assert!(why.contains("changed since"), "{why}");

    for (now, back, line) in [(&b, &a, &second), (&a, &old, &first)] {
        let mut host = comments(55, now);
        let expected = back.clone();
        host.expect_edit_comment()
            .withf(move |_, _, body| body == expected)
            .times(1)
            .returning(|_, _, _| Wrote::Done(String::new()));
        on(&mut conn, (&repo, &pr, "55"), &host)
            .undo(mark(line))
            .unwrap()
            .expect("a kept body");
    }
}

#[test]
fn a_comment_found_nowhere_is_answered_with_what_this_word_leaves_out() {
    let mut conn = db("inline");
    let (repo, pr) = (repo(), pr());
    let host = comments(55, "another");
    let why = on(&mut conn, (&repo, &pr, "99"), &host).edit("new");
    let why = why.err().expect("refused").line;
    assert!(why.contains("edits no inline comment"), "{why}");
}

#[test]
fn a_refused_edit_leaves_the_earlier_undo() {
    let mut conn = db("refused");
    let (repo, pr) = (repo(), pr());
    let first = Footer::Short.add("first");
    let second = Footer::Short.add("second");
    let mut host = comments(55, &first);
    expect_edit(&mut host, Wrote::Done(String::new()));
    on(&mut conn, (&repo, &pr, "55"), &host)
        .edit("second")
        .unwrap();
    let mut refusal = comments(55, &second);
    expect_edit(&mut refusal, Wrote::Refused(Why("no".into())));
    let tried = on(&mut conn, (&repo, &pr, "55"), &refusal).edit("third");
    assert!(tried.is_err());
    assert_eq!(bodies(&conn), [first]);
}

#[test]
fn undo_writes_nothing_over_a_later_change() {
    let mut conn = db("moved");
    let (repo, pr) = (repo(), pr());
    let mut done = comments(55, &Footer::Short.add("pass runs"));
    expect_edit(&mut done, Wrote::Done(String::new()));
    on(&mut conn, (&repo, &pr, "55"), &done)
        .edit("chat's words")
        .unwrap();
    let host = comments(55, &Footer::Short.add("pass ended"));
    let why = on(&mut conn, (&repo, &pr, "55"), &host).undo(1);
    let why = why.err().expect("refused").line;
    assert!(why.contains("changed since"), "{why}");
}
