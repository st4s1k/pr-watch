use mockall::predicate::{always, eq};
use prw_core::action::DraftWord;
use prw_core::jirarest::MockJiraRest;
use serde_json::{json, Value};

use crate::world::{creating, fields, made, read, screen, World, SITE};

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
    let jira = screen();
    w.set(&jira, &["type=Task", "project=PRJ", "summary=A task"])
        .unwrap();

    let needs = w.say(&jira, DraftWord::Needs).unwrap();

    assert_eq!(needs, "Team (customfield_10300): Orders, Ops\n");
}

#[test]
fn edit_reads_any_ticket_and_the_draft_shows_its_body_change() {
    let mut w = World::new("words-edit");
    let jira = screen();

    w.say(&jira, edit("PRJ-2122")).unwrap();
    w.set(&jira, &["type=Task"]).unwrap();
    let again = w.say(&jira, edit("PRJ-2121")).unwrap();
    w.say(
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
    let jira = MockJiraRest::new();
    let text = "Run `make` with $HOME and $(x).\nThe user's `flag` isn't set, kept as \\n here.";
    let given = file_body(&w, "body.md", text);

    w.say(&jira, DraftWord::Body(Ok(&given))).unwrap();
    let shown = w.say(&jira, DraftWord::Show(Ok(()))).unwrap();

    assert_eq!(w.draft().unwrap()["body"], text);
    let changed = w.rows("changed");
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0]["fields"]["undo"].is_string());
    assert!(shown.contains("body: 2 lines"), "{shown}");
    let missing = format!("@{}", w.folder.join("none.md").display());
    let large = file_body(&w, "large.md", &"x".repeat((1 << 20) + 1));
    for path in [missing, large] {
        let refused = w.say(&jira, DraftWord::Body(Ok(&path))).unwrap_err();
        assert_eq!(refused.code, 2, "{path}");
        assert!(refused.line.contains(&path), "{path}: {}", refused.line);
        assert_eq!(w.draft().unwrap()["body"], text, "{path}");
    }
}

