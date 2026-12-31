use crate::panelled;

use eframe::egui::{self, Role};
use egui_kittest::{
    kittest::{By, NodeT, Queryable},
    Harness,
};
use panelled::{Asked, Panelled};
use prw_ui::theme::{self, Tone};
use prw_ui::themes::{Mode, Scheme};
use prw_window::app::App;
use prw_window::appearance::Appearance;
use prw_window::panel::PanelPress;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub(crate) const WORLD: &str = include_str!("worlds/panel.json");
const OFF: &str = include_str!("worlds/panel-off.json");

fn running() -> String {
    let mut world: serde_json::Value = serde_json::from_str(WORLD).unwrap();
    world["running"] = serde_json::json!(["api #7"]);
    world.to_string()
}

pub(crate) fn open(name: &str, world: &str) -> (Harness<'static, App>, Arc<Mutex<Asked>>) {
    prw_types::clock::fix("2026-11-23T12:00:00Z");
    open_over(name, &[world])
}

fn open_over(name: &str, worlds: &[&str]) -> (Harness<'static, App>, Arc<Mutex<Asked>>) {
    let (prw, asked) = Panelled::new(worlds);
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("topbar")
        .join(name);
    std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(4);
    (harness, asked)
}

pub(crate) fn presses(asked: &Arc<Mutex<Asked>>) -> Vec<PanelPress> {
    asked.lock().unwrap().presses.clone()
}

fn button<'h>(
    harness: &'h Harness<'static, App>,
    name: &'h str,
    last: bool,
) -> egui_kittest::Node<'h> {
    let mut all = harness.get_all_by_role_and_label(Role::Button, name);
    let found = if last { all.next_back() } else { all.next() };
    found.unwrap_or_else(|| panic!("no button named {name}"))
}

#[test]
fn power_asks_before_shut_down_and_cancel_sends_nothing() {
    let (mut harness, asked) = open("power-asks.json", WORLD);
    button(&harness, "Shut down", false).click();
    harness.run_steps(3);
    harness.get_by_label("Shut down PR Watch?");
    assert!(presses(&asked).is_empty(), "nothing is sent before the yes");
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Shut down PR Watch?").is_none());
    assert!(presses(&asked).is_empty(), "Cancel sends nothing");
}

#[test]
fn the_yes_of_the_question_shuts_down() {
    let (mut harness, asked) = open("power-yes.json", WORLD);
    button(&harness, "Shut down", false).click();
    harness.run_steps(3);
    button(&harness, "Shut down", true).click();
    harness.run_steps(3);
    assert_eq!(presses(&asked), [PanelPress::Shutdown { review: None }]);
    assert!(harness.query_by_label("Shut down PR Watch?").is_none());
}

#[test]
fn shut_down_with_a_review_running_offers_finish_or_stop() {
    let (mut harness, asked) = open("power-running.json", &running());
    button(&harness, "Shut down", false).click();
    harness.run_steps(3);
    harness.get_by_label("Shut down, let it finish");
    harness.get_by_label("Shut down and stop it").click();
    harness.run_steps(3);
    assert_eq!(
        presses(&asked),
        [PanelPress::Shutdown {
            review: Some("stop".into())
        }]
    );
}

#[test]
fn a_shut_down_watcher_offers_power_on_which_is_pressed_at_once() {
    let (mut harness, asked) = open("power-on.json", OFF);
    assert!(harness
        .query_by_role_and_label(Role::Button, "Shut down")
        .is_none());
    button(&harness, "Power on", false).click();
    harness.run_steps(3);
    assert_eq!(presses(&asked), [PanelPress::PowerOn]);
}

#[test]
fn the_chip_says_the_state_prw_gives_and_the_interval_in_force() {
    let (harness, _) = open("chip.json", WORLD);
    harness.get_by_label_contains("2 min ago");
    let every = harness.get_by_role_and_label(Role::ComboBox, "Every");
    assert_eq!(every.accesskit_node().value().as_deref(), Some("1 min"));
    let (off, _) = open("chip-off.json", OFF);
    off.get_by_label("Shut down since 10:30");
    assert!(
        off.query_by_role_and_label(Role::ComboBox, "Every")
            .is_none(),
        "shut down: no interval to pick"
    );
}

#[test]
fn the_load_meter_of_a_test_window_shows_the_fixed_load() {
    let (harness, _) = open("load.json", WORLD);
    harness.get_by_label("2.0");
    harness.get_by_label_contains("8 cores");
}

#[test]
fn a_choice_of_the_interval_is_pressed() {
    let (mut harness, asked) = open("interval.json", WORLD);
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .click();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::Button, "5 min").click();
    harness.run_steps(3);
    assert_eq!(
        presses(&asked),
        [PanelPress::Interval {
            after: false,
            seconds: 300,
        }]
    );
}

