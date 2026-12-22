use mockall::predicate::{always, eq};
use prw_action::action::DraftWord;
use prw_core::jira::ticket::Person;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::chat::{Chat, ENDED};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::api::NewTicketApi;
use crate::draft::Draft;
use crate::world::{
    creating, edit, fields, found_people, made, screen_board, screen_fields, screen_ticket,
    screen_types, unasked_board, Sent, World, SITE,
};

fn file_body(w: &World, name: &str, text: &str) -> String {
    let path = w.folder.join(name);
    std::fs::write(&path, text).unwrap();
    format!("@{}", path.display())
}

#[test]
fn needs_names_the_field_jira_requires_with_its_values() {
    let mut w = World::new("words-needs");
    let board = screen_board();
    w.set(&board, &["type=Task", "project=PRJ", "summary=A task"])
        .unwrap();

    let needs = w.say(&board, DraftWord::Needs).unwrap();

    assert_eq!(needs, "Team (customfield_10300): Orders, Ops\n");
}

#[test]
fn edit_reads_any_ticket_and_the_draft_shows_its_body_change() {
    let mut w = World::new("words-edit");
    let board = screen_board();

    w.say(&board, edit("PRJ-2122")).unwrap();
    w.set(&board, &["summary=Another name"]).unwrap();
    let again = w.say(&board, edit("PRJ-2121")).unwrap();
    w.say(
        &board,
        DraftWord::Body(Ok("# Add the gift flag\n\nThe new words.\n")),
    )
    .unwrap();

    assert_eq!(again, "editing PRJ-2121\n");
    let draft = w.read();
    assert_eq!(draft["mode"], "edit");
    assert_eq!(draft["before"]["body"], "The old words.");
    assert_eq!(draft["diff"]["head"], "Description · 1 changed", "{draft}");
    assert_eq!(draft["diff"]["rows"][0]["parts"][1]["text"], "old");
}

#[test]
fn a_body_given_as_a_file_goes_in_whole_and_a_file_that_cannot_be_taken_is_named_and_changes_nothing(
) {
    let mut w = World::new("words-body-file");
    let board = screen_board();
    let text = "Run `make` with $HOME and $(x).\nThe user's `flag` isn't set, kept as \\n here.";
    let given = file_body(&w, "body.md", text);

    w.say(&board, DraftWord::Body(Ok(&given))).unwrap();
    let shown = w.say(&board, DraftWord::Show(Ok(()))).unwrap();

    assert_eq!(w.draft().unwrap()["body"], text);
    let changed = w.rows("changed");
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0]["fields"]["undo"].is_string());
    assert!(shown.contains("body: 2 lines"), "{shown}");
    let missing = format!("@{}", w.folder.join("none.md").display());
    let large = file_body(&w, "large.md", &"x".repeat((1 << 20) + 1));
    for path in [missing, large] {
        let refused = w.say(&board, DraftWord::Body(Ok(&path))).unwrap_err();
        assert_eq!(refused.code, 2, "{path}");
        assert!(refused.line.contains(&path), "{path}: {}", refused.line);
        assert_eq!(w.draft().unwrap()["body"], text, "{path}");
    }
}

#[test]
fn an_assignee_named_once_in_jira_keeps_its_id_and_shows_its_name() {
    let mut w = World::new("words-assignee-once");
    let unread_board = unasked_board();
    let (board, sent) = creating(Ok(made()));
    w.set(
        &unread_board,
        &[
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            "summary=A subtask",
            "assignee=me",
        ],
    )
    .unwrap();

    w.set(&board, &["assignee=Dora Kay"]).unwrap();

    assert_eq!(w.read()["assignee"], "Dora Kay");
    assert_eq!(w.press(&board)["ok"], true);
    assert_eq!(fields(&sent)["assignee"]["accountId"], "d-1");
}

#[test]
fn an_assignee_jira_has_twice_or_never_is_refused_with_names() {
    let mut w = World::new("words-assignee-refused");
    let board = screen_board();
    w.set(&board, &["summary=x"]).unwrap();

    let twice = w.set(&board, &["assignee=Ann Lee"]).unwrap_err();
    let never = w.set(&board, &["assignee=Zed"]).unwrap_err();

    assert_eq!(twice.code, 2);
    assert!(
        twice.line.contains("a-1") && twice.line.contains("a-2"),
        "{}",
        twice.line
    );
    assert!(never.line.contains("Zed Bo"), "{}", never.line);
    assert_eq!(w.read()["assignee"], "");
    assert_eq!(w.rows("changed").len(), 1, "only the summary");
}

