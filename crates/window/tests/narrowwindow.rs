use crate::common;

use common::fixed::WORLD;
use common::watching::{fields_world, usage_world, window_sized, Watching};
use eframe::egui::{self, vec2, Pos2, Rect, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_ui::collision;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::keys::Act;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::search::{Scope, Search};
use prw_window::settings::Section;

const NARROW_WIDTHS: [f32; 2] = [480.0, 520.0];
const HEIGHT: f32 = 900.0;

fn frame_rect(width: f32) -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(width, HEIGHT))
}

fn assert_clean(harness: &Harness<'static, App>, width: f32) {
    collision::assert_no_collisions(&harness.ctx, &harness.output().shapes, frame_rect(width));
}

#[test]
fn detail_steps_have_no_overlap_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = window_sized(
            &format!("narrow-detail-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        let data = MyPrs::parse(WORLD).expect("valid my-prs world fixture");
        let step_names: Vec<String> = data.band.cards[0]
            .steps
            .iter()
            .map(|s| s.name.clone())
            .collect();
        assert_eq!(step_names.len(), 4);
        harness.state_mut().state.selected = data.band.cards.first().map(|c| c.key.clone());
        harness.state_mut().state.my_prs = Some(data);
        harness.state_mut().focus_pane(Pane::Detail);
        harness.run_steps(6);

        assert_clean(&harness, width);

        let rects: Vec<Rect> = step_names
            .iter()
            .map(|name| harness.get_by_label(name).rect())
            .collect();
        if harness
            .state()
            .pane_rect(Pane::Detail)
            .is_some_and(|r| r.width() < theme::COMPACT)
        {
            for pair in rects.windows(2) {
                assert!(
                    pair[1].top() >= pair[0].bottom() - 0.5,
                    "step {:?} did not stack below {:?} at {width}",
                    pair[1],
                    pair[0]
                );
            }
        }
    }
}

#[test]
fn settings_general_and_reviews_have_no_overlap_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        for section in [Section::General, Section::Reviews] {
            let (prw, _) = Watching::new();
            let prw = prw.field_answers(vec![Ok(fields_world())]);
            let mut harness = window_sized(
                &format!("narrow-settings-{section:?}-{width}.json"),
                prw,
                vec2(width, HEIGHT),
            );
            harness.state_mut().close_pane(Pane::Detail);
            harness.state_mut().state.settings.section = section;
            harness.state_mut().focus_pane(Pane::Settings);
            harness.run_steps(6);

            assert_clean(&harness, width);

            if width == 520.0 && section == Section::General {
                let label = harness.get_by_label("Dark theme").rect();
                let control = harness
                    .get_by_role_and_label(Role::ComboBox, "Dark theme")
                    .rect();
                assert!(
                    control.top() >= label.bottom() - 0.5,
                    "Dark theme control {control:?} did not stack under label {label:?}"
                );
            }
        }
    }
}

#[test]
fn settings_shortcuts_have_no_overlap_and_reset_fits_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let act = Act::CheckNow;
        let mut map = std::collections::BTreeMap::new();
        map.insert(act.id(), "Cmd+Shift+K".to_string());
        let (prw, _) = Watching::new();
        let prw = prw.with_keys(map);
        let mut harness = window_sized(
            &format!("narrow-shortcuts-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().state.settings.section = Section::Shortcuts;
        harness.state_mut().focus_pane(Pane::Settings);
        harness.run_steps(6);

        assert_clean(&harness, width);

        let pane = harness
            .state()
            .pane_rect(Pane::Settings)
            .expect("Settings pane rect");
        let reset = harness
            .get_by_role_and_label(Role::Link, &format!("Reset {}", act.label()))
            .rect();
        assert!(
            reset.right() <= pane.right() + 0.5,
            "Reset link {reset:?} overflows Settings pane {pane:?} at {width}"
        );
        let full_w = harness.ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                "Reset".to_string(),
                theme::regular(theme::BODY),
                egui::Color32::WHITE,
            )
            .size()
            .x
        });
        assert!(
            reset.width() + 0.5 >= full_w,
            "Reset link {reset:?} narrower than text width {full_w}"
        );
    }
}

#[test]
fn search_palette_fits_within_margins_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let mut harness = window_sized(
            &format!("narrow-search-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().state.search = Some(Search::new(Scope::All));
        harness.run_steps(6);

        assert_clean(&harness, width);

        let input = harness.get_by_role(Role::TextInput).rect();
        assert!(
            input.left() >= theme::MODAL_EDGE - 1.0
                && input.right() <= width - theme::MODAL_EDGE + 1.0,
            "Search input {input:?} outside margins [{}, {}] at {width}",
            theme::MODAL_EDGE,
            width - theme::MODAL_EDGE
        );
    }
}

#[test]
fn usage_pane_has_no_overlap_at_480_and_520_window() {
    for width in NARROW_WIDTHS {
        let (prw, _) = Watching::new();
        let prw = prw.usage_answers(vec![Ok(usage_world())]);
        let mut harness = window_sized(
            &format!("narrow-usage-{width}.json"),
            prw,
            vec2(width, HEIGHT),
        );
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Usage);
        harness.run_steps(6);

        assert_clean(&harness, width);

        let refresh = harness.get_by_label("Refresh Usage").rect();
        for node in harness.query_all_by_role(Role::Label) {
            let label = node.accesskit_node().label().unwrap_or_default();
            if !label.is_empty() {
                assert!(
                    !refresh.intersects(node.rect()),
                    "Refresh Usage {refresh:?} intersects label '{label}' {:?} at {width}",
                    node.rect()
                );
            }
        }
    }
}
