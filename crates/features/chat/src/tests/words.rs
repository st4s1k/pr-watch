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

    post(&mut w, Ok(ChatTool::Ask), "Which Nicu?").unwrap();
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
