use egui::{Pos2, Rect, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::collision;
use prw_ui::tabs::{TabGo, TabMark, TabStrip};
use prw_ui::theme::{self, SPRING_NIGHT};

const NAMES: [&str; 7] = [
    "ABC-101", "ABC-202", "shop#12", "ABC-303", "ABC-404", "shop#31", "ABC-505",
];

fn strip(count: usize, width: f32) -> Harness<'static, Vec<TabGo>> {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(width, 400.0))
        .build_ui_state(
            move |ui, heard: &mut Vec<TabGo>| {
                egui_extras::install_image_loaders(ui.ctx());
                let tabs: Vec<_> = NAMES[..count]
                    .iter()
                    .map(|name| (name.to_string(), TabMark::None))
                    .collect();
                heard.extend(
                    TabStrip {
                        tabs: &tabs,
                        picked: 0,
                        dot: None,
                    }
                    .show(ui),
                );
            },
            Vec::new(),
        );
    harness.run();
    harness
}

fn in_row(harness: &Harness<'static, Vec<TabGo>>, count: usize) -> Vec<&'static str> {
    NAMES[..count]
        .iter()
        .copied()
        .filter(|name| harness.query_by_label(&format!("Hide {name}")).is_some())
        .collect()
}

#[test]
fn four_tabs_in_a_narrow_strip_take_one_row() {
    let harness = strip(4, 300.0);
    let rects: Vec<_> = in_row(&harness, 4)
        .iter()
        .map(|name| harness.get_by_label(&format!("Hide {name}")).rect())
        .collect();
    assert!(rects.len() > 1, "{rects:?}");
    for rect in &rects {
        assert!((rect.top() - rects[0].top()).abs() <= 0.5, "{rects:?}");
        assert!(rect.right() <= 300.0, "{rects:?}");
    }
    assert!(harness.get_by_label("New chat").rect().right() <= 300.0);
}

#[test]
fn each_close_mark_sits_beside_its_name() {
    let harness = strip(4, 600.0);
    for name in &NAMES[..4] {
        let words = harness.get_by_label(name).rect();
        let close = harness.get_by_label(&format!("Hide {name}")).rect();
        assert!((words.top() - close.top()).abs() <= 0.5, "{name}");
        let gap = close.left() - words.right();
        assert!((-0.5..theme::ICON_BUTTON.x).contains(&gap), "{name}: {gap}");
    }
}

#[test]
fn more_chats_shows_and_lists_every_chat() {
    let mut harness = strip(7, 300.0);
    harness.get_by_label("More chats").click();
    harness.run();
    for name in NAMES {
        harness.get_by_label(&format!("Open {name}"));
    }
}

#[test]
fn a_pick_in_the_list_sends_pick() {
    let mut harness = strip(7, 300.0);
    assert!(!in_row(&harness, 7).contains(&NAMES[6]));
    harness.get_by_label("More chats").click();
    harness.run();
    harness.get_by_label(&format!("Open {}", NAMES[6])).click();
    harness.run();
    assert_eq!(harness.state().as_slice(), [TabGo::Pick(6)]);
    assert!(harness.query_by_label("Open ABC-101").is_none());
}

#[test]
fn with_room_for_all_there_is_no_list() {
    let harness = strip(2, 600.0);
    assert!(harness.query_by_label("More chats").is_none());
}

fn tabs(marks: &[TabMark]) -> Vec<(String, TabMark)> {
    marks.iter().map(|mark| ("a".to_string(), *mark)).collect()
}

fn picking(tabs: &[(String, TabMark)], picked: usize) -> TabStrip<'_> {
    TabStrip {
        tabs,
        picked,
        dot: None,
    }
}

#[test]
fn shown_keeps_the_picked_tab() {
    let seven = tabs(&[TabMark::None; 7]);
    let widths = [80.0; 7];
    assert_eq!(picking(&seven, 6).shown(&widths, 300.0), [0, 6]);
    assert_eq!(picking(&seven, 0).shown(&widths, 100.0), [0]);
    assert_eq!(picking(&seven, 3).shown(&widths, 100.0), [3]);
    assert_eq!(
        picking(&seven, 3).shown(&widths, 700.0),
        [0, 1, 2, 3, 4, 5, 6]
    );
}

