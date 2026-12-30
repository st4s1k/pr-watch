use super::*;
use prw_action::action::{ChatPost, ChatTool};
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::{MockSessions, Sessions};
use prw_sessions::lane::Direct;
use prw_store::store;
use prw_types::statedir::StateDir;
use std::path::PathBuf;

use crate::words::{ChatWord, Flags};
use prw_types::fresh_dir;

const CREATE: &str = r#"{"version":"1.0","createSurface":{"surfaceId":"draft","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"Column","children":["title","create"]},{"id":"title","component":"Text","text":{"@path":"/title"}},{"id":"create","component":"Button","child":"create_label","action":{"event":{"name":"create","context":{"key":"PRJ-1"}}}},{"id":"create_label","component":"Text","text":"Create it"}],"dataModel":{"title":"Add the gift flag"}}}"#;
const RETITLE: &str = r#"{"version":"1.0","updateDataModel":{"surfaceId":"draft","path":"/title","value":"Add the gift flag to orders"}}"#;
const DELETE: &str = r#"{"version":"1.0","deleteSurface":{"surfaceId":"draft"}}"#;
const WRONG: &str = r#"{"version":"1.0","updateComponents":{"surfaceId":"draft","components":[{"id":"root","component":"Chart"}]}}"#;

struct Room {
    dir: PathBuf,
    conn: Db,
    chat: Chat,
}

impl Room {
    fn new(tag: &str) -> Room {
        let dir = fresh_dir(&format!("prw-widget-{tag}"));
        let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
        let chat = Chat::open_record(&mut conn, &json!({}), 100).unwrap();
        Room { dir, conn, chat }
    }

    fn keep(&mut self, lines: &[&str]) -> Result<String, Failure> {
        Widget::new(&mut self.conn, &self.chat, 200).keep(lines)
    }

    fn thread(&self) -> Vec<Value> {
        Chat::messages(&self.conn, &self.chat.id, 0)
    }

    fn press(&mut self, n: i64, source: &str) -> Result<Vec<Value>, Failure> {
        self.press_as(n, source, source)
    }

    fn press_as(&mut self, n: i64, source: &str, key: &str) -> Result<Vec<Value>, Failure> {
        let press = Press {
            n,
            label: "Create it",
            name: "create",
            source,
            key,
            context: json!({"key": "PRJ-1"}),
        };
        self.act(&MockSessions::new(), press)
    }

    fn act(&mut self, sessions: &dyn Sessions, press: Press) -> Result<Vec<Value>, Failure> {
        let state_dir = StateDir::new(&self.dir);
        let programs = MockPrograms::new();
        let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
        let session = ChatSession::of(
            &state_dir, sessions, &programs, &claude, &notifier, &self.chat,
        );
        Widget::act(
            &Direct::on(&mut self.conn),
            &session,
            &self.chat,
            300,
            press,
        )
    }

