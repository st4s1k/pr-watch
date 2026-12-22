use mockall::predicate::eq;
use prw_action::action::DraftWord;
use prw_core::jira::Fail;
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_store::chat::Chat;
use prw_store::testhelp::TestDb;
use prw_tickets::{Asks, MadeInChat};
use serde_json::{json, Value};

use crate::draft::Draft;
use crate::world::{
    answering, creating, fields, lost, made, parent, refused, screen_board, yours_already,
    yours_made_at, World, BODY, GONE_PID, MINUTE, NOW, SITE,
};

fn subtask(w: &mut World, board: &dyn TicketBoard, more: &[&str]) {
    let mut pairs = vec![
        "type=Sub-task",
        "project=PRJ",
        "parent=PRJ-2121",
        "summary=A subtask",
    ];
    pairs.extend_from_slice(more);
    w.set(board, &pairs).unwrap();
}

fn made_in_chat(w: &World, key: &str) -> bool {
    MadeInChat::read(&w.conn).unwrap().has(key, "")
}

#[test]
fn a_create_sends_one_post_with_the_converted_body() {
    let mut w = World::new("create-sends");
    let (board, sent) = creating(Ok(made()));
    w.set(
        &board,
        &[
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            "summary=Add the retry flag",
            "like=PRJ-2121",
            "labels=orders",
        ],
    )
    .unwrap();
    w.say(&board, DraftWord::Body(Ok(BODY))).unwrap();
    let version = w.draft().unwrap()["version"].clone();
    let request = json!({"chat": w.chat.id, "version": 1});
    let stale = w.api().make(&request, &board).1;

    let request = json!({"chat": w.chat.id, "version": version});
    let pressed = w.api().make(&request, &board).1;
    let again = w.press(&board);

    assert_eq!(stale["changed"], true, "{stale}");
    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(pressed["key"], "PRJ-2300");
    assert_eq!(pressed["link"], format!("{SITE}/browse/PRJ-2300"));
    let fields = fields(&sent);
    assert_eq!(fields["project"]["key"], "PRJ");
    assert_eq!(fields["issuetype"]["id"], "10002");
    assert_eq!(fields["summary"], "Add the retry flag");
    assert_eq!(fields["parent"]["key"], "PRJ-2121");
    assert_eq!(
        fields["assignee"]["accountId"], "me-id",
        "under your story it is yours"
    );
    assert_eq!(fields["labels"], json!(["orders"]), "not the sibling's");
    let kinds: Vec<&str> = fields["description"]["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["paragraph", "paragraph", "heading", "orderedList"]);
    assert!(w.draft().is_none(), "the draft is gone");
    assert!(made_in_chat(&w, "PRJ-2300"), "its Start is yours");
    assert!(w
        .rows("status")
        .iter()
        .any(|one| one["text"].as_str().unwrap().contains("PRJ-2300 created")));
    assert_eq!(again["ok"], false, "never a second create: {again}");
}

#[test]
fn a_field_jira_requires_is_asked_never_guessed() {
    let mut w = World::new("create-asks");
    let board = screen_board();
    w.set(&board, &["type=Task", "project=PRJ", "summary=A task"])
        .unwrap();

    let pressed = w.press(&board);

    assert_eq!(pressed["ok"], false, "{pressed}");
    assert_eq!(
        pressed["message"],
        "Jira needs Team for this ticket: ask in the chat."
    );
}

#[test]
fn a_chat_on_a_ticket_edits_any_ticket_with_no_guard_and_jira_changes_on_your_press() {
    let mut w = World::new("create-update");
    let mut board = screen_board();
    board
        .expect_edit_ticket()
        .withf(|key, body| {
            key.as_str() == "PRJ-2121" && body["description"].to_string().contains("The new words.")
        })
        .times(1)
        .returning(|_, _| Ok(()));
    w.say(
        &board,
        DraftWord::Edit {
            key: "PRJ-2121",
            shape: Ok(()),
        },
    )
    .unwrap();
    w.say(
        &board,
        DraftWord::Body(Ok("# Add the gift flag\n\nThe new words.\n")),
    )
    .unwrap();

    let request = json!({"chat": w.chat.id});
    let updated = w.api().change(&request, &board).1;

    assert_eq!(updated["ok"], true, "{updated}");
    assert_eq!(updated["message"], "PRJ-2121 updated.");
    assert!(!made_in_chat(&w, "PRJ-2121"), "it was not made here");
}

#[test]
fn a_failed_create_ends_in_one_dot() {
    let mut w = World::new("create-one-dot");
    let (board, _) = creating(refused("HTTP 400: assignee: Please select a valid user."));
    subtask(&mut w, &board, &["assignee=Dora Kay"]);

    let pressed = w.press(&board);

    assert_eq!(
        pressed["message"],
        "Jira refused the assignee Dora Kay. Ask in the chat for another one."
    );
}

#[test]
fn a_refused_field_keeps_jiras_words() {
    let mut w = World::new("create-refused-field");
    let (board, _) = creating(refused("HTTP 400: components: Component is required."));
    subtask(&mut w, &board, &[]);

    let pressed = w.press(&board);

    assert_eq!(pressed["ok"], false, "{pressed}");
    assert_eq!(
        pressed["message"],
        "Jira did not accept it: HTTP 400: components: Component is required. Ask in the chat to change it."
    );
    assert!(w.draft().is_some(), "the draft is kept");
    assert!(!made_in_chat(&w, "PRJ-2300"), "no ticket was made");
    let draft = w.draft().unwrap();
    assert!(draft["unanswered"].is_null(), "no press is lost: {draft}");
}

#[test]
fn an_assignee_refused_with_another_field_keeps_both() {
    let mut w = World::new("create-refused-both");
    let (board, _) = creating(refused(
        "HTTP 400: assignee: Please select a valid user.; components: Component is required.",
    ));
    subtask(&mut w, &board, &["assignee=Dora Kay"]);

    let pressed = w.press(&board);

    assert_eq!(
        pressed["message"],
        "Jira did not accept it: HTTP 400: assignee: Please select a valid user.; components: Component is required. Ask in the chat to change it."
    );
}

#[test]
fn a_refused_assignee_without_a_name_keeps_jiras_words() {
    let mut w = World::new("create-refused-me");
    let (board, _) = creating(refused("HTTP 400: assignee: Please select a valid user."));
    subtask(&mut w, &board, &["assignee=me"]);

    let pressed = w.press(&board);

    assert_eq!(
        pressed["message"],
        "Jira did not accept it: HTTP 400: assignee: Please select a valid user. Ask in the chat to change it."
    );
}

#[test]
fn the_criteria_reach_jira_in_order_with_their_numbers() {
    let mut w = World::new("create-criteria");
    let (board, sent) = creating(Ok(made()));
    subtask(&mut w, &board, &[]);
    let body = "## Acceptance criteria\n\n1. **Void a paid order**  \n   **Given** a paid order  \n   **Then** it is voided\n\n2. **Void a free order**  \n   **Given** a free order  \n   **Then** it is voided\n";
    w.say(&board, DraftWord::Body(Ok(body))).unwrap();

    assert_eq!(w.press(&board)["ok"], true);

    let fields = fields(&sent);
    let lists: Vec<&Value> = fields["description"]["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["type"] == "orderedList")
        .collect();
    let orders: Vec<i64> = lists
        .iter()
        .map(|one| one["attrs"]["order"].as_i64().unwrap())
        .collect();
    assert_eq!(orders, [1, 2], "{fields}");
    for (list, title) in lists.iter().zip(["Void a paid order", "Void a free order"]) {
        assert!(list.to_string().contains(title), "{title} in {list}");
    }
}

#[test]
fn a_pressing_left_by_a_dead_word_does_not_block_the_next_press() {
    let mut w = World::new("create-dead-press");
    let (mut board, sent) = creating(Ok(made()));
    board
        .expect_recent_created()
        .times(1)
        .returning(|_, _, _| Ok(Vec::new()));
    w.titled(&board);

    w.pressing(std::process::id(), NOW);
    let held = w.press(&board);
    w.pressing(GONE_PID, NOW);
    let freed = w.press(&board);

    assert_eq!(held["message"], "It is being sent now.", "{held}");
    assert_eq!(freed["ok"], true, "{freed}");
    assert_eq!(sent.lock().unwrap().len(), 1);
}

#[test]
fn a_pressing_older_than_the_stuck_limit_does_not_block_the_next_press() {
    let mut w = World::new("create-stuck-press");
    let (mut board, sent) = creating(Ok(made()));
    board
        .expect_recent_created()
        .times(1)
        .returning(|_, _, _| Ok(Vec::new()));
    w.titled(&board);
    let stuck = prw_types::clock::LOCK_STUCK;

    w.pressing(std::process::id(), NOW - stuck + 1);
    let held = w.press(&board);
    w.pressing(std::process::id(), NOW - stuck);
    let freed = w.press(&board);

    assert_eq!(held["message"], "It is being sent now.", "{held}");
    assert_eq!(freed["ok"], true, "{freed}");
    assert_eq!(sent.lock().unwrap().len(), 1);
}

#[test]
fn with_no_jira_login_a_draft_says_what_it_lacks_and_a_full_one_sends_nothing() {
    let mut w = World::new("create-no-login");
    let board = screen_board();
    let mut no_login_board = MockTicketBoard::new();
    no_login_board
        .expect_check_login()
        .returning(|| Err(Fail::NoLogin("no Jira login saved".into())));
    let chat = w.chat.id.clone();
    w.say_in(&chat, &no_login_board, DraftWord::Set(&["project=PRJ"]))
        .unwrap();
    let request = json!({"chat": chat});

    let untitled = w.api().make(&request, &no_login_board).1;
    w.set(&board, &["summary=A task"]).unwrap();
    let full = w.api().make(&request, &no_login_board).1;

    assert_eq!(
        untitled["message"],
        "The draft has no summary yet. Ask in the chat."
    );
    assert_eq!(
        full["message"],
        "Jira refused: your login or its rights do not let you do this. Check your email and token on the setup page, then try again."
    );
    assert!(w.draft().is_some(), "the draft is kept");
}

#[test]
fn a_link_is_sent_once_after_the_ticket_with_its_kind() {
    let mut w = World::new("create-link");
    let (mut board, _) = creating(Ok(made()));
    board
        .expect_link_tickets()
        .with(
            eq("Blocks"),
            eq("PRJ-2122".parse::<prw_types::TicketKey>().unwrap()),
            eq("PRJ-2300".parse::<prw_types::TicketKey>().unwrap()),
        )
        .times(1)
        .returning(|_, _, _| Ok(()));
    w.titled(&board);
    w.set(&board, &["link=is blocked by PRJ-2122"]).unwrap();

    let pressed = w.press(&board);

    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(pressed["message"], "PRJ-2300 created.", "{pressed}");
    assert!(pressed.get("notLinked").is_none(), "{pressed}");
    let said = w.rows("status");
    assert!(
        said.iter()
            .all(|one| !one["text"].as_str().unwrap().contains("not linked")),
        "{said:?}"
    );
}

#[test]
fn a_draft_with_answers_closes_its_ask_from_any_chat() {
    let mut w = World::new("create-answers");
    let (other_board, _) = creating(Ok(made()));
    let (board, sent) = creating(Ok(made()));
    let (ask, _) = Asks::ask(
        &mut w.conn,
        "PRJ-2121",
        "PRJ-2121",
        "Bump the bootstrap image",
        "outside this story",
        "PRJ-2121-build",
        NOW,
    )
    .unwrap();
    let ask_id = ask["id"].as_str().unwrap().to_string();
    let pr_chat = Chat::open_record(&mut w.conn, &json!({"pr": "org/repo#42"}), NOW).unwrap();
    let other_chat = Chat::open_record(&mut w.conn, &json!({"pr": "org/repo#43"}), NOW).unwrap();

    w.say_in(
        &other_chat.id,
        &other_board,
        DraftWord::Set(&[
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            "summary=Unlinked subtask",
        ]),
    )
    .unwrap();
    let shown = w
        .say_in(&other_chat.id, &other_board, DraftWord::Show(Ok(())))
        .unwrap();
    assert!(
        shown.contains("waiting asks:")
            && shown.contains(&format!("{ask_id} \u{b7} Bump the bootstrap image")),
        "{shown}"
    );
    let other_read = w.api().read(&json!({"chat": other_chat.id})).1;
    assert_eq!(other_read["answers"], "", "{other_read}");

    let unlinked = w
        .api()
        .make(&json!({"chat": other_chat.id}), &other_board)
        .1;
    assert_eq!(unlinked["ok"], true, "{unlinked}");
    assert_eq!(
        Asks::get(&w.conn, &ask_id).unwrap()["state"],
        "open",
        "draft without answers leaves ask open"
    );

    let answer_pair = format!("answers={ask_id}");
    w.say_in(
        &pr_chat.id,
        &board,
        DraftWord::Set(&[
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            &answer_pair,
            "summary=Bump the bootstrap image",
        ]),
    )
    .unwrap();
    let pr_read = w.api().read(&json!({"chat": pr_chat.id})).1;
    assert_eq!(pr_read["answers"], "Bump the bootstrap image", "{pr_read}");

    let pressed = w.api().make(&json!({"chat": pr_chat.id}), &board).1;
    assert_eq!(pressed["ok"], true, "{pressed}");
    let after = Asks::get(&w.conn, &ask_id).unwrap();
    assert_eq!(after["state"], "created", "{after}");
    assert_eq!(after["created"], "PRJ-2300", "{after}");
    let sent_fields = fields(&sent);
    assert!(sent_fields.get("answers").is_none(), "{sent_fields}");
}

#[test]
fn update_applies_sprint_id_and_skips_set_sprint_when_empty() {
    let mut w = World::new("create-update-sprint-id");
    let mut board = screen_board();
    board.expect_project_sprints().times(0);
    board
        .expect_edit_ticket()
        .withf(|key, _| key.as_str() == "PRJ-2121")
        .times(1)
        .returning(|_, _| Ok(()));
    board
        .expect_set_sprint()
        .with(
            eq("PRJ-2121".parse::<prw_types::TicketKey>().unwrap()),
            eq(42),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    w.say(
        &board,
        DraftWord::Edit {
            key: "PRJ-2121",
            shape: Ok(()),
        },
    )
    .unwrap();
    w.set(&board, &["sprint=42 (Sprint 42)"]).unwrap();
    let preview = w.read();
    assert!(
        preview["lines"][1]
            .as_str()
            .unwrap()
            .contains("sprint (Sprint 42)"),
        "{preview}"
    );

    let request = json!({"chat": w.chat.id});
    let updated = w.api().change(&request, &board).1;

    assert_eq!(updated["ok"], true, "{updated}");
    assert_eq!(updated["message"], "PRJ-2121 updated.");
}

#[test]
fn update_resolves_active_sprint_and_rejects_unknown_sprint_before_editing() {
    let mut w = World::new("create-update-sprint-active");
    let mut board = screen_board();
    board
        .expect_project_sprints()
        .with(eq("PRJ"))
        .returning(|_| {
            Ok(vec![prw_core::jira::ticket::Sprint {
                id: Some(77),
                name: "Sprint 77".into(),
                state: "active".into(),
                ..prw_core::jira::ticket::Sprint::default()
            }])
        });
    board
        .expect_edit_ticket()
        .withf(|key, _| key.as_str() == "PRJ-2121")
        .times(1)
        .returning(|_, _| Ok(()));
    board
        .expect_set_sprint()
        .with(
            eq("PRJ-2121".parse::<prw_types::TicketKey>().unwrap()),
            eq(77),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    w.say(
        &board,
        DraftWord::Edit {
            key: "PRJ-2121",
            shape: Ok(()),
        },
    )
    .unwrap();
    w.set(&board, &["sprint=No Such Sprint"]).unwrap();

    let request = json!({"chat": w.chat.id});
    let bad = w.api().change(&request, &board).1;
    assert_eq!(bad["ok"], false, "{bad}");
    assert!(
        bad["message"].as_str().unwrap().contains("No Such Sprint"),
        "{bad}"
    );
    assert!(w.draft().is_some(), "draft is kept on invalid sprint");

    w.set(&board, &["sprint=active"]).unwrap();
    let good = w.api().change(&request, &board).1;
    assert_eq!(good["ok"], true, "{good}");
    assert!(w.draft().is_none());
}

const OWN_EDIT_AT: &str = "2026-11-02T09:00:00.000+0000";
const OTHER_EDIT_AT: &str = "2026-11-02T10:30:00.000+0000";

fn update_again_after_a_failed_sprint(name: &str, jira_changed_to: Option<&str>) -> (u16, Value) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    let mut w = World::new(name);
    let updated = Arc::new(Mutex::new(None::<String>));
    let sprints = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&updated);
    let mut board = crate::world::screen_board_reading(move |key| {
        let mut ticket = crate::world::screen_ticket(key)?;
        if let Some(at) = seen.lock().unwrap().as_ref() {
            ticket.updated = at.clone();
        }
        Ok(ticket)
    });
    let marks = Arc::clone(&updated);
    board.expect_edit_ticket().returning(move |_, _| {
        *marks.lock().unwrap() = Some(OWN_EDIT_AT.to_string());
        Ok(())
    });
    let tries = Arc::clone(&sprints);
    board.expect_set_sprint().returning(move |_, _| {
        if tries.fetch_add(1, Ordering::SeqCst) == 0 {
            Err(Fail::Failed {
                status: Some(503),
                line: "Service Unavailable".into(),
            })
        } else {
            Ok(())
        }
    });
    w.say(
        &board,
        DraftWord::Edit {
            key: "PRJ-2121",
            shape: Ok(()),
        },
    )
    .unwrap();
    w.set(&board, &["sprint=42 (Sprint 42)"]).unwrap();
    let request = json!({"chat": w.chat.id});
    let first = w.api().change(&request, &board).1;
    assert_eq!(first["ok"], false, "{first}");
    if let Some(at) = jira_changed_to {
        *updated.lock().unwrap() = Some(at.to_string());
    }

    w.api().change(&request, &board)
}

#[test]
fn an_update_pressed_again_after_its_sprint_failed_is_not_taken_for_a_change_in_jira() {
    let (_, again) = update_again_after_a_failed_sprint("update-again", None);

    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(again["message"], "PRJ-2121 updated.");
}

#[test]
fn an_update_pressed_again_after_someone_else_changed_the_ticket_says_changed_in_jira() {
    let (code, again) =
        update_again_after_a_failed_sprint("update-again-other", Some(OTHER_EDIT_AT));

    assert_eq!(code, 409, "{again}");
    assert_eq!(again["ok"], false, "{again}");
    assert_eq!(
        again["message"],
        "Changed in Jira since it was read: check the before and after again."
    );
    assert!(again.get("changedInJira").is_none(), "{again}");
}

#[test]
fn create_pressed_again_after_a_lost_answer_takes_the_ticket_jira_made() {
    let mut w = World::new("create-lost-found");
    let mut board = answering(vec![Err(lost())]);
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(Some(parent())), eq(12))
        .times(1)
        .returning(|_, _, _| Ok(vec![yours_already("PRJ-2290", "A task")]));
    w.titled(&board);

    let first = w.press(&board);
    w.now += 2 * MINUTE;
    let again = w.press(&board);

    assert_eq!(
        first["message"],
        format!("Jira did not answer well (no answer from {SITE}: operation timed out). The draft is kept: try again in a minute."),
        "{first}"
    );
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(again["key"], "PRJ-2290");
    assert_eq!(again["link"], format!("{SITE}/browse/PRJ-2290"));
    assert!(w
        .rows("status")
        .iter()
        .any(|one| one["text"].as_str().unwrap().contains("PRJ-2290 created")));
}

#[test]
fn create_pressed_again_after_a_server_error_takes_the_ticket_jira_made() {
    let mut w = World::new("create-server-error");
    let mut board = answering(vec![Err(Fail::Failed {
        status: Some(504),
        line: "HTTP 504".into(),
    })]);
    board
        .expect_recent_created()
        .times(1)
        .returning(|_, _, _| Ok(vec![yours_already("PRJ-2290", "A task")]));
    w.titled(&board);

    let first = w.press(&board);
    let again = w.press(&board);

    assert_eq!(
        first["message"],
        "Jira did not answer well (HTTP 504). The draft is kept: try again in a minute."
    );
    assert_eq!(again["key"], "PRJ-2290", "never a second ticket: {again}");
}

const FULL: &str = "database or disk is full";

fn board_whose_links_run(work: impl Fn() + Send + 'static) -> MockTicketBoard {
    let mut board = answering(vec![Ok(made())]);
    board.expect_link_tickets().returning(move |_, _, _| {
        work();
        Ok(())
    });
    board
}

#[test]
fn a_made_ticket_is_marked_as_yours_when_only_its_first_mark_failed() {
    let mut w = World::new("create-first-mark-fails");
    let db = w.state_dir.db();
    let board = board_whose_links_run({
        let db = db.clone();
        move || TestDb::accept_inserts(&db, "serve").unwrap()
    });
    w.titled(&board);
    w.set(&board, &["link=is blocked by PRJ-2122"]).unwrap();
    TestDb::refuse_inserts(&db, "serve", FULL).unwrap();

    let pressed = w.press(&board);

    assert_eq!(pressed["message"], "PRJ-2300 created.");
    assert!(w.draft().is_none(), "the draft is done");
    assert!(made_in_chat(&w, "PRJ-2300"), "its Start is yours");
}

#[test]
fn a_made_ticket_that_cannot_be_marked_keeps_its_draft_and_the_next_press_finds_it() {
    let mut w = World::new("create-no-mark");
    let mut board = board_whose_links_run(|| ());
    board
        .expect_recent_created()
        .returning(|_, _, _| Ok(vec![yours_already("PRJ-2300", "A task")]));
    w.titled(&board);
    w.set(&board, &["link=is blocked by PRJ-2122"]).unwrap();
    let db = w.state_dir.db();
    TestDb::refuse_inserts(&db, "serve", FULL).unwrap();

    let failed = w.press(&board);
    let said = w.rows("status");
    let held = MadeInChat::read(&w.conn).unwrap().has("PRJ-2300", "A task");
    TestDb::accept_inserts(&db, "serve").unwrap();
    let again = w.press(&board);

    assert_eq!(failed["ok"], false, "{failed}");
    assert_eq!(failed["message"], format!("pr-watch.db: {FULL}"));
    assert_eq!(said, Vec::<Value>::new(), "nothing says it is created yet");
    assert!(held, "Plan by itself leaves it to you meanwhile");
    assert_eq!(again["message"], "PRJ-2300 created.");
    assert!(w.draft().is_none(), "the draft is done");
    assert!(made_in_chat(&w, "PRJ-2300"), "its Start is yours");
}

#[test]
fn a_made_ticket_whose_chat_line_cannot_be_kept_keeps_its_draft_too() {
    let mut w = World::new("create-no-line");
    let mut board = answering(vec![Ok(made())]);
    board
        .expect_recent_created()
        .returning(|_, _, _| Ok(vec![yours_already("PRJ-2300", "A task")]));
    w.titled(&board);
    let db = w.state_dir.db();
    TestDb::refuse_inserts(&db, "chat_messages", FULL).unwrap();

    let failed = w.press(&board);
    let kept = w.draft();
    TestDb::accept_inserts(&db, "chat_messages").unwrap();
    let again = w.press(&board);

    assert_eq!(failed["message"], format!("pr-watch.db: {FULL}"));
    assert!(kept.is_some(), "the draft waits for the next press");
    assert_eq!(again["message"], "PRJ-2300 created.");
    assert!(w.draft().is_none(), "the draft is done");
    assert!(made_in_chat(&w, "PRJ-2300"), "its Start is yours");
}

fn listed_when_asked_for(board: &mut MockTicketBoard, reach: u64) {
    board
        .expect_recent_created()
        .returning(move |_, _, minutes| {
            Ok(if minutes >= reach {
                vec![yours_already("PRJ-2290", "A task")]
            } else {
                Vec::new()
            })
        });
}

#[test]
fn create_pressed_again_half_an_hour_after_a_lost_answer_takes_the_ticket_jira_made() {
    let mut w = World::new("create-lost-half-an-hour");
    let mut board = answering(vec![Err(lost()), Ok(made())]);
    listed_when_asked_for(&mut board, 30);
    w.titled(&board);

    w.press(&board);
    w.now += 30 * MINUTE;
    let again = w.press(&board);

    assert_eq!(again["key"], "PRJ-2290", "never a second ticket: {again}");
}

fn pressed_again_with_an_older_twin(name: &str, made_since: &[&str]) -> Value {
    let mut w = World::new(name);
    let mut board = answering(vec![Err(lost()), Ok(made())]);
    let mut listed = vec![yours_made_at("PRJ-2280", "A task", NOW - 5 * MINUTE)];
    listed.extend(
        made_since
            .iter()
            .map(|key| yours_made_at(key, "A task", NOW + 1)),
    );
    board
        .expect_recent_created()
        .returning(move |_, _, _| Ok(listed.clone()));
    w.titled(&board);

    w.press(&board);
    w.now += 5 * MINUTE;
    w.press(&board)
}

#[test]
fn a_ticket_of_the_same_title_made_before_the_press_is_not_taken_for_the_lost_one() {
    let again = pressed_again_with_an_older_twin("create-lost-twin-both", &["PRJ-2290"]);

    assert_eq!(again["key"], "PRJ-2290", "{again}");
}

#[test]
fn when_only_a_ticket_made_before_the_press_is_there_a_new_one_is_posted() {
    let again = pressed_again_with_an_older_twin("create-lost-twin-only", &[]);

    assert_eq!(again["key"], "PRJ-2300", "{again}");
}

#[test]
fn a_second_lost_answer_still_looks_back_to_the_first_press() {
    let mut w = World::new("create-lost-twice");
    let mut board = answering(vec![Err(lost()), Err(lost()), Ok(made())]);
    listed_when_asked_for(&mut board, 40);
    w.titled(&board);

    w.press(&board);
    w.now += 20 * MINUTE;
    w.press(&board);
    w.now += 20 * MINUTE;
    let third = w.press(&board);

    assert_eq!(third["key"], "PRJ-2290", "never a second ticket: {third}");
}

#[test]
fn a_draft_marked_before_the_mark_had_a_time_looks_back_ten_minutes() {
    let mut w = World::new("create-lost-no-time");
    let mut board = answering(Vec::new());
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(Some(parent())), eq(10))
        .times(1)
        .returning(|_, _, _| Ok(vec![yours_already("PRJ-2290", "A task")]));
    w.titled(&board);
    let chat = w.chat.id.clone();
    Draft::new(&mut w.conn, &chat)
        .update(|one| one["unanswered"] = json!(true))
        .unwrap();

    let pressed = w.press(&board);

    assert_eq!(pressed["key"], "PRJ-2290", "{pressed}");
}

