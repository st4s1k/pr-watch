use crate::common;
use common::watching::{usage_world, Watching};
use eframe::egui::Role;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::pane::Pane;

fn usage_at(
    name: &str,
    width: f32,
    answer: prw_window::usage::UsageAnswer,
) -> Harness<'static, App> {
    let (prw, _) = Watching::new();
    let mut harness = common::watching::window_sized(
        name,
        prw.usage_answers(vec![Ok(answer)]),
        eframe::egui::vec2(width, 1100.0),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);
    harness
}

#[test]
fn the_week_legend_has_its_own_row_and_the_follow_switch_keeps_its_name_beside_it() {
    for width in [480.0, 1280.0] {
        let harness = usage_at("usage-week-rows.json", width, usage_world());
        let name = harness
            .get_by_role_and_label(Role::Label, "Follow the week's line")
            .rect();
        let switch = harness
            .get_by_role_and_label(Role::Switch, "Follow the week's line")
            .rect();
        assert!(
            (name.center().y - switch.center().y).abs() < 2.0 && name.right() <= switch.left(),
            "{width}: {name:?} beside {switch:?}"
        );
        let pick = harness.get_by_role_and_label(Role::Button, "Week").rect();
        let legend = harness.get_by_label("Week used").rect();
        assert!(
            legend.top() >= switch.bottom(),
            "{width}: {legend:?} under {switch:?}"
        );
        assert!(name.left() >= pick.left() - 4.0);
        assert!(
            legend.left() < pick.right(),
            "{width}: {legend:?} starts the row"
        );
        if name.top() > pick.bottom() {
            assert!(
                name.left() < pick.right(),
                "{width}: {name:?} starts the row"
            );
        }
    }
}

#[test]
fn until_goes_to_the_next_row_with_its_list() {
    for width in [380.0, 420.0, 480.0, 700.0] {
        let harness = usage_at("usage-until.json", width, usage_world());
        let name = harness.get_by_role_and_label(Role::Label, "until").rect();
        let list = harness
            .get_by_role_and_label(Role::ComboBox, "Spend until")
            .rect();
        assert!(
            (name.center().y - list.center().y).abs() < 2.0,
            "{width}: {name:?} beside {list:?}"
        );
    }
}

#[test]
fn the_fields_of_the_pace_stand_in_one_column() {
    let harness = usage_at("usage-pace-column.json", 1280.0, usage_world());
    let left = |name: &str| {
        harness
            .get_by_role_and_label(Role::SpinButton, name)
            .rect()
            .left()
    };
    assert_eq!(left("Ahead at most"), left("Spend now"));
}

#[test]
fn the_share_kept_for_a_workday_has_one_percent_sign() {
    let mut answer = usage_world();
    answer.limits.mode = "workdays".into();
    let harness = usage_at("usage-workday-words.json", 1280.0, answer);
    harness.get_by_label("left per remaining workday");
}

#[test]
fn the_source_in_use_is_named_once_and_the_others_stay_inside_the_pane() {
    let mut answer = usage_world();
    answer.providers.agy = true;
    let mut other = answer.sources[0].clone();
    other.id = "agy-gemini".into();
    other.name = "Antigravity Gemini".into();
    other.summary = "18.0 % week used · 52 % 5h used · waits for the week line, goes on about \
                     Thu 09:10 · resets Sun 00:00"
        .into();
    let summary = other.summary.clone();
    answer.sources.push(other);
    let harness = usage_at("usage-sources-narrow.json", 480.0, answer);
    assert!(harness.query_by_label("Claude subscription").is_none());
    let picked = harness.get_by_role_and_label(Role::ComboBox, "Active source");
    assert_eq!(
        picked.accesskit_node().value().as_deref(),
        Some("Claude subscription")
    );
    let summary = harness.get_by_label(&summary).rect();
    assert!(summary.right() <= 480.0, "{summary:?}");
}

#[test]
fn usage_pane_uses_pane_pad_outer_margin() {
    let harness = usage_at("usage-pane-margin.json", 900.0, usage_world());
    let usage_title = harness.get_by_role_and_label(Role::Label, "Usage").rect();
    let intro = harness
        .get_by_label("How much of your plan PR Watch uses. Your own sessions are never held.")
        .rect();
    assert!(
        (intro.left() - usage_title.left()).abs() <= 1.0,
        "Usage body left ({}) should align with Usage heading left ({})",
        intro.left(),
        usage_title.left()
    );
    let mut state = prw_window::usage::UsageState::default();
    state.set_answer(Some(usage_world()));
    let mut folds = prw_window::folds::Folds::default();
    let usage_origin = std::rc::Rc::new(std::cell::Cell::new(0.0_f32));
    let usage_origin_in = std::rc::Rc::clone(&usage_origin);
    let mut pane = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(eframe::egui::vec2(640.0, 480.0))
        .build_ui(move |ui| {
            usage_origin_in.set(ui.available_rect_before_wrap().left());
            let _ = prw_window::usagepane::UsagePane {
                state: &state,
                folds: &mut folds,
            }
            .ui(ui);
        });
    pane.run_steps(2);
    let standalone_intro = pane
        .get_by_label("How much of your plan PR Watch uses. Your own sessions are never held.")
        .rect();
    let mut sessions = prw_window::sessions::SessionsState::default();
    sessions.set_answer(Some(prw_window::sessions::SessionsAnswer::default()));
    let pending = prw_window::pending::Pending::default();
    let sessions_origin = std::rc::Rc::new(std::cell::Cell::new(0.0_f32));
    let sessions_origin_in = std::rc::Rc::clone(&sessions_origin);
    let mut sessions_pane =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(640.0, 480.0))
            .build_ui(move |ui| {
                sessions_origin_in.set(ui.available_rect_before_wrap().left());
                let _ = prw_window::sessionspane::SessionsPane {
                    state: &mut sessions,
                    pending: &pending,
                }
                .ui(ui);
            });
    sessions_pane.run_steps(2);
    let sessions_left = sessions_pane
        .query_all_by_label_contains("live")
        .next()
        .expect("sessions count label")
        .rect()
        .left();
    let intro_pad = standalone_intro.left() - usage_origin.get();
    let sessions_pad = sessions_left - sessions_origin.get();
    assert!(
        (intro_pad - f32::from(prw_ui::theme::PANE_PAD)).abs() <= 1.0,
        "UsagePane body left pad ({intro_pad}) should equal PANE_PAD ({})",
        prw_ui::theme::PANE_PAD
    );
    assert!(
        (intro_pad - sessions_pad).abs() <= 1.0,
        "UsagePane left pad ({intro_pad}) should match SessionsPane left pad ({sessions_pad})"
    );
}

