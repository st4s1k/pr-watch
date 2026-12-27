use crate::common;

use common::watching::{window_sized, Watching};
#[cfg(feature = "plus")]
use common::{stages_world, window_answering};
use eframe::egui::epaint::{ClippedShape, RectShape};
use eframe::egui::{self, vec2, Rect, Role, Shape, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_window::addrepo::AddRepo;
use prw_window::ask::Ask;
use prw_window::minepress::MinePress;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::search::{Scope, Search};
use prw_window::startask::StartAsk;

const EDGE: f32 = 18.0;

fn flat<'a>(shape: &'a Shape, found: &mut Vec<&'a Shape>) {
    match shape {
        Shape::Vec(items) => items.iter().for_each(|item| flat(item, found)),
        one => found.push(one),
    }
}

struct Dialog {
    outer: Rect,
    text_left: f32,
    shadows: Vec<RectShape>,
}

impl Dialog {
    fn around(ctx: &egui::Context, shapes: &[ClippedShape], inside: Rect) -> Self {
        let mut painted = Vec::new();
        for clipped in shapes {
            flat(&clipped.shape, &mut painted);
        }
        let style = ctx.global_style();
        let frames = |shape: &&Shape| {
            matches!(shape, Shape::Rect(rect)
                if rect.fill == style.visuals.window_fill
                    && rect.stroke == style.visuals.window_stroke
                    && rect.rect.contains_rect(inside.expand(4.0)))
        };
        let at = painted.iter().rposition(frames).expect("a painted dialog");
        let text_left = painted[at..]
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(text) => Some(text.pos.x),
                _ => None,
            })
            .fold(f32::INFINITY, f32::min);
        let shadows = painted
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect) if rect.blur_width > 0.0 => Some(rect.clone()),
                _ => None,
            })
            .collect();
        Dialog {
            outer: painted[at].visual_bounding_rect(),
            text_left,
            shadows,
        }
    }

    fn of<S>(harness: &Harness<'static, S>, inside: Rect) -> Self {
        Self::around(&harness.ctx, &harness.output().shapes, inside)
    }
}

fn near(found: f32, want: f32, what: &str) {
    assert!((found - want).abs() <= 1.0, "{what} is {found}, not {want}");
}

fn asked<S: 'static>(state: S, show: fn(&egui::Context, &mut S)) -> Harness<'static, S> {
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(vec2(900.0, 600.0))
            .build_ui_state(move |ui, state: &mut S| show(ui.ctx(), state), state);
    harness.run_steps(4);
    harness
}

fn flat_with_its_edge<S>(harness: &Harness<'static, S>, title: &str) {
    let title = harness.get_by_label(title).rect();
    let dialog = Dialog::of(harness, title);
    near(title.left() - dialog.outer.left(), EDGE, "the inner edge");
    assert!(dialog.shadows.is_empty(), "shadows: {:?}", dialog.shadows);
}

fn pictures_in<S>(harness: &Harness<'static, S>, button: Rect) -> usize {
    let mut painted = Vec::new();
    for clipped in &harness.output().shapes {
        flat(&clipped.shape, &mut painted);
    }
    painted
        .iter()
        .filter(|shape| match shape {
            Shape::Rect(rect) => rect.brush.is_some() && button.contains_rect(rect.rect),
            Shape::Mesh(mesh) => button.contains_rect(mesh.calc_bounds()),
            _ => false,
        })
        .count()
}

#[test]
fn the_start_question_has_an_18_px_edge_and_no_shadow() {
    let start = StartAsk::new("API-201", "Audit log for price changes", None, false);
    let harness = asked(Some(start), |ctx, asking| {
        let _ = StartAsk::show(ctx, asking);
    });
    flat_with_its_edge(&harness, "Start API-201");
}

#[test]
fn a_red_question_has_an_18_px_edge_no_shadow_and_no_icon() {
    let action = CardAction::Mine {
        key: "api#1".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(1),
        press: MinePress::Rebase {
            keys: vec!["api#1".into()],
        },
    };
    let ask = Ask::new("Stop api #1?", "Its session closes.", "Stop", action);
    let harness = asked(Some(ask), |ctx, asking| {
        let _ = Ask::show(ctx, asking);
    });
    flat_with_its_edge(&harness, "Stop api #1?");
    let yes = harness.get_by_role_and_label(Role::Button, "Stop").rect();
    assert_eq!(pictures_in(&harness, yes), 0, "the red yes wears no icon");
}