#[test]
fn create_pressed_again_after_a_lost_answer_posts_when_jira_made_nothing() {
    let mut w = World::new("create-lost-none");
    let mut board = answering(vec![Err(lost()), Ok(made())]);
    board
        .expect_recent_created()
        .times(1)
        .returning(|_, _, _| Ok(vec![yours_already("PRJ-2290", "Another task")]));
    w.titled(&board);

    w.press(&board);
    let again = w.press(&board);

    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(again["key"], "PRJ-2300");
}

#[test]
fn a_first_create_never_takes_a_ticket_of_yours_with_the_same_summary() {
    let mut w = World::new("create-first-no-look");
    let mut board = answering(vec![Ok(made())]);
    board.expect_recent_created().times(0);
    w.titled(&board);

    let pressed = w.press(&board);

    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(pressed["key"], "PRJ-2300");
}

#[test]
fn a_look_that_fails_after_a_lost_answer_keeps_the_draft_and_looks_again() {
    let mut w = World::new("create-lost-look-fails");
    let mut board = answering(vec![Err(lost())]);
    let looks = std::sync::Mutex::new(
        vec![Err(lost()), Ok(vec![yours_already("PRJ-2290", "A task")])].into_iter(),
    );
    board
        .expect_recent_created()
        .times(2)
        .returning(move |_, _, _| looks.lock().unwrap().next().unwrap());
    w.titled(&board);

    w.press(&board);
    let failed = w.press(&board);
    let again = w.press(&board);

    assert_eq!(
        failed["message"],
        format!("Jira did not answer well (no answer from {SITE}: operation timed out). The draft is kept: try again in a minute."),
        "{failed}"
    );
    assert_eq!(again["key"], "PRJ-2290", "{again}");
}

