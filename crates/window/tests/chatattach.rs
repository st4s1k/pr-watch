use crate::common;
use common::label_shown;

use crate::common::Told;
use common::watching::{fix_clock, fresh, Seen, Watching, CHAT_WORLD};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_window::app::App;
use prw_window::chat::{Thread, ThreadAnswer};
use prw_window::chatlook::ChatLook;
use prw_window::chatstate::{ChatState, ChatUse};
use prw_window::chattabs::ChatTabs;
use prw_window::desk::Desk;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct FakeDesk {
    copied: Vec<PathBuf>,
    picked: Vec<PathBuf>,
}

impl Desk for FakeDesk {
    fn copied_files(&self) -> Vec<PathBuf> {
        self.copied.clone()
    }

    fn pick_files(&self) -> Receiver<Vec<PathBuf>> {
        let (send, receive) = mpsc::channel();
        send.send(self.picked.clone()).unwrap();
        receive
    }
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|why| why.to_string())
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = fresh(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    image::RgbaImage::from_pixel(4, 3, image::Rgba([200, 40, 40, 255]))
        .save(&path)
        .unwrap();
    path
}

fn attach_window(name: &str, prw: Watching, desk: FakeDesk) -> Harness<'static, App> {
    fix_clock();
    let layout = fresh(name);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .with_accessibility_check(true)
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)).with_desk(Box::new(desk)));
    harness.run_steps(3);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    harness
}

fn focus_box(harness: &mut Harness<'static, App>) {
    harness.get_by_label("Message").click();
    harness.run_steps(2);
}

fn typed(harness: &Harness<'static, App>) -> String {
    harness
        .state()
        .state
        .chats
        .current()
        .map(|chat| chat.input.text.clone())
        .unwrap_or_default()
}

fn sent_files(seen: &Arc<Mutex<Seen>>) -> Vec<Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(at, _)| at == "/api/chat/send")
        .flat_map(|(_, body)| body["files"].as_array().cloned().unwrap_or_default())
        .map(|file| file["name"].clone())
        .collect()
}

fn send(harness: &mut Harness<'static, App>) {
    harness.get_by_label("Send").click();
    harness.run_steps(8);
}

#[test]
fn a_pasted_picture_is_the_row_pasted_picture_png_with_a_thumbnail_and_a_remove_cross() {
    let (prw, seen) = Watching::new();
    let mut harness = attach_window("attach-picture.json", prw, FakeDesk::default());
    focus_box(&mut harness);
    harness.event(egui::Event::PasteImage(Arc::new(egui::ColorImage::filled(
        [6, 4],
        egui::Color32::RED,
    ))));
    harness.run_steps(4);
    harness.get_by_label("pasted picture.png");
    harness.get_by_label("Open pasted picture.png");
    harness.get_by_label("Remove pasted picture.png");
    assert_eq!(typed(&harness), "");
    send(&mut harness);
    assert_eq!(sent_files(&seen), [json!("pasted picture.png")]);
}

#[test]
fn a_file_copied_in_finder_attaches_and_its_name_is_not_typed() {
    let (prw, seen) = Watching::new();
    let dir = folder("attach-finder");
    let log = dir.join("notes.log");
    std::fs::write(&log, "one line").unwrap();
    let desk = FakeDesk {
        copied: vec![log],
        ..FakeDesk::default()
    };
    let mut harness = attach_window("attach-finder.json", prw, desk);
    focus_box(&mut harness);
    harness.event(egui::Event::Paste("notes.log".into()));
    harness.run_steps(4);
    harness.get_by_label("notes.log");
    assert_eq!(typed(&harness), "", "the file's name is not typed");
    send(&mut harness);
    assert_eq!(sent_files(&seen), [json!("notes.log")]);
}

#[test]
fn pasted_text_with_no_copied_file_is_typed() {
    let (prw, _) = Watching::new();
    let mut harness = attach_window("attach-text.json", prw, FakeDesk::default());
    focus_box(&mut harness);
    harness.event(egui::Event::Paste("see the log".into()));
    harness.run_steps(4);
    assert_eq!(typed(&harness), "see the log");
    assert!(!label_shown(&harness, "Remove see the log"));
}

