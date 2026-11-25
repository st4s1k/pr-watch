// The Usage card's and the Week tooltip's names ("This week", "Calendar", "Runs out") never break inside a word: the
// name column is as wide as its widest name, and under a width that cannot hold name and value side by side the name goes
// above its value (the maintainer, 2026-11-07: "please fix this layout"). With BOARD_PICTURES=<folder> each test saves its picture.
mod common;
use common::{board, card, picture, settle, H};
use eframe::egui::{self, accesskit::Role, Rect};
use egui_kittest::kittest::NodeT;
use egui_kittest::kittest::Queryable;
use prw_dev::theme::{regular, BODY};

const NAMES: [&str; 3] = ["This week", "Calendar", "Runs out"];

/// Every drawn name is one line high and as wide as its letters
fn whole(h: &H, what: &str) {
    let line = h.ctx.fonts_mut(|f| f.row_height(&regular(BODY)));
    let letters = |words: &str| {
        h.ctx.fonts_mut(|f| {
            f.layout_no_wrap(words.into(), regular(BODY), egui::Color32::WHITE)
                .size()
                .x
        })
    };
    let mut seen = 0;
    for name in NAMES {
        for n in h.query_all_by_label(name) {
            let r: Rect = n.rect();
            assert!(
                r.height() < line * 1.5,
                "{what}: {name} is {} high, a line is {line}",
                r.height()
            );
            assert!(
                r.width() >= letters(name) - 1.0,
                "{what}: {name} is {} wide, its letters {}",
                r.width(),
                letters(name)
            );
            seen += 1;
        }
    }
    assert!(seen >= 3, "{what}: only {seen} names drawn");
}

fn open_week(h: &mut H) {
    let button = h
        .query_all_by_label_contains("Week")
        .find(|n| n.accesskit_node().role() == Role::Button);
    button.expect("the Week button in the header").click();
    settle(h);
}

#[test]
fn the_card_names_stay_whole_at_a_wide_and_a_narrow_width() {
    for (width, what) in [(1100.0, "wide"), (700.0, "middle"), (420.0, "narrow")] {
        let mut h = board(width);
        whole(&h, what);
        let usage = card(&h, "USAGE").frame;
        picture(&mut h, &format!("usage-labels-card-{what}"), Some(usage));
    }
}

#[test]
fn the_week_tooltip_names_stay_whole_at_a_wide_and_a_narrow_width() {
    for (width, what) in [(1100.0, "wide"), (420.0, "narrow")] {
        let mut h = board(width);
        open_week(&mut h);
        whole(&h, what);
        // the tooltip's names are the ones over the card's own
        let top = card(&h, "USAGE").frame.min.y;
        let tip = NAMES
            .iter()
            .flat_map(|n| {
                h.query_all_by_label(n)
                    .map(|x| x.rect())
                    .filter(|r| r.min.y < top)
            })
            .fold(Rect::NOTHING, |all, r| all.union(r));
        picture(
            &mut h,
            &format!("usage-labels-tip-{what}"),
            Some(tip.expand2(egui::vec2(120.0, 60.0))),
        );
    }
}