fn pressed_after_a_cut_off(name: &str, pid: u32, since: i64, listed_minutes: u64) -> Value {
    let mut w = World::new(name);
    let mut board = answering(Vec::new());
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(Some(parent())), eq(listed_minutes))
        .times(1)
        .returning(move |_, _, _| Ok(vec![yours_made_at("PRJ-2290", "A task", NOW - since)]));
    w.titled(&board);
    w.pressing(pid, NOW - since);

    w.press(&board)
}

#[test]
fn create_pressed_again_after_a_quit_takes_the_ticket_jira_made() {
    let pressed = pressed_after_a_cut_off("create-quit-found", GONE_PID, 2 * MINUTE, 12);

    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(pressed["key"], "PRJ-2290");
}

#[test]
fn create_pressed_again_after_a_stuck_press_takes_the_ticket_jira_made() {
    let stuck = prw_types::clock::LOCK_STUCK;
    let pressed = pressed_after_a_cut_off("create-stuck-found", std::process::id(), stuck, 20);

    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(pressed["key"], "PRJ-2290");
}

#[test]
fn a_ticket_of_the_same_title_made_before_the_cut_off_press_is_not_taken() {
    let mut w = World::new("create-quit-twin");
    let mut board = answering(vec![Ok(made())]);
    board
        .expect_recent_created()
        .times(1)
        .returning(|_, _, _| Ok(vec![yours_made_at("PRJ-2280", "A task", NOW - 7 * MINUTE)]));
    w.titled(&board);
    w.pressing(GONE_PID, NOW - 2 * MINUTE);

    let pressed = w.press(&board);

    assert_eq!(pressed["key"], "PRJ-2300", "{pressed}");
}

