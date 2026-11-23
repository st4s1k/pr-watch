#![allow(clippy::disallowed_methods)]
// The chat dock's pictures (part 35f), drawn headless by egui_kittest. With `PRW_PICTURES=<folder>` it writes `chat.png` (the
// New ticket chat with its draft's row), `chat-draft.png` (the Draft pane beside it) and `chat-states.png` (a thread of every kind:
// a working line, a silent session, a message not sent). Without it nothing is drawn, so a plain test run opens no GPU and writes
// nothing. Dark only: Spring Night is the one theme until part 37.
mod common;

use common::watching::{window, Watching, CHAT_DRAFT_WORLD, CHAT_WORLD};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use prw_window::prw::Told;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn folder() -> Option<PathBuf> {
    std::env::var_os("PRW_PICTURES").map(PathBuf::from)
}

fn told(change: impl FnOnce(&mut Value)) -> Told {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    change(&mut body);
    Told { ok: true, body }
}

/// The window with the chat open, and the Draft pane too when `draft`.
fn shown(name: &str, prw: Watching, draft: bool) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    if !draft {
        harness.state_mut().close_pane(Pane::List);
    }
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::new_ticket());
    harness.run_steps(10);
    if draft {
        harness.state_mut().focus_pane(Pane::Draft);
        harness.state_mut().focus_pane(Pane::Chat);
        harness.run_steps(8);
    }
    harness
}

fn save(harness: &mut Harness<'static, App>, folder: &Path, name: &str) {
    std::fs::create_dir_all(folder).unwrap();
    harness
        .render()
        .expect("draw the window")
        .save(folder.join(name))
        .expect("save the picture");
}

#[test]
fn chat_pictures() {
    let Some(folder) = folder() else { return };
    let (prw, _) = Watching::new();
    save(
        &mut shown("chat-picture.json", prw, false),
        &folder,
        "chat.png",
    );

    let (prw, _) = Watching::new();
    save(
        &mut shown("chat-draft-picture.json", prw, true),
        &folder,
        "chat-draft.png",
    );

    let (prw, _) = Watching::new();
    let diff: Value = serde_json::from_str(include_str!("worlds/draft-diff.json")).unwrap();
    let mut edit: Value = serde_json::from_str(CHAT_DRAFT_WORLD).unwrap();
    edit["mode"] = json!("edit");
    edit["key"] = json!("SHOP-4987");
    edit["summary"] = json!("Retry a timed-out request");
    edit["lines"] = json!([
        "Changing SHOP-4987",
        "Its summary and description change; nothing else does."
    ]);
    edit["links"] = json!([]);
    edit["before"] = json!({"summary": "Retry a request", "body": "# Retry"});
    edit["body"] = diff["body"].clone();
    edit["diff"] = diff["diff"].clone();
    let prw = prw.tool_read_answers(
        "/api/newticket/draft",
        vec![Told {
            ok: true,
            body: edit,
        }],
    );
    save(
        &mut shown("chat-edit-picture.json", prw, true),
        &folder,
        "chat-draft-edit.png",
    );

    let (prw, _) = Watching::new();
    let busy = told(|body| {
        body["busy"] = json!(true);
        body["working"] = json!("Reading the ticket");
        body["nowSince"] = json!("2026-11-23T14:43:01Z");
        body["noAnswer"] = json!(false);
        let messages = body["messages"].as_array_mut().unwrap();
        messages.push(json!({"n": 5, "at": "2026-11-23T14:45:00Z", "who": "app", "kind": "status", "run": false, "settled": false,
            "buttons": [], "text": "Not sent: its session is gone.", "fields": {"action": "start-and-send"}}));
        messages.push(json!({"n": 6, "at": "2026-11-23T14:45:30Z", "who": "session", "kind": "ask", "run": false, "settled": false,
            "buttons": [], "text": "Keep 90 days from the order or from its delivery?\n\n- The ticket says `90 days`\n- The parent says delivery", "fields": {}}));
    });
    let prw = prw.tool_read_answers("/api/chat", vec![busy]);
    save(
        &mut shown("chat-states-picture.json", prw, false),
        &folder,
        "chat-states.png",
    );
}
