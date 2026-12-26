use crate::common;

use crate::common::painted::{filled, find, frame_around, painted};
use crate::common::Told;
use common::watching::{posted, window, window_sized, Watching, CHAT_WORLD};
use eframe::egui::{self, accesskit::Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use num_traits::ToPrimitive;
use prw_ui::theme::{self, Palette, SPRING_NIGHT};
use prw_window::app::App;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use serde_json::{json, Value};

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
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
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
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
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
    named["session"] = json!("SHOP-8600-ticket-chat");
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
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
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
        has_colour(&empty_image, ppp, send_rect, SPRING_NIGHT.dim),
        "empty Send icon uses dim disabled colour"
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

fn checked_rows(harness: &Harness<'static, App>) -> Vec<String> {
    ["Opus", "Sonnet", "low", "medium", "high"]
        .into_iter()
        .filter(|row| harness.get_by_label(row).accesskit_node().toggled() == Some(Toggled::True))
        .map(str::to_string)
        .collect()
}

fn open_picker(harness: &mut Harness<'static, App>, face: &str) {
    harness.get_by_label(face).click();
    harness.run_steps(3);
}

#[test]
fn the_menu_checks_the_model_and_effort_in_use() {
    let (prw, _) = Watching::new();
    let mut harness = chat_dock("chatbox-checked.json", prw);
    open_picker(&mut harness, "Opus \u{b7} medium");
    assert_eq!(checked_rows(&harness), ["Opus", "medium"]);
}

#[test]
fn a_pick_moves_the_check() {
    for (name, row, face, checked) in [
        (
            "chatbox-checked-model.json",
            "Sonnet",
            "Sonnet \u{b7} medium",
            ["Sonnet", "medium"],
        ),
        (
            "chatbox-checked-effort.json",
            "high",
            "Opus \u{b7} high",
            ["Opus", "high"],
        ),
    ] {
        let (prw, _) = Watching::new();
        let mut harness = chat_dock(name, prw.holding_tool_posts("/api/chat/model"));
        open_picker(&mut harness, "Opus \u{b7} medium");
        harness.get_by_label(row).click();
        harness.run_steps(3);
        open_picker(&mut harness, face);
        assert_eq!(checked_rows(&harness), checked);
    }
}

fn galley_of(harness: &Harness<'static, App>, words: &str) -> Option<(bool, egui::Rect)> {
    fn walk(shape: &egui::Shape, words: &str) -> Option<(bool, egui::Rect)> {
        match shape {
            egui::Shape::Vec(items) => items.iter().find_map(|item| walk(item, words)),
            egui::Shape::Text(text) if text.galley.text() == words => {
                Some((text.galley.elided, text.visual_bounding_rect()))
            }
            _ => None,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| walk(&clipped.shape, words))
}

#[test]
fn the_face_keeps_the_effort_whole_at_chat_width() {
    let name = "Opus with a model name far too long for the width of any chat pane at all, \
                and then some more words to be sure of it";
    let face = format!("{name} \u{b7} medium");
    let mut world = Watching::tool_world("/api/chat");
    world.body["model"]["face"] = json!(face);
    world.body["model"]["models"][0]["name"] = json!(name);
    let answers = std::iter::repeat_with(|| Told {
        ok: world.ok,
        body: world.body.clone(),
    })
    .take(40)
    .collect();
    let (prw, _) = Watching::new();
    let harness = chat_dock(
        "chatbox-long-face.json",
        prw.tool_read_answers("/api/chat", answers),
    );
    let picker = harness.get_by_label(&face).rect();
    let (cut, effort) = galley_of(&harness, "\u{b7} medium").expect("the effort on its own");
    assert!(!cut, "the effort is whole");
    assert!(picker.contains_rect(effort), "{effort:?} inside {picker:?}");
    let (cut, _) = galley_of(&harness, name).expect("the model name on its own");
    assert!(cut, "the model name gives way");
}

fn chat_at(name: &str, width: f32, prw: Watching) -> Harness<'static, App> {
    let mut harness = window_sized(name, prw, egui::vec2(width, 900.0));
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    harness
}

fn box_top(harness: &Harness<'static, App>) -> f32 {
    let field = harness.get_by_label("Message").rect();
    let well = palette(harness).well;
    filled(harness)
        .into_iter()
        .find(|one| one.fill == well && one.rect.contains(field.center()))
        .expect("the message box")
        .rect
        .top()
}

fn chip_rows(harness: &Harness<'static, App>) -> Vec<egui::Rect> {
    let mut rows: Vec<egui::Rect> = Vec::new();
    for label in [
        "Stand-up",
        "What waits on whom",
        "Overnight",
        "Sprint end",
        "Jira vs reality",
    ] {
        let chip = harness.get_by_label(label).rect();
        match rows.last_mut() {
            Some(row) if (row.top() - chip.top()).abs() < 1.0 => *row = row.union(chip),
            _ => rows.push(chip),
        }
    }
    rows
}

#[test]
fn everything_over_the_message_box_stands_six_px_apart() {
    for (width, rows) in [(800.0, 2..=3), (1100.0, 1..=3)] {
        let (prw, _) = Watching::new();
        let harness = chat_at(&format!("chatbox-foot-{width}.json"), width, prw);
        let draft = frame_around(&harness, &find(&harness, "Create in Jira")).rect;
        let chips = chip_rows(&harness);
        assert!(rows.contains(&chips.len()), "{width}: {chips:?}");

        let mut stack = vec![draft];
        stack.extend(&chips);
        let mut gaps: Vec<f32> = stack
            .windows(2)
            .map(|pair| pair[1].top() - pair[0].bottom())
            .collect();
        gaps.push(box_top(&harness) - stack[stack.len() - 1].bottom());

        assert!(
            gaps.iter().all(|gap| (gap - 6.0).abs() < 0.5),
            "{width}: {gaps:?}"
        );
    }
}

#[test]
fn a_foot_with_no_draft_and_no_chips_is_the_message_box_alone() {
    let mut moving: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    moving["chat"]["hold"] = json!("moving");
    let (prw, _) = Watching::new();
    let prw = prw
        .tool_read_answers(
            "/api/chat",
            vec![Told {
                ok: true,
                body: moving,
            }],
        )
        .tool_read_answers(
            "/api/newticket/draft",
            vec![Told::failed("That draft is not there.")],
        );
    let harness = chat_at("chatbox-foot-bare.json", 1100.0, prw);
    assert!(painted(&harness)
        .iter()
        .all(|text| text.words != "Create in Jira" && text.words != "Stand-up"));
    let thread = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text().starts_with("We agreed the void") => {
                Some(clipped.clip_rect)
            }
            _ => None,
        })
        .expect("the thread");
    assert!(
        (box_top(&harness) - thread.bottom()).abs() < 0.5,
        "{thread:?}"
    );
}