#[test]
fn a_press_cut_off_after_a_lost_answer_still_looks_back_to_the_lost_one() {
    let mut w = World::new("create-lost-then-quit");
    let mut board = answering(vec![Err(lost())]);
    board
        .expect_recent_created()
        .with(eq("PRJ"), eq(Some(parent())), eq(50))
        .times(1)
        .returning(|_, _, _| Ok(vec![yours_already("PRJ-2290", "A task")]));
    w.titled(&board);
    w.press(&board);
    w.pressing(GONE_PID, NOW + 20 * MINUTE);

    w.now += 40 * MINUTE;
    let pressed = w.press(&board);

    assert_eq!(pressed["key"], "PRJ-2290", "{pressed}");
}

#[test]
fn a_look_that_fails_after_a_quit_keeps_the_draft_and_looks_again() {
    let mut w = World::new("create-quit-look-fails");
    let mut board = answering(Vec::new());
    let looks = std::sync::Mutex::new(
        vec![Err(lost()), Ok(vec![yours_already("PRJ-2290", "A task")])].into_iter(),
    );
    board
        .expect_recent_created()
        .times(2)
        .returning(move |_, _, _| looks.lock().unwrap().next().unwrap());
    w.titled(&board);
    w.pressing(GONE_PID, NOW);

    let failed = w.press(&board);
    let kept = w.draft();
    let again = w.press(&board);

    assert_eq!(failed["ok"], false, "{failed}");
    assert!(kept.is_some(), "the draft is kept");
    assert_eq!(again["key"], "PRJ-2290", "{again}");
}

