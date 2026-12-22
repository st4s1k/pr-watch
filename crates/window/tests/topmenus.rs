use crate::common::painted::{painted, within, Painted};
use crate::topbar::{changed, icon_ink, open, open_in, presses, rect_shapes, WORLD};
use eframe::egui::{self, Color32, Pos2, Rect, Role, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme::{self, TopBarStrip};
use prw_ui::themes::Scheme;
use prw_window::app::App;
use prw_window::panel::PanelPress;

const FRAME: f32 = theme::PAD_MARGIN as f32 + theme::KIT_STROKE;

fn scheme(name: &str) -> &'static Scheme {
    Scheme::ALL.iter().find(|one| one.name == name).unwrap()
}

fn striped() -> &'static Scheme {
    Scheme::ALL
        .iter()
        .find(|one| one.palette.shapes.top_strip == TopBarStrip::Accent)
        .expect("a theme with a strip on the top bar")
}

fn popup_with(harness: &Harness<'static, App>, words: &str) -> Rect {
    let t = theme::tokens(&harness.ctx);
    let texts: Vec<Painted> = painted(harness)
        .into_iter()
        .filter(|text| text.words == words)
        .collect();
    rect_shapes(harness)
        .iter()
        .filter(|one| one.fill == t.panel && one.stroke.color == t.hair)
        .map(|one| one.rect)
        .filter(|rect| texts.iter().any(|text| rect.contains_rect(text.rect)))
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .unwrap_or_else(|| panic!("no popup with {words:?}"))
}

fn press(harness: &mut Harness<'static, App>, at: Pos2) {
    harness.hover_at(at);
    harness.step();
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.run_steps(3);
}

fn open_steps(harness: &mut Harness<'static, App>) {
    harness.get_by_label_contains("2 min ago").click();
    harness.run_steps(4);
}

fn open_every(harness: &mut Harness<'static, App>) {
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .click();
    harness.run_steps(4);
}

fn open_button(harness: &mut Harness<'static, App>, name: &str) {
    harness.get_by_role_and_label(Role::Button, name).click();
    harness.run_steps(4);
}

fn open_load(harness: &mut Harness<'static, App>) {
    harness.get_by_label("Load").click();
    crate::common::settle(harness, |harness| {
        harness.query_by_label("What we run").is_some()
    });
    harness.run_steps(2);
}

fn hours_on() -> String {
    changed(|world| {
        world["afterHours"] = serde_json::Value::Null;
        world["hours"] = serde_json::json!({
            "on": true, "from": "08:00", "to": "19:00", "afterEvery": 3600
        });
    })
}

fn row(harness: &Harness<'static, App>, popup: Rect, name: &str, last: bool) -> Rect {
    let mut all = harness
        .query_all_by_role_and_label(Role::Button, name)
        .map(|node| node.rect())
        .filter(|rect| popup.contains_rect(*rect));
    let found = if last { all.next_back() } else { all.next() };
    found.unwrap_or_else(|| panic!("no row {name:?} in {popup:?}"))
}

#[test]
fn the_check_steps_are_as_wide_as_a_dialog_and_hold_their_seconds() {
    for width in [1100.0, 800.0] {
        let (mut harness, _) = open("menus-steps.json", WORLD);
        harness.set_size(egui::vec2(width, 700.0));
        harness.run_steps(4);
        open_steps(&mut harness);
        let popup = popup_with(&harness, "Check steps");
        let wanted = theme::DIALOG_WIDTH + 2.0 * FRAME;
        assert!((popup.width() - wanted).abs() < 1.0, "{width}: {popup:?}");
        for seconds in ["11\u{a0}s", "12\u{a0}s", "6\u{a0}s"] {
            within(&harness, seconds, popup);
        }
    }
}