#[test]
fn a_set_that_changes_only_the_id_says_changed_and_moves_the_version() {
    let mut w = World::new("words-assignee-id");
    let board = unasked_board();
    w.set(&board, &["assignee=a-1 (Ann Lee)"]).unwrap();
    let before = w.draft().unwrap()["version"].as_i64().unwrap();

    let second = w.set(&board, &["assignee=a-2 (Ann Lee)"]).unwrap();

    assert!(second.contains("kept changed"), "{second}");
    assert_eq!(w.draft().unwrap()["version"].as_i64(), Some(before + 1));
    assert_eq!(w.rows("changed").len(), 2);
}

#[test]
fn a_name_ending_in_a_bracket_is_looked_up_and_me_is_not_printed_as_an_id() {
    let mut w = World::new("words-assignee-bracket");
    let mut board = MockTicketBoard::new();
    board.expect_check_login().returning(|| Ok(()));
    board.expect_find_people().returning(|query| match query {
        "Ann" => Ok(vec![Person {
            account_id: "a-1".parse().ok(),
            display_name: "Ann Lee".into(),
            active: true,
            ..Person::default()
        }]),
        _ => Ok(found_people(query)),
    });
    board
        .expect_read_ticket()
        .returning(|key, _| screen_ticket(key));
    board.expect_issue_types().returning(screen_types);
    board.expect_create_fields().returning(screen_fields);
    w.set(&board, &["project=PRJ", "summary=A task"]).unwrap();

    let named = w.set(&board, &["assignee=Ann Lee (External)"]).unwrap_err();
    w.set(&board, &["assignee=me"]).unwrap();
    let shown = w.show(&board);

    assert!(named.line.contains("Ann Lee"), "looked up: {}", named.line);
    assert!(!shown.contains("\"me\""), "{shown}");
}

#[test]
fn show_prints_each_field_and_what_is_missing() {
    let mut w = World::new("words-show");
    let board = screen_board();
    w.set(&board, &["type=Task", "project=PRJ", "summary=A task"])
        .unwrap();

    let shown = w.show(&board);

    for line in ["project: PRJ", "summary: A task", "missing: Team"] {
        assert!(shown.contains(line), "{line} in {shown}");
    }
}

#[test]
fn a_second_show_of_one_version_adds_no_row() {
    let mut w = World::new("words-show-twice");
    let board = screen_board();
    w.set(&board, &["project=PRJ", "summary=A task"]).unwrap();

    w.show(&board);
    let again = w.show(&board);
    let rows_once = w.rows("draft").len();
    w.set(&board, &["summary=Another"]).unwrap();
    w.show(&board);

    assert!(again.contains("already in the chat"), "{again}");
    assert_eq!(rows_once, 1);
    assert_eq!(w.rows("draft").len(), 2);
}

#[test]
fn a_show_after_create_adds_no_draft_row() {
    let mut w = World::new("words-show-after-create");
    let (board, _) = creating(Ok(made()));
    w.titled(&board);
    assert_eq!(w.press(&board)["ok"], true);

    let shown = w.show(&board);
    let read = w.read();
    w.titled(&board);

    assert_eq!(shown, "no draft to show: none is open in this chat\n");
    assert_eq!(read["ok"], false, "no draft is made by looking: {read}");
    assert_eq!(
        w.rows("draft").len(),
        2,
        "the next draft gets its own row, though it counts from 1 again"
    );
}

#[test]
fn a_typed_create_it_creates_the_ticket_once_and_a_second_makes_no_second_ticket() {
    let mut w = World::new("words-create-twice");
    let (board, _) = creating(Ok(made()));
    w.titled(&board);

    let first = w.say(&board, DraftWord::Create { anyway: false }).unwrap();
    let again = w.say(&board, DraftWord::Create { anyway: false }).unwrap();

    assert_eq!(first, format!("PRJ-2300 created. {SITE}/browse/PRJ-2300\n"));
    assert_eq!(again, "PRJ-2300 created. Nothing was sent again.\n");
}

#[test]
fn a_typed_update_it_changes_the_ticket_once() {
    let mut w = World::new("words-update-twice");
    let mut board = screen_board();
    board
        .expect_edit_ticket()
        .with(
            eq("PRJ-2121".parse::<prw_types::TicketKey>().unwrap()),
            always(),
        )
        .times(1)
        .returning(|_, _| Ok(()));
    w.say(&board, edit("PRJ-2121")).unwrap();
    w.say(
        &board,
        DraftWord::Body(Ok("# Add the gift flag\n\nThe new words.\n")),
    )
    .unwrap();

    let first = w.say(&board, DraftWord::Update).unwrap();
    let again = w.say(&board, DraftWord::Update).unwrap();

    assert_eq!(first, format!("PRJ-2121 updated. {SITE}/browse/PRJ-2121\n"));
    assert_eq!(again, "PRJ-2121 updated. Nothing was sent again.\n");
}

