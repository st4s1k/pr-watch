use crate::common;

use crate::common::Told;
use common::watching::{window, Watching, CHAT_DRAFT_WORLD, CHAT_WORLD};
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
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

fn shown(name: &str, prw: Watching, draft: bool) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    show_chat(&mut harness, draft);
    harness
}

pub(crate) fn show_chat(harness: &mut Harness<'static, App>, draft: bool) {
    if !draft {
        harness.state_mut().close_pane(Pane::List);
    }
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    if draft {
        harness.state_mut().focus_pane(Pane::Draft);
        harness.state_mut().focus_pane(Pane::Chat);
        harness.run_steps(8);
    }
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
    edit["key"] = json!("SHOP-8661");
    edit["summary"] = json!("Retry a timed-out request");
    edit["lines"] = json!([
        "Changing SHOP-8661",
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

#[test]
fn chat_code_pictures() {
    use egui_kittest::kittest::Queryable;
    use prw_ui::theme;
    use prw_ui::themes::SPRING;

    let Some(folder) = folder() else { return };
    for (name, palette, out) in [
        (
            "chat-code-dark.json",
            &theme::SPRING_NIGHT,
            "chat-code-dark.png",
        ),
        ("chat-code-light.json", &SPRING, "chat-code-light.png"),
    ] {
        let (prw, _) = Watching::new();
        let coded = told(|body| {
            let messages = body["messages"].as_array_mut().unwrap();
            messages.push(json!({
                "n": 5, "at": "2026-11-23T14:45:00Z", "who": "session", "kind": "say",
                "run": false, "settled": false, "buttons": [], "fields": {},
                "text": "Run `cargo test` for this helper:\n\n```rust\nfn sum(a: i32, b: i32) -> i32 {\n    a + b\n}\n```"
            }));
        });
        let mut harness = shown(name, prw.tool_read_answers("/api/chat", vec![coded]), false);
        theme::install(&harness.ctx, palette);
        harness.run_steps(2);
        let rect = harness
            .query_all_by_label_contains("Run cargo test")
            .next()
            .expect("inline code text")
            .rect();
        let from = eframe::egui::pos2(rect.left() + 2.0, rect.center().y);
        let to = eframe::egui::pos2(rect.left() + 90.0, rect.center().y);
        harness
            .input_mut()
            .events
            .push(eframe::egui::Event::PointerMoved(from));
        harness
            .input_mut()
            .events
            .push(eframe::egui::Event::PointerButton {
                pos: from,
                button: eframe::egui::PointerButton::Primary,
                pressed: true,
                modifiers: eframe::egui::Modifiers::NONE,
            });
        harness.step();
        harness
            .input_mut()
            .events
            .push(eframe::egui::Event::PointerMoved(to));
        harness.step();
        harness
            .input_mut()
            .events
            .push(eframe::egui::Event::PointerButton {
                pos: to,
                button: eframe::egui::PointerButton::Primary,
                pressed: false,
                modifiers: eframe::egui::Modifiers::NONE,
            });
        harness.run_steps(2);
        save(&mut harness, &folder, out);
    }
}

#[test]
fn the_working_row_keeps_stop_apart_at_400_and_800() {
    use egui_kittest::kittest::Queryable;
    let long =
        "Reading the ticket, its subtasks and every open pull request of the repo ".repeat(3);
    for width in [400.0, 800.0] {
        let (prw, _) = Watching::new();
        let busy = told(|body| {
            body["busy"] = json!(true);
            body["working"] = json!(long);
        });
        let mut harness = shown(
            "chat-working-row.json",
            prw.tool_read_answers("/api/chat", vec![busy]),
            false,
        );
        harness.set_size(eframe::egui::vec2(width, 700.0));
        harness.run_steps(6);
        let words = harness
            .query_all_by_label_contains("Reading the ticket, its subtasks")
            .next()
            .expect("the working words")
            .rect();
        let stop = harness.get_by_label("Stop").rect();
        assert!(!stop.intersects(words), "{width}: {stop:?} over {words:?}");
        assert!(
            (stop.center().y - words.center().y).abs() <= 2.0,
            "{width}: one row, {stop:?} and {words:?}"
        );
    }
}

#[test]
fn chat_widget_pictures() {
    use prw_ui::theme;
    use prw_ui::themes::SPRING;

    let Some(folder) = folder() else { return };
    let widgets: Value = serde_json::from_str(include_str!("worlds/chat-widget.json")).unwrap();
    for (palette, tone) in [(&theme::SPRING_NIGHT, "dark"), (&SPRING, "light")] {
        let (prw, _) = Watching::new();
        let prw = prw.tool_read_answers(
            "/api/chat",
            vec![Told {
                ok: true,
                body: widgets.clone(),
            }],
        );
        let mut harness = shown(&format!("chat-widgets-{tone}.json"), prw, false);
        theme::install(&harness.ctx, palette);
        harness.run_steps(2);
        save(&mut harness, &folder, &format!("chat-widgets-{tone}.png"));
    }
}

#[test]
fn chat_draft_row_pictures() {
    use prw_ui::theme;
    use prw_ui::themes::SPRING;

    let Some(folder) = folder() else { return };
    let draft: Value = serde_json::from_str(CHAT_DRAFT_WORLD).unwrap();
    for (palette, tone) in [(&theme::SPRING_NIGHT, "dark"), (&SPRING, "light")] {
        let (prw, _) = Watching::new();
        let reads = (0..50)
            .map(|_| Told {
                ok: true,
                body: draft.clone(),
            })
            .collect();
        let prw = prw.tool_read_answers("/api/newticket/draft", reads);
        let mut harness = shown(&format!("chat-draft-row-{tone}.json"), prw, false);
        theme::install(&harness.ctx, palette);
        harness.run_steps(2);
        save(&mut harness, &folder, &format!("chat-draft-row-{tone}.png"));
    }
}

#[test]
fn chat_dock_pictures() {
    use prw_ui::theme;
    use prw_ui::themes::SPRING;

    let Some(folder) = folder() else { return };
    for (palette, tone) in [(&theme::SPRING_NIGHT, "dark"), (&SPRING, "light")] {
        let (prw, _) = Watching::new();
        let unread = told(|body| body["unread"] = json!(true));
        let mut harness = shown(
            &format!("chat-dock-{tone}.json"),
            prw.tool_read_answers("/api/chat", vec![unread]),
            false,
        );
        theme::install(&harness.ctx, palette);
        harness.run_steps(2);
        save(&mut harness, &folder, &format!("chat-dock-{tone}.png"));
        harness.state_mut().open_chat(ChatUse::ticket("SHOP-8600"));
        harness.run_steps(10);
        save(&mut harness, &folder, &format!("chat-tabs-{tone}.png"));
    }
}

#[test]
fn chat_ticket_row_pictures() {
    use common::fixed::{Fixed, REVIEWS_WORLD, TICKETS_WORLD, WORLD};
    use prw_ui::theme;
    use prw_ui::themes::SPRING;
    use prw_window::myprs::MyPrs;

    let Some(folder) = folder() else { return };
    for (palette, tone) in [(&theme::SPRING_NIGHT, "dark"), (&SPRING, "light")] {
        let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
        prs.jira_signed_in = true;
        let fixed = Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD);
        let layout = common::watching::fresh(&format!("chat-ticket-row-{tone}.json"));
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(eframe::egui::vec2(1400.0, 900.0))
                .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
        harness.run_steps(3);
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Tickets);
        theme::install(&harness.ctx, palette);
        harness.run_steps(10);
        save(
            &mut harness,
            &folder,
            &format!("chat-ticket-row-{tone}.png"),
        );
    }
}

#[test]
fn chat_empty_pictures() {
    use prw_ui::theme;
    use prw_ui::themes::SPRING;

    let Some(folder) = folder() else { return };
    let shots = [
        ("chat-pr-none", ChatUse::pr("orders#5", Some("PRJ-7"))),
        ("ask-empty", ChatUse::clean()),
    ];
    for (palette, tone) in [(&theme::SPRING_NIGHT, "dark"), (&SPRING, "light")] {
        for (name, using) in &shots {
            let quiet = told(|body| {
                body["messages"] = json!([]);
            });
            let reads = (0..50).map(|_| quiet.clone()).collect();
            let (prw, _) = Watching::new();
            let mut harness = window(
                &format!("{name}-{tone}.json"),
                prw.tool_read_answers("/api/chat", reads),
            );
            harness.state_mut().close_pane(Pane::List);
            harness.state_mut().close_pane(Pane::Detail);
            harness.state_mut().open_chat(using.clone());
            theme::install(&harness.ctx, palette);
            harness.run_steps(10);
            save(&mut harness, &folder, &format!("{name}-{tone}.png"));
        }
    }
}

#[test]
fn question_pictures() {
    use common::fixed::{Fixed, ASKS_WORLD, REVIEWS_WORLD, WORLD};
    use egui_kittest::kittest::Queryable;
    use prw_ui::theme;
    use prw_ui::themes::SPRING;
    use prw_window::myprs::MyPrs;

    let Some(folder) = folder() else { return };
    for (palette, tone) in [(&theme::SPRING_NIGHT, "dark"), (&SPRING, "light")] {
        let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
        prs.jira_signed_in = true;
        let fixed = Fixed::new(prs, ASKS_WORLD, REVIEWS_WORLD);
        let layout = common::watching::fresh(&format!("questions-{tone}.json"));
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(eframe::egui::vec2(1400.0, 900.0))
                .build_eframe(move |_cc| App::new(layout, Box::new(fixed)));
        harness.run_steps(3);
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Tickets);
        theme::install(&harness.ctx, palette);
        harness.run_steps(10);
        save(&mut harness, &folder, &format!("questions-list-{tone}.png"));
        harness
            .get_by_label(
                "Chat about A booking cancelled after check-in: refund the price, or keep the fee?",
            )
            .click();
        harness.run_steps(10);
        save(&mut harness, &folder, &format!("question-chat-{tone}.png"));
    }
}

