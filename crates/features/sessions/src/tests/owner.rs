use super::*;
use crate::record::Record;
use prw_core::session::Kind;
use prw_store::{keep, store};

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
    let at = |conn: &Db| (place().held(conn, &dir), place().by(conn, &dir));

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

    assert!(place().held(&conn, &dir).is_some());
    assert_eq!(place().by(&conn, &dir).as_deref(), Some("someone"));
    assert_eq!(
        place().nothing_to(&conn, &dir, "stage").as_deref(),
        Some("held by someone, nothing to stage")
    );
    drop(std::fs::remove_dir_all(&*dir));
}

#[test]
fn one_pass_reads_your_sessions_and_each_folder_once() {
    let (conn, dir) = world("pass");
    std::fs::create_dir_all(dir.join("sessions")).unwrap();
    std::fs::write(
        dir.config(),
        r#"{"repos":[{"name":"orders","repo":"acme/orders"}]}"#,
    )
    .unwrap();
    let file = dir.join("sessions/1.json");
    let listed = serde_json::json!({"pid": std::process::id(), "sessionId": "c1", "cwd": "/w", "name": "hand"});
    std::fs::write(&file, listed.to_string()).unwrap();
    let mut git = prw_core::git::MockGit::new();
    git.expect_expanded_url()
        .times(1)
        .return_const(Some("git@github.com:acme/orders.git".to_string()));
    git.expect_current_branch()
        .times(1)
        .return_const(Some("feat".to_string()));
    let looked = Looked::default();
    let on =
        |branch| Owner::of("orders#1", None, branch, Some(&git)).session_in(&looked, &conn, &dir);

    assert_eq!(on("other"), None);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(on("feat").as_deref(), Some("hand"));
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