#[test]
fn every_menu_of_the_bar_starts_its_words_equally_far_from_its_edge() {
    for name in ["Spring Night", "Ocean Breeze Light"] {
        let world = changed(|_| {});
        for (open, words) in [
            (open_steps as fn(&mut Harness<'static, App>), "Check steps"),
            (open_every, "Working hours"),
            (|harness| open_button(harness, "Theme"), "Mode"),
            (open_load, "Quiet"),
            (
                |harness| open_button(harness, "Status"),
                "Nothing needs a look",
            ),
        ] {
            let mut harness = open_in(scheme(name), &world);
            open(&mut harness);
            let popup = popup_with(&harness, words);
            let first = within(&harness, words, popup);
            let left = first.ink_left - popup.left();
            assert!((left - FRAME).abs() <= 1.0, "{name}: {words}: {left}");
        }
    }
}

#[test]
fn a_row_of_the_interval_and_theme_menus_is_pressed_over_all_its_width() {
    let (mut harness, asked) = open("menus-rows.json", WORLD);
    open_button(&mut harness, "Theme");
    let popup = popup_with(&harness, "Mode");
    for name in ["Light", "Dark"] {
        let row = row(&harness, popup, name, false);
        assert!(
            (row.width() - popup.shrink(FRAME).width()).abs() < 1.0,
            "{name}: {row:?} in {popup:?}"
        );
    }
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);

    open_every(&mut harness);
    let popup = popup_with(&harness, "Working hours");
    let inside = popup.shrink(FRAME);
    for name in ["Manual", "1 min", "5 min", "15 min", "30 min", "1 h"] {
        let row = row(&harness, popup, name, false);
        assert!(
            (row.width() - inside.width()).abs() < 1.0,
            "{name}: {row:?} in {popup:?}"
        );
    }
    let hour = row(&harness, popup, "1 h", false);
    press(
        &mut harness,
        egui::pos2(inside.right() - 2.0, hour.center().y),
    );
    assert_eq!(
        presses(&asked),
        [PanelPress::Interval {
            after: false,
            seconds: 3600,
        }]
    );
}

#[test]
fn with_working_hours_on_each_list_of_intervals_has_half_of_the_menu() {
    let (mut harness, asked) = open("menus-halves.json", &hours_on());
    open_every(&mut harness);
    let popup = popup_with(&harness, "Inside hours");
    let inside = popup.shrink(FRAME);
    let (left, right) = (
        row(&harness, popup, "5 min", false),
        row(&harness, popup, "5 min", true),
    );
    assert!((left.width() - right.width()).abs() < 1.0);
    assert!((left.left() - inside.left()).abs() < 1.0);
    assert!((right.right() - inside.right()).abs() < 1.0);
    assert!(left.right() <= inside.center().x && right.left() >= inside.center().x);
    for head in ["Inside hours", "After hours"] {
        assert!(!within(&harness, head, inside).cut, "{head} is cut");
    }
    let after = within(&harness, "After hours", inside);
    assert!(
        within(&harness, "Inside hours", inside).rect.right() < after.rect.left(),
        "the two heads stand apart"
    );
    press(
        &mut harness,
        egui::pos2(left.right() - 2.0, left.center().y),
    );
    assert_eq!(
        presses(&asked),
        [PanelPress::Interval {
            after: false,
            seconds: 300,
        }]
    );
}

#[test]
fn the_chosen_theme_is_marked_at_its_left_edge_and_not_along_its_top() {
    let mut harness = open_in(striped(), WORLD);
    open_button(&mut harness, "Theme");
    let popup = popup_with(&harness, "Mode");
    let chosen = row(&harness, popup, "Light", false);
    let brand = theme::tokens(&harness.ctx).brand;
    let marks: Vec<Rect> = rect_shapes(&harness)
        .iter()
        .filter(|one| one.fill == brand && popup.contains_rect(one.rect))
        .map(|one| one.rect)
        .collect();
    let bar = Rect::from_min_size(chosen.min, egui::vec2(theme::PICKED_BAR, chosen.height()));
    assert!(marks.contains(&bar), "{marks:?} mark {chosen:?}");
    assert!(
        marks.iter().all(|mark| mark.width() < mark.height()),
        "no line along a row: {marks:?}"
    );
}

#[test]
fn a_pick_of_a_theme_closes_its_menu() {
    let (mut harness, _) = open("menus-theme-pick.json", WORLD);
    open_button(&mut harness, "Theme");
    let popup = popup_with(&harness, "Mode");
    let light = row(&harness, popup, "Light", false);
    press(&mut harness, light.center());
    assert!(harness.query_by_label("Mode").is_none());
}

#[test]
fn check_now_in_the_steps_closes_them() {
    let (mut harness, _) = open("menus-steps-check.json", WORLD);
    open_steps(&mut harness);
    let popup = popup_with(&harness, "Check steps");
    let check = row(&harness, popup, "Check now", false);
    press(&mut harness, check.center());
    assert!(harness.query_by_label("Check steps").is_none());
}

fn neighbours(harness: &Harness<'static, App>) -> [Rect; 4] {
    [
        harness
            .get_by_role_and_label(Role::Button, "Check now")
            .rect(),
        harness.get_by_label("Load").rect(),
        harness.get_by_role_and_label(Role::Button, "Status").rect(),
        harness
            .get_by_role_and_label(Role::ComboBox, "Every")
            .rect(),
    ]
}

#[test]
fn nothing_in_the_bar_moves_when_the_interval_menu_or_the_status_opens() {
    let (mut harness, _) = open("menus-still.json", WORLD);
    let closed = neighbours(&harness);
    open_every(&mut harness);
    assert_eq!(neighbours(&harness), closed, "the interval menu is open");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    open_button(&mut harness, "Status");
    assert_eq!(neighbours(&harness), closed, "the status is open");
}

#[test]
fn the_dot_between_two_facts_of_a_step_has_the_same_gap_on_both_sides() {
    let (mut harness, _) = open("menus-dot.json", WORLD);
    open_steps(&mut harness);
    let popup = popup_with(&harness, "Check steps");
    let name = within(&harness, "Read GitHub", popup);
    let facts = within(&harness, "9 repos, 19 PRs", popup);
    let at_once = within(&harness, "4\u{a0}at\u{a0}once", popup);
    let dots: Vec<Painted> = painted(&harness)
        .into_iter()
        .filter(|text| text.words == "\u{b7}" && popup.contains_rect(text.rect))
        .filter(|text| text.rect.y_range().contains(name.rect.center().y))
        .collect();
    let [first, second] = &dots[..] else {
        panic!("two dots in the step's row, not {dots:?}");
    };
    for (left, dot, right) in [(&name, first, &facts), (&facts, second, &at_once)] {
        let gaps = (
            dot.ink_left - left.rect.right(),
            right.ink_left - dot.rect.right(),
        );
        assert!((gaps.0 - gaps.1).abs() <= 1.0, "{gaps:?}");
        assert!((gaps.0 - theme::ROW_GAP).abs() <= 1.0, "{gaps:?}");
    }
}

#[test]
fn the_bars_strip_and_bottom_line_run_unbroken_over_its_separators() {
    let harness = open_in(striped(), WORLD);
    let t = theme::tokens(&harness.ctx);
    let width = harness.ctx.content_rect().width();
    let shapes = &harness.output().shapes;
    let edge = |colour: Color32| {
        shapes
            .iter()
            .position(|clipped| {
                matches!(&clipped.shape, Shape::Rect(one)
                    if one.fill == colour && (one.rect.width() - width).abs() < 0.1 && one.rect.height() <= theme::TOP_STRIP)
            })
            .expect("an edge of the bar")
    };
    let separators: Vec<usize> = shapes
        .iter()
        .enumerate()
        .filter(|(_, clipped)| {
            matches!(&clipped.shape, Shape::LineSegment { points, .. }
                if (points[0].x - points[1].x).abs() < 0.1
                    && points.iter().all(|point| point.y <= theme::BAR))
        })
        .map(|(at, _)| at)
        .collect();
    assert_eq!(separators.len(), 2, "the bar's two upright lines");
    for at in separators {
        assert!(at < edge(t.top_strip), "the strip is over the separator");
        assert!(at < edge(t.bar_line), "the line is over the separator");
    }
}

#[test]
fn a_fold_button_with_no_room_is_fainter_than_one_that_works() {
    let ink = |width: f32| {
        let (mut harness, _) = open("menus-fold.json", WORLD);
        harness.set_size(egui::vec2(width, 900.0));
        harness.run_steps(4);
        let fold = harness
            .query_all_by_role_and_label(Role::Button, "Show labels")
            .next()
            .or_else(|| {
                harness
                    .query_all_by_role_and_label(Role::Button, "Hide labels")
                    .next()
            })
            .expect("a fold button")
            .rect();
        let t = theme::tokens(&harness.ctx);
        (icon_ink(&harness, fold), t.muted, t.faint)
    };
    let (works, muted, _) = ink(1200.0);
    assert_eq!(works, Some(muted));
    let (no_room, _, faint) = ink(1000.0);
    assert_eq!(no_room, Some(faint));
}