pub(crate) fn changed(change: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut world: serde_json::Value = serde_json::from_str(WORLD).unwrap();
    change(&mut world);
    world.to_string()
}

fn paused() -> String {
    changed(|world| {
        world["pauseNote"] = serde_json::json!({
            "text": "Pause is now Manual: press Check now, or pick 5 min to check by itself again.",
            "back": {"seconds": 300, "text": "Back to 5 min"},
        });
    })
}

#[test]
fn the_chip_opens_the_checks_steps_with_their_times_and_the_next_check() {
    let (mut harness, _) = open("steps.json", WORLD);
    assert!(harness.query_by_label("Check steps").is_none());
    harness.get_by_label_contains("2 min ago").click();
    harness.run_steps(3);
    harness.get_by_label("Check steps");
    harness.get_by_label("Last check");
    harness.get_by_label("Read GitHub");
    harness.get_by_label_contains("billing: 1 PR");
    harness.get_by_label("Next check 11:59 · 1 min between checks");
}

#[test]
fn a_pause_note_says_so_and_got_it_sends_it_away() {
    let (mut harness, asked) = open_over("note-got-it.json", &[&paused(), WORLD]);
    harness.get_by_label_contains("Pause is now Manual");
    harness.get_by_role_and_label(Role::Link, "Got it").click();
    harness.run_steps(3);
    assert_eq!(presses(&asked), [PanelPress::PauseNoteSeen]);
    assert!(
        harness
            .query_by_label_contains("Pause is now Manual")
            .is_none(),
        "the note goes at once"
    );
}

#[test]
fn back_to_the_old_interval_sets_it_and_then_the_note_goes() {
    let (mut harness, asked) = open("note-back.json", &paused());
    harness
        .get_by_role_and_label(Role::Link, "Back to 5 min")
        .click();
    harness.run_steps(3);
    assert_eq!(
        presses(&asked),
        [
            PanelPress::Interval {
                after: false,
                seconds: 300,
            },
            PanelPress::PauseNoteSeen
        ]
    );
}

#[test]
fn a_note_with_no_old_interval_to_go_back_to_has_only_got_it() {
    let world = changed(|world| {
        world["pauseNote"] = serde_json::json!({"text": "Pause is now Manual.", "back": null});
    });
    let (harness, _) = open("note-only-got-it.json", &world);
    harness.get_by_role_and_label(Role::Link, "Got it");
    assert!(harness
        .query_by_role_and_label(Role::Link, "Back to 5 min")
        .is_none());
}

#[test]
fn a_banner_runs_the_watcher_from_here_or_opens_settings() {
    let banner = |button: &str| {
        changed(|world| {
            world["banner"] = serde_json::json!({
                "text": "The watcher runs from another copy, with its settings, not this copy.",
                "detail": "", "tone": "amber", "button": button,
            });
        })
    };
    let (mut harness, asked) = open("banner-take.json", &banner("take"));
    harness.get_by_label_contains("The watcher runs from another copy");
    harness.get_by_label("Run it from here").click();
    harness.run_steps(3);
    assert_eq!(presses(&asked), [PanelPress::TakeWatcher]);

    let (mut harness, asked) = open("banner-settings.json", &banner("settings"));
    harness.get_by_label("Open Settings").click();
    harness.run_steps(6);
    assert!(presses(&asked).is_empty(), "Open Settings sends nothing");
    harness.get_by_label("AI provider");
}

#[test]
fn the_version_button_opens_whats_new_with_the_notes_of_that_version() {
    let (mut harness, asked) = open("whats-new.json", WORLD);
    harness
        .get_by_role_and_label(Role::Button, "What's new")
        .click();
    harness.run_steps(4);
    assert_eq!(asked.lock().unwrap().whats_new, ["v1.261.16"]);
    assert!(
        harness
            .query_all(By::new().label_contains("Version "))
            .next()
            .is_none(),
        "What's new must not repeat the version on a second line"
    );
    harness.get_by_label("The window stays in the menu bar");
    harness.get_by_label("Closing it hides it.");
    for marks in ["**", "`"] {
        assert!(harness
            .query_all(By::new().label_contains(marks))
            .next()
            .is_none());
    }
    harness.get_by_label_contains("Added");
    harness.get_by_label_contains("prw press question <KEY>");
    button(&harness, "Close", true).click();
    harness.run_steps(3);
    assert!(harness
        .query_by_label("The window stays in the menu bar")
        .is_none());
}

