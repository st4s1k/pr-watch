use crate::common;

use common::watching::{window, Seen, Watching, CHAT_WORLD};
use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use num_traits::ToPrimitive;
use prw_ui::theme::{self, Palette, SPRING_NIGHT};
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use prw_window::prw::Told;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn chat_dock(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    harness
}

fn pixel_at(coord: f32) -> u32 {
    coord.floor().max(0.0).to_u32().unwrap_or(0)
}

fn posted(seen: &Arc<Mutex<Seen>>, path: &str) -> Vec<Value> {
    seen.lock()
        .unwrap()
        .tool_posts
        .iter()
        .filter(|(at, _)| at == path)
        .map(|(_, body)| body.clone())
        .collect()
}

fn row_height(harness: &mut Harness<'static, App>) -> f32 {
    harness
        .ctx
        .fonts_mut(|fonts| fonts.row_height(&theme::regular(theme::BODY)))
}

fn has_colour(image: &image::RgbaImage, ppp: f32, rect: egui::Rect, want: egui::Color32) -> bool {
    let want = want.to_array();
    let x0 = pixel_at(rect.left() * ppp);
    let x1 = pixel_at(rect.right() * ppp).min(image.width().saturating_sub(1));
    let y0 = pixel_at(rect.top() * ppp);
    let y1 = pixel_at(rect.bottom() * ppp).min(image.height().saturating_sub(1));
    (y0..=y1).any(|y| (x0..=x1).any(|x| image.get_pixel(x, y).0 == want))
}

fn palette(harness: &Harness<'static, App>) -> &'static Palette {
    theme::tokens(&harness.ctx)
}

fn well_height(harness: &mut Harness<'static, App>, chat_rect: egui::Rect) -> f32 {
    let ppp = harness.ctx.pixels_per_point();
    let image = harness.render().expect("render chat box");
    let t = palette(harness);
    let well = t.well.to_array();
    let x = pixel_at((chat_rect.left() + 2.0) * ppp);
    let y0 = pixel_at(chat_rect.top() * ppp);
    let y1 = pixel_at((chat_rect.bottom() - 2.0) * ppp).min(image.height().saturating_sub(1));
    let count = (y0..=y1)
        .filter(|&y| image.get_pixel(x, y).0 == well)
        .count();
    count.to_f32().unwrap_or(0.0) / ppp
}

#[test]
fn height_starts_at_three_rows_grows_with_lines_and_scrolls_past_ten() {
    let (prw, _) = Watching::new();
    let mut harness = chat_dock("chatbox-height.json", prw);
    let chat_rect = harness.state().pane_rect(Pane::Chat).expect("chat rect");
    let row = row_height(&mut harness);
    let empty_edit = harness.get_by_label("Message").rect();
    let empty_well = well_height(&mut harness, chat_rect);
    assert!(
        empty_edit.height() >= row * 3.0 - 1.0,
        "empty box should be at least 3 rows ({row}), got {}",
        empty_edit.height()
    );

    harness.get_by_label("Message").click();
    harness.run_steps(2);
    harness.event(egui::Event::Paste("a\nb\nc\nd\ne\nf".into()));
    harness.run_steps(4);
    let six_edit = harness.get_by_label("Message").rect();
    let six_well = well_height(&mut harness, chat_rect);
    assert!(
        six_edit.height() >= empty_edit.height() + row * 2.5,
        "6 lines should grow by ~3 rows: empty={}, six={}, row={row}",
        empty_edit.height(),
        six_edit.height()
    );
    assert!(
        six_well - empty_well >= row * 2.5,
        "composer should grow taller with 6 lines: empty={empty_well}, six={six_well}"
    );

    let many = "x\n".repeat(30);
    harness.event(egui::Event::Paste(many));
    harness.run_steps(4);
    let thirty_edit = harness.get_by_label("Message").rect();
    let thirty_well = well_height(&mut harness, chat_rect);
    assert!(
        thirty_well - empty_well <= row * 8.0,
        "30 lines should cap visible box around 10 rows (empty={empty_well}, thirty={thirty_well}, row={row})"
    );
    assert!(
        thirty_edit.height() > thirty_well + row * 5.0,
        "30 lines should scroll inside (edit_h={}, thirty_well={thirty_well})",
        thirty_edit.height()
    );
}

#[test]
fn bottom_section_spans_the_chat_width_with_no_text_border() {
    let (prw, _) = Watching::new();
    let mut harness = chat_dock("chatbox-section.json", prw);
    harness.get_by_label("Message").click();
    harness.run_steps(3);
    let chat_rect = harness.state().pane_rect(Pane::Chat).expect("chat rect");
    let msg_rect = harness.get_by_label("Message").rect();
    let attach_rect = harness.get_by_label("Attach").rect();
    let ppp = harness.ctx.pixels_per_point();
    let image = harness.render().expect("render chat box");
    let t = palette(&harness);

    let left_edge = image
        .get_pixel(
            pixel_at((chat_rect.left() + 2.0) * ppp),
            pixel_at(msg_rect.center().y * ppp),
        )
        .0;
    let right_edge = image
        .get_pixel(
            pixel_at((chat_rect.right() - 2.0) * ppp),
            pixel_at(msg_rect.center().y * ppp),
        )
        .0;
    assert_ne!(
        left_edge,
        t.bg.to_array(),
        "left edge of bottom section is darker than bg"
    );
    assert_eq!(
        left_edge, right_edge,
        "bottom section fill runs edge to edge"
    );

    let inside_top = image
        .get_pixel(
            pixel_at((msg_rect.left() + 2.0) * ppp),
            pixel_at(msg_rect.top() * ppp),
        )
        .0;
    assert_eq!(
        inside_top, left_edge,
        "focused text edit draws no border or focus ring"
    );

    let top_band = egui::Rect::from_min_max(
        egui::pos2(chat_rect.left() + 4.0, msg_rect.top() - 20.0),
        egui::pos2(chat_rect.left() + 24.0, msg_rect.top() - 8.0),
    );
    assert!(
        has_colour(&image, ppp, top_band, SPRING_NIGHT.edge),
        "1 px edge line sits at the top of the bottom section"
    );
    assert!(
        attach_rect.bottom() <= chat_rect.bottom() - 10.0,
        "14 px padding inside the bottom section"
    );
}

#[test]
fn placeholder_reads_message_with_no_session_id_and_reason_when_off() {
    let mut named: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    named["session"] = json!("SHOP-4664-ticket-chat");
    let (prw, _) = Watching::new();
    let prw = prw.tool_read_answers(
        "/api/chat",
        vec![Told {
            ok: true,
            body: named,
        }],
    );
    let harness = chat_dock("chatbox-placeholder.json", prw);
    let node = harness.get_by_label("Message");
    assert_eq!(node.accesskit_node().placeholder(), Some("Message"));

    let mut moving: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    moving["chat"]["hold"] = json!("moving");
    let (prw, _) = Watching::new();
    let prw = prw.tool_read_answers(
        "/api/chat",
        vec![Told {
            ok: true,
            body: moving,
        }],
    );
    let harness = chat_dock("chatbox-placeholder-off.json", prw);
    let node = harness.get_by_label("Message");
    assert_eq!(
        node.accesskit_node().placeholder(),
        Some("Its session starts in the new repo")
    );
}

#[test]
fn send_is_a_32px_icon_button_faint_when_empty_and_attach_sits_at_the_left() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_dock("chatbox-send.json", prw);
    let send = harness.get_by_label("Send");
    let send_rect = send.rect();
    let attach_rect = harness.get_by_label("Attach").rect();
    assert!(
        (send_rect.width() - 32.0).abs() < 0.5 && (send_rect.height() - 32.0).abs() < 0.5,
        "Send is 32 px square, got {send_rect:?}"
    );
    assert!(
        (attach_rect.width() - 32.0).abs() < 0.5 && (attach_rect.height() - 32.0).abs() < 0.5,
        "Attach is 32 px square, got {attach_rect:?}"
    );
    assert!(
        attach_rect.right() < send_rect.left()
            && (attach_rect.center().y - send_rect.center().y).abs() < 1.0,
        "Attach at left and Send at right on the same row"
    );
    assert!(send.accesskit_node().is_disabled());
    assert_eq!(harness.query_all_by_label("Send").count(), 1);

    let ppp = harness.ctx.pixels_per_point();
    let empty_image = harness.render().expect("render empty send");
    assert!(
        has_colour(&empty_image, ppp, send_rect, SPRING_NIGHT.faint),
        "empty Send icon uses faint colour"
    );
    assert!(
        !has_colour(&empty_image, ppp, send_rect, SPRING_NIGHT.green),
        "Send is not a green button"
    );

    harness.get_by_label("Send").hover();
    harness.run_steps(4);
    assert!(
        harness.query_by_label("Send (Return)").is_some(),
        "Send tooltip shows Send (Return)"
    );

    harness.get_by_label("Message").click();
    harness.run_steps(2);
    harness.get_by_label("Message").type_text("Ship it");
    harness.run_steps(3);
    let send = harness.get_by_label("Send");
    assert!(!send.accesskit_node().is_disabled());
    let ready_image = harness.render().expect("render ready send");
    assert!(
        has_colour(&ready_image, ppp, send_rect, SPRING_NIGHT.text),
        "ready Send icon uses primary ink"
    );

    harness.get_by_label("Send").click();
    harness.run_steps(8);
    assert_eq!(
        posted(&seen, "/api/chat/send"),
        vec![json!({"id": "ab12cd34", "text": "Ship it", "texts": [], "files": []})]
    );
}

