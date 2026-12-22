use super::*;

fn story(id: &str) -> Record {
    Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse("PRJ-2121"),
        folder: "/s/checkouts/tickets/storage-PRJ-2121".into(),
        ..Record::new(id.parse().unwrap())
    }
}

#[test]
fn a_second_story_session_is_named_by_its_repo_from_its_record() {
    assert_eq!(
        Member::role_of(&story("PRJ-2121-storage-build"), 2),
        "story@storage"
    );
    assert_eq!(
        Member::role_of(&story("plan-PRJ-2121-storage"), 2),
        "story@storage"
    );
}

#[test]
fn the_first_story_session_is_the_story() {
    assert_eq!(
        Member::role_of(&story("PRJ-2121-storage-build"), 1),
        "story"
    );
}

struct Row {
    id: &'static str,
    kind: &'static str,
    key: &'static str,
    pr: &'static str,
    claude: &'static str,
    state: &'static str,
}

fn row(id: &'static str, kind: &'static str, state: &'static str) -> Row {
    Row {
        id,
        kind,
        key: "PRJ-1",
        pr: "",
        claude: "",
        state,
    }
}

fn kept(name: &str, rows: &[Row]) -> (std::path::PathBuf, Db) {
    let dir = std::env::temp_dir().join(format!("prw-members-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    for (n, one) in rows.iter().enumerate() {
        let at = 100 + i64::try_from(n).unwrap_or(i64::MAX);
        conn.write(|tx| tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, now)
             VALUES (?1, ?2, ?3, ?4, ?2, ?1, ?5, ?6, ?7, '', ?6, 'secret words')",
            prw_store::store::params![one.id, one.kind, one.key, one.pr, one.claude, at, one.state],
        ))
        .unwrap();
    }
    (dir, conn)
}

fn world(name: &str) -> (std::path::PathBuf, Db, Card) {
    let (dir, conn) = kept(
        name,
        &[
            Row {
                claude: "c1",
                ..row("PRJ-1-plan", "plan", "idle")
            },
            Row {
                claude: "c1",
                ..row("PRJ-1-build", "build", "working")
            },
            Row {
                pr: "orders#5",
                ..row("PRJ-1-orders-5-fix", "fix", "waits_for_approval")
            },
            Row {
                pr: "orders#5",
                key: "",
                ..row("orders-5-review", "review", "ended")
            },
            row("PRJ-1-orders-conflict", "conflict", "working"),
            row("PRJ-1-orders-ticket-chat", "chat", "idle"),
            Row {
                claude: "c3",
                ..row("PRJ-1-orders-mine", "mine", "working")
            },
            Row {
                key: "PRJ-9",
                ..row("PRJ-9-build", "build", "working")
            },
        ],
    );
    let card = Card {
        keys: vec!["PRJ-1".into()],
        prs: vec!["orders#5".into()],
        ids: Vec::new(),
    };
    (dir, conn, card)
}

fn roles(members: &Members) -> Vec<&str> {
    members.iter().map(|one| one.role.as_str()).collect()
}