#[test]
fn a_dropped_file_attaches_as_a_picked_one() {
    let (prw, _) = Watching::new();
    let dir = folder("attach-drop");
    let log = dir.join("build.log");
    std::fs::write(&log, "failed").unwrap();
    let mut harness = attach_window("attach-drop.json", prw, FakeDesk::default());
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(Dropped(log)));
    harness.run_steps(4);
    harness.get_by_label("build.log");
    harness.get_by_label("Remove build.log");
}

#[test]
fn picture_or_file_attaches_every_file_the_dialog_gives() {
    let (prw, _) = Watching::new();
    let dir = folder("attach-pick");
    let log = dir.join("trace.txt");
    std::fs::write(&log, "trace").unwrap();
    let desk = FakeDesk {
        picked: vec![log, png(&dir, "screen.png")],
        ..FakeDesk::default()
    };
    let mut harness = attach_window("attach-pick.json", prw, desk);
    harness.get_by_label("Attach").click();
    harness.run_steps(3);
    harness.get_by_label("Picture or file\u{2026}").click();
    harness.run_steps(4);
    harness.get_by_label("Remove trace.txt");
    harness.get_by_label("Remove screen.png");
    harness.get_by_label("Open screen.png");
}

#[test]
fn a_sent_picture_shows_its_thumbnail_and_a_click_shows_it_large_until_esc() {
    let dir = folder("attach-sent");
    let shot = png(&dir, "shot.png");
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["messages"][0]["fields"]["attachments"] =
        json!([{"name": "shot.png", "path": shot.to_string_lossy()}]);
    let (prw, _) = Watching::new();
    let mut clean: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    clean["chat"]["id"] = json!("ef56ab78");
    clean["messages"] = json!([]);
    let reads = vec![
        Told { ok: true, body },
        Told {
            ok: true,
            body: clean,
        },
    ];
    let prw = prw.tool_read_answers("/api/chat", reads);
    let mut harness = attach_window("attach-sent.json", prw, FakeDesk::default());
    harness.get_by_label("Open shot.png").click();
    harness.run_steps(4);
    assert!(label_shown(&harness, "Close the picture"));
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
    assert!(!label_shown(&harness, "Close the picture"));
}

#[test]
fn a_click_on_a_rows_thumbnail_shows_the_same_view() {
    let (prw, _) = Watching::new();
    let dir = folder("attach-row");
    let desk = FakeDesk {
        picked: vec![png(&dir, "row.png")],
        ..FakeDesk::default()
    };
    let mut harness = attach_window("attach-row.json", prw, desk);
    harness.get_by_label("Attach").click();
    harness.run_steps(3);
    harness.get_by_label("Picture or file\u{2026}").click();
    harness.run_steps(4);
    harness.get_by_label("Open row.png").click();
    harness.run_steps(4);
    assert!(label_shown(&harness, "Close the picture"));
    harness.get_by_label("Close the picture").click();
    harness.run_steps(4);
    assert!(!label_shown(&harness, "Close the picture"));
}

#[test]
fn the_picture_rows_name_and_the_text_rows_name_start_at_the_same_x() {
    let (prw, _) = Watching::new();
    let dir = folder("attach-x");
    let desk = FakeDesk {
        picked: vec![png(&dir, "x.png")],
        ..FakeDesk::default()
    };
    let mut harness = attach_window("attach-x.json", prw, desk);
    focus_box(&mut harness);
    harness.event(egui::Event::Paste("word ".repeat(60)));
    harness.run_steps(3);
    harness.get_by_label("Attach").click();
    harness.run_steps(3);
    harness.get_by_label("Picture or file\u{2026}").click();
    harness.run_steps(4);
    let picture = harness.get_by_label("x.png").rect().left();
    let text = harness.get_by_label("Text: pasted text").rect().left();
    assert!((picture - text).abs() < 0.5, "{picture} and {text}");
}