#[test]
fn an_assignee_named_once_in_jira_keeps_its_id_and_shows_its_name() {
    let mut w = World::new("words-assignee-once");
    let unread = MockJiraRest::new();
    let (jira, sent) = creating(Ok(made()));
    w.set(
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

    w.set(&jira, &["assignee=Dora Kay"]).unwrap();

    assert_eq!(w.read()["assignee"], "Dora Kay");
    assert_eq!(w.press(&jira)["ok"], true);
    assert_eq!(fields(&sent)["assignee"]["accountId"], "d-1");
}

#[test]
fn an_assignee_jira_has_twice_or_never_is_refused_with_names() {
    let mut w = World::new("words-assignee-refused");
    let jira = screen();
    w.set(&jira, &["summary=x"]).unwrap();

    let twice = w.set(&jira, &["assignee=Ann Lee"]).unwrap_err();
    let never = w.set(&jira, &["assignee=Zed"]).unwrap_err();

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
    let jira = MockJiraRest::new();
    w.set(&jira, &["assignee=a-1 (Ann Lee)"]).unwrap();
    let before = w.draft().unwrap()["version"].as_i64().unwrap();

    let second = w.set(&jira, &["assignee=a-2 (Ann Lee)"]).unwrap();

    assert!(second.contains("kept changed"), "{second}");
    assert_eq!(w.draft().unwrap()["version"].as_i64(), Some(before + 1));
    assert_eq!(w.rows("changed").len(), 2);
}

#[test]
fn a_name_ending_in_a_bracket_is_looked_up_and_me_is_not_printed_as_an_id() {
    let mut w = World::new("words-assignee-bracket");
    let mut jira = MockJiraRest::new();
    jira.expect_get().returning(|path| match path {
        "/rest/api/3/user/search?query=Ann" => {
            Ok(json!([{"accountId": "a-1", "displayName": "Ann Lee", "active": true}]))
        }
        _ => read(path),
    });
    w.set(&jira, &["project=PRJ", "summary=A task"]).unwrap();

    let named = w.set(&jira, &["assignee=Ann Lee (External)"]).unwrap_err();
    w.set(&jira, &["assignee=me"]).unwrap();
    let shown = w.show(&jira);

    assert!(named.line.contains("Ann Lee"), "looked up: {}", named.line);
    assert!(!shown.contains("\"me\""), "{shown}");
}

#[test]
fn show_prints_each_field_and_what_is_missing() {
    let mut w = World::new("words-show");
    let jira = screen();
    w.set(&jira, &["type=Task", "project=PRJ", "summary=A task"])
        .unwrap();

    let shown = w.show(&jira);

    for line in ["project: PRJ", "summary: A task", "missing: Team"] {
        assert!(shown.contains(line), "{line} in {shown}");
    }
}

#[test]
fn a_second_show_of_one_version_adds_no_row() {
    let mut w = World::new("words-show-twice");
    let jira = screen();
    w.set(&jira, &["project=PRJ", "summary=A task"]).unwrap();

    w.show(&jira);
    let again = w.show(&jira);
    let rows_once = w.rows("draft").len();
    w.set(&jira, &["summary=Another"]).unwrap();
    w.show(&jira);

    assert!(again.contains("already in the chat"), "{again}");
    assert_eq!(rows_once, 1);
    assert_eq!(w.rows("draft").len(), 2);
}

#[test]
fn a_show_after_create_adds_no_draft_row() {
    let mut w = World::new("words-show-after-create");
    let (jira, _) = creating(Ok(made()));
    w.titled(&jira);
    assert_eq!(w.press(&jira)["ok"], true);

    let shown = w.show(&jira);
    let read = w.read();
    w.titled(&jira);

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
    let (jira, _) = creating(Ok(made()));
    w.titled(&jira);

    let first = w.say(&jira, DraftWord::Create { anyway: false }).unwrap();
    let again = w.say(&jira, DraftWord::Create { anyway: false }).unwrap();

    assert_eq!(first, format!("PRJ-2300 created. {SITE}/browse/PRJ-2300\n"));
    assert_eq!(again, "PRJ-2300 created. Nothing was sent again.\n");
}

#[test]
fn a_typed_update_it_changes_the_ticket_once() {
    let mut w = World::new("words-update-twice");
    let mut jira = screen();
    jira.expect_put()
        .with(eq("/rest/api/3/issue/PRJ-2121"), always())
        .times(1)
        .returning(|_, _| Ok(Value::Null));
    w.say(&jira, edit("PRJ-2121")).unwrap();
    w.say(
        &jira,
        DraftWord::Body(Ok("# Add the void flag\n\nThe new words.\n")),
    )
    .unwrap();

    let first = w.say(&jira, DraftWord::Update).unwrap();
    let again = w.say(&jira, DraftWord::Update).unwrap();

    assert_eq!(first, format!("PRJ-2121 updated. {SITE}/browse/PRJ-2121\n"));
    assert_eq!(again, "PRJ-2121 updated. Nothing was sent again.\n");
}

#[test]
fn the_word_and_the_press_make_the_same_call() {
    let mut w = World::new("words-same-call");
    let (jira, sent) = creating(Ok(made()));
    let (pressed_jira, pressed_sent) = creating(Ok(made()));
    w.titled(&jira);
    let by_word = w.chat.id.clone();
    w.chat = w.another_chat("two");
    w.titled(&pressed_jira);

    w.say_in(&by_word, Ok(&jira), DraftWord::Create { anyway: false })
        .unwrap();
    let pressed = w.press(&pressed_jira);

    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(fields(&sent), fields(&pressed_sent));
}

#[test]
fn create_over_an_edit_draft_and_update_over_a_new_one_name_the_other_word() {
    let mut w = World::new("words-other-word");
    let jira = screen();
    w.titled(&jira);

    let update = w.say(&jira, DraftWord::Update).unwrap_err();
    w.say(&jira, edit("PRJ-2121")).unwrap();
    let create = w
        .say(&jira, DraftWord::Create { anyway: false })
        .unwrap_err();

    assert_eq!(update.line, "this draft makes a new ticket: run `create`");
    assert_eq!(create.line, "this draft changes PRJ-2121: run `update`");
}