#[cfg(feature = "plus")]
#[test]
fn a_big_dialog_is_its_share_of_the_window_and_its_content_starts_18_px_in() {
    let window = vec2(1280.0, 800.0);
    for (press, close, share) in [
        ("Expand ticket", "Close the ticket", theme::SCREEN_SHARE),
        ("Stages", "Close Stages", theme::STAGES_SHARE),
    ] {
        let (mut harness, _, _) =
            window_answering(&format!("big-{share}.json"), vec![Ok(stages_world())]);
        harness.state_mut().focus_pane(Pane::Detail);
        harness.run_steps(4);
        for words in ["Refunds for lost parcels", press] {
            harness.get_by_role_and_label(Role::Button, words).click();
            harness.run_steps(4);
        }
        harness.set_size(window);
        harness.run_steps(6);
        let close = harness.get_by_label(close).rect();
        let dialog = Dialog::of(&harness, close);
        near(dialog.outer.width(), window.x * share, press);
        near(dialog.outer.height(), window.y * share, press);
        near(
            dialog.text_left - dialog.outer.left(),
            EDGE,
            "the content's left edge",
        );
        near(
            dialog.outer.right() - close.right(),
            EDGE,
            "the close mark's right edge",
        );
    }
}

fn keeps_off_the_edges(outer: Rect, window: Vec2) {
    let edge = theme::MODAL_EDGE - 1.0;
    assert!(
        outer.left() >= edge && outer.right() <= window.x - edge,
        "{outer:?} is nearer than {} to the edge of {window:?}",
        theme::MODAL_EDGE
    );
}

#[test]
fn search_and_add_repo_keep_the_window_edge_at_480_with_their_frame() {
    let window = vec2(480.0, 900.0);
    let mut harness = window_sized("dialogframe-search.json", Watching::new().0, window);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.search = Some(Search::new(Scope::All));
    harness.run_steps(6);
    let input = harness.get_by_role(Role::TextInput).rect();
    keeps_off_the_edges(Dialog::of(&harness, input).outer, window);

    let mut harness = window_sized("dialogframe-addrepo.json", Watching::new().0, window);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.add_repo = Some(AddRepo::new());
    harness.run_steps(6);
    let title = harness.get_by_label("Add repo").rect();
    keeps_off_the_edges(Dialog::of(&harness, title).outer, window);
}

#[test]
fn a_pane_in_a_dialog_has_one_ground_to_the_edge_and_its_close_mark_a_ground() {
    let window = vec2(1280.0, 800.0);
    for (name, pane) in [("settings", Pane::Settings), ("welcome", Pane::Welcome)] {
        let file = format!("dialogframe-pane-{name}.json");
        let mut harness = window_sized(&file, Watching::new().0, window);
        harness.state_mut().focus_pane(pane);
        harness.run_steps(6);
        let close = harness
            .get_all_by_label("Close")
            .map(|node| node.rect())
            .max_by(|a, b| a.right().total_cmp(&b.right()))
            .expect("the close mark");
        let mut painted = Vec::new();
        for clipped in &harness.output().shapes {
            flat(&clipped.shape, &mut painted);
        }
        let edge = harness.ctx.global_style().visuals.window_stroke;
        let (outer, ground) = painted
            .iter()
            .rev()
            .find_map(|shape| match shape {
                Shape::Rect(rect)
                    if rect.stroke == edge && rect.rect.contains_rect(close.shrink(4.0)) =>
                {
                    Some((rect.rect, rect.fill))
                }
                _ => None,
            })
            .expect("the dialog's frame");
        assert_eq!(ground, theme::SPRING_NIGHT.bg, "{name}: the edge");
        let under_the_mark = painted.iter().any(|shape| {
            matches!(shape, Shape::Rect(rect)
                if rect.fill == ground && rect.rect.contains_rect(close.shrink(0.5))
                    && rect.rect.width() < outer.width() / 2.0)
        });
        assert!(under_the_mark, "{name}: the mark has no ground of its own");
    }
}

#[test]
fn wait_form_and_start_ask_keep_off_the_edges_at_narrow_widths() {
    use prw_window::myprs::Card;
    use prw_window::waitform::WaitForm;

    for width in [480.0, 360.0] {
        let window = vec2(width, 600.0);
        let form = WaitForm::new(&Card {
            key: "api#221".into(),
            repo: "api".into(),
            number: prw_types::PrNumber::new(221),
            wait_ticket: "API-12".into(),
            ..Card::default()
        });
        let mut wait_harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(window)
                .build_ui_state(
                    |ui, slot: &mut Option<WaitForm>| {
                        let _ = WaitForm::show(ui.ctx(), slot);
                    },
                    Some(form),
                );
        wait_harness.run_steps(4);
        let title = wait_harness.get_by_label("Waits for someone").rect();
        keeps_off_the_edges(Dialog::of(&wait_harness, title).outer, window);

        let start = StartAsk::new("API-201", "Audit log for price changes", None, false);
        let mut start_harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(window)
                .build_ui_state(
                    |ui, asking: &mut Option<StartAsk>| {
                        let _ = StartAsk::show(ui.ctx(), asking);
                    },
                    Some(start),
                );
        start_harness.run_steps(4);
        let title = start_harness.get_by_label("Start API-201").rect();
        keeps_off_the_edges(Dialog::of(&start_harness, title).outer, window);
    }
}