#[test]
fn the_word_and_the_press_make_the_same_call() {
    let mut w = World::new("words-same-call");
    let (board, sent) = creating(Ok(made()));
    let (pressed_board, pressed_sent) = creating(Ok(made()));
    w.titled(&board);
    let by_word = w.chat.id.clone();
    w.chat = w.another_chat("two");
    w.titled(&pressed_board);

    w.say_in(&by_word, &board, DraftWord::Create { anyway: false })
        .unwrap();
    let pressed = w.press(&pressed_board);

    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(fields(&sent), fields(&pressed_sent));
}

#[test]
fn create_over_an_edit_draft_and_update_over_a_new_one_name_the_other_word() {
    let mut w = World::new("words-other-word");
    let board = screen_board();
    w.titled(&board);

    let update = w.say(&board, DraftWord::Update).unwrap_err();
    w.say(&board, edit("PRJ-2121")).unwrap();
    let create = w
        .say(&board, DraftWord::Create { anyway: false })
        .unwrap_err();

    assert_eq!(update.line, "this draft makes a new ticket: run `create`");
    assert_eq!(create.line, "this draft changes PRJ-2121: run `update`");
}

#[test]
fn discard_is_the_one_word_a_closed_chat_still_takes() {
    let mut w = World::new("words-discard-closed");
    let board = screen_board();
    let id = w.chat.id.clone();
    w.damage_draft(&id);
    Chat::set(&mut w.conn, &id, None, ENDED, "").unwrap();

    let shown = w.say(&board, DraftWord::Show(Ok(()))).unwrap_err();
    let first = w.say(&board, DraftWord::Discard).unwrap();
    let again = w.say(&board, DraftWord::Discard).unwrap();

    assert_eq!(shown.line, format!("chat {id} is not open"));
    assert_eq!(first, "draft discarded\n");
    assert_eq!(again, "no draft to discard: none is open in this chat\n");
    assert_eq!(w.chats_with_a_draft(), Vec::<String>::new());
}

#[test]
fn discard_removes_an_open_draft_and_reports_when_none_is_open() {
    let mut w = World::new("words-discard");
    let board = screen_board();
    w.titled(&board);

    let first = w.say(&board, DraftWord::Discard).unwrap();
    let again = w.say(&board, DraftWord::Discard).unwrap();

    assert_eq!(first, "draft discarded\n");
    assert_eq!(again, "no draft to discard: none is open in this chat\n");
    assert!(w.draft().is_none());
    let changed = w.rows("changed");
    assert_eq!(
        changed.last().unwrap()["text"],
        "Changed: draft discarded",
        "{changed:?}"
    );
}

#[test]
fn an_edit_refuses_each_field_update_does_not_send_and_asks_jira_nothing() {
    let mut w = World::new("words-edit-refuses");
    w.say(&screen_board(), edit("PRJ-2121")).unwrap();
    let before = w.draft();
    let changed = w.rows("changed").len();
    let unasked = unasked_board();

    for name in [
        "type",
        "project",
        "parent",
        "answers",
        "assignee",
        "labels",
        "priority",
        "like",
        "looks-like",
        "customfield_1",
        "link",
        "unlink",
    ] {
        let value = match name {
            "link" => "is blocked by PRJ-2122",
            "parent" | "like" | "looks-like" | "unlink" => "PRJ-2122",
            "project" => "PRJ",
            _ => "Ann",
        };
        let refused = w.set(&unasked, &[&format!("{name}={value}")]).unwrap_err();
        assert_eq!(refused.code, 2, "{name}");
        assert!(
            refused.line.contains(&format!("so {name} is not set.")),
            "{name}: {}",
            refused.line
        );
    }
    let like = w.say(&unasked, DraftWord::Like("PRJ-2122")).unwrap_err();

    assert!(like.line.contains("so like is not set."), "{}", like.line);
    assert_eq!(w.draft(), before);
    assert_eq!(w.rows("changed").len(), changed);
}

#[test]
fn a_set_on_an_edit_with_one_refused_field_changes_none_and_names_each_refused_once() {
    let mut w = World::new("words-edit-all-or-nothing");
    w.say(&screen_board(), edit("PRJ-2121")).unwrap();
    let before = w.draft();

    let refused = w
        .set(
            &unasked_board(),
            &[
                "summary=Another name",
                "link=blocks PRJ-1",
                "link=blocks PRJ-2",
                "labels=api",
            ],
        )
        .unwrap_err();

    assert_eq!(
        refused.line,
        "PRJ-2121 exists: Update changes its summary, description and sprint only, so link, labels are not set. Any other field is changed in Jira."
    );
    assert_eq!(w.draft(), before);
}