#[test]
fn the_picker_sits_between_attach_and_send_and_sends_a_pick() {
    let (prw, seen) = Watching::new();
    let mut harness = chat_dock("chatbox-model.json", prw);
    let picker = harness.get_by_label("Opus \u{b7} medium").rect();
    let attach = harness.get_by_label("Attach").rect();
    let send = harness.get_by_label("Send").rect();
    assert!(
        attach.right() < picker.left() && picker.right() < send.left(),
        "the picker is between Attach {attach:?} and Send {send:?}, got {picker:?}"
    );
    assert!((picker.height() - 32.0).abs() < 0.5, "{picker:?}");

    harness.get_by_label("Opus \u{b7} medium").click();
    harness.run_steps(3);
    harness.get_by_label("Sonnet").click();
    harness.run_steps(3);

    assert_eq!(
        posted(&seen, "/api/chat/model"),
        [json!({"id": "ab12cd34", "model": "sonnet", "effort": "medium"})]
    );
}

#[test]
fn a_pick_shows_on_the_picker_before_the_request_answers() {
    let (prw, _) = Watching::new();
    let mut harness = chat_dock(
        "chatbox-model-held.json",
        prw.holding_tool_posts("/api/chat/model"),
    );

    harness.get_by_label("Opus \u{b7} medium").click();
    harness.run_steps(3);
    harness.get_by_label("Sonnet").click();
    harness.run_steps(3);

    assert_eq!(
        harness.query_all_by_label("Sonnet \u{b7} medium").count(),
        1
    );
}