fn words_font(harness: &Harness<'static, App>, words: &str) -> Option<egui::FontFamily> {
    fn walk(shape: &egui::Shape, words: &str) -> Option<egui::FontFamily> {
        match shape {
            egui::Shape::Vec(items) => items.iter().find_map(|item| walk(item, words)),
            egui::Shape::Text(text) if text.galley.text() == words => text
                .galley
                .job
                .sections
                .first()
                .map(|s| s.format.font_id.family.clone()),
            _ => None,
        }
    }
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| walk(&clipped.shape, words))
}

#[test]
fn update_notes_part_head_is_semibold_and_differs_from_line() {
    let (mut harness, _) = open("notes-part-head.json", WORLD);
    harness
        .get_by_role_and_label(Role::Button, "What's new")
        .click();
    harness.run_steps(4);
    let head_font =
        words_font(&harness, "The window stays in the menu bar").expect("part head painted");
    let line_font = words_font(&harness, "Closing it hides it.").expect("body line painted");
    assert_eq!(head_font, theme::semibold(theme::BODY).family);
    assert_ne!(head_font, line_font);
}

#[test]
fn bell_before_first_answer_says_not_read_yet_and_click_does_nothing() {
    let (mut harness, asked) = open("bell-unready.json", WORLD);
    harness.state_mut().state.panel.answer = None;
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::Button, "Notifications")
        .hover();
    harness.run_steps(6);
    harness.get_by_label("Notifications: not read yet");
    harness
        .get_by_role_and_label(Role::Button, "Notifications")
        .click();
    harness.run_steps(3);
    assert_eq!(presses(&asked), []);
}

#[test]
fn the_bell_turns_notifications_off_as_the_panels_switch_does() {
    let (mut harness, asked) = open("bell.json", WORLD);
    harness
        .get_by_role_and_label(Role::Button, "Notifications")
        .click();
    harness.run_steps(3);
    assert_eq!(
        presses(&asked),
        [PanelPress::Switch {
            id: "notify".into(),
            on: false
        }]
    );
}

fn bell_drawn(harness: &mut Harness<'static, App>, name: &str) -> bool {
    harness.ctx.forget_all_images();
    harness.run_steps(2);
    harness
        .ctx
        .try_load_bytes(&format!("bytes://icon-{name}.svg"))
        .is_ok()
}

#[test]
fn the_bell_is_crossed_while_notifications_are_off_and_plain_while_on() {
    let (mut on, _) = open("bell-on.json", WORLD);
    assert!(bell_drawn(&mut on, "Bell"), "on: the plain bell");
    assert!(!bell_drawn(&mut on, "BellOff"), "on: not the crossed one");

    let off = changed(|world| world["switches"][1]["on"] = serde_json::json!(false));
    let (mut off, _) = open("bell-off.json", &off);
    assert!(bell_drawn(&mut off, "BellOff"), "off: the crossed bell");
    assert!(!bell_drawn(&mut off, "Bell"), "off: not the plain one");
}

pub(crate) fn top_of(full: &image::RgbaImage) -> image::RgbaImage {
    let high = (full.height() * 2 / 5).max(1);
    image::imageops::crop_imm(full, 0, 0, full.width(), high).to_image()
}

#[test]
fn topbar_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = std::path::Path::new(&folder);
    let top = |harness: &mut Harness<'static, App>, name: &str| {
        let full = harness.render().expect("draw the window");
        top_of(&full).save(folder.join(name)).unwrap();
    };
    let (mut harness, _) = open("pictures-every.json", WORLD);
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .click();
    harness.run_steps(4);
    top(&mut harness, "topbar-interval.png");

    let (mut harness, _) = open("pictures-steps.json", WORLD);
    harness.get_by_label_contains("2 min ago").click();
    harness.run_steps(4);
    top(&mut harness, "topbar-check-steps.png");

    let both = changed(|world| {
        world["pauseNote"] = serde_json::json!({
            "text": "Pause is now Manual: press Check now, or pick 5 min to check by itself again.",
            "back": {"seconds": 300, "text": "Back to 5 min"},
        });
        world["banner"] = serde_json::json!({
            "text": "The watcher runs from another copy, with its settings, not this copy.",
            "detail": "", "tone": "amber", "button": "take",
        });
    });
    let (mut harness, _) = open("pictures-notices.json", &both);
    top(&mut harness, "topbar-notices.png");

    let (mut harness, _) = open("pictures-bell-on.json", WORLD);
    top(&mut harness, "topbar-bell-on.png");
    let silent = changed(|world| world["switches"][1]["on"] = serde_json::json!(false));
    let (mut harness, _) = open("pictures-bell-off.json", &silent);
    top(&mut harness, "topbar-bell-off.png");

    let (mut harness, _) = open("pictures-theme.json", WORLD);
    harness.get_by_role_and_label(Role::Button, "Theme").click();
    harness.run_steps(4);
    top(&mut harness, "topbar-theme-menu.png");

    for (name, world, shows) in [
        ("topbar-shut-down-asks.png", WORLD.to_string(), "Shut down"),
        ("topbar-shut-down-review-runs.png", running(), "Shut down"),
        ("topbar-whats-new.png", WORLD.to_string(), "What's new"),
    ] {
        let (mut harness, _) = open("pictures-ask.json", &world);
        button(&harness, shows, false).click();
        harness.run_steps(4);
        harness
            .render()
            .expect("draw the window")
            .save(folder.join(name))
            .unwrap();
    }
}