#[test]
fn docked_usage_panel_at_440_px_shows_daily_budget_and_no_builds_without_overflow() {
    let (prw, _) = Watching::new();
    let mut harness = common::watching::window_sized(
        "usage-docked-440.json",
        prw.usage_answers(vec![Ok(usage_world())]),
        eframe::egui::vec2(1280.0, 960.0),
    );
    harness.state_mut().frame.sizes.right = 440.0;
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);

    assert_eq!(harness.state().frame.modal, None);
    let rect = harness
        .state()
        .pane_rect(Pane::Usage)
        .expect("docked Usage pane rect");
    assert!(
        (rect.width() - 440.0).abs() <= 16.0,
        "docked Usage width {rect:?}"
    );
    harness.get_by_label("Daily budget");
    harness.get_by_role_and_label(Role::ComboBox, "PR Watch may use");
    harness.get_by_label("Stop PR Watch when I'm at");
    assert!(
        harness.query_by_label("Builds").is_none(),
        "app Usage must not show Builds"
    );
    prw_ui::collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(1280.0, 960.0),
        ),
    );
}

#[test]
fn the_5h_chart_says_the_split_once() {
    let mut harness = usage_at("usage-5h-split.json", 1280.0, usage_world());
    harness.get_by_label("5h").click();
    harness.run_steps(4);
    assert_eq!(
        harness
            .query_all_by_label_contains("Your sessions 32 %")
            .count(),
        1
    );
}

#[test]
fn other_active_sources_heading_shows_only_when_other_sources_exist() {
    let single = usage_at("usage-other-single.json", 640.0, usage_world());
    assert!(
        single.query_by_label("Other active sources").is_none(),
        "single-source Usage pane must not show Other active sources heading"
    );

    let mut answer = usage_world();
    answer.providers.agy = true;
    let mut other = answer.sources[0].clone();
    other.id = "agy-claude".into();
    other.name = "Antigravity Claude".into();
    other.summary = "65.0 % week used".into();
    answer.sources.push(other);

    let multi = usage_at("usage-other-multi.json", 640.0, answer);
    let heading = multi.get_by_label("Other active sources").rect();
    let other_row = multi.get_by_label("Antigravity Claude").rect();
    assert!(
        heading.bottom() <= other_row.top() + 1.0,
        "heading {heading:?} should sit above other source row {other_row:?}"
    );
}

#[test]
fn usage_pane_scroll_content_keeps_bottom_breathing_room_with_and_without_kinds() {
    let want = f32::from(prw_ui::theme::PANE_PAD) + prw_ui::theme::SECTION_BREAK;
    for (with_kinds, final_label) in [
        (true, "Model per review ›"),
        (
            false,
            "Counts everything: your sessions, the web, the phone. A pass starts only if it fits under each.",
        ),
    ] {
        let mut answer = usage_world();
        if !with_kinds {
            answer.kinds.clear();
        }
        let mut state = prw_window::usage::UsageState::default();
        state.set_answer(Some(answer));
        let mut folds = prw_window::folds::Folds::default();
        let pane_bottom = std::rc::Rc::new(std::cell::Cell::new(0.0_f32));
        let pane_bottom_in = std::rc::Rc::clone(&pane_bottom);
        let mut pane =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(eframe::egui::vec2(520.0, 320.0))
                .build_ui(move |ui| {
                    pane_bottom_in.set(ui.available_rect_before_wrap().bottom());
                    let _ = prw_window::usagepane::UsagePane {
                        state: &state,
                        folds: &mut folds,
                    }
                    .ui(ui);
                });
        pane.run_steps(2);
        let center = eframe::egui::pos2(260.0, 160.0);
        pane.hover_at(center);
        for _ in 0..8 {
            pane.event(eframe::egui::Event::MouseWheel {
                unit: eframe::egui::MouseWheelUnit::Point,
                delta: eframe::egui::vec2(0.0, -400.0),
                phase: eframe::egui::TouchPhase::Move,
                modifiers: eframe::egui::Modifiers::NONE,
                source: eframe::egui::MouseWheelSource::Unknown,
            });
            pane.run_steps(2);
        }
        let last = pane.get_by_label(final_label).rect();
        let margin = pane_bottom.get() - last.bottom();
        assert!(
            (margin - want).abs() <= 1.5,
            "with_kinds={with_kinds}: bottom margin after final control ({margin:.2}) should equal PANE_PAD + SECTION_BREAK ({want:.2})"
        );
    }
}