#[test]
fn an_edit_takes_the_summary_and_the_sprint() {
    let mut w = World::new("words-edit-takes");
    w.say(&screen_board(), edit("PRJ-2121")).unwrap();

    let said = w
        .set(
            &unasked_board(),
            &["summary=Another name", "sprint=42 (Sprint 42)"],
        )
        .unwrap();

    assert!(said.contains("kept changed"), "{said}");
    let draft = w.draft().unwrap();
    assert_eq!(draft["fields"]["summary"], "Another name");
    assert_eq!(draft["fields"]["sprint"], "42");
}

#[test]
fn an_edit_over_a_new_ticket_drops_what_update_does_not_send_and_names_it() {
    let mut w = World::new("words-edit-drops");
    let board = screen_board();
    w.set(
        &board,
        &[
            "summary=A task",
            "sprint=42 (Sprint 42)",
            "link=is blocked by PRJ-2122",
            "labels=api",
            "customfield_1=7 (Orders)",
        ],
    )
    .unwrap();

    let said = w.say(&board, edit("PRJ-2121")).unwrap();
    let shown = w.show(&board);

    let left_out =
        "not sent on an update: link is blocked by PRJ-2122, labels api, customfield_1 Orders";
    assert_eq!(said, format!("editing PRJ-2121\n{left_out}\n"));
    assert_eq!(
        w.rows("changed").last().unwrap()["text"],
        format!("Changed: now changing PRJ-2121 instead of creating a ticket · {left_out}")
    );
    for line in [
        "summary: A task\n",
        "sprint: Sprint 42 (42)\n",
        "labels: (none)\n",
        "links: (none)\n",
    ] {
        assert!(shown.contains(line), "{line} in {shown}");
    }
    assert!(!shown.contains("customfield_1"), "{shown}");
}

#[test]
fn an_edit_with_nothing_to_drop_says_only_which_ticket_it_changes() {
    let mut w = World::new("words-edit-bare");

    let said = w.say(&screen_board(), edit("PRJ-2121")).unwrap();

    assert_eq!(said, "editing PRJ-2121\n");
    assert_eq!(
        w.rows("changed").last().unwrap()["text"],
        "Changed: now changing PRJ-2121 instead of creating a ticket"
    );
}

#[test]
fn undo_on_an_edit_brings_back_no_field_update_does_not_send() {
    let mut w = World::new("words-edit-undo");
    let board = screen_board();
    w.set(&board, &["summary=A task", "labels=api"]).unwrap();
    w.set(&board, &["summary=Another name"]).unwrap();
    let token = w.rows("changed").last().unwrap()["fields"]["undo"]
        .as_str()
        .unwrap()
        .to_string();
    w.say(&board, edit("PRJ-2121")).unwrap();
    let chat = w.chat.clone();

    let undone = NewTicketApi::undo(&mut w.conn, &chat, &token).unwrap();

    let draft = w.draft().unwrap();
    assert_eq!(draft["fields"]["summary"], "A task");
    assert_eq!(draft["fields"]["labels"], json!([]));
    assert!(
        undone.ends_with(", not sent on an update: labels api"),
        "{undone}"
    );
}

#[test]
fn show_and_needs_of_an_edit_ask_for_no_field_of_a_new_ticket() {
    let mut w = World::new("words-edit-show");
    let board = screen_board();
    w.say(&board, edit("PRJ-2121")).unwrap();

    let shown = w.show(&board);
    let needs = w.say(&board, DraftWord::Needs).unwrap();

    assert!(!shown.contains("Create"), "{shown}");
    assert_eq!(needs, "nothing is missing\n");
}

#[test]
fn an_edit_kept_from_an_older_version_with_a_link_is_updated_without_it() {
    let mut w = World::new("words-edit-older");
    let mut board = screen_board();
    let sent = Sent::default();
    let seen = Arc::clone(&sent);
    board
        .expect_edit_ticket()
        .times(1)
        .returning(move |_, fields| {
            seen.lock().unwrap().push(Value::clone(fields));
            Ok(())
        });
    board.expect_link_tickets().times(0);
    w.say(&board, edit("PRJ-2121")).unwrap();
    let chat = w.chat.id.clone();
    Draft::new(&mut w.conn, &chat)
        .update(|one| {
            one["fields"]["links"] = json!([{"kind": "blocks", "key": "PRJ-2122"}]);
            one["fields"]["labels"] = json!(["api"]);
        })
        .unwrap();

    w.set(&board, &["summary=Another name"]).unwrap();
    let said = w.say(&board, DraftWord::Update).unwrap();

    assert_eq!(said, format!("PRJ-2121 updated. {SITE}/browse/PRJ-2121\n"));
    assert_eq!(fields(&sent), json!({"summary": "Another name"}));
}
