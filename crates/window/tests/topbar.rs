// The top bar's Power and check interval (part 35b), which work through `prw` as the menu-bar panel's do: Power asks before
// Shut down (and offers finish or stop for a review that runs), Power on is pressed at once, and the chip says the state `prw`
// gives and picks the interval. Drawn headless by egui_kittest over a `prw` that answers the panel and keeps its presses.
#[path = "common/panelled.rs"]
mod panelled;

use eframe::egui::{self, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use panelled::{Asked, Panelled};
use prw_window::app::App;
use prw_window::panel::PanelPress;
use prw_window::window::Window;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/panel.json");
const OFF: &str = include_str!("worlds/panel-off.json");

/// The world with a review running on this Mac.
fn running() -> String {
    let mut world: serde_json::Value = serde_json::from_str(WORLD).unwrap();
    world["running"] = serde_json::json!(["api #7"]);
    world.to_string()
}

fn open(name: &str, world: &str) -> (Harness<'static, App>, Arc<Mutex<Asked>>) {
    std::env::set_var("PRW_NOW", "2026-11-23T12:00:00Z");
    open_over(name, &[world])
}

/// The window over a `prw` that answers each read of the panel with the next world (the last again).
fn open_over(name: &str, worlds: &[&str]) -> (Harness<'static, App>, Arc<Mutex<Asked>>) {
    let (prw, asked) = Panelled::new(worlds);
    let layout = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("topbar")
        .join(name);
    std::fs::create_dir_all(layout.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&layout);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(4);
    (harness, asked)
}

fn presses(asked: &Arc<Mutex<Asked>>) -> Vec<PanelPress> {
    asked.lock().unwrap().presses.clone()
}

/// The button of the top bar (the first of its name), or the answer of the question (the last).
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
fn a_choice_of_the_interval_is_pressed() {
    let (mut harness, asked) = open("interval.json", WORLD);
    harness
        .get_by_role_and_label(Role::ComboBox, "Every")
        .click();
    harness.run_steps(3);
    harness.get_by_role_and_label(Role::Button, "5 min").click();
    harness.run_steps(3);
    assert_eq!(presses(&asked), [PanelPress::Interval { seconds: 300 }]);
}

/// The world with `change` made to its JSON.
fn changed(change: impl FnOnce(&mut serde_json::Value)) -> String {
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
fn a_pause_note_says_so_and_ok_sends_it_away() {
    // `prw` reads the panel again once the press is answered, and then has no note
    let (mut harness, asked) = open_over("note-ok.json", &[&paused(), WORLD]);
    harness.get_by_label_contains("Pause is now Manual");
    harness.get_by_role_and_label(Role::Button, "OK").click();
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
        .get_by_role_and_label(Role::Button, "Back to 5 min")
        .click();
    harness.run_steps(3);
    assert_eq!(
        presses(&asked),
        [
            PanelPress::Interval { seconds: 300 },
            PanelPress::PauseNoteSeen
        ]
    );
}

#[test]
fn a_note_with_no_old_interval_to_go_back_to_has_only_ok() {
    let world = changed(|world| {
        world["pauseNote"] = serde_json::json!({"text": "Pause is now Manual.", "back": null});
    });
    let (harness, _) = open("note-only-ok.json", &world);
    harness.get_by_role_and_label(Role::Button, "OK");
    assert!(harness
        .query_by_role_and_label(Role::Button, "Back to 5 min")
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
    harness.get_by_label("Credentials");
}

#[test]
fn the_version_button_opens_whats_new_with_the_notes_of_that_version() {
    let (mut harness, asked) = open("whats-new.json", WORLD);
    harness
        .get_by_role_and_label(Role::Button, "What's new")
        .click();
    harness.run_steps(4);
    assert_eq!(asked.lock().unwrap().whats_new, ["v1.261.16"]);
    harness.get_by_label("Version v1.261.16");
    harness.get_by_label("The window stays in the menu bar");
    harness.get_by_label("Closing it hides it.");
    button(&harness, "Close", true).click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Version v1.261.16").is_none());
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

/// Which of the bell's two drawings the top bar draws now: each icon is loaded under its own `bytes://icon-<name>.svg` when painted,
/// so the loaded ones are forgotten and one frame says which comes back (the first frames draw it before the panel answered).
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

/// With `PRW_PICTURES=<folder>` the pictures of part 35b: the top bar with the interval's list (`topbar-interval.png`), the check's
/// steps (`topbar-check-steps.png`), the notices under it (`topbar-notices.png`), the bell on and off (`topbar-bell-on.png`, `topbar-bell-off.png`), the theme menu (`topbar-theme-menu.png`),
/// What's new (`topbar-whats-new.png`) and the question Power asks (`topbar-shut-down-asks.png`, and
/// `topbar-shut-down-review-runs.png`). Without it nothing is drawn.
#[test]
fn topbar_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = std::path::Path::new(&folder);
    let top = |harness: &mut Harness<'static, App>, name: &str| {
        let full = harness.render().expect("draw the window");
        let high = (full.height() * 2 / 5).max(1);
        image::imageops::crop_imm(&full, 0, 0, full.width(), high)
            .to_image()
            .save(folder.join(name))
            .unwrap();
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
    let finished = prw_core::clock::parse("2026-11-23T14:45:37Z").unwrap();
    let mut world: serde_json::Value = serde_json::from_str(WORLD).unwrap();
    world["state"]["at"] = serde_json::json!(finished);
    std::env::set_var("PRW_NOW", "2026-11-23T14:46:00Z");
    let (mut harness, asked) = open_over("chip-age.json", &[&world.to_string()]);
    harness.get_by_label_contains("23 s ago");
    let reads = asked.lock().unwrap().panel_reads;
    std::env::set_var("PRW_NOW", "2026-11-23T14:46:01Z");
    harness.run_steps(2);
    harness.get_by_label_contains("24 s ago");
    assert_eq!(asked.lock().unwrap().panel_reads, reads);
}