#[test]
fn an_update_pressed_again_after_a_quit_never_looks_for_a_made_ticket() {
    let mut w = World::new("update-quit");
    let mut board = screen_board();
    board.expect_recent_created().times(0);
    board
        .expect_edit_ticket()
        .times(1)
        .returning(|_, _| Err(lost()));
    w.say(
        &board,
        DraftWord::Edit {
            key: "PRJ-2121",
            shape: Ok(()),
        },
    )
    .unwrap();
    w.pressing(GONE_PID, NOW);

    let request = json!({"chat": w.chat.id});
    let pressed = w.api().change(&request, &board).1;

    assert_eq!(pressed["ok"], false, "{pressed}");
    let draft = w.draft().unwrap();
    assert!(draft["unanswered"].is_null(), "{draft}");
}

#[test]
fn a_create_while_the_drafts_cannot_be_read_says_why_and_works_once_they_can() {
    let mut w = World::new("create-unreadable");
    let (board, _) = creating(Ok(made()));
    w.titled(&board);
    let db = w.state_dir.db();
    let request = json!({"chat": w.chat.id});

    TestDb::rename_table(&db, "drafts", "drafts_gone").unwrap();
    let (code, broken) = w.api().make(&request, &board);
    TestDb::rename_table(&db, "drafts_gone", "drafts").unwrap();
    let again = w.press(&board);

    assert_eq!(code, 500, "{broken}");
    assert!(
        broken["message"]
            .as_str()
            .unwrap()
            .contains("no such table: drafts"),
        "{broken}"
    );
    assert_eq!(again["ok"], true, "{again}");
}

