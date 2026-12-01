use super::*;

fn story(id: &str) -> Record {
    Record {
        id: id.into(),
        kind: Kind::Build,
        key: "PRJ-2121".into(),
        folder: "/s/checkouts/tickets/trading-PRJ-2121".into(),
        ..Record::default()
    }
}

#[test]
fn a_second_story_session_is_named_by_its_repo_from_its_record() {
    assert_eq!(
        Member::role_of(&story("PRJ-2121-trading-build"), 2),
        "story@trading"
    );
    assert_eq!(
        Member::role_of(&story("plan-PRJ-2121-trading"), 2),
        "story@trading"
    );
}

#[test]
fn the_first_story_session_is_the_story() {
    assert_eq!(
        Member::role_of(&story("PRJ-2121-trading-build"), 1),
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

fn kept(name: &str, rows: &[Row]) -> (std::path::PathBuf, Connection) {
    let dir = std::env::temp_dir().join(format!("prw-members-{name}-{}", std::process::id()));
    let conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
    for (n, one) in rows.iter().enumerate() {
        let at = 100 + i64::try_from(n).unwrap_or(i64::MAX);
        conn.execute(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, now)
             VALUES (?1, ?2, ?3, ?4, ?2, ?1, ?5, ?6, ?7, '', ?6, 'secret words')",
            rusqlite::params![one.id, one.kind, one.key, one.pr, one.claude, at, one.state],
        )
        .unwrap();
    }
    (dir, conn)
}

fn world(name: &str) -> (std::path::PathBuf, Connection, Card) {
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
    let members = Members::of(&conn, &card);
    assert_eq!(roles(&members), ["review#5", "fix#5", "story"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn your_own_session_comes_first_among_the_same_sessions_with_its_state_and_no_text() {
    let (dir, conn, card) = world("seen");
    let members = Members::with_yours(&conn, &card);
    assert_eq!(roles(&members), ["yours", "review#5", "fix#5", "story"]);
    assert_eq!(
        members.states(),
        [
            format!(
                "yours  PRJ-1-orders-mine  running, busy or idle unknown  since {}",
                prw_core::clock::stamp(106)
            ),
            format!(
                "review#5  orders-5-review  ended  since {}",
                prw_core::clock::stamp(103)
            ),
            format!(
                "fix#5  PRJ-1-orders-5-fix  waits for approval  since {}",
                prw_core::clock::stamp(102)
            ),
            format!(
                "story  PRJ-1-build  working  since {}",
                prw_core::clock::stamp(101)
            ),
        ]
    );
    assert!(members.list().contains("secret words"));
    assert!(members.states().iter().all(|line| !line.contains("secret")));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn your_own_session_that_ended_says_ended_and_one_that_lives_does_not_claim_to_work() {
    let record = |state: &str| Record {
        kind: Kind::Mine,
        state: state.into(),
        ..Record::default()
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
        ..Record::default()
    };
    assert_eq!(Member::state_word(&record), "waits for approval");
}

#[test]
fn a_card_with_no_session_lists_none() {
    let (dir, conn) = kept("none", &[]);
    let members = Members::with_yours(&conn, &Card::default());
    assert_eq!(members.states(), Vec::<String>::new());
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
fn the_heads_list_your_own_first_with_the_idle_time_and_no_text() {
    let (dir, conn, card) = world("heads");
    let members = Members::with_yours(&conn, &card);
    let heads = members.heads(&conn, &[listed("c3", "", false, 500)]);
    let names: Vec<&str> = heads
        .iter()
        .filter_map(|one| one["name"].as_str())
        .collect();
    assert_eq!(
        names,
        [
            "PRJ-1-orders-mine",
            "orders-5-review",
            "PRJ-1-orders-5-fix",
            "PRJ-1-build"
        ]
    );
    let yours = &heads[0];
    assert_eq!(
        (
            &yours["yours"],
            &yours["live"],
            &yours["busy"],
            &yours["updated"]
        ),
        (&json!(true), &json!(true), &json!(false), &json!(500)),
        "idle since its last update in Claude's own list"
    );
    assert_eq!(
        (&heads[3]["live"], &heads[3]["updated"]),
        (&json!(false), &json!(101)),
        "a session Claude does not list keeps its own time"
    );
    assert!(heads
        .iter()
        .all(|one| !one.to_string().contains("secret words")));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_states_say_which_session_holds_the_ticket() {
    let (dir, conn, card) = world("holder");
    let members = Members::with_yours(&conn, &card);
    let holder = listed("c9", "PRJ-1 keys", true, 500);
    let lines = members.states_holding(Some(&holder));
    assert_eq!(lines.len(), members.states().len() + 1);
    assert_eq!(
        lines.last().map(String::as_str),
        Some("yours, started outside PR Watch  PRJ-1 keys  holds the ticket  in /w/orders")
    );
    assert_eq!(members.states_holding(None), members.states());
    std::fs::remove_dir_all(dir).unwrap();
}
