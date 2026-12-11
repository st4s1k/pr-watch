use crate::common;

use common::watching::{window, Seen, Watching, CHAT_WORLD};
use eframe::egui::RawInput;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::menuaction::MenuAction;
use prw_window::pane::Pane;
use prw_window::prw::Told;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn posted(seen: &Arc<Mutex<Seen>>, path: &str) -> Vec<Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(at, _)| at == path)
        .map(|(_, body)| body.clone())
        .collect()
}

fn dev_thread(id: &str, busy: bool) -> Value {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["chat"]["id"] = json!(id);
    body["chat"]["args"] = json!({"name": "pr-watch-dev"});
    body["busy"] = json!(busy);
    body
}

#[test]
fn menu_action_and_empty_chat_button_open_dev_chat() {
    assert_eq!(
        MenuAction::from_id(MenuAction::DevChat.id()),
        Some(MenuAction::DevChat)
    );

    let (prw, seen) = Watching::new();
    let mut harness: Harness<'static, App> = window("devchat-menu.json", prw);
    harness.state_mut().menu_action(MenuAction::DevChat);
    harness.run_steps(6);

    let opened = posted(&seen, "/api/chat/open");
    assert!(
        opened
            .iter()
            .any(|req| req["args"]["name"] == "pr-watch-dev"),
        "{opened:?}"
    );

    let (prw2, seen2) = Watching::new();
    let mut h2 = window("devchat-empty.json", prw2);
    h2.state_mut().close_pane(Pane::List);
    h2.state_mut().close_pane(Pane::Detail);
    h2.state_mut().focus_pane(Pane::Chat);
    h2.run_steps(4);
    h2.query_all_by_label("Dev chat")
        .find(|node| node.accesskit_node().toggled().is_none())
        .expect("the empty pane's Dev chat button")
        .click();
    h2.run_steps(6);

    let opened2 = posted(&seen2, "/api/chat/open");
    assert!(
        opened2
            .iter()
            .any(|req| req["args"]["name"] == "pr-watch-dev"),
        "{opened2:?}"
    );
}

#[test]
fn settle_flag_clears_and_restarts_dev_chat() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("devchat-settle-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let tools = root.join("dev");
    let state = tools.join("state");
    fs::create_dir_all(&state).unwrap();
    let prev_tools = std::env::var_os("PR_WATCH_TOOLS");
    let prev_dev_tools = std::env::var_os("PRW_DEV_TOOLS");
    std::env::remove_var("PR_WATCH_TOOLS");
    std::env::set_var("PRW_DEV_TOOLS", &tools);

    let open_reply = json!({
        "ok": true,
        "chat": {
            "id": "dev123",
            "title": "pr-watch-dev",
            "args": {"name": "pr-watch-dev"},
            "state": "running"
        }
    });
    let clear_reply = json!({
        "ok": true,
        "chat": {
            "id": "dev456",
            "title": "pr-watch-dev",
            "args": {"name": "pr-watch-dev"},
            "state": "stopped"
        }
    });
    let (base_prw, seen) = Watching::new();
    let prw = base_prw
        .tool_post_answers(
            "/api/chat/open",
            vec![Told {
                ok: true,
                body: open_reply,
            }],
        )
        .tool_read_answers(
            "/api/chat",
            vec![
                Told {
                    ok: true,
                    body: dev_thread("dev123", true),
                },
                Told {
                    ok: true,
                    body: dev_thread("dev123", false),
                },
                Told {
                    ok: true,
                    body: dev_thread("dev456", false),
                },
            ],
        )
        .tool_post_answers(
            "/api/chat/clear",
            vec![Told {
                ok: true,
                body: clear_reply,
            }],
        );

    let mut harness = window("devchat-settle.json", prw);
    harness.state_mut().menu_action(MenuAction::DevChat);
    for step in 0..8 {
        harness.input_mut().time = Some(f64::from(step) * 0.2);
        harness.step();
    }

    std::thread::sleep(Duration::from_millis(20));
    fs::write(state.join(".settle-clear"), "pr-watch-dev").unwrap();

    harness.input_mut().time = Some(10.0);
    harness.step();
    for step in 1..8 {
        let input = RawInput {
            time: Some(10.0 + f64::from(step) * 0.2),
            ..RawInput::default()
        };
        let _ = std::mem::replace(harness.input_mut(), input);
        harness.step();
    }

    assert!(
        !posted(&seen, "/api/chat/clear").is_empty(),
        "expected /api/chat/clear: {:?}",
        seen.lock().unwrap().tool_posts
    );
    assert!(
        posted(&seen, "/api/chat/send")
            .iter()
            .any(|b| b["id"] == "dev456" && b["start"] == true),
        "expected start_again /api/chat/send: {:?}",
        seen.lock().unwrap().tool_posts
    );

    match prev_tools {
        Some(value) => std::env::set_var("PR_WATCH_TOOLS", value),
        None => std::env::remove_var("PR_WATCH_TOOLS"),
    }
    match prev_dev_tools {
        Some(value) => std::env::set_var("PRW_DEV_TOOLS", value),
        None => std::env::remove_var("PRW_DEV_TOOLS"),
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn slash_clear_in_dev_chat_keeps_dev_identity_and_starts_no_session() {
    let open_reply = json!({
        "ok": true,
        "chat": {
            "id": "dev123",
            "title": "pr-watch-dev",
            "args": {"name": "pr-watch-dev"},
            "state": "stopped"
        }
    });
    let clear_reply = json!({
        "ok": true,
        "chat": {
            "id": "dev456",
            "title": "pr-watch-dev",
            "args": {"name": "pr-watch-dev"},
            "state": "stopped"
        }
    });
    let (base_prw, seen) = Watching::new();
    let prw = base_prw
        .tool_post_answers(
            "/api/chat/open",
            vec![Told {
                ok: true,
                body: open_reply,
            }],
        )
        .tool_post_answers(
            "/api/chat/clear",
            vec![Told {
                ok: true,
                body: clear_reply,
            }],
        )
        .tool_read_answers(
            "/api/chat",
            vec![
                Told {
                    ok: true,
                    body: dev_thread("dev123", false),
                },
                Told {
                    ok: true,
                    body: dev_thread("dev456", false),
                },
            ],
        );

    let mut harness = window("devchat-slash-clear.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().menu_action(MenuAction::DevChat);
    harness.run_steps(8);

    harness.get_by_label("Message").click();
    harness.run_steps(2);
    harness.get_by_label("Message").type_text("/clear");
    harness.run_steps(3);
    harness.get_by_label("Send").click();
    harness.run_steps(8);

    assert_eq!(
        posted(&seen, "/api/chat/clear"),
        vec![json!({"id": "dev123"})]
    );
    assert_eq!(posted(&seen, "/api/chat/send"), [] as [Value; 0]);
    let chat = harness.state().state.chats.current().unwrap();
    assert_eq!(chat.id.as_deref(), Some("dev456"));
    assert!(chat
        .using
        .as_ref()
        .is_some_and(prw_window::chatstate::ChatUse::is_dev_chat));
}
