use crate::common;

use crate::common::Told;
use common::watching::{window, Seen, Watching, CHAT_WORLD};
use eframe::egui::RawInput;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::menuaction::MenuAction;
use prw_window::pane::Pane;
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
fn settle_flag_clears_even_when_board_snapshot_has_not_caught_up() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("devchat-settle-lag-{}", std::process::id()));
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

    let mut harness = window("devchat-settle-lag.json", prw);
    harness
        .state_mut()
        .state
        .dev_panes
        .set_board(prw_dev::Board::new(serde_json::Value::Null));
    harness.state_mut().menu_action(MenuAction::DevChat);
    for step in 0..8 {
        harness.input_mut().time = Some(f64::from(step) * 0.2);
        harness.step();
    }

    std::thread::sleep(Duration::from_millis(20));
    fs::write(state.join(".settle-clear"), "pr-watch-dev").unwrap();

    harness.input_mut().time = Some(10.0);
    harness.step();
    for step in 1..20 {
        std::thread::sleep(Duration::from_millis(10));
        let input = RawInput {
            time: Some(10.0 + f64::from(step) * 0.2),
            ..RawInput::default()
        };
        let _ = std::mem::replace(harness.input_mut(), input);
        harness.step();
        if !posted(&seen, "/api/chat/send").is_empty() {
            break;
        }
    }

    assert!(
        !posted(&seen, "/api/chat/clear").is_empty(),
        "expected /api/chat/clear even when board snap.settle_flag is None: {:?}",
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

#[test]
fn dev_chat_keeps_persistent_quick_chips_across_active_turns_and_clear() {
    let mut chips_body = dev_thread("dev123", false);
    chips_body["messages"] = json!([
        {
            "n": 1,
            "at": "2026-12-04T15:54:00Z",
            "who": "session",
            "kind": "surface",
            "run": false,
            "settled": false,
            "buttons": [],
            "text": "Widget chips",
            "fields": {
                "surfaceId": "chips",
                "messages": [{
                    "version": "1.0",
                    "createSurface": {
                        "surfaceId": "chips",
                        "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
                        "components": [
                            {"id": "root", "component": "Row", "children": ["c1", "c2", "c3", "c4"]},
                            {"id": "t1", "component": "Text", "text": "Lanes status"},
                            {"id": "c1", "component": "Button", "child": "t1", "action": {"event": {"name": "say", "context": {"text": "Which lanes are running or paused?"}}}},
                            {"id": "t2", "component": "Text", "text": "Open topics"},
                            {"id": "c2", "component": "Button", "child": "t2", "action": {"event": {"name": "say", "context": {"text": "What topics wait for me?"}}}},
                            {"id": "t3", "component": "Text", "text": "Usage"},
                            {"id": "c3", "component": "Button", "child": "t3", "action": {"event": {"name": "say", "context": {"text": "How much usage is left?"}}}},
                            {"id": "t4", "component": "Text", "text": "Parked items"},
                            {"id": "c4", "component": "Button", "child": "t4", "action": {"event": {"name": "say", "context": {"text": "What is parked?"}}}}
                        ]
                    }
                }],
                "acted": [],
                "closed": false
            }
        }
    ]);
    let mut active_body = dev_thread("dev123", false);
    active_body["messages"] = json!([
        {
            "n": 2,
            "at": "2026-12-04T15:55:00Z",
            "who": "you",
            "kind": "say",
            "run": false,
            "settled": false,
            "buttons": [],
            "text": "Stand-up: what has been done, what is in progress, what is blocked or parked and why, and what is next?",
            "fields": {}
        }
    ]);
    let mut cleared_body = dev_thread("dev456", false);
    cleared_body["messages"] = json!([]);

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
    let reads = vec![
        Told {
            ok: true,
            body: chips_body,
        },
        Told {
            ok: true,
            body: active_body,
        },
        Told {
            ok: true,
            body: cleared_body,
        },
    ];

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
        .tool_read_answers("/api/chat", reads);

    let mut harness = window("devchat-chips.json", prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().menu_action(MenuAction::DevChat);
    harness.run_steps(10);

    for label in [
        "Stand-up",
        "Lanes status",
        "Open topics",
        "Usage",
        "Parked items",
    ] {
        assert_eq!(
            harness.query_all_by_label(label).count(),
            1,
            "{label} appears once"
        );
    }
    for general_only in [
        "What waits on whom",
        "Overnight",
        "Sprint end",
        "Jira vs reality",
    ] {
        assert!(
            harness.query_by_label(general_only).is_none(),
            "{general_only}"
        );
    }

    harness.get_by_label("Stand-up").click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        vec![json!({
            "id": "dev123",
            "text": "Stand-up: what has been done, what is in progress, what is blocked or parked and why, and what is next?",
            "texts": [],
            "files": []
        })]
    );
    assert!(
        harness.query_by_label("Parked items").is_none(),
        "session-only chip hides once the chat has messages"
    );
    for label in ["Stand-up", "Lanes status", "Open topics", "Usage"] {
        assert!(
            harness.query_by_label(label).is_some(),
            "{label} stays in active dev chat"
        );
    }

    harness.get_by_label("Lanes status").click();
    harness.run_steps(6);
    assert_eq!(
        posted(&seen, "/api/chat/send").last(),
        Some(&json!({
            "id": "dev123",
            "text": "Which lanes are running or paused?",
            "texts": [],
            "files": []
        }))
    );

    harness.get_by_label("Clear this chat").click();
    harness.run_steps(2);
    harness
        .get_by_label(prw_window::chattabview::CLEAR_YES)
        .click();
    harness.run_steps(10);
    for label in ["Stand-up", "Lanes status", "Open topics", "Usage"] {
        assert!(
            harness.query_by_label(label).is_some(),
            "{label} stays after Clear"
        );
    }
}

#[test]
fn discuss_button_on_waiting_topic_attaches_context_and_mockup_chips_without_overwriting_draft() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("devchat-discuss-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let pic_path = dir.join("shot.png");
    let png_bytes = vec![137, 80, 78, 71, 13, 10, 26, 10];
    fs::write(&pic_path, &png_bytes).unwrap();
    let pic = pic_path.to_string_lossy().to_string();

    let (base_prw, seen) = Watching::new();
    let prw = base_prw
        .tool_post_answers(
            "/api/chat/open",
            vec![Told {
                ok: true,
                body: json!({
                    "ok": true,
                    "chat": {
                        "id": "dev-discuss",
                        "title": "pr-watch-dev",
                        "args": {"name": "pr-watch-dev"},
                        "state": "running"
                    }
                }),
            }],
        )
        .tool_read_answers(
            "/api/chat",
            vec![Told {
                ok: true,
                body: dev_thread("dev-discuss", false),
            }],
        );

    let mut harness = window("devchat-discuss.json", prw);
    let mut board = prw_dev::Board::new(json!({}));
    board.tools = Some(PathBuf::from("/fake/dev"));
    board.topics = Some(vec![prw_dev::topics::Topic {
        stem: "my-topic".into(),
        name: "My waiting topic".into(),
        line: "Needs your decision.".into(),
        state: "asking (needs a yes)".into(),
        picture: Some(pic.clone()),
    }]);
    harness.state_mut().state.dev_panes.set_board(board);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Topics);
    harness.run_steps(6);

    harness.get_by_label(prw_dev::discuss::LABEL).click();
    harness.run_steps(10);

    let chat = harness
        .state()
        .state
        .chats
        .current()
        .expect("dev chat tab should open");
    assert!(chat
        .using
        .as_ref()
        .is_some_and(prw_window::chatstate::ChatUse::is_dev_chat));
    assert!(
        chat.input.text.is_empty(),
        "Discuss must leave input text empty"
    );
    assert!(
        chat.input.ready(false, false),
        "attached chips make empty input ready to send"
    );
    assert_eq!(chat.input.rows.len(), 2, "{:?}", chat.input.rows);
    assert_eq!(
        chat.input.rows[0],
        prw_window::chatinput::Row::Text {
            name: "my-topic".into(),
            text: format!("Discuss my-topic \u{2014} My waiting topic\nMockup: {pic}"),
            pasted: false,
            shown: false,
        }
    );
    let prw_window::chatinput::Row::File {
        name,
        bytes,
        picture,
        ..
    } = &chat.input.rows[1]
    else {
        panic!("expected Row::File, got {:?}", chat.input.rows[1]);
    };
    assert_eq!(name, "shot.png");
    assert_eq!(bytes.as_ref(), png_bytes.as_slice());
    assert!(*picture);
    assert!(
        posted(&seen, "/api/chat/send").is_empty(),
        "Discuss must not auto-send"
    );
    assert!(
        posted(&seen, "/api/chat/say").is_empty(),
        "Discuss must not auto-send"
    );
    let box_id = harness.state().state.chats.current().unwrap().box_id();
    assert!(
        harness.ctx.memory(|memory| memory.has_focus(box_id)),
        "Dev chat composer should be focused"
    );

    harness
        .state_mut()
        .state
        .chats
        .current_mut()
        .unwrap()
        .input
        .text = "keep this draft".into();
    harness.state_mut().focus_pane(Pane::Topics);
    harness.run_steps(6);
    harness.get_by_label(prw_dev::discuss::LABEL).click();
    harness.run_steps(10);

    let chat = harness.state().state.chats.current().unwrap();
    assert_eq!(chat.input.text, "keep this draft");
    assert_eq!(
        chat.input.rows.len(),
        2,
        "repeat Discuss must deduplicate attached chips"
    );

    let _ = fs::remove_dir_all(&dir);
}