#[test]
fn the_chip_counts_its_age_on_with_the_clock_and_reads_nothing_new() {
    let finished = prw_types::clock::parse("2026-11-23T14:45:37Z").unwrap();
    let mut world: serde_json::Value = serde_json::from_str(WORLD).unwrap();
    world["state"]["at"] = serde_json::json!(finished);
    prw_types::clock::fix("2026-11-23T14:46:00Z");
    let (mut harness, asked) = open_over("chip-age.json", &[&world.to_string()]);
    harness.get_by_label_contains("23 s ago");
    let reads = asked.lock().unwrap().panel_reads;
    prw_types::clock::fix("2026-11-23T14:46:01Z");
    harness.run_steps(2);
    harness.get_by_label_contains("24 s ago");
    assert_eq!(asked.lock().unwrap().panel_reads, reads);
}

#[cfg(feature = "plus")]
#[test]
fn top_bar_tooltips_stay_outside_middle_pane_headers_when_detail_is_closed() {
    let (mut harness, _) = open("tooltip-headers.json", WORLD);
    harness
        .state_mut()
        .close_pane(prw_window::pane::Pane::Detail);
    harness.state_mut().state.jira_signed_in = true;
    harness.state_mut().state.update.answer = Some(prw_window::updateline::UpdateLine {
        show: prw_window::updateline::Show::Button,
        words: "v1.402.0 available".into(),
        ..prw_window::updateline::UpdateLine::default()
    });
    let viewport = harness.ctx.viewport_rect();
    for view in [
        prw_window::mainview::MainView::MyPrs,
        prw_window::mainview::MainView::Reviews,
        prw_window::mainview::MainView::MyTickets,
    ] {
        harness.state_mut().set_view(view);
        harness.run_steps(4);
        let pane = harness
            .state()
            .pane_rect(view.pane())
            .expect("middle pane open");
        let header = egui::Rect::from_min_max(
            pane.min,
            egui::pos2(pane.max.x, pane.min.y + prw_ui::theme::HEAD_ROW),
        );
        for (role, label, tip_text) in [
            (Role::ComboBox, "Every", "How often PR Watch checks GitHub"),
            (Role::Button, "Update", "v1.402.0 available"),
            (Role::Button, "Notifications", "Notifications o"),
        ] {
            button(&harness, "Check now", false).hover();
            harness.run_steps(3);
            harness.get_by_role_and_label(role, label).hover();
            harness.run_steps(6);
            let tip = harness
                .query_all_by_label_contains(tip_text)
                .find(|node| node.accesskit_node().role() != Role::Button)
                .unwrap_or_else(|| panic!("{view:?}: missing tooltip for {label}"))
                .rect();
            assert!(
                viewport.contains_rect(tip),
                "{view:?}: {label} tooltip ({tip:?}) must stay inside viewport ({viewport:?})"
            );
            assert!(
                !tip.intersects(header),
                "{view:?}: {label} tooltip ({tip:?}) overlaps header ({header:?})"
            );
        }
    }
}

