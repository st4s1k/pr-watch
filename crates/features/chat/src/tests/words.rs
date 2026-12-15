use super::*;
use crate::world::{World, NOW};

const STORY: &str = "PRJ-1-plan";
const RULE: &str = "a told session may only ask or say while its ask is open";

fn flags() -> Flags<'static> {
    Flags {
        file: None,
        old: None,
        new: None,
        undo: None,
        after_push: None,
        sources: Vec::new(),
        catalog: false,
    }
}

fn told(name: &str, open: bool) -> World {
    let mut w = World::new(name);
    w.live("chat", "working");
    w.session(STORY, "plan", "working");
    if open {
        let ask = Ask {
            chat: w.chat.id.clone(),
            session: STORY.into(),
            n: 1,
            at: NOW,
            text: "Add it".into(),
            state: "sent".into(),
        };
        assert!(ask.asked_back(&mut w.conn, NOW));
    }
    w
}

fn post(w: &mut World, kind: Parsed<ChatTool>, text: &str) -> Result<String, Failure> {
    let id = w.chat.id.clone();
    let said = Ok(ChatPost {
        chat: &id,
        kind,
        text: Some(text),
    });
    ChatWord::new(flags(), STORY, NOW).run(&mut w.conn, said)
}

fn from_story(w: &World) -> Vec<Value> {
    w.thread()
        .into_iter()
        .filter(|one| one["fields"]["from"] == STORY)
        .collect()
}

#[test]
fn a_say_after_an_ask_back_closes_the_ask() {
    let mut w = told("words-sayclose", true);

    post(&mut w, Ok(ChatTool::Ask), "Which Ann?").unwrap();
    post(&mut w, Ok(ChatTool::Say), "Added.").unwrap();
    let closed = post(&mut w, Ok(ChatTool::Ask), "One more?").unwrap_err();

    let kinds: Vec<Value> = from_story(&w)
        .iter()
        .map(|one| one["kind"].clone())
        .collect();
    assert_eq!(kinds, [json!("ask"), json!("say")]);
    assert_eq!(closed.line, RULE);
}

#[test]
fn a_told_session_is_refused_with_the_real_rule() {
    let mut w = told("words-rule", true);

    let refused = post(&mut w, Ok(ChatTool::Working), "x").unwrap_err();

    assert_eq!(refused.line, RULE);
    assert_eq!(from_story(&w), [] as [Value; 0]);
}

#[test]
fn a_session_with_no_open_ask_is_still_refused() {
    let mut w = told("words-noask", false);

    for kind in [ChatTool::Ask, ChatTool::Say] {
        let refused = post(&mut w, Ok(kind), "x").unwrap_err();
        assert_eq!(refused.line, RULE, "{kind:?}");
    }
    assert_eq!(from_story(&w), [] as [Value; 0]);
}

#[test]
fn a_told_session_that_says_a_kind_that_is_no_tool_is_refused_with_the_real_rule() {
    let mut w = told("words-notool", true);

    let refused = post(&mut w, Err(usage("plan is not a tool of this chat")), "x").unwrap_err();

    assert_eq!(refused.line, RULE);
}

#[test]
fn a_say_or_ask_with_a_file_and_no_text_is_refused_and_posts_nothing() {
    let mut w = told("words-notext", true);
    let before = w.thread();
    let id = w.chat.id.clone();
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

    for kind in [ChatTool::Ask, ChatTool::Say] {
        for text in [None, Some("  "), Some("\\n")] {
            let said = Ok(ChatPost {
                chat: &id,
                kind: Ok(kind),
                text,
            });
            let flags = Flags {
                file: Some(file),
                ..flags()
            };
            let refused = ChatWord::new(flags, STORY, NOW)
                .run(&mut w.conn, said)
                .unwrap_err();
            assert_eq!(
                refused.line,
                format!(
                    "{} needs its words in the quoted text; --file only attaches a file",
                    kind.as_str()
                ),
                "{kind:?} {text:?}"
            );
        }
    }

    assert_eq!(w.thread(), before);
    assert!(Ask::open(&w.conn, &id, STORY).is_some());
}

#[test]
fn after_push_goes_only_with_say_and_a_pr_key() {
    let mut w = World::new("words-afterpush");
    let id = w.chat.id.clone();
    let mut left = |kind: ChatTool, pr: &str| {
        let flags = Flags {
            after_push: Some(pr),
            ..flags()
        };
        let said = Ok(ChatPost {
            chat: &id,
            kind: Ok(kind),
            text: Some("Update the description."),
        });
        ChatWord::new(flags, "", NOW).run(&mut w.conn, said)
    };

    let asked = left(ChatTool::Ask, "orders#167").unwrap_err();
    let unknown = left(ChatTool::Say, "nope").unwrap_err();
    left(ChatTool::Say, "acme/orders#167").unwrap();

    assert_eq!(asked.line, "--after-push goes only with say");
    assert_eq!(unknown.line, "--after-push takes a PR as repo#n, not nope");
    let thread = w.thread();
    assert_eq!(thread.len(), 1);
    assert_eq!(
        thread[0]["fields"]["after_push"],
        json!({"pr": "orders#167", "since": NOW})
    );
}

#[test]
fn session_reply_snapshots_turn_activity_and_clears_done_for_next_turn() {
    let mut w = World::new("words-activity");
    w.live("chat", "working");
    let sid = w.chat.session.clone();
    prw_sessions::did::Done::start_turn(&mut w.conn, &sid, NOW - 16).unwrap();
    prw_sessions::did::Done::keep(
        &mut w.conn,
        &sid,
        prw_core::session::Kind::Chat,
        &json!({
            "tool_name": "Bash",
            "tool_input": {"command": "git grep \"title\" crates/"},
            "tool_response": {"exit_code": 0}
        }),
        NOW - 10,
    )
    .unwrap();
    prw_sessions::did::Done::keep(
        &mut w.conn,
        &sid,
        prw_core::session::Kind::Chat,
        &json!({
            "tool_name": "Read",
            "tool_input": {"file_path": "/work/window.rs"}
        }),
        NOW - 5,
    )
    .unwrap();
    prw_sessions::did::Done::keep(
        &mut w.conn,
        &sid,
        prw_core::session::Kind::Chat,
        &json!({
            "tool_name": "Bash",
            "tool_input": {"command": "prw chat c1 say \"Remove it.\""}
        }),
        NOW - 1,
    )
    .unwrap();

    let id = w.chat.id.clone();
    let said = Ok(ChatPost {
        chat: &id,
        kind: Ok(ChatTool::Say),
        text: Some("Remove it."),
    });
    ChatWord::new(flags(), &sid, NOW)
        .run(&mut w.conn, said)
        .unwrap();

    let thread = w.thread();
    assert_eq!(thread.len(), 1);
    let activity = &thread[0]["fields"]["activity"];
    assert_eq!(activity["durationSecs"], json!(16));
    assert_eq!(
        activity["commands"],
        json!([{"command": "git grep \"title\" crates/", "failed": false}])
    );
    assert_eq!(
        activity["files"],
        json!([{"path": "/work/window.rs", "name": "window.rs", "edited": false}])
    );
    assert_eq!(prw_sessions::did::Done::of(&w.conn, &sid).unwrap(), []);
    assert!(prw_sessions::did::Done::turn_began(&w.conn, &sid).is_none());
}