#[test]
fn a_chat_tells_the_story_fix_and_review_sessions_and_a_plan_that_went_on_is_the_build() {
    let (dir, conn, card) = world("tells");
    let members = Members::with_yours(&conn, &card).unwrap();
    let theirs: Vec<&str> = members
        .iter()
        .filter(|one| one.record.kind != Kind::Mine)
        .map(|one| one.role.as_str())
        .collect();
    assert_eq!(theirs, ["review#5", "fix#5", "story"]);
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn your_own_session_comes_first_among_the_same_sessions_with_its_state_and_no_text() {
    let (dir, conn, card) = world("seen");
    let members = Members::with_yours(&conn, &card).unwrap();
    assert_eq!(roles(&members), ["yours", "review#5", "fix#5", "story"]);
    assert_eq!(
        members.states(),
        [
            format!(
                "yours  PRJ-1-orders-mine  running, busy or idle unknown  since {}",
                prw_types::clock::stamp(106)
            ),
            format!(
                "review#5  orders-5-review  ended  since {}",
                prw_types::clock::stamp(103)
            ),
            format!(
                "fix#5  PRJ-1-orders-5-fix  waits for approval  since {}",
                prw_types::clock::stamp(102)
            ),
            format!(
                "story  PRJ-1-build  working  since {}",
                prw_types::clock::stamp(101)
            ),
        ]
    );
    assert!(members.list().contains("secret words"));
    assert!(members.states().iter().all(|line| !line.contains("secret")));
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn your_own_session_that_ended_says_ended_and_one_that_lives_does_not_claim_to_work() {
    let record = |state: &str| Record {
        kind: Kind::Mine,
        state: state.into(),
        ..Record::new("mine-1".parse().unwrap())
    };
    assert_eq!(Member::state_word(&record("ended")), "ended");
    assert_eq!(
        Member::state_word(&record("working")),
        "running, busy or idle unknown"
    );
}

#[test]
fn a_state_with_an_underscore_reads_as_words() {
    let record = Record {
        kind: Kind::Fix,
        state: "waits_for_approval".into(),
        ..Record::new("fix-1".parse().unwrap())
    };
    assert_eq!(Member::state_word(&record), "waits for approval");
}

#[test]
fn a_card_with_no_session_lists_none() {
    let (dir, conn) = kept("none", &[]);
    let members = Members::with_yours(&conn, &Card::default()).unwrap();
    assert_eq!(members.states(), Vec::<String>::new());
    assert_eq!(members.list(), "No session of this card is known.\n");
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_sessions_read_that_fails_is_not_an_empty_card() {
    let (dir, conn, card) = world("unread");
    prw_store::testhelp::TestDb::rename_table(
        &dir.join("pr-watch.db"),
        "sessions",
        "sessions_gone",
    )
    .unwrap();
    let read = Members::with_yours(&conn, &card).map(|members| members.list());
    let why = read.unwrap_err();
    assert!(
        why.line.starts_with("the sessions could not be read: "),
        "{why}"
    );
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_damaged_session_of_another_pr_leaves_the_cards_sessions_and_is_logged() {
    let (dir, conn, card) = world("damaged");
    conn.write(|tx| {
        tx.exec(
            "UPDATE sessions SET kind = 'unread', state = 'ended', pr = 'billing#7' WHERE id = 'PRJ-9-build'",
            [],
        )
    })
    .unwrap();
    let (members, lines) = prw_core::log::captured(|| Members::with_yours(&conn, &card).unwrap());
    assert_eq!(roles(&members), ["yours", "review#5", "fix#5", "story"]);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("billing#7: its session PRJ-9-build could not be read"),
        "{lines:?}"
    );
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_session_whose_read_fails_is_not_an_unknown_one() {
    let (dir, conn, _) = world("unread-id");
    assert!(Member::by_id(&conn, "PRJ-1-build").unwrap().is_some());
    assert!(Member::by_id(&conn, "PRJ-1-gone").unwrap().is_none());
    prw_store::testhelp::TestDb::rename_table(
        &dir.join("pr-watch.db"),
        "sessions",
        "sessions_gone",
    )
    .unwrap();
    assert!(Member::by_id(&conn, "PRJ-1-build").is_err());
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}

fn listed(session: &str, name: &str, busy: bool, updated: i64) -> Listed {
    Listed {
        pid: 1,
        session: session.into(),
        name: name.into(),
        folder: "/w/orders".into(),
        busy,
        waiting: false,
        socket: String::new(),
        started: 100,
        updated,
    }
}

#[test]
fn the_states_say_which_session_holds_the_ticket() {
    let (dir, conn, card) = world("holder");
    let members = Members::with_yours(&conn, &card).unwrap();
    let holder = listed("c9", "PRJ-1 keys", true, 500);
    let lines = members.states_holding(Some(&holder));
    assert_eq!(lines.len(), members.states().len() + 1);
    assert_eq!(
        lines.last().map(String::as_str),
        Some("yours, started outside PR Watch  PRJ-1 keys  holds the ticket  in /w/orders")
    );
    assert_eq!(members.states_holding(None), members.states());
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}
