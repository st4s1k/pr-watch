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
            .get_by_role_and_label(Role::CheckBox, "Follow the week's line")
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
    let usage_title = harness.get_by_label("Usage").rect();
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
    let standalone = pane.get_by_label("Usage").rect();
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
    let usage_pad = standalone.left() - usage_origin.get();
    let intro_pad = standalone_intro.left() - usage_origin.get();
    let sessions_pad = sessions_left - sessions_origin.get();
    assert!(
        (usage_pad - f32::from(prw_ui::theme::PANE_PAD)).abs() <= 1.0,
        "UsagePane left pad ({usage_pad}) should equal PANE_PAD ({})",
        prw_ui::theme::PANE_PAD
    );
    assert!(
        (intro_pad - f32::from(prw_ui::theme::PANE_PAD)).abs() <= 1.0,
        "UsagePane body left pad ({intro_pad}) should equal PANE_PAD ({})",
        prw_ui::theme::PANE_PAD
    );
    assert!(
        (usage_pad - sessions_pad).abs() <= 1.0,
        "UsagePane left pad ({usage_pad}) should match SessionsPane left pad ({sessions_pad})"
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