    fn live(&mut self) {
        self.conn
            .write(|tx| tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, now)
                 VALUES ('chat-1', 'chat', '', '', 'chat', 'chat-1', '', 100, 'idle', '', 100, '')",
                [],
            ))
            .unwrap();
        Chat::set(&mut self.conn, &self.chat.id, Some("chat-1"), "started", "").unwrap();
        self.chat = Chat::get(&self.conn, &self.chat.id).unwrap();
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_widget_is_one_thread_message_and_a_later_line_changes_it_in_place() {
    let mut room = Room::new("inplace");

    let first = room.keep(&[CREATE]);
    let later = room.keep(&[RETITLE]);

    assert_eq!(first, Ok("kept surface draft #1\n".to_string()));
    assert_eq!(later, Ok("kept surface draft #1\n".to_string()));
    let thread = room.thread();
    assert_eq!(thread.len(), 1);
    assert_eq!(thread[0]["who"], "session");
    assert_eq!(thread[0]["kind"], "surface");
    assert_eq!(thread[0]["text"], "Widget draft");
    assert_eq!(thread[0]["fields"]["surfaceId"], "draft");
    let messages = thread[0]["fields"]["messages"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(messages.len(), 2);
    assert_eq!(
        messages[1]["updateDataModel"]["value"],
        "Add the gift flag to orders"
    );
}

#[test]
fn a_later_line_frees_the_buttons_pressed_before_it() {
    let mut room = Room::new("repress");
    room.keep(&[CREATE]).unwrap();
    Chat::mark(&mut room.conn, &room.chat.id, 1, "acted", json!(["create"]));

    room.keep(&[RETITLE]).unwrap();

    assert_eq!(room.thread()[0]["fields"]["acted"], json!([]));
}

#[test]
fn a_surface_id_the_chat_already_has_is_refused() {
    let mut room = Room::new("twice");
    room.keep(&[CREATE]).unwrap();

    let again = room.keep(&[CREATE]).unwrap_err();

    assert!(
        again.line.contains(r#""code":"INTEGRITY_ERROR""#),
        "{}",
        again.line
    );
    assert!(
        again.line.contains("open in this chat already"),
        "{}",
        again.line
    );
    assert_eq!(room.thread().len(), 1);
}

#[test]
fn a_fault_in_line_two_keeps_no_line() {
    let mut room = Room::new("fault");

    let refused = room.keep(&[CREATE, WRONG]).unwrap_err();

    assert!(
        refused
            .line
            .contains(r#""error":{"code":"VALIDATION_FAILED""#),
        "{}",
        refused.line
    );
    assert!(
        refused.line.contains("Chart is not in the catalog"),
        "{}",
        refused.line
    );
    assert_eq!(room.thread(), [] as [Value; 0]);
}

#[test]
fn a_line_for_a_closed_or_an_unknown_surface_is_refused() {
    let mut room = Room::new("unknown");

    let unknown = room.keep(&[RETITLE]).unwrap_err();
    room.keep(&[CREATE]).unwrap();
    Widget::new(&mut room.conn, &room.chat, 200)
        .close(1)
        .unwrap();
    let closed = room.keep(&[RETITLE]).unwrap_err();

    for refused in [unknown, closed] {
        assert!(
            refused
                .line
                .contains("The surface draft is not open in this chat"),
            "{}",
            refused.line
        );
    }
}

#[test]
fn delete_surface_closes_the_widget_and_frees_its_id() {
    let mut room = Room::new("delete");
    room.keep(&[CREATE]).unwrap();

    let deleted = room.keep(&[DELETE]);
    let again = room.keep(&[CREATE]);

    assert_eq!(deleted, Ok("kept surface draft #1\n".to_string()));
    assert_eq!(again, Ok("kept surface draft #2\n".to_string()));
    let thread = room.thread();
    assert_eq!(thread[0]["fields"]["closed"], true);
    assert_eq!(thread[1]["fields"]["closed"], Value::Null);
}

#[test]
fn the_catalog_flag_prints_our_catalog_and_keeps_nothing() {
    let mut room = Room::new("catalog");
    let flags = Flags {
        file: None,
        old: None,
        new: None,
        undo: None,
        after_push: None,
        sources: Vec::new(),
        catalog: true,
    };
    let said = Ok(ChatPost {
        chat: &room.chat.id.clone(),
        kind: Ok(ChatTool::Widget),
        text: None,
    });

    let printed = ChatWord::new(flags, "", 200)
        .run(&mut room.conn, said)
        .unwrap();

    assert!(printed.contains(r#""protocolVersion": "1.0""#), "{printed}");
    assert!(printed.contains(r#""instructions""#), "{printed}");
    assert_eq!(room.thread(), [] as [Value; 0]);
}

#[test]
fn a_told_session_sends_no_widget() {
    let mut room = Room::new("told");
    let flags = Flags {
        file: None,
        old: None,
        new: None,
        undo: None,
        after_push: None,
        sources: Vec::new(),
        catalog: false,
    };
    let id = room.chat.id.clone();
    let said = Ok(ChatPost {
        chat: &id,
        kind: Ok(ChatTool::Widget),
        text: Some(CREATE),
    });

    let refused = ChatWord::new(flags, "PRJ-1-orders-plan", 200)
        .run(&mut room.conn, said)
        .unwrap_err();

    assert_eq!(
        refused.line,
        "a told session may only ask or say while its ask is open"
    );
    assert_eq!(room.thread(), [] as [Value; 0]);
}

#[test]
fn closing_a_widget_sends_nothing_and_twice_is_once() {
    let mut room = Room::new("close");
    room.keep(&[CREATE]).unwrap();

    for _ in 0..2 {
        Widget::new(&mut room.conn, &room.chat, 200)
            .close(1)
            .unwrap();
    }

    let thread = room.thread();
    assert_eq!(thread.len(), 1);
    assert_eq!(thread[0]["fields"]["closed"], true);
    assert_eq!(Chat::get(&room.conn, &room.chat.id).unwrap().session, "");
}

#[test]
fn closing_a_widget_marks_closed_untold_once_and_delete_surface_does_not() {
    let mut room = Room::new("close-untold");
    room.keep(&[CREATE]).unwrap();

    Widget::new(&mut room.conn, &room.chat, 200)
        .close(1)
        .unwrap();

    let thread = room.thread();
    assert_eq!(thread[0]["fields"]["closed"], true);
    assert_eq!(thread[0]["fields"]["closed_untold"], true);
    assert_eq!(Chat::get(&room.conn, &room.chat.id).unwrap().session, "");

    Chat::mark(
        &mut room.conn,
        &room.chat.id,
        1,
        "closed_untold",
        Value::Null,
    );
    Widget::new(&mut room.conn, &room.chat, 200)
        .close(1)
        .unwrap();
    assert_eq!(room.thread()[0]["fields"]["closed_untold"], Value::Null);

    room.keep(&[CREATE]).unwrap();
    room.keep(&[DELETE]).unwrap();
    let second = &room.thread()[1];
    assert_eq!(second["fields"]["closed"], true);
    assert_eq!(second["fields"]["closed_untold"], Value::Null);
}

#[test]
fn an_action_on_a_closed_widget_or_an_unknown_component_is_refused() {
    let mut room = Room::new("refused");
    room.keep(&[CREATE]).unwrap();

    let unknown = room.press(1, "merge").unwrap_err();
    let not_a_widget = room.press(7, "create").unwrap_err();
    Widget::new(&mut room.conn, &room.chat, 200)
        .close(1)
        .unwrap();
    let closed = room.press(1, "create").unwrap_err();

    assert_eq!(unknown.line, "merge is no component of the widget draft.");
    assert_eq!(not_a_widget.line, "#7 is no widget of this chat.");
    assert_eq!(closed.line, "The widget draft is closed.");
    let thread = room.thread();
    assert_eq!(thread.len(), 1);
    assert_eq!(thread[0]["fields"]["acted"], Value::Null);
}

#[test]
fn a_press_key_of_another_component_is_refused() {
    let mut room = Room::new("key");
    room.keep(&[CREATE]).unwrap();

    let other = room.press_as(1, "create", "title@/items/0").unwrap_err();
    let longer = room.press_as(1, "create", "create_label").unwrap_err();

    assert_eq!(other.line, "title@/items/0 is no press of create.");
    assert_eq!(longer.line, "create_label is no press of create.");
    assert_eq!(room.thread()[0]["fields"]["acted"], Value::Null);
}

const ROWS: &str = r#"{"version":"1.0","createSurface":{"surfaceId":"repos","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"List","children":{"componentId":"pick","path":"/items"}},{"id":"pick","component":"Button","child":"label","action":{"event":{"name":"pick","context":{"repo":{"@path":"name"}}}}},{"id":"label","component":"Text","text":{"@path":"name"}}],"dataModel":{"items":[{"name":"orders"},{"name":"billing"}]}}}"#;

#[test]
fn each_row_of_a_list_of_buttons_is_pressed_once_on_its_own() {
    let mut room = Room::new("rows");
    room.live();
    room.keep(&[ROWS]).unwrap();
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .withf(|id, line| id.as_str() == "chat-1" && line.contains(r#""sourceComponentId":"pick""#))
        .times(2)
        .returning(|_, _| Ok(()));
    let keys = ["pick@/items/0", "pick@/items/1"];
    let press = |row: usize, repo: &'static str| Press {
        n: 1,
        label: repo,
        name: "pick",
        source: "pick",
        key: keys[row],
        context: json!({"repo": repo}),
    };

    for (row, repo) in [(0, "orders"), (1, "billing"), (0, "orders")] {
        room.act(&sessions, press(row, repo)).unwrap();
    }

    let acts: Vec<Value> = room
        .thread()
        .into_iter()
        .filter(|one| one["kind"] == "action")
        .map(|one| one["text"].clone())
        .collect();
    assert_eq!(acts, [json!("orders"), json!("billing")]);
    assert_eq!(room.thread()[0]["fields"]["acted"], json!(keys));
}

const SKILL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../skills-prw/prw-chat-widgets/SKILL.md"
);

fn ready_lines() -> Vec<String> {
    let text = std::fs::read_to_string(SKILL).unwrap();
    text.split("```json\n")
        .skip(1)
        .map(|block| block.split("\n```").next().unwrap().trim().to_string())
        .collect()
}

fn button_labels(surface: &Value) -> Vec<Value> {
    let components = surface["fields"]["messages"][0]["createSurface"]["components"]
        .as_array()
        .unwrap();
    components
        .iter()
        .filter(|one| one["component"] == "Button")
        .map(|button| {
            let face = components
                .iter()
                .find(|one| one["id"] == button["child"])
                .unwrap();
            face["text"].clone()
        })
        .collect()
}

#[test]
fn the_widget_skill_lines_pass_the_check_and_keep_their_buttons() {
    let lines = ready_lines();
    assert_eq!(lines.len(), 3, "one ready line for each case: {lines:?}");

    let cases = [
        ("answer", json!(["Close both", "Not now"])),
        ("draft", json!(["Post it"])),
        ("items", json!([{"@path": "name"}])),
    ];
    for (line, (surface, labels)) in lines.iter().zip(cases) {
        let checked = Check::ours().unwrap().message(line);
        assert!(checked.is_ok(), "{surface}: {:?}", checked.err());
        let mut room = Room::new(&format!("skill-{surface}"));

        let kept = room.keep(&[line]);

        assert_eq!(kept, Ok(format!("kept surface {surface} #1\n")));
        assert_eq!(json!(button_labels(&room.thread()[0])), labels, "{surface}");
    }
}

#[test]
fn a_press_at_a_prompt_is_kept_says_it_waits_and_goes_once_after_the_prompt() {
    let mut room = Room::new("prompt");
    room.live();
    room.keep(&[ROWS]).unwrap();
    let at = |room: &Room, state: &str| {
        room.conn
            .write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = ?1",
                    prw_store::store::params![state],
                )
            })
            .unwrap();
    };
    at(&room, "waits_for_approval");
    let mut held = MockSessions::new();
    held.expect_send().never();
    let press = Press {
        n: 1,
        label: "orders",
        name: "pick",
        source: "pick",
        key: "pick@/items/0",
        context: json!({"repo": "orders"}),
    };

    room.act(&held, press).unwrap();

    let thread = room.thread();
    let waits = thread.iter().any(|one| {
        one["kind"] == "status"
            && one["text"]
                .as_str()
                .is_some_and(|t| t.contains("waits for your approval"))
    });
    let kept = thread
        .iter()
        .any(|one| one["kind"] == "action" && one["fields"]["untold"].is_string());
    assert!(waits && kept, "{thread:?}");
    at(&room, "idle");
    let mut after = MockSessions::new();
    after.expect_send().times(1).returning(|_, _| Ok(()));
    let state_dir = StateDir::new(&room.dir);
    for _ in 0..2 {
        ChatSession::sweep(
            &state_dir,
            &after,
            &MockPrograms::new(),
            &MockProvider::new(),
            &MockNotifier::new(),
            &mut room.conn,
            400,
        );
    }
}
