use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View, Window};
use super::world::{World, ROWS};
use crate::chatpictures::show_chat;
use crate::common::watching::{CHAT_DRAFT_WORLD, CHAT_WORLD};
use prw_window::pane::Pane;

const THREAD: World = World::of(CHAT_WORLD, &["/messages"]).numbered("/messages");
const DRAFT: World = World::of(CHAT_DRAFT_WORLD, &["/lines", "/links"]);
const WORKING: World = World::fixed(include_str!("../worlds/chat-working.json"));
const ROUND: World = World::fixed(include_str!("../worlds/chat-round.json"));
const CHIPS: World = World::fixed(include_str!("../worlds/chat-chips.json"));
const PICTURE: World = World::fixed(include_str!("../worlds/chat-sent-picture.json"));

fn chat(name: &'static str, thread: World) -> View {
    View::of(name, Pane::Chat)
        .answering("/api/chat", thread)
        .fills(&[Fill::Full])
        .then(|window| show_chat(window, false))
}

fn draft(name: &'static str) -> View {
    View::of(name, Pane::List)
        .answering("/api/chat", THREAD)
        .answering("/api/newticket/draft", DRAFT)
}

fn draft_alone(window: &mut Window) {
    show_chat(window, true);
    window.state_mut().close_pane(Pane::Chat);
    window.state_mut().focus_pane(Pane::Draft);
}

const KNOWN: &[Known] = &[];

pub fn group() -> Group {
    Group {
        name: "chat",
        views: vec![
            chat("chat", THREAD).fills(&[Fill::Full, Fill::Empty, Fill::Long]),
            chat("chat-working", WORKING),
            chat("chat-round", ROUND),
            chat("chat-chips", CHIPS),
            chat("chat-picture", PICTURE),
            draft("draft").then(draft_alone),
            draft("new-ticket").then(|window| show_chat(window, true)),
        ],
        known: KNOWN,
    }
}

#[test]
fn full_views_keep_their_texts_apart() {
    group().check(Fill::Full);
}

#[test]
fn empty_views_keep_their_texts_apart() {
    group().check(Fill::Empty);
}

#[test]
fn long_views_keep_their_texts_apart() {
    group().check(Fill::Long);
}

#[test]
fn the_messages_of_a_long_chat_can_be_told_apart() {
    let chat: serde_json::Value = THREAD.read(Fill::Long);
    let messages = chat["messages"].as_array().expect("the messages");
    let said: std::collections::BTreeSet<String> = messages
        .iter()
        .map(|message| format!("{}{}", message["text"], message["fields"]["label"]))
        .collect();
    assert_eq!(said.len(), ROWS, "{said:#?}");
}
