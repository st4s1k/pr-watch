use crate::common;

use common::fixed::*;
use common::watching::fix_clock;
use eframe::egui::{self, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_types::clock;
use prw_ui::{controls, theme};
use prw_window::app::App;
use prw_window::liveline::WATCH_TIP;
use prw_window::myprs::{CardStep, MyPrs};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn active_fix_step(said: &str) -> CardStep {
    CardStep {
        name: "Fix".into(),
        state: "run".into(),
        word: "running".into(),
        fact: "on it · 6 min".into(),
        lead: "on it · ".into(),
        clock: "6 min".into(),
        since: "2026-11-23T14:40:00Z".into(),
        life: "active".into(),
        doing: "Running the upload tests".into(),
        doing_since: "2026-11-23T14:45:20Z".into(),
        doing_clock: "40 s".into(),
        said: said.into(),
        session: "API-12-api-221-fix".into(),
        session_name: "Fixing".into(),
        url: String::new(),
        label: String::new(),
    }
}

fn open_card(
    name: &str,
    patch: impl FnOnce(&mut prw_window::myprs::Card),
) -> (Harness<'static, App>, Calls) {
    fix_clock();
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_file(&layout);
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs fixture");
    patch(&mut prs.band.cards[0]);
    let key = prs.band.cards[0].key.clone();
    let feed = Fixed::new(prs, TICKETS_WORLD, REVIEWS_WORLD);
    let calls = Arc::clone(&feed.calls);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .with_accessibility_check(true)
            .build_eframe(move |_cc| App::new(layout, Box::new(feed)));
    harness
        .state_mut()
        .focus_pane(prw_window::pane::Pane::Detail);
    harness.state_mut().state.selected = Some(key);
    harness.run_steps(4);
    (harness, calls)
}

#[test]
fn card_draws_live_line_for_busy_fix_step_and_none_for_waiting_or_idle() {
    let (mut busy, _) = open_card("liveline-busy.json", |card| {
        card.steps[1] = active_fix_step("The retry cap holds on 504 now; next I check that the…");
    });
    busy.get_by_role_and_label(Role::Link, "Running the upload tests");
    busy.get_by_role_and_label(Role::Link, "on it · 6 min");
    busy.get_by_role_and_label(Role::Link, "Running the upload tests")
        .hover();
    busy.run_steps(4);
    busy.get_by_label_contains(WATCH_TIP);

    let (idle, _) = open_card("liveline-idle.json", |card| {
        card.steps[1] = CardStep {
            name: "Fix".into(),
            state: "waits".into(),
            word: "waits".into(),
            fact: "0 of 2 · idle 12 min".into(),
            life: String::new(),
            doing: String::new(),
            session: String::new(),
            ..CardStep::default()
        };
    });
    assert!(idle
        .query_by_role_and_label(Role::Link, "Running the upload tests")
        .is_none());
    assert!(idle
        .query_by_role_and_label(Role::Link, "0 of 2 · idle 12 min")
        .is_none());

    let (waiting, _) = open_card("liveline-waiting.json", |card| {
        card.steps[1] = CardStep {
            name: "Fix".into(),
            state: "done".into(),
            word: "done".into(),
            fact: "2 of 2".into(),
            ..CardStep::default()
        };
        card.steps[3] = CardStep {
            name: "Merge".into(),
            state: "waits".into(),
            word: "waits".into(),
            fact: "a teammate".into(),
            life: "waiting".into(),
            ..CardStep::default()
        };
    });
    assert!(waiting
        .query_by_role_and_label(Role::Link, "a teammate")
        .is_none());
}

#[test]
fn clicking_live_line_and_step_words_opens_session_viewer_with_its_id() {
    let (mut from_line, calls_line) = open_card("liveline-click-line.json", |card| {
        card.steps[1] = active_fix_step("The retry cap holds on 504 now.");
    });
    from_line
        .get_by_role_and_label(Role::Link, "Running the upload tests")
        .click();
    from_line.run_steps(4);
    assert_eq!(
        from_line
            .state()
            .state
            .sessions
            .screen
            .as_ref()
            .map(|screen| screen.id.as_str()),
        Some("API-12-api-221-fix")
    );
    assert!(calls_line
        .lock()
        .unwrap()
        .iter()
        .any(|call| call == "GET /api/sessions/screen"));

    let (mut from_step, calls_step) = open_card("liveline-click-step.json", |card| {
        card.steps[1] = active_fix_step("The retry cap holds on 504 now.");
    });
    from_step
        .get_by_role_and_label(Role::Link, "on it · 6 min")
        .click();
    from_step.run_steps(4);
    assert_eq!(
        from_step
            .state()
            .state
            .sessions
            .screen
            .as_ref()
            .map(|screen| screen.id.as_str()),
        Some("API-12-api-221-fix")
    );
    assert!(calls_step
        .lock()
        .unwrap()
        .iter()
        .any(|call| call == "GET /api/sessions/screen"));
}

#[test]
fn faint_sentence_is_hidden_when_equal_to_action_words() {
    let same = active_fix_step("Running the upload tests");
    assert_eq!(same.shown_said(), None);

    let same_cut = active_fix_step("Running the upload tests…");
    assert_eq!(same_cut.shown_said(), None);

    let different = active_fix_step("The retry cap holds on 504 now.");
    assert_eq!(
        different.shown_said(),
        Some("The retry cap holds on 504 now.")
    );
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn breathing_dot_does_not_animate_under_reduced_motion() {
    assert!((controls::breath_alpha(0.0, false) - controls::breath_alpha(1.0, false)).abs() > 0.2);
    assert_eq!(controls::breath_alpha(0.0, true), 1.0);
    assert_eq!(controls::breath_alpha(1.0, true), 1.0);

    let frame = |reduced: bool, at: f64| {
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, move |ctx| {
            crate::common::setup(ctx);
            theme::set_reduced_motion(ctx, reduced);
        })
        .with_size(egui::vec2(64.0, 32.0))
        .build_ui(|ui| {
            let t = theme::tokens(ui.ctx());
            controls::breathing_dot(ui, t.blue);
        });
        harness.input_mut().time = Some(at);
        harness.step();
        harness.render().expect("breathing dot frame").into_raw()
    };

    assert!(
        frame(false, 0.0) != frame(false, 1.0),
        "breathing dot must animate when reduced motion is off"
    );
    assert!(
        frame(true, 0.0) == frame(true, 1.0),
        "breathing dot must stay still when reduced motion is on"
    );
}

fn aged_step(since_secs_ago: i64) -> CardStep {
    let now = clock::now();
    let at = clock::stamp(now - since_secs_ago);
    CardStep {
        since: at.clone(),
        doing_since: at,
        ..active_fix_step("")
    }
}

#[test]
fn a_card_fact_waits_until_its_text_changes() {
    fix_clock();
    let now = clock::now();
    let wait = |ago: i64| aged_step(ago).shown_fact(now).1;
    assert_eq!(wait(30), Some(Duration::from_secs(1)));
    assert_eq!(wait(310), Some(Duration::from_secs(20)));
    assert_eq!(wait(3 * 3600), Some(Duration::from_mins(30)));
    assert_eq!(wait(3569), Some(Duration::from_secs(1)));
    let none = CardStep {
        since: String::new(),
        ..aged_step(30)
    };
    assert_eq!(none.shown_fact(now).1, None);
}

#[test]
fn a_doing_age_waits_until_its_text_changes() {
    fix_clock();
    let now = clock::now();
    let wait = |ago: i64| aged_step(ago).shown_doing_age(now).1;
    assert_eq!(wait(30), Some(Duration::from_secs(1)));
    assert_eq!(wait(3 * 3600), Some(Duration::from_mins(30)));
    let none = CardStep {
        doing_since: String::new(),
        ..aged_step(30)
    };
    assert_eq!(none.shown_doing_age(now).1, None);
}

#[test]
fn live_line_dot_uses_mark_colour_in_light_theme() {
    use eframe::egui::epaint::Shape;
    use prw_ui::themes::LIGHT;
    use prw_window::cardouts::Outs;
    use prw_window::liveline::LiveLine;

    fn has_circle(shape: &Shape, colour: egui::Color32) -> bool {
        match shape {
            Shape::Circle(c) => c.fill == colour && (c.radius - 3.0).abs() < 0.1,
            Shape::Vec(many) => many.iter().any(|one| has_circle(one, colour)),
            _ => false,
        }
    }

    assert_ne!(LIGHT.blue, LIGHT.blue_mark);
    let steps = vec![active_fix_step("")];
    let mut harness = prw_ui::kit_harness::builder(&LIGHT, |ctx| {
        crate::common::setup(ctx);
        theme::set_reduced_motion(ctx, true);
    })
    .with_size(egui::vec2(400.0, 80.0))
    .build_ui(|ui| {
        let mut state = prw_window::state::State::default();
        let (_, mut outs) = Outs::of(&mut state);
        LiveLine::show(ui, &steps, &mut outs);
    });
    harness.step();
    let shapes = &harness.output().shapes;
    assert!(
        shapes
            .iter()
            .any(|clipped| has_circle(&clipped.shape, LIGHT.blue_mark)),
        "live line dot must paint with light theme blue_mark, not dark-ink blue"
    );
}