#[test]
fn every_attached_row_has_its_name_and_its_cross_in_the_same_columns() {
    let (prw, _) = Watching::new();
    let mut harness = attach_window("attach-columns.json", prw, FakeDesk::default());
    let long = "a-very-long-name-of-a-log-file-that-somebody-saved-with-its-date-2026-12-01.log";
    let input = &mut harness.state_mut().state.chats.current_mut().unwrap().input;
    input.is_pasted_away(&"word ".repeat(60));
    input.attach_file(long, b"abc");
    input.attach_file("b.log", b"abc");
    harness.run_steps(4);
    let names = ["Text: pasted text", long, "b.log"].map(|name| harness.get_by_label(name).rect());
    let crosses = ["Remove the text", &format!("Remove {long}"), "Remove b.log"]
        .map(|name| harness.get_by_label(name).rect());
    for (name, cross) in names.iter().zip(&crosses) {
        assert!((name.left() - names[0].left()).abs() < 0.5, "{names:?}");
        assert!(
            (cross.left() - crosses[0].left()).abs() < 0.5,
            "{crosses:?}"
        );
        assert!(
            (name.center().y - cross.center().y).abs() < 2.0,
            "{name:?} {cross:?}"
        );
        assert!(name.right() < cross.left(), "{name:?} {cross:?}");
    }
    harness.get_by_label("Show").click();
    harness.run_steps(3);
    harness.get_by_label("Hide");
}

#[test]
fn the_attach_menu_opens_over_the_box_and_moves_nothing_in_it() {
    let (prw, _) = Watching::new();
    let mut harness = attach_window("attach-menu.json", prw, FakeDesk::default());
    harness.set_size(egui::vec2(700.0, 900.0));
    harness.run_steps(6);
    let places = |harness: &Harness<'static, App>| {
        ["Attach", "Opus \u{b7} medium", "Send"].map(|name| harness.get_by_label(name).rect())
    };
    let before = places(&harness);
    harness.get_by_label("Attach").click();
    harness.run_steps(3);
    harness.get_by_label("Picture or file\u{2026}");
    assert_eq!(places(&harness), before);
    harness.get_by_label("Attach").click();
    harness.run_steps(3);
    let still = harness.query_by_label("Picture or file\u{2026}");
    assert!(still.is_none(), "a second press closes the menu");
}

#[test]
fn the_fields_of_an_added_text_stand_apart() {
    let (prw, _) = Watching::new();
    let mut harness = attach_window("attach-fields.json", prw, FakeDesk::default());
    let chat = harness.state_mut().state.chats.current_mut().unwrap();
    chat.input.adding = Some(prw_window::chatinput::AddText::default());
    harness.run_steps(4);
    let name = harness.get_by_label("Name").rect();
    let text = harness.get_by_label("The text").rect();
    let gap = text.top() - name.bottom();
    assert!(gap >= prw_ui::theme::GAP.y - 0.5, "{name:?} {text:?}");
}

fn held(ctx: &egui::Context) -> usize {
    let loaders = ctx.loaders();
    let bytes: usize = loaders
        .bytes
        .lock()
        .iter()
        .map(|loader| loader.byte_size())
        .sum();
    let images: usize = loaders
        .image
        .lock()
        .iter()
        .map(|loader| loader.byte_size())
        .sum();
    bytes + images
}

