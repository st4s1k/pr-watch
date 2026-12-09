use crate::common;
use common::{card, settle, WIDE};
use common::{pixels, saved};

use eframe::egui::{self, accesskit::Role, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::Board;

type H = Harness<'static, Board>;

fn board() -> H {
    let mut h = Harness::builder()
        .with_size(egui::vec2(WIDE, 900.0))
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), Board::new(saved()));
    settle(&mut h);
    h
}

fn strip(harness: &mut H, chart: Rect, lift: f32) -> Vec<u8> {
    let ppp = harness.ctx.pixels_per_point();
    let img = harness.render().expect("render");
    let rect = Rect::from_min_max(
        egui::pos2(chart.min.x + 60.0, chart.max.y - lift - 20.0),
        egui::pos2(chart.max.x - 20.0, chart.max.y - lift),
    );
    let (x, y) = (pixels(rect.min.x * ppp), pixels(rect.min.y * ppp));
    let (wide, high) = (pixels(rect.width() * ppp), pixels(rect.height() * ppp));
    image::imageops::crop_imm(&img, x, y, wide, high)
        .to_image()
        .into_raw()
}

fn whole_when_scrolled(mut h: H, key: &str, lift: f32) {
    let chart = card(&h, key).frame;
    assert!(chart.max.y < 900.0, "{key} is below the first screen");
    let before = strip(&mut h, chart, lift);
    let skip = chart.max.y - 110.0 - lift;
    h.hover_at(egui::pos2(10.0, 500.0));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -skip),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    settle(&mut h);
    let now = card(&h, key).frame;
    assert!(now.max.y < 115.0 + lift, "the board did not scroll");
    let after = strip(&mut h, now, lift);
    let differ = after.iter().zip(&before).filter(|(a, b)| a != b).count();
    assert!(
        differ < before.len() / 25,
        "the area under {key} shrank: {differ} of {} bytes differ",
        before.len()
    );
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn the_week_chart_keeps_its_area_when_scrolled_partly_out_of_view() {
    whole_when_scrolled(board(), "WEEK CHART", 10.0);
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn the_day_chart_keeps_its_bands_when_scrolled_partly_out_of_view() {
    let mut h = board();
    h.get_by_label("chart").click();
    settle(&mut h);
    h.get_all(By::new().label("Day"))
        .find(|n| n.accesskit_node().role() != Role::ComboBox)
        .expect("the option")
        .click();
    settle(&mut h);
    whole_when_scrolled(h, "DAY CHART", 56.0);
}
