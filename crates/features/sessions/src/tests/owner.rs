use super::*;
use crate::record::Record;
use prw_core::session::Kind;
use prw_store::{keep, store};
use prw_types::loads::{Load, Loads};

use crate::testhelp::TestSessions;

fn world(name: &str) -> (Db, StateDir) {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-owner-{}-{name}", std::process::id())),
    );
    std::env::set_var("CLAUDE_CONFIG_DIR", &*dir);
    let conn = store::open(&dir.join("pr-watch.db")).unwrap();
    (conn, dir)
}

fn place() -> Owner<'static> {
    static ZZZ: std::sync::LazyLock<TicketKey> =
        std::sync::LazyLock::new(|| "ZZZ-1".parse().unwrap());
    Owner::of("orders#167", Some(&ZZZ), "zzz-branch", None)
}

#[test]
fn held_and_by_name_the_same_holds() {
    let (mut conn, dir) = world("holds");
    let at = |conn: &Db| {
        (
            place().held(conn, &dir).unwrap(),
            place().by(conn, &dir).unwrap(),
        )
    };

    let (held, by) = at(&conn);
    assert!(held.is_none() && by.is_none());

    keep::Keep::on(&conn)
        .note_put("claim", "orders#167", "a terminal")
        .unwrap();
    let (held, by) = at(&conn);
    assert_eq!(by.as_deref(), Some("a terminal"));
    assert!(held.unwrap().contains("claimed by a terminal"));

    let session = Record {
        kind: Kind::Fix,
        pr: "orders#167".into(),
        ..Record::new("fix-orders-167-1".parse().unwrap())
    };
    Record::claim(&mut conn, &session, false).unwrap();
    keep::Keep::on(&conn)
        .note_put("claim", "orders#167", "fix-orders-167-1")
        .unwrap();
    let (held, by) = at(&conn);
    assert!(held.is_none() && by.is_none());

    keep::Keep::on(&conn)
        .note_del("claim", "orders#167")
        .unwrap();
    keep::Keep::on(&conn)
        .note_put("ticket-claim", "ZZZ-1", r#"{"by":"x","at":""}"#)
        .unwrap();
    let (held, by) = at(&conn);
    assert!(held.is_some() && by.as_deref() == Some("x"));
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn a_claim_that_cannot_be_read_is_held_by_someone() {
    let (conn, dir) = world("unread");
    keep::Keep::on(&conn)
        .note_put("ticket-claim", "ZZZ-1", "{")
        .unwrap();

    assert!(place().held(&conn, &dir).unwrap().is_some());
    assert_eq!(place().by(&conn, &dir).unwrap().as_deref(), Some("someone"));
    assert_eq!(
        place().nothing_to(&conn, &dir, "stage").unwrap().as_deref(),
        Some("held by someone, nothing to stage")
    );
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn one_pass_reads_your_sessions_and_each_folder_once() {
    let (conn, dir) = world("pass");
    std::fs::write(
        dir.config(),
        r#"{"repos":[{"name":"orders","repo":"acme/orders"}]}"#,
    )
    .unwrap();
    TestSessions::yours(&dir, "hand").unwrap();
    let mut git = prw_core::git::MockGit::new();
    git.expect_expanded_url()
        .times(1)
        .return_const(Some("git@github.com:acme/orders.git".to_string()));
    git.expect_current_branch()
        .times(1)
        .return_const(Some("feat".to_string()));
    let looked = Looked::default();
    let on = |branch| {
        Owner::of("orders#1", None, branch, Some(&git))
            .session_in(&looked, &conn, &dir)
            .unwrap()
    };

    assert_eq!(on("other"), None);
    std::fs::remove_dir_all(dir.join("sessions")).unwrap();
    assert_eq!(on("feat").as_deref(), Some("hand"));
    drop(std::fs::remove_dir_all(&*dir));
}

const UNREAD: &str = "PR Watch cannot read its sessions right now: ";

fn unread<T>(answer: Result<Option<T>, Failure>) -> bool {
    answer.is_err_and(|why| why.line.starts_with(UNREAD))
}

#[test]
fn a_damaged_session_is_never_read_as_no_session_of_yours() {
    let (mut conn, dir) = world("damaged");
    TestSessions::yours(&dir, "ZZZ-1 by hand").unwrap();
    assert_eq!(
        place().session(&conn, &dir).unwrap().as_deref(),
        Some("ZZZ-1 by hand")
    );
    TestSessions::damaged_running(&mut conn, &"fix-shop-9".parse().unwrap()).unwrap();

    assert!(unread(place().held(&conn, &dir)));
    assert!(unread(place().by(&conn, &dir)));
    assert!(unread(place().nothing_to(&conn, &dir, "stage")));
    assert!(unread(place().session(&conn, &dir)));
    assert!(unread(place().holder(&conn, &dir)));
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn a_damaged_session_that_ended_changes_no_answer() {
    let (mut conn, dir) = world("damaged-ended");
    TestSessions::damaged_ended(&mut conn, &"fix-shop-9".parse().unwrap()).unwrap();

    assert_eq!(place().held(&conn, &dir).unwrap(), None);
    assert_eq!(place().by(&conn, &dir).unwrap(), None);
    assert_eq!(place().session(&conn, &dir).unwrap(), None);
    assert_eq!(place().holder(&conn, &dir).unwrap(), None);

    TestSessions::yours(&dir, "ZZZ-1 by hand").unwrap();
    let name = Some("ZZZ-1 by hand");
    let held = place().held(&conn, &dir).unwrap().unwrap();
    assert!(
        held.starts_with("ZZZ-1 is held by your session ZZZ-1 by hand"),
        "{held}"
    );
    assert_eq!(place().by(&conn, &dir).unwrap().as_deref(), name);
    assert_eq!(place().session(&conn, &dir).unwrap().as_deref(), name);
    let holder = place().holder(&conn, &dir).unwrap().unwrap();
    assert_eq!(holder.name, "ZZZ-1 by hand");
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn one_pass_tries_a_list_of_sessions_that_cannot_be_read_once() {
    let (mut conn, dir) = world("damaged-pass");
    TestSessions::damaged_running(&mut conn, &"fix-shop-9".parse().unwrap()).unwrap();
    let looked = Looked::default();
    Loads::reset();

    for key in ["orders#1", "orders#2"] {
        let owner = Owner::of(key, None, "feat", None);
        assert!(unread(owner.held_in(&looked, &conn, &dir)), "{key}");
    }

    assert_eq!(Loads::count(Load::Sessions), 1);
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn a_claim_by_a_session_whose_record_is_damaged_is_never_read_as_no_claim() {
    let (mut conn, dir) = world("damaged-claim");
    TestSessions::damaged_running(&mut conn, &"fix-shop-9".parse().unwrap()).unwrap();
    keep::Keep::on(&conn)
        .note_put("claim", "orders#167", "fix-shop-9")
        .unwrap();

    assert!(unread(place().claim(&conn)));
    drop(std::fs::remove_dir_all(&*dir));
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::Owner;

    proptest! {
        #[test]
        fn a_key_is_looked_for_in_any_text_without_stopping(
            text in Texts::new()
                .pieces(&["PRJ-12", "prj-12", "\u{df}", "\u{130}", "-", "\u{e9}PRJ-12\u{e9}"])
                .samples(&["fix prj-12 now", "\u{df}\u{df}PRJ-12\u{130}"])
                .strategy()
        ) {
            let _ = Owner::names(&text, "PRJ-12");
            let _ = Owner::names(&text, &text);
        }
    }
}