fn with_a_sent_picture(name: &str) -> (egui::Context, ChatTabs) {
    let shot = png(&folder(name), "shot.png");
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    body["messages"][0]["fields"]["attachments"] =
        json!([{"name": "shot.png", "path": shot.to_string_lossy()}]);
    let thread = Thread::from(serde_json::from_value::<ThreadAnswer>(body).unwrap());
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    let uri = prw_types::hostpath::HostPath::to_file_uri(
        prw_types::System::current(),
        &shot.to_string_lossy(),
    );
    for _ in 0..2000 {
        if matches!(
            ctx.try_load_bytes(&uri),
            Ok(egui::load::BytesPoll::Ready { .. })
        ) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let size = usize::try_from(std::fs::metadata(&shot).unwrap().len()).unwrap();
    assert!(held(&ctx) >= size, "the loader holds the picture");
    let mut tabs = ChatTabs::default();
    let mut tab = ChatState::default();
    tab.id = Some("ab12cd34".into());
    tab.thread = Some(Arc::new(thread));
    tabs.tabs.push(tab);
    (ctx, tabs)
}

#[test]
fn clear_forgets_the_sent_pictures_the_loader_held() {
    let cleared = Told {
        ok: true,
        body: json!({"ok": true, "chat": {"id": "ef56ab78", "state": "stopped"}}),
    };
    let (prw, _) = Watching::new();
    let prw = prw.tool_post_answers("/api/chat/clear", vec![cleared]);
    let (ctx, mut tabs) = with_a_sent_picture("attach-clear");
    let tab = tabs.current_mut().unwrap();
    tab.clear(&prw);
    tab.poll(&prw, 0.0, ChatLook::Viewed, false);
    assert_eq!(tab.id.as_deref(), Some("ef56ab78"));
    tabs.forget(&ctx);
    assert_eq!(held(&ctx), 0);
}

#[test]
fn hiding_a_tab_forgets_its_sent_pictures() {
    let (ctx, mut tabs) = with_a_sent_picture("attach-hide");
    tabs.hide(0);
    tabs.forget(&ctx);
    assert_eq!(held(&ctx), 0);
}

#[test]
fn expanding_a_long_pasted_text_keeps_the_thread_and_composer_visible() {
    let (prw, _) = Watching::new();
    let mut harness = attach_window("attach-long-paste.json", prw, FakeDesk::default());
    harness.set_size(egui::vec2(1000.0, 680.0));
    harness.run_steps(4);
    let long: String = (0..80)
        .map(|i| format!("log line {i}: request timed out after 30s"))
        .collect::<Vec<_>>()
        .join("\n");
    focus_box(&mut harness);
    harness.event(egui::Event::Paste(long));
    harness.run_steps(4);
    harness.get_by_label("Show").click();
    harness.run_steps(4);

    let chat_rect = harness.state().pane_rect(Pane::Chat).unwrap();
    let thread_msg = harness.get_by_label("Changed: type").rect();
    let message = harness.get_by_label("Message").rect();
    let attach = harness.get_by_label("Attach").rect();
    let send = harness.get_by_label("Send").rect();
    assert!(
        chat_rect.contains_rect(message)
            && chat_rect.contains_rect(attach)
            && chat_rect.contains_rect(send),
        "composer controls must stay inside Pane::Chat {chat_rect:?}: msg={message:?}, attach={attach:?}, send={send:?}"
    );
    assert!(
        thread_msg.bottom() < message.top() && thread_msg.top() >= chat_rect.top(),
        "thread message {thread_msg:?} must stay visible above composer {message:?}"
    );
}

#[test]
fn adding_a_long_text_keeps_the_thread_and_composer_visible() {
    let (prw, _) = Watching::new();
    let mut harness = attach_window("attach-long-add.json", prw, FakeDesk::default());
    harness.set_size(egui::vec2(1000.0, 680.0));
    harness.run_steps(4);
    let long: String = (0..80)
        .map(|i| format!("stack frame {i}: handle_order"))
        .collect::<Vec<_>>()
        .join("\n");
    let chat = harness.state_mut().state.chats.current_mut().unwrap();
    chat.input.adding = Some(prw_window::chatinput::AddText {
        name: "trace.log".into(),
        text: long,
    });
    harness.run_steps(4);

    let chat_rect = harness.state().pane_rect(Pane::Chat).unwrap();
    let thread_msg = harness.get_by_label("Changed: type").rect();
    let message = harness.get_by_label("Message").rect();
    let send = harness.get_by_label("Send").rect();
    let cancel = harness
        .get_all_by_label("Cancel")
        .map(|node| node.rect())
        .max_by(|a, b| a.bottom().total_cmp(&b.bottom()))
        .expect("Cancel link");
    let attaches: Vec<_> = harness
        .get_all_by_label("Attach")
        .map(|node| node.rect())
        .collect();
    assert_eq!(attaches.len(), 2);
    for rect in [message, send, cancel].into_iter().chain(attaches) {
        assert!(
            chat_rect.contains_rect(rect),
            "control {rect:?} must stay inside Pane::Chat {chat_rect:?}"
        );
    }
    assert!(
        thread_msg.bottom() < message.top() && thread_msg.top() >= chat_rect.top(),
        "thread message {thread_msg:?} must stay visible above composer {message:?}"
    );
}