fn loaded(harness: &mut Harness<'static, App>, uris: &[String]) {
    for _ in 0..50 {
        let ready = uris.iter().all(|uri| {
            matches!(
                harness.ctx.try_load_bytes(uri),
                Ok(eframe::egui::load::BytesPoll::Ready { .. })
            )
        });
        if ready {
            return;
        }
        harness.run_steps(1);
    }
}

#[test]
fn chat_attachment_pictures() {
    use prw_ui::theme;
    use prw_ui::themes::SPRING;
    use prw_window::chatinput::Row;
    use prw_window::picturedialog::PictureDialog;

    let Some(folder) = folder() else { return };
    let shot = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("chat-attachments-shot.png");
    image::RgbaImage::from_fn(320, 200, |x, y| {
        image::Rgba([
            40,
            u8::try_from(x % 256).unwrap(),
            u8::try_from(y % 256).unwrap(),
            255,
        ])
    })
    .save(&shot)
    .unwrap();
    let png = std::fs::read(&shot).unwrap();
    let path = shot.to_string_lossy().to_string();
    let file = prw_types::hostpath::HostPath::to_file_uri(prw_types::System::current(), &path);
    for (palette, tone) in [(&theme::SPRING_NIGHT, "dark"), (&SPRING, "light")] {
        let (prw, _) = Watching::new();
        let sent = told(|body| {
            body["messages"][0]["fields"]["attachments"] =
                json!([{"name": "shot.png", "path": path}]);
        });
        let mut harness = shown(
            &format!("chat-attachments-{tone}.json"),
            prw.tool_read_answers("/api/chat", vec![sent]),
            false,
        );
        theme::install(&harness.ctx, palette);
        let chat = harness.state_mut().state.chats.current_mut().unwrap();
        chat.input
            .is_pasted_away(&"2026-12-01 build failed at step 4\n".repeat(12));
        chat.input.attach_file("pasted picture.png", &png);
        let Some(eframe::egui::ImageSource::Bytes { uri: row, .. }) =
            chat.input.rows.last().and_then(Row::thumb)
        else {
            panic!("the pasted picture has no thumbnail");
        };
        harness.run_steps(2);
        loaded(&mut harness, &[file.clone(), row.to_string()]);
        harness.run_steps(2);
        save(
            &mut harness,
            &folder,
            &format!("chat-attachments-{tone}.png"),
        );
        harness
            .state_mut()
            .state
            .chats
            .current_mut()
            .unwrap()
            .picture = Some(PictureDialog {
            name: "shot.png".into(),
            source: eframe::egui::ImageSource::Uri(file.clone().into()),
        });
        harness.run_steps(4);
        save(
            &mut harness,
            &folder,
            &format!("chat-picture-open-{tone}.png"),
        );
    }
}

#[cfg(feature = "dev")]
mod developer {
    use super::*;

    #[test]
    fn dev_chat_rail_dot_picture() {
        use prw_ui::theme;

        let Some(folder) = folder() else { return };
        let (prw, _) = Watching::new();
        let unread = told(|body| body["unread"] = json!(true));
        let mut harness = common::watching::window(
            "dev-chat-rail-dot-dark.json",
            prw.tool_read_answers("/api/chat", vec![unread; 40]),
        );
        harness.state_mut().open_dev_chat();
        harness.run_steps(6);
        harness.state_mut().open_chat(ChatUse::clean());
        harness.run_steps(6);
        theme::install(&harness.ctx, &theme::SPRING_NIGHT);
        harness.run_steps(2);
        save(&mut harness, &folder, "dev-chat-rail-dot-dark.png");
    }
}
