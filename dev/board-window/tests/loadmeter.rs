// The header's Mac load: the cells and colours for a load, the hover line, the limit from the setting, and that drawing
// it asks for no frame of its own. The load and cores are fed in, so no real Mac load is needed.
use eframe::egui::vec2;
use egui_kittest::Harness;
use prw_dev::loadmeter::{draw, limit_from, top, Meter};
use prw_dev::theme::{AMBER, RED, TEXT3};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn on_ten(load: f32) -> Meter {
    Meter {
        load,
        cores: 10,
        limit: limit_from(&json!({}), 10),
    }
}

#[test]
fn the_cells_and_the_colour_follow_the_load() {
    for (load, cells, colour) in [(3.0, 2, TEXT3), (12.0, 6, AMBER), (58.0, 10, RED)] {
        let m = on_ten(load);
        assert_eq!((m.cells(), m.colour()), (cells, colour), "load {load}");
    }
}

#[test]
fn the_hover_line_has_the_numbers_filled_in() {
    assert_eq!(
        on_ten(58.0).tip(None),
        "Mac load: the 1-minute load average, now 58.0.\nThis Mac has 10 cores; one per core is full.\nAbove 20 (twice the cores) a ticket session waits and the runners yield."
    );
}

#[test]
fn the_hover_says_the_ticket_session_rule_not_a_hold() {
    let tip = on_ten(12.0).tip(None);
    assert!(!tip.contains("hold new work"));
    assert!(tip.contains("Above 20 (twice the cores) a ticket session waits"));
}

#[test]
fn top_now_shows_only_above_the_cores() {
    let ps = "100.0 /bin/rustc\n68.4 /usr/bin/idle\n18 idea";
    let line = top(ps);
    assert!(on_ten(12.0)
        .tip(Some(&line))
        .starts_with("Top now:\nrustc 100 %\nidle 68 %\nidea 18 %\n"));
    assert!(!on_ten(8.0).tip(Some(&line)).contains("Top now"));
}

#[test]
fn top_takes_three_by_basename() {
    let ps = "  99.6 /Applications/Foo.app/Contents/foo\n 50.0 /usr/sbin/bar\n 2.0 /x/baz\n 1.0 /x/four\n";
    assert_eq!(top(ps), "foo 100 %\nbar 50 %\nbaz 2 %");
}

#[test]
fn the_limit_follows_the_setting() {
    let m = Meter {
        load: 12.0,
        cores: 10,
        limit: limit_from(&json!({"testfix": {"load": 30}}), 10),
    };
    assert_eq!(m.cells(), 4);
    assert!(m.tip(None).contains("Above 30 a ticket session waits"));
}

#[test]
fn drawing_it_asks_for_no_frame() {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let mut h = Harness::builder()
        .allow_missing_glyphs()
        .with_size(vec2(600.0, 40.0))
        .build_ui(|ui| {
            draw(ui, Some(on_ten(12.0)), true);
        });
    h.ctx.set_request_repaint_callback(move |_| {
        count.fetch_add(1, Ordering::Relaxed);
    });
    h.run_steps(3);
    assert_eq!(asked.load(Ordering::Relaxed), 0);
}