pub(crate) fn rect_shapes(harness: &Harness<'static, App>) -> Vec<egui::epaint::RectShape> {
    fn walk(shape: &egui::Shape, out: &mut Vec<egui::epaint::RectShape>) {
        match shape {
            egui::Shape::Vec(items) => items.iter().for_each(|item| walk(item, out)),
            egui::Shape::Rect(rect) => out.push(rect.clone()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &harness.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

fn top_fill(harness: &Harness<'static, App>, button: egui::Rect) -> Option<egui::Color32> {
    rect_shapes(harness)
        .iter()
        .filter(|one| one.brush.is_none() && one.fill != egui::Color32::TRANSPARENT)
        .filter(|one| {
            one.rect.center().distance(button.center()) < 2.0
                && (one.rect.size() - button.size()).length() < 6.0
        })
        .map(|one| one.fill)
        .next_back()
}

fn top_stroke(harness: &Harness<'static, App>, button: egui::Rect) -> Option<egui::Stroke> {
    rect_shapes(harness)
        .iter()
        .filter(|one| one.brush.is_none() && one.stroke.width > 0.0)
        .filter(|one| {
            one.rect.center().distance(button.center()) < 2.0
                && (one.rect.size() - button.size()).length() < 6.0
        })
        .map(|one| one.stroke)
        .next_back()
}

pub(crate) fn icon_ink(
    harness: &Harness<'static, App>,
    button: egui::Rect,
) -> Option<egui::Color32> {
    rect_shapes(harness)
        .iter()
        .filter(|one| one.brush.is_some() && button.contains(one.rect.center()))
        .map(|one| one.fill)
        .next_back()
}

#[test]
fn hovering_the_chip_lights_it_and_shows_the_hand() {
    let (mut harness, _) = open("chip-hover.json", WORLD);
    let t = theme::tokens(&harness.ctx);
    let chip = harness.get_by_label_contains("2 min ago").rect();
    assert_ne!(top_fill(&harness, chip), Some(t.chrome_hover));
    harness.get_by_label_contains("2 min ago").hover();
    harness.run_steps(4);
    assert_eq!(top_fill(&harness, chip), Some(t.chrome_hover));
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
}

pub(crate) fn open_in(scheme: &Scheme, world: &str) -> Harness<'static, App> {
    prw_types::clock::fix("2026-11-23T12:00:00Z");
    let (mut prw, _) = Panelled::new(&[world]);
    prw.hold_check = true;
    prw.look = Some(Appearance {
        mode: if scheme.dark { Mode::Dark } else { Mode::Light },
        dark: scheme.id.into(),
        light: scheme.id.into(),
        ..Appearance::default()
    });
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("topbar")
        .join(format!("chrome-{}.json", scheme.id));
    std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&layout);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(6);
    harness
}

#[test]
fn top_bar_buttons_hover_for_the_chrome_and_power_is_neutral_at_rest_red_on_hover() {
    for scheme in Scheme::ALL {
        let name = scheme.name;
        let mut on = open_in(scheme, WORLD);
        let t = theme::tokens(&on.ctx);
        assert_eq!(t.chrome, scheme.palette.chrome, "{name} is the look");
        let rect = button(&on, "Shut down", false).rect();
        assert_eq!(
            top_fill(&on, rect),
            None,
            "{name} Shut down neutral fill at rest"
        );
        assert_eq!(
            top_stroke(&on, rect),
            Some(egui::Stroke::new(theme::KIT_STROKE, t.chrome_edge)),
            "{name} Shut down chrome_edge outline at rest"
        );
        assert_eq!(
            icon_ink(&on, rect),
            Some(t.on_chrome),
            "{name} Shut down neutral icon at rest"
        );
        assert!(
            theme::contrast(t.chrome_edge, t.chrome) >= 3.0,
            "{name} Shut down rest border >= 3:1"
        );
        assert!(
            theme::contrast(t.on_chrome, t.chrome) >= 3.0,
            "{name} Shut down rest icon >= 3:1"
        );

        button(&on, "Shut down", false).hover();
        on.run_steps(4);
        assert_eq!(
            top_fill(&on, rect),
            Some(t.power_fill),
            "{name} Shut down soft red fill on hover"
        );
        assert_eq!(
            top_stroke(&on, rect),
            Some(egui::Stroke::new(theme::KIT_STROKE, t.power_edge)),
            "{name} Shut down red border on hover"
        );
        assert_eq!(
            icon_ink(&on, rect),
            Some(t.red),
            "{name} Shut down red icon on hover"
        );
        assert!(
            theme::contrast(t.red, t.power_fill) >= 3.0,
            "{name} Shut down hover icon reads on power_fill"
        );
        assert!(
            theme::contrast(t.red, t.chrome)
                .max(theme::contrast(t.power_fill, t.chrome))
                .max(theme::contrast(t.power_edge, t.chrome))
                >= 3.0,
            "{name} Shut down hover stands out on chrome"
        );

        let mut off = open_in(scheme, OFF);
        let green = t.on_chrome_tone(Tone::Green);
        let off_rect = button(&off, "Power on", false).rect();
        assert_eq!(top_fill(&off, off_rect), None, "{name} Power on rest fill");
        assert_eq!(
            icon_ink(&off, off_rect),
            Some(green),
            "{name} Power on stays green"
        );
        assert!(
            theme::contrast(green, t.chrome) >= 3.0,
            "{name} Power on stands out on chrome"
        );
        button(&off, "Power on", false).hover();
        off.run_steps(4);
        assert_eq!(
            top_fill(&off, off_rect),
            Some(t.chrome_hover),
            "{name} Power on hover fill"
        );
        assert_eq!(
            icon_ink(&off, off_rect),
            Some(green),
            "{name} Power on hover icon"
        );
        assert!(
            theme::contrast(green, t.chrome_hover) >= 3.0,
            "{name} Power on reads while hovered"
        );
    }
}

#[test]
fn interval_pill_shows_after_hours_inside_hours_and_off_states() {
    let off = changed(|world| {
        world["afterHours"] = serde_json::Value::Null;
        world["hours"] = serde_json::json!({
            "on": false, "from": "08:00", "to": "19:00", "afterEvery": 3600
        });
    });
    let (harness, _) = open("interval-pill-off.json", &off);
    let every = harness.get_by_role_and_label(Role::ComboBox, "Every");
    assert_eq!(every.accesskit_node().value().as_deref(), Some("1 min"));

    let inside = changed(|world| {
        world["afterHours"] = serde_json::Value::Null;
        world["hours"] = serde_json::json!({
            "on": true, "from": "08:00", "to": "19:00", "afterEvery": 900
        });
    });
    let (harness, _) = open("interval-pill-inside.json", &inside);
    let every = harness.get_by_role_and_label(Role::ComboBox, "Every");
    assert_eq!(
        every.accesskit_node().value().as_deref(),
        Some("1 min \u{b7} 08\u{2013}19")
    );

    let outside = changed(|world| {
        world["afterHours"] = serde_json::json!({
            "every": 900, "next": "2026-11-23T22:15:00Z", "from": "08:00"
        });
        world["hours"] = serde_json::json!({
            "on": true, "from": "08:00", "to": "19:00", "afterEvery": 900
        });
    });
    let (mut harness, _) = open("interval-pill-outside.json", &outside);
    let every = harness.get_by_role_and_label(Role::ComboBox, "Every");
    assert_eq!(
        every.accesskit_node().value().as_deref(),
        Some("After hours \u{b7} 15 min")
    );
    assert!(
        bell_drawn(&mut harness, "Moon"),
        "outside working hours draws the moon icon"
    );
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .hover();
    harness.run_steps(6);
    harness.get_by_label("Outside working hours until 08:00");
}

#[test]
fn interval_menu_changes_both_intervals_and_working_hours() {
    let inside = changed(|world| {
        world["afterHours"] = serde_json::Value::Null;
        world["hours"] = serde_json::json!({
            "on": true, "from": "08:00", "to": "19:00", "afterEvery": 3600
        });
    });
    let (mut harness, asked) = open("interval-menu-both.json", &inside);
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Inside hours");
    harness.get_by_label("After hours");

    button(&harness, "5 min", false).click();
    harness.run_steps(3);
    button(&harness, "15 min", true).click();
    harness.run_steps(3);

    let from = harness.get_by_role_and_label(Role::TextInput, "From");
    from.focus();
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("09:00".into()));
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);

    harness
        .get_by_role_and_label(Role::Switch, "Working hours")
        .click();
    harness.run_steps(3);

    assert_eq!(
        presses(&asked),
        [
            PanelPress::Interval {
                after: false,
                seconds: 300,
            },
            PanelPress::Interval {
                after: true,
                seconds: 900,
            },
            PanelPress::Hours {
                from: "09:00".into(),
                to: "19:00".into(),
                on: None,
            },
            PanelPress::Hours {
                from: String::new(),
                to: String::new(),
                on: Some(false),
            },
        ]
    );
}