#[test]
fn hidden_news_only_for_hidden_tabs() {
    let some = tabs(&[TabMark::Unread, TabMark::None, TabMark::Waits]);
    let strip = picking(&some, 1);
    assert_eq!(strip.hidden_news(&[1, 2, 0]), None);
    assert_eq!(strip.hidden_news(&[1, 2]), Some(TabMark::Unread));
    assert_eq!(strip.hidden_news(&[1]), Some(TabMark::Waits));
    assert_eq!(strip.hidden_news(&[0, 1]), Some(TabMark::Waits));
}

#[test]
fn the_picked_tab_stays_in_view_when_the_strip_narrows() {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(1000.0, 400.0))
        .build_ui(|ui| {
            egui_extras::install_image_loaders(ui.ctx());
            let seven: Vec<_> = NAMES
                .iter()
                .map(|name| (name.to_string(), TabMark::None))
                .collect();
            picking(&seven, 5).show(ui);
        });
    harness.run();
    assert!(harness.query_by_label("More chats").is_none());
    harness.set_size(Vec2::new(260.0, 400.0));
    harness.run();
    harness.get_by_label("More chats");
    let picked = harness.get_by_label("Hide shop#31").rect();
    assert!(picked.right() <= 260.0, "{picked:?}");
}

#[test]
fn narrow_tab_strip_truncates_single_active_tab_without_collision() {
    let width = 180.0;
    let long_name = "Very long chat tab title that overflows";
    for tabs in [
        vec![(long_name.to_owned(), TabMark::None)],
        vec![
            ("First tab".to_owned(), TabMark::Unread),
            (long_name.to_owned(), TabMark::Waits),
        ],
    ] {
        let picked = tabs.len() - 1;
        let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, |ctx| {
            egui_extras::install_image_loaders(ctx);
            collision::watch(ctx);
        })
        .with_size(Vec2::new(width, 80.0))
        .build_ui(move |ui| {
            let _ = TabStrip {
                tabs: &tabs,
                picked,
                dot: None,
            }
            .show(ui);
        });
        harness.run();
        assert!(harness.get_by_label("New chat").rect().right() <= width);
        if let Some(more) = harness.query_by_label("More chats") {
            assert!(more.rect().right() <= width);
            assert!(more.rect().left() >= 0.0);
        }
        collision::assert_no_collisions(
            &harness.ctx,
            &harness.output().shapes,
            Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 80.0)),
        );
    }
}

#[test]
fn picked_tab_uses_neutral_picked_fill_not_green_selection_in_dark_and_light() {
    use prw_ui::themes::LIGHT;

    fn walk(shape: &egui::Shape, area: Rect, out: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Rect(rect) if rect.rect.intersects(area) && rect.fill.a() > 0 => {
                out.push(rect.fill);
            }
            egui::Shape::Vec(list) => {
                for item in list {
                    walk(item, area, out);
                }
            }
            _ => {}
        }
    }

    for scheme_palette in [&SPRING_NIGHT, &LIGHT] {
        let mut harness = prw_ui::kit_harness::builder(scheme_palette, |ctx| {
            egui_extras::install_image_loaders(ctx);
        })
        .with_size(Vec2::new(400.0, 80.0))
        .build_ui(|ui| {
            let tabs = vec![
                ("First".to_string(), TabMark::None),
                ("Second".to_string(), TabMark::None),
            ];
            let _ = TabStrip {
                tabs: &tabs,
                picked: 0,
                dot: None,
            }
            .show(ui);
        });
        harness.run_steps(2);
        let tab_rect = harness.get_by_label("First").rect();
        let mut fills = Vec::new();
        for clipped in &harness.output().shapes {
            walk(&clipped.shape, tab_rect, &mut fills);
        }
        let expected = if theme::is_dark(scheme_palette) {
            scheme_palette.picked
        } else {
            scheme_palette.panel
        };
        assert!(
            fills.contains(&expected),
            "picked tab must fill with {expected:?}, got {fills:?}",
        );
        assert!(
            !fills.contains(&scheme_palette.green),
            "picked tab must not fill with green wash"
        );
    }
}
