// A chart's coloured area stays whole when the top of the chart is scrolled out of view (the maintainer, 2026-10-30:
// "when it goes out of view, the colored area under it shrinks"): the strip just above 0 % looks the same scrolled or not.
mod common;
use common::saved;
use common::{card, settle, WIDE};

use prw_dev::Board;
use eframe::egui::{self, accesskit::Role, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;

type H = Harness<'static, Board>;

/// The board in a 900 high window at 72 dpi, so a picture of it fits a texture
fn board() -> H {
    let mut h = Harness::builder()
        .with_size(egui::vec2(WIDE, 900.0))
        .with_render_cursor(false)
        .build_ui_state(|ui, b: &mut Board| b.ui(ui), Board::new(saved()));
    settle(&mut h);
    h
}

/// The pixels of a strip along the bottom of `chart`, 20 points high, its lower edge `lift` points over the chart's foot
fn strip(h: &mut H, chart: Rect, lift: f32) -> Vec<u8> {
    let ppp = h.ctx.pixels_per_point();
    let img = h.render().expect("render");
    let r = Rect::from_min_max(
        egui::pos2(chart.min.x + 60.0, chart.max.y - lift - 20.0),
        egui::pos2(chart.max.x - 20.0, chart.max.y - lift),
    );
    let (x, y) = ((r.min.x * ppp) as u32, (r.min.y * ppp) as u32);
    let (w, high) = ((r.width() * ppp) as u32, (r.height() * ppp) as u32);
    image::imageops::crop_imm(&img, x, y, w, high)
        .to_image()
        .into_raw()
}

fn whole_when_scrolled(mut h: H, key: &str, lift: f32) {
    let chart = card(&h, key).frame;
    assert!(chart.max.y < 900.0, "{key} is below the first screen");
    let before = strip(&mut h, chart, lift);
    // scrolled so most of the chart is under the header: the line is out of view, the strip above 0 % is not
    let skip = chart.max.y - 110.0 - lift;
    h.hover_at(egui::pos2(10.0, 500.0)); // beside the cards, not over a chart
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
    // a dash of a line may start elsewhere: a few in a hundred bytes differ, a missing area is far more
    let differ = after.iter().zip(&before).filter(|(a, b)| a != b).count();
    assert!(
        differ < before.len() / 25,
        "the area under {key} shrank: {differ} of {} bytes differ",
        before.len()
    );
}

#[test]
fn the_week_chart_keeps_its_area_when_scrolled_partly_out_of_view() {
    whole_when_scrolled(board(), "WEEK CHART", 10.0);
}

#[test]
fn the_day_chart_keeps_its_bands_when_scrolled_partly_out_of_view() {
    let mut h = board();
    h.get_by_label("chart").click();
    settle(&mut h);
    h.get_all(By::new().label("Day"))
        .find(|n| n.accesskit_node().role() != Role::ComboBox)
        .expect("the option")
        .click();
    settle(&mut h);
    whole_when_scrolled(h, "DAY CHART", 56.0); // over the hours under the bands
}