#[test]
fn an_update_while_the_drafts_cannot_be_read_says_why() {
    let mut w = World::new("update-unreadable");
    let board = screen_board();
    let db = w.state_dir.db();
    let request = json!({"chat": w.chat.id});

    TestDb::rename_table(&db, "drafts", "drafts_gone").unwrap();
    let (code, broken) = w.api().change(&request, &board);

    assert_eq!(code, 500, "{broken}");
}

#[test]
fn a_create_of_a_draft_that_is_not_json_says_so() {
    let mut w = World::new("create-not-json");
    let board = screen_board();
    w.titled(&board);
    w.conn
        .write(|tx| tx.exec("UPDATE drafts SET data = '{cut'", []))
        .unwrap();
    let request = json!({"chat": w.chat.id});

    let (code, broken) = w.api().make(&request, &board);

    assert_eq!(code, 500, "{broken}");
    assert!(
        broken["message"]
            .as_str()
            .unwrap()
            .starts_with("the draft is not JSON: "),
        "{broken}"
    );
}

#[test]
fn a_create_with_no_draft_says_it_is_not_there() {
    let mut w = World::new("create-no-draft");
    let board = screen_board();
    let request = json!({"chat": w.chat.id});

    let (code, gone) = w.api().make(&request, &board);

    assert_eq!(code, 404, "{gone}");
    assert_eq!(gone["message"], "That draft is not there any more.");
}