fn type_hours(harness: &mut Harness<'static, App>, field: &str, hours: &str) {
    harness
        .get_by_role_and_label(Role::TextInput, field)
        .focus();
    harness.run_steps(2);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text(hours.into()));
    harness.run_steps(2);
}

fn hours_shown(harness: &Harness<'static, App>, field: &str) -> Option<String> {
    harness
        .get_by_role_and_label(Role::TextInput, field)
        .value()
}

#[test]
fn escape_in_the_working_hours_drops_what_was_typed_and_a_second_one_closes_the_menu() {
    let inside = changed(|world| {
        world["hours"] = serde_json::json!({
            "on": true, "from": "08:00", "to": "19:00", "afterEvery": 3600
        });
    });
    for (field, saved) in [("From", "08:00"), ("To", "19:00")] {
        let (mut harness, asked) = open(&format!("hours-escape-{field}.json"), &inside);
        harness
            .get_by_role_and_label(Role::ComboBox, "Every")
            .click();
        harness.run_steps(3);
        type_hours(&mut harness, field, "09:3");
        assert_eq!(hours_shown(&harness, field).as_deref(), Some("09:3"));

        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert_eq!(hours_shown(&harness, field).as_deref(), Some(saved));
        assert_eq!(presses(&asked), []);

        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert!(harness.query_by_label("Inside hours").is_none(), "{field}");
        assert_eq!(presses(&asked), []);
    }
}

