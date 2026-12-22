use super::*;
use mockall::predicate::eq;
use prw_core::git::MockGit;
use prw_store::store;
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;
use serde_json::json;

fn world(name: &str) -> Db {
    let dir = fresh_dir(&format!("prw-pulled-{name}"));
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    keep::Keep::on(&conn)
        .note_put(
            "pushed",
            "orders#167",
            &json!({"sha": "abc1234567", "own": "fix-orders-167"}).to_string(),
        )
        .unwrap();
    conn
}

fn mine() -> Vec<OpenPr> {
    vec![OpenPr {
        key: "orders#167".into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(167),
        title: "Fix the total".into(),
        word: "fixing".into(),
        owner: "you".into(),
        branch: "fix-total".into(),
        head: "abc1234567".into(),
        mine: true,
        findings: Vec::new(),
    }]
}

fn git(has: bool) -> MockGit {
    let mut git = MockGit::new();
    git.expect_current_branch()
        .with(eq(Path::new("/work/orders")))
        .returning(|_| Some("fix-total".into()));
    git.expect_is_ancestor()
        .with(eq(Path::new("/work/orders")), eq("abc1234567"), eq("HEAD"))
        .returning(move |_, _, _| has);
    git
}

fn note(conn: &mut Db, git: &MockGit) -> String {
    Pulled {
        folder: "/work/orders",
        session: "claude-yours",
        git,
    }
    .note(conn, &mine())
}

#[test]
fn a_copy_behind_its_own_sessions_push_is_told_to_pull_once() {
    let mut conn = world("behind");
    let git = git(false);

    let first = note(&mut conn, &git);
    let again = note(&mut conn, &git);

    assert!(
        first.starts_with("PR Watch pushed abc1234 on fix-total: pull before you work."),
        "{first}"
    );
    assert_eq!(again, "");
}

#[test]
fn a_copy_that_has_the_push_is_told_nothing() {
    let mut conn = world("has");

    assert_eq!(note(&mut conn, &git(true)), "");
}

#[test]
fn a_folder_on_no_branch_is_told_nothing() {
    let mut conn = world("detached");
    let mut git = MockGit::new();
    git.expect_current_branch().returning(|_| None);

    assert_eq!(note(&mut conn, &git), "");
}

#[test]
fn a_stop_that_cannot_be_read_says_nothing_until_it_is_read() {
    let mut conn = world("stop-unread");
    let git = git(false);
    Tell::of("another-session", "orders#167")
        .stop(&mut conn)
        .unwrap();

    TestDb::hide_note(&conn, "tellstopped", "orders#167").unwrap();
    let (unread, lines) = prw_core::log::captured(|| note(&mut conn, &git));
    TestDb::show_note(&conn, "tellstopped", "orders#167").unwrap();
    let after = note(&mut conn, &git);

    assert_eq!(unread, "");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("orders#167: "), "{lines:?}");
    assert!(after.starts_with("PR Watch pushed abc1234"), "{after}");
}
