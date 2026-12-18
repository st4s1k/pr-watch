use super::*;
use prw_store::store;
use prw_types::clock;

#[test]
fn on_it_clock_uses_later_of_read_and_session_start() {
    let db = std::env::temp_dir().join(format!("prw-thread-clock-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let conn = store::open(&db).unwrap();
    let read_early = clock::parse("2026-12-09T12:11:00Z").unwrap();
    let began = clock::parse("2026-12-09T15:24:00Z").unwrap();
    let now = clock::parse("2026-12-09T15:25:00Z").unwrap();

    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &read_early.to_string())
        .unwrap();

    let session = Record {
        began,
        since: began,
        ..Record::new("fix-shop-1".parse().unwrap())
    };
    let told = Told {
        session: &session,
        heard: vec!["f1".into()],
        at: Some(began),
        stopped: false,
    };
    let one = Open {
        id: "f1".into(),
        mark: "f1".into(),
        key: "f1".into(),
        comment: false,
    };

    let owner = Lines::owner(&conn, "shop#1", now, Some(&told), None, &one);
    assert_eq!(owner["kind"], "on it");
    assert_eq!(owner["since"], stamp(began));

    let read_late = clock::parse("2026-12-09T15:24:30Z").unwrap();
    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &read_late.to_string())
        .unwrap();
    let owner_late = Lines::owner(&conn, "shop#1", now, Some(&told), None, &one);
    assert_eq!(owner_late["kind"], "on it");
    assert_eq!(owner_late["since"], stamp(read_late));
    let _ = std::fs::remove_file(&db);
}

#[test]
fn owner_line_does_not_reuse_first_opening_read_for_reopened_finding() {
    let db = std::env::temp_dir().join(format!("prw-thread-reopen-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let conn = store::open(&db).unwrap();
    let began = clock::parse("2026-12-09T15:24:00Z").unwrap();
    let now = clock::parse("2026-12-09T15:25:00Z").unwrap();

    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &began.to_string())
        .unwrap();

    let session = Record {
        began,
        since: began,
        ..Record::new("fix-shop-1".parse().unwrap())
    };
    let told = Told {
        session: &session,
        heard: vec!["f1".into()],
        at: Some(began),
        stopped: false,
    };
    let reopened = Open {
        id: "f1".into(),
        mark: "f1@2".into(),
        key: "f1".into(),
        comment: false,
    };

    let owner = Lines::owner(&conn, "shop#1", now, Some(&told), None, &reopened);
    assert_eq!(owner["kind"], "waits");
    let _ = std::fs::remove_file(&db);
}

#[test]
fn rebase_leftovers_at_the_own_head_are_offered_unless_staged_or_live_session() {
    use prw_core::git::{Files, MockGit};
    use prw_core::githost::MockGitHost;
    use prw_store::checkouts::{REBASE_STOPPED, UNSAVED};

    let root = std::env::temp_dir().join(format!("prw-thread-leftovers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let state_dir = StateDir::new(root.clone());
    let conn = store::open(&root.join("state.db")).unwrap();
    let pr_key: PrKey = "orders#167".parse().unwrap();
    let place = state_dir.pr_worktree(&pr_key);
    std::fs::create_dir_all(place.join(".git")).unwrap();

    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    git.expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(|_, _| Ok(vec!["src/a.rs".into()]));
    let branches = MockGitHost::new();
    let checkouts = Checkouts::new(&state_dir, &git, &branches);

    let card = json!({
        "repo": "orders",
        "number": 167,
        "head": "0000111",
        "branch": "ORD-5",
        "state": Pr::YourCall.id(),
        "why": format!("{REBASE_STOPPED}: {UNSAVED}"),
        "staged": false,
    });
    let pass = Pass {
        live: Vec::new(),
        looked: Looked::default(),
    };
    let thread = Lines::thread(
        &conn,
        &state_dir,
        None,
        Some(&checkouts),
        1000,
        &pass,
        &card,
    )
    .unwrap();
    assert_eq!(thread["tell"]["leftovers"], json!(["src/a.rs"]));

    let mut staged_card = card.clone();
    staged_card["staged"] = json!(true);
    let staged_thread = Lines::thread(
        &conn,
        &state_dir,
        None,
        Some(&checkouts),
        1000,
        &pass,
        &staged_card,
    )
    .unwrap();
    assert!(staged_thread["tell"].is_null());

    let live_pass = Pass {
        live: vec![Record {
            folder: place.to_string_lossy().into_owned(),
            ..Record::new("fix-orders-167".parse().unwrap())
        }],
        looked: Looked::default(),
    };
    let live_thread = Lines::thread(
        &conn,
        &state_dir,
        None,
        Some(&checkouts),
        1000,
        &live_pass,
        &card,
    )
    .unwrap();
    assert!(live_thread["tell"].is_null());

    let _ = std::fs::remove_dir_all(&root);
}