#[test]
fn tab_in_the_working_hours_saves_what_was_typed() {
    let inside = changed(|world| {
        world["hours"] = serde_json::json!({
            "on": true, "from": "08:00", "to": "19:00", "afterEvery": 3600
        });
    });
    let (mut harness, asked) = open("hours-tab.json", &inside);
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .click();
    harness.run_steps(3);
    type_hours(&mut harness, "From", "09:30");
    harness.key_press(egui::Key::Tab);
    harness.run_steps(3);
    let hours = PanelPress::Hours {
        from: "09:30".into(),
        to: "19:00".into(),
        on: None,
    };
    assert_eq!(presses(&asked), [hours]);
}

#[test]
fn check_steps_timeline_bar_does_not_overlap_long_error_lines() {
    let long_error = "billing: failed to fetch pull requests from GitHub API because the upstream server returned 502 Bad Gateway after retrying";
    let world = changed(|world| {
        world["check"]["steps"][0]["lines"] = serde_json::json!([{
            "amber": true,
            "bar": {"from": 0.1, "to": 0.9, "slow": true},
            "text": long_error,
        }]);
    });
    let (mut harness, _) = open("steps-overlap.json", &world);
    harness.get_by_label_contains("2 min ago").click();
    harness.run_steps(3);
    let label_rect = harness.get_by_label(long_error).rect();
    let check_now_rect = button(&harness, "Check now", false).rect();
    let timeline_left = check_now_rect.max.x - theme::TIMELINE_WIDTH;
    assert!(
        label_rect.max.x <= timeline_left,
        "label right ({}) must not overlap timeline track left ({})",
        label_rect.max.x,
        timeline_left
    );
}

#[test]
fn interval_arrow_uses_on_chrome_ink() {
    for scheme in Scheme::ALL {
        let harness = open_in(scheme, WORLD);
        let t = theme::tokens(&harness.ctx);
        let rect = harness
            .get_by_role_and_label(Role::ComboBox, "Every")
            .rect();
        assert_eq!(
            icon_ink(&harness, rect),
            Some(t.on_chrome),
            "{}",
            scheme.name
        );
        assert!(
            theme::contrast(t.on_chrome, t.chrome) >= 3.0,
            "{}: on_chrome on chrome",
            scheme.name
        );
    }
}

#[test]
fn check_now_is_outlined_in_top_bar_and_keeps_main_button_in_steps_popup_across_themes() {
    for scheme in Scheme::ALL {
        let mut harness = open_in(scheme, WORLD);
        let t = theme::tokens(&harness.ctx);
        let rect = button(&harness, "Check now", false).rect();
        assert_eq!(
            top_fill(&harness, rect),
            None,
            "{}: top-bar Check now must not use solid main_fill",
            scheme.name
        );
        assert_eq!(
            top_stroke(&harness, rect),
            Some(egui::Stroke::new(theme::KIT_STROKE, t.chrome_edge)),
            "{}: top-bar Check now uses chrome_edge outline",
            scheme.name
        );
        assert_eq!(
            crate::common::words_ink_in(&harness, "Check now", rect),
            Some(t.on_chrome),
            "{}: top-bar Check now uses on_chrome ink",
            scheme.name
        );
        assert!(
            theme::contrast(t.chrome_edge, t.chrome) >= 3.0,
            "{}: Check now edge >= 3:1",
            scheme.name
        );
        assert!(
            theme::contrast(t.on_chrome, t.chrome) >= 4.5,
            "{}: Check now ink >= 4.5:1",
            scheme.name
        );
        button(&harness, "Check now", false).hover();
        harness.run_steps(4);
        assert_eq!(
            top_fill(&harness, rect),
            Some(t.chrome_hover),
            "{}: top-bar Check now hover fill",
            scheme.name
        );
        assert!(
            theme::contrast(t.on_chrome, t.chrome_hover) >= 4.5,
            "{}: Check now ink on hover >= 4.5:1",
            scheme.name
        );

        harness.get_by_label_contains("2 min ago").click();
        harness.run_steps(4);
        let popup_rect = harness
            .get_all_by_role_and_label(Role::Button, "Check now")
            .find(|node| node.rect().top() > theme::BAR)
            .unwrap_or_else(|| panic!("{} popup Check now", scheme.name))
            .rect();
        assert_eq!(
            top_fill(&harness, popup_rect),
            Some(t.main_fill),
            "{} popup",
            scheme.name
        );
        assert_eq!(
            crate::common::words_ink_in(&harness, "Check now", popup_rect),
            Some(t.main_ink),
            "{} popup",
            scheme.name
        );

        harness.key_press(egui::Key::Escape);
        harness.run_steps(2);
        button(&harness, "Check now", false).click();
        harness.run_steps(4);
        let disabled_rect = button(&harness, "Check now", false).rect();
        assert_eq!(
            top_fill(&harness, disabled_rect),
            None,
            "{} disabled",
            scheme.name
        );
        assert_eq!(
            crate::common::words_ink_in(&harness, "Check now", disabled_rect),
            Some(t.dim),
            "{} disabled",
            scheme.name
        );
    }
}

