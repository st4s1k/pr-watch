use mockall::predicate::{always, eq};
use prw_core::action::DraftWord;
use prw_core::jira::ticket::Person;
use prw_core::jirarest::MockJiraRest;
use prw_core::ticketboard::MockTicketBoard;
use serde_json::Value;

use crate::world::{
    creating, fields, found_people, made, screen, screen_board, screen_fields, screen_ticket,
    screen_types, World, SITE,
};

fn edit(key: &str) -> DraftWord<'_> {
    DraftWord::Edit { key, shape: Ok(()) }
}

fn file_body(w: &World, name: &str, text: &str) -> String {
    let path = w.folder.join(name);
    std::fs::write(&path, text).unwrap();
    format!("@{}", path.display())
}

#[test]
fn needs_names_the_field_jira_requires_with_its_values() {
    let mut w = World::new("words-needs");
    let (board, jira) = (screen_board(), screen());
    w.set(
        &board,
        &jira,
        &["type=Task", "project=PRJ", "summary=A task"],
    )
    .unwrap();

    let needs = w.say(&board, &jira, DraftWord::Needs).unwrap();

    assert_eq!(needs, "Team (customfield_10300): Orders, Ops\n");
}

#[test]
fn edit_reads_any_ticket_and_the_draft_shows_its_body_change() {
    let mut w = World::new("words-edit");
    let (board, jira) = (screen_board(), screen());

    w.say(&board, &jira, edit("PRJ-2122")).unwrap();
    w.set(&board, &jira, &["type=Task"]).unwrap();
    let again = w.say(&board, &jira, edit("PRJ-2121")).unwrap();
    w.say(
        &board,
        &jira,
        DraftWord::Body(Ok("# Add the void flag\n\nThe new words.\n")),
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
    let (board, jira) = (screen_board(), MockJiraRest::new());
    let text = "Run `make` with $HOME and $(x).\nThe user's `flag` isn't set, kept as \\n here.";
    let given = file_body(&w, "body.md", text);

    w.say(&board, &jira, DraftWord::Body(Ok(&given))).unwrap();
    let shown = w.say(&board, &jira, DraftWord::Show(Ok(()))).unwrap();

    assert_eq!(w.draft().unwrap()["body"], text);
    let changed = w.rows("changed");
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0]["fields"]["undo"].is_string());
    assert!(shown.contains("body: 2 lines"), "{shown}");
    let missing = format!("@{}", w.folder.join("none.md").display());
    let large = file_body(&w, "large.md", &"x".repeat((1 << 20) + 1));
    for path in [missing, large] {
        let refused = w
            .say(&board, &jira, DraftWord::Body(Ok(&path)))
            .unwrap_err();
        assert_eq!(refused.code, 2, "{path}");
        assert!(refused.line.contains(&path), "{path}: {}", refused.line);
        assert_eq!(w.draft().unwrap()["body"], text, "{path}");
    }
}

#[test]
fn an_assignee_named_once_in_jira_keeps_its_id_and_shows_its_name() {
    let mut w = World::new("words-assignee-once");
    let (unread_board, unread) = (MockTicketBoard::new(), MockJiraRest::new());
    let (board, jira, sent) = creating(Ok(made()));
    w.set(
        &unread_board,
        &unread,
        &[
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            "summary=A subtask",
            "assignee=me",
        ],
    )
    .unwrap();

    w.set(&board, &jira, &["assignee=Dora Kay"]).unwrap();

    assert_eq!(w.read()["assignee"], "Dora Kay");
    assert_eq!(w.press(&board, &jira)["ok"], true);
    assert_eq!(fields(&sent)["assignee"]["accountId"], "d-1");
}

#[test]
fn an_assignee_jira_has_twice_or_never_is_refused_with_names() {
    let mut w = World::new("words-assignee-refused");
    let (board, jira) = (screen_board(), screen());
    w.set(&board, &jira, &["summary=x"]).unwrap();

    let twice = w.set(&board, &jira, &["assignee=Ann Lee"]).unwrap_err();
    let never = w.set(&board, &jira, &["assignee=Zed"]).unwrap_err();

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
    let (board, jira) = (MockTicketBoard::new(), MockJiraRest::new());
    w.set(&board, &jira, &["assignee=a-1 (Ann Lee)"]).unwrap();
    let before = w.draft().unwrap()["version"].as_i64().unwrap();

    let second = w.set(&board, &jira, &["assignee=a-2 (Ann Lee)"]).unwrap();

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
            account_id: "a-1".into(),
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
    let jira = MockJiraRest::new();
    w.set(&board, &jira, &["project=PRJ", "summary=A task"])
        .unwrap();

    let named = w
        .set(&board, &jira, &["assignee=Ann Lee (External)"])
        .unwrap_err();
    w.set(&board, &jira, &["assignee=me"]).unwrap();
    let shown = w.show(&board, &jira);

    assert!(named.line.contains("Ann Lee"), "looked up: {}", named.line);
    assert!(!shown.contains("\"me\""), "{shown}");
}

#[test]
fn show_prints_each_field_and_what_is_missing() {
    let mut w = World::new("words-show");
    let (board, jira) = (screen_board(), screen());
    w.set(
        &board,
        &jira,
        &["type=Task", "project=PRJ", "summary=A task"],
    )
    .unwrap();

    let shown = w.show(&board, &jira);

    for line in ["project: PRJ", "summary: A task", "missing: Team"] {
        assert!(shown.contains(line), "{line} in {shown}");
    }
}

#[test]
fn a_second_show_of_one_version_adds_no_row() {
    let mut w = World::new("words-show-twice");
    let (board, jira) = (screen_board(), screen());
    w.set(&board, &jira, &["project=PRJ", "summary=A task"])
        .unwrap();

    w.show(&board, &jira);
    let again = w.show(&board, &jira);
    let rows_once = w.rows("draft").len();
    w.set(&board, &jira, &["summary=Another"]).unwrap();
    w.show(&board, &jira);

    assert!(again.contains("already in the chat"), "{again}");
    assert_eq!(rows_once, 1);
    assert_eq!(w.rows("draft").len(), 2);
}

#[test]
fn a_show_after_create_adds_no_draft_row() {
    let mut w = World::new("words-show-after-create");
    let (board, jira, _) = creating(Ok(made()));
    w.titled(&board, &jira);
    assert_eq!(w.press(&board, &jira)["ok"], true);

    let shown = w.show(&board, &jira);
    let read = w.read();
    w.titled(&board, &jira);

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
    let (board, jira, _) = creating(Ok(made()));
    w.titled(&board, &jira);

    let first = w
        .say(&board, &jira, DraftWord::Create { anyway: false })
        .unwrap();
    let again = w
        .say(&board, &jira, DraftWord::Create { anyway: false })
        .unwrap();

    assert_eq!(first, format!("PRJ-2300 created. {SITE}/browse/PRJ-2300\n"));
    assert_eq!(again, "PRJ-2300 created. Nothing was sent again.\n");
}

#[test]
fn a_typed_update_it_changes_the_ticket_once() {
    let mut w = World::new("words-update-twice");
    let board = screen_board();
    let mut jira = screen();
    jira.expect_put()
        .with(eq("/rest/api/3/issue/PRJ-2121"), always())
        .times(1)
        .returning(|_, _| Ok(Value::Null));
    w.say(&board, &jira, edit("PRJ-2121")).unwrap();
    w.say(
        &board,
        &jira,
        DraftWord::Body(Ok("# Add the void flag\n\nThe new words.\n")),
    )
    .unwrap();

    let first = w.say(&board, &jira, DraftWord::Update).unwrap();
    let again = w.say(&board, &jira, DraftWord::Update).unwrap();

    assert_eq!(first, format!("PRJ-2121 updated. {SITE}/browse/PRJ-2121\n"));
    assert_eq!(again, "PRJ-2121 updated. Nothing was sent again.\n");
}

#[test]
fn the_word_and_the_press_make_the_same_call() {
    let mut w = World::new("words-same-call");
    let (board, jira, sent) = creating(Ok(made()));
    let (pressed_board, pressed_jira, pressed_sent) = creating(Ok(made()));
    w.titled(&board, &jira);
    let by_word = w.chat.id.clone();
    w.chat = w.another_chat("two");
    w.titled(&pressed_board, &pressed_jira);

    w.say_in(
        &by_word,
        &board,
        Ok(&jira),
        DraftWord::Create { anyway: false },
    )
    .unwrap();
    let pressed = w.press(&pressed_board, &pressed_jira);

    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(fields(&sent), fields(&pressed_sent));
}

#[test]
fn create_over_an_edit_draft_and_update_over_a_new_one_name_the_other_word() {
    let mut w = World::new("words-other-word");
    let (board, jira) = (screen_board(), screen());
    w.titled(&board, &jira);

    let update = w.say(&board, &jira, DraftWord::Update).unwrap_err();
    w.say(&board, &jira, edit("PRJ-2121")).unwrap();
    let create = w
        .say(&board, &jira, DraftWord::Create { anyway: false })
        .unwrap_err();

    assert_eq!(update.line, "this draft makes a new ticket: run `create`");
    assert_eq!(create.line, "this draft changes PRJ-2121: run `update`");
}