fn after_hours(world: &mut serde_json::Value) {
    world["afterHours"] = serde_json::json!({
        "every": 3600, "next": "2026-11-23T20:00:00Z", "from": "08:00"
    });
    world["hours"] = serde_json::json!({
        "on": true, "from": "08:00", "to": "19:00", "afterEvery": 3600
    });
}

fn hovered_words(harness: &mut Harness<'static, App>, words: &str) -> bool {
    harness.run_steps(8);
    harness.query_by_label_contains(words).is_some()
}

#[test]
fn after_hours_check_now_ends_before_the_theme_button_at_480() {
    let (mut harness, _) = open("after-hours-480.json", &changed(after_hours));
    harness.set_size(egui::vec2(480.0, 900.0));
    harness.run_steps(4);
    let check = button(&harness, "Check now", false).rect();
    let theme = button(&harness, "Theme", false).rect();
    assert!(
        check.right() <= theme.left(),
        "Check now {check:?} lies on Theme {theme:?}"
    );
    let every = harness.get_by_role_and_label(Role::ComboBox, "Every");
    assert_eq!(every.accesskit_node().value().as_deref(), Some("1 h"));
    every.hover();
    assert!(
        hovered_words(&mut harness, "After hours \u{b7} 1 h"),
        "the words the pill left out show on hover"
    );
}

#[test]
fn check_now_is_off_while_the_watcher_is_shut_down() {
    let (mut harness, _) = open("check-off.json", OFF);
    let check = button(&harness, "Check now", false);
    assert!(check.accesskit_node().is_disabled());
    check.hover();
    assert!(hovered_words(&mut harness, "Shut down: power on first"));
    harness
        .get_by_label_contains("Shut down since 10:30")
        .click();
    harness.run_steps(3);
    assert!(button(&harness, "Check now", true)
        .accesskit_node()
        .is_disabled());
}

#[test]
fn the_working_hours_show_whole_in_a_menu_as_wide_as_its_content() {
    let (mut harness, _) = open("hours-whole.json", &changed(after_hours));
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .click();
    harness.run_steps(4);
    for time in ["08:00", "19:00"] {
        let whole = harness.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text)
                if text.galley.text() == time
                    && clipped.clip_rect.x_range().contains(text.visual_bounding_rect().left())
                    && clipped.clip_rect.x_range().contains(text.visual_bounding_rect().right()))
        });
        assert!(whole, "{time} is cut");
    }
    let switch = harness
        .get_by_role_and_label(Role::Switch, "Working hours")
        .rect();
    let after = harness.get_by_label("After hours").rect();
    assert!(
        switch.right() <= after.right() + theme::DIALOG_WIDTH / 4.0,
        "the switch {switch:?} stands far from the menu's content {after:?}"
    );
}

#[test]
fn a_steps_lines_start_under_its_name() {
    let (mut harness, _) = open("steps-align.json", WORLD);
    harness.get_by_label_contains("2 min ago").click();
    harness.run_steps(3);
    let name = harness.get_by_label("Read GitHub").rect();
    let line = harness.get_by_label("billing: 1 PR \u{b7} 9 s").rect();
    assert_eq!(line.left(), name.left());
}

#[test]
fn a_banners_link_stands_at_the_right_like_the_other_notices() {
    let world = changed(|world| {
        world["providerNote"] = serde_json::json!({"text": "Antigravity is signed in too."});
        world["banner"] = serde_json::json!({
            "text": "config.json does not read.", "detail": "Undo last save is there",
            "tone": "red", "button": "settings",
        });
    });
    let (mut harness, _) = open("banner-link.json", &world);
    let got_it = harness.get_by_label("Got it").rect();
    let open_settings = harness.get_by_label("Open Settings").rect();
    assert_eq!(open_settings.right(), got_it.right());
    let banner = harness.get_by_label("config.json does not read.");
    assert_eq!(open_settings.center().y, banner.rect().center().y);
    banner.hover();
    harness.run_steps(8);
    assert_eq!(
        harness
            .query_all_by_label_contains("Undo last save is there")
            .count(),
        1,
        "the hover does not repeat the words beside it"
    );
}
