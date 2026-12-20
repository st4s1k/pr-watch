use eframe::egui::os::OperatingSystem;
use eframe::egui::{self, Event, Key, Modifiers, RawInput};
use egui_kittest::{kittest::Queryable, Harness};
use prw_core::keymap::KeyMap;
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::keys::{Act, KeyTable, Keys, Shortcut, KEYS};
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::settings::Section;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

fn kept(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(act, key)| (act.to_string(), key.to_string()))
        .collect()
}

fn answered<T>(answer: T) -> Receiver<T> {
    let (send, receive) = mpsc::channel();
    let _ = send.send(answer);
    receive
}

struct Keyed {
    read: Result<BTreeMap<String, String>, String>,
    reply: Result<String, String>,
    reads: Arc<AtomicUsize>,
    checks: Arc<AtomicUsize>,
    keeps: Arc<Mutex<Vec<BTreeMap<String, String>>>>,
}

impl Prw for Keyed {
    fn reviews(&self) -> std::sync::mpsc::Receiver<Result<prw_window::reviews::Reviews, String>> {
        std::sync::mpsc::channel().1
    }

    fn sessions(
        &self,
        _page: usize,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::SessionsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn session_screen(
        &self,
        _id: String,
        _since: String,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::Screen, String>> {
        std::sync::mpsc::channel().1
    }

    fn activity(
        &self,
        _ask: prw_window::activity::ActivityAsk,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::activity::ActivityAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn logs(
        &self,
        _ask: prw_window::logs::LogsAsk,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::logs::LogsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn tickets(
        &self,
        _read: prw_window::tickets::TicketsRead,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::tickets::Tickets, String>> {
        std::sync::mpsc::channel().1
    }

    fn welcome(&self) -> std::sync::mpsc::Receiver<Result<prw_window::welcome::Welcome, String>> {
        std::sync::mpsc::channel().1
    }

    fn check_now(&self) -> Receiver<Result<String, String>> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        answered(Ok("Checked".into()))
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        answered(Ok(MyPrs::default()))
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        answered(self.read.clone())
    }

    fn keep_keys(&self, keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        self.keeps.lock().unwrap().push(keys);
        answered(self.reply.clone())
    }

    fn card_action(&self, _action: CardAction) -> Receiver<Result<String, String>> {
        answered(Ok(String::new()))
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn errors(
        &self,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::errors::ErrorsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn acknowledge_errors(
        &self,
        _which: prw_window::errors::Acknowledge,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn health(
        &self,
        _fresh: bool,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::health::Health, String>> {
        std::sync::mpsc::channel().1
    }

    fn reveal(
        &self,
        _reveal: prw_window::errors::Reveal,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }
}

struct Opened {
    harness: Harness<'static, App>,
    reads: Arc<AtomicUsize>,
    checks: Arc<AtomicUsize>,
    keeps: Arc<Mutex<Vec<BTreeMap<String, String>>>>,
}

impl Opened {
    fn keeps(&self) -> Vec<BTreeMap<String, String>> {
        self.keeps.lock().unwrap().clone()
    }

    fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }

    fn record(&mut self, name: &str, modifiers: Modifiers, key: Key) {
        self.harness.get_by_label(&format!("Key of {name}")).click();
        self.harness.run_steps(2);
        self.harness.key_press_modifiers(modifiers, key);
        self.harness.run_steps(3);
    }

    fn click(&mut self, label: &str) {
        self.harness.get_by_label(label).click();
        self.harness.run_steps(3);
    }
}

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("keys");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

fn open(name: &str, kept_now: &[(&str, &str)], reply: Result<String, String>) -> Opened {
    open_reading(name, Ok(kept(kept_now)), reply)
}

fn open_reading(
    name: &str,
    read: Result<BTreeMap<String, String>, String>,
    reply: Result<String, String>,
) -> Opened {
    let reads = Arc::new(AtomicUsize::new(0));
    let checks = Arc::new(AtomicUsize::new(0));
    let keeps = Arc::new(Mutex::new(Vec::new()));
    let prw = Keyed {
        read,
        reply,
        reads: Arc::clone(&reads),
        checks: Arc::clone(&checks),
        keeps: Arc::clone(&keeps),
    };
    let layout = fresh(name);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .with_accessibility_check(true)
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness.get_by_label("Settings").click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::Button, "Shortcuts")
        .click();
    harness.run_steps(3);
    Opened {
        harness,
        reads,
        checks,
        keeps,
    }
}

fn shown(app: &App, pane: Pane) -> bool {
    app.on_screen(pane)
}

fn kept_ok() -> String {
    "Kept.".into()
}

#[test]
fn keys_that_could_not_be_read_show_why_and_have_no_row_to_change() {
    let why = "pr-watch.db: no such table: memory";
    let world = open_reading("unread.json", Err(why.into()), Ok(kept_ok()));
    assert!(
        world.harness.query_by_label_contains(why).is_some(),
        "the section says why the keys are not shown"
    );
    assert!(
        world.harness.query_by_label("Key of Check now").is_none(),
        "no key can be changed on top of defaults that were guessed"
    );
    assert!(world.keeps().is_empty(), "nothing is kept");
}

#[test]
fn the_table_reads_kept_keys_over_the_defaults() {
    let table = KeyTable::from_kept(&kept(&[
        ("check-now", "Cmd+K"),
        ("no-such-action", "Cmd+J"),
        ("next-tab", "Cmd+Shift+Cmd"),
        ("tab-1", ""),
    ]));
    assert_eq!(
        table.key_of(Act::CheckNow),
        Shortcut::parse("Cmd+K"),
        "a kept key replaces the default"
    );
    assert_eq!(
        table.key_of(Act::NextTab),
        table.default_of(Act::NextTab),
        "a key that does not read leaves the default"
    );
    assert_eq!(table.key_of(Act::Tab(1)), None, "an empty key is no key");
    assert_eq!(
        table.key_of(Act::Tab(2)),
        table.default_of(Act::Tab(2)),
        "an action that is not kept keeps its default"
    );
    assert_eq!(
        table.acts().count(),
        KEYS.len(),
        "a name the table does not hold adds no action"
    );
}

#[test]
fn a_key_is_the_same_text_on_every_system() {
    let cmd_k = Shortcut::parse("Cmd+K").unwrap();
    let mac_cmd = Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    };
    let ctrl_elsewhere = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };
    assert_eq!(Shortcut::from_press(mac_cmd, Key::K), Some(cmd_k));
    assert_eq!(Shortcut::from_press(ctrl_elsewhere, Key::K), Some(cmd_k));
    assert_eq!(
        Shortcut::from_press(Modifiers::CTRL, Key::K),
        Shortcut::parse("Ctrl+K"),
        "on a Mac, Ctrl alone is Ctrl"
    );
    assert_eq!(
        Shortcut::from_press(
            Modifiers {
                ctrl: true,
                ..mac_cmd
            },
            Key::K
        ),
        Shortcut::parse("Cmd+Ctrl+K"),
        "on a Mac, Cmd and Ctrl are both kept"
    );
    for text in ["Cmd+K", "Ctrl+Shift+Tab", "Alt+1", "Cmd+Shift+Minus"] {
        let key = Shortcut::parse(text).unwrap_or_else(|| panic!("{text} reads"));
        assert_eq!(Shortcut::text(&key), text, "{text} reads back as written");
    }
    for key in KEYS.iter().map(|(_, key)| key) {
        let text = Shortcut::text(key);
        assert_eq!(Shortcut::parse(&text), Some(*key), "{text} reads back");
    }
}

#[test]
fn a_key_needs_cmd_ctrl_or_alt() {
    assert_eq!(Shortcut::from_press(Modifiers::NONE, Key::K), None);
    assert_eq!(Shortcut::from_press(Modifiers::SHIFT, Key::K), None);
    assert!(Shortcut::from_press(Modifiers::ALT, Key::K).is_some());
    assert_eq!(Shortcut::parse("K"), None);
    assert_eq!(Shortcut::parse("Shift+K"), None);
}

#[test]
fn every_key_the_window_records_is_one_the_kept_map_accepts() {
    let mut recorded = 0;
    for key in Key::ALL {
        let held = Modifiers::COMMAND | Modifiers::SHIFT;
        let Some(shortcut) = Shortcut::from_press(held, *key) else {
            continue;
        };
        recorded += 1;
        let text = Shortcut::text(&shortcut);
        let kept = serde_json::json!({"next-tab": text});
        assert_eq!(
            KeyMap::parse(&kept).map(|_| ()),
            Ok(()),
            "{text} is recorded, so prw must keep it"
        );
    }
    assert!(recorded > 100, "the window records most keys: {recorded}");
}

#[test]
fn off_the_mac_ctrl_and_cmd_are_one_key() {
    let windows = OperatingSystem::Windows;
    let ctrl = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };
    let ctrl_tab = Shortcut::from_press(ctrl, Key::Tab).unwrap();
    let table = KeyTable::defaults_on(windows);
    assert_eq!(
        table.holder(&ctrl_tab),
        Some(Act::NextTab),
        "Ctrl+Tab is the key of Next view or tool"
    );
    let own = table.with(Act::NextTab, Some(ctrl_tab));
    assert!(own.is_default(Act::NextTab), "its own key is its default");
    assert!(own.kept().is_empty(), "recording it again changes nothing");
    let moved = table.with(Act::CheckNow, Some(ctrl_tab));
    assert_eq!(
        moved.key_of(Act::NextTab),
        None,
        "the key leaves Next view or tool, so it is on one action only"
    );

    let from_a_mac = KeyTable::from_kept_on(windows, &kept(&[("check-now", "Ctrl+Tab")]));
    assert_eq!(
        from_a_mac.key_of(Act::CheckNow),
        Some(ctrl_tab),
        "a Ctrl kept on a Mac reads as the one key here"
    );
    assert_eq!(
        from_a_mac.key_of(Act::NextTab),
        None,
        "and it left Next view or tool"
    );

    let mac = KeyTable::defaults_on(OperatingSystem::Mac);
    let mac_ctrl_tab = Shortcut::from_press(Modifiers::CTRL, Key::Tab).unwrap();
    assert_eq!(mac.holder(&mac_ctrl_tab), Some(Act::NextTab));
    let cmd = Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    };
    let mac_cmd_tab = Shortcut::from_press(cmd, Key::Tab).unwrap();
    assert_eq!(mac.holder(&mac_cmd_tab), None, "on a Mac they are two keys");
}

#[test]
fn each_action_has_one_key_and_no_key_two_actions() {
    let table = KeyTable::defaults();
    let acts: Vec<Act> = table.acts().collect();
    let mut wanted = vec![
        Act::CheckNow,
        Act::Search,
        Act::SearchWork,
        Act::Find,
        Act::NextTab,
    ];
    wanted.extend((1..=9).map(Act::Tab));
    for act in &wanted {
        assert_eq!(
            acts.iter().filter(|a| *a == act).count(),
            1,
            "{act:?} has one key"
        );
        assert!(table.key_of(*act).is_some(), "{act:?} has a default key");
    }
    assert_eq!(acts.len(), wanted.len(), "no action but the table's");
    for (act, text) in [
        (Act::Search, "Cmd+Shift+P"),
        (Act::SearchWork, "Cmd+Shift+F"),
        (Act::Find, "Cmd+F"),
    ] {
        assert_eq!(table.key_of(act), Shortcut::parse(text), "{act:?}");
    }
    for act in &acts {
        let key = table.key_of(*act).unwrap();
        assert_eq!(
            table.holder(&key),
            Some(*act),
            "no key is held by two actions"
        );
    }
}

#[test]
fn a_table_gives_back_what_differs_from_the_defaults() {
    let table = KeyTable::defaults();
    assert!(table.kept().is_empty(), "the defaults keep nothing");
    let moved = table.with(Act::NextTab, table.default_of(Act::CheckNow));
    assert_eq!(
        moved.kept(),
        kept(&[("check-now", ""), ("next-tab", "Cmd+R")]),
        "the action that held the key loses it"
    );
    assert_eq!(
        moved.reset(Act::NextTab).kept(),
        kept(&[("check-now", "")]),
        "a reset action is on its default, and the key it lost stays lost"
    );
    assert_eq!(
        moved.reset(Act::CheckNow).kept(),
        kept(&[("next-tab", "")]),
        "a reset takes the default key back, from the action that holds it"
    );
}

fn acts_pressed(table: &KeyTable, modifiers: Modifiers, key: Key) -> Vec<Act> {
    let ctx = egui::Context::default();
    let press = Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let input = RawInput {
        events: vec![press],
        ..RawInput::default()
    };
    let mut acts = Vec::new();
    ctx.run_pass(input, |ctx| acts = Keys::pressed(ctx, table))
        .drop_without_applying_deltas();
    acts
}

#[test]
fn the_most_specific_key_runs_alone() {
    let table = KeyTable::defaults()
        .with(Act::CheckNow, Shortcut::parse("Cmd+K"))
        .with(Act::NextTab, Shortcut::parse("Cmd+Shift+K"));
    let pressed = |modifiers: Modifiers| acts_pressed(&table, modifiers, Key::K);
    assert_eq!(
        pressed(Modifiers::COMMAND | Modifiers::SHIFT),
        [Act::NextTab]
    );
    assert_eq!(pressed(Modifiers::COMMAND), [Act::CheckNow]);
}

#[test]
fn a_key_with_cmd_and_ctrl_runs_before_the_one_with_cmd_or_ctrl() {
    let table = KeyTable::defaults_on(OperatingSystem::Mac)
        .with(Act::Tab(1), Shortcut::parse("Ctrl+R"))
        .with(Act::Tab(2), Shortcut::parse("Cmd+Ctrl+R"));
    let cmd_ctrl_r = Modifiers {
        mac_cmd: true,
        command: true,
        ctrl: true,
        ..Modifiers::NONE
    };
    let cmd_r = Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    };
    assert_eq!(
        acts_pressed(&table, cmd_ctrl_r, Key::R),
        [Act::Tab(2)],
        "Cmd+Ctrl+R runs Show view or tool 2, not Check now (Cmd+R) or Show view or tool 1 (Ctrl+R), which come first in the table"
    );
    assert_eq!(
        acts_pressed(&table, cmd_r, Key::R),
        [Act::CheckNow],
        "Cmd+R runs Check now alone"
    );
    assert_eq!(
        acts_pressed(&table, Modifiers::CTRL, Key::R),
        [Act::Tab(1)],
        "Ctrl+R runs Show view or tool 1 alone"
    );
}

#[test]
fn a_recorded_key_is_kept_once_and_runs_its_action() {
    let mut world = open("recorded.json", &[], Ok(kept_ok()));
    world.record("Check now", Modifiers::COMMAND, Key::K);
    assert_eq!(
        world.keeps(),
        [kept(&[("check-now", "Cmd+K")])],
        "prw is asked once, with the one changed key"
    );
    assert_eq!(
        world
            .harness
            .state()
            .state
            .settings
            .keys
            .table
            .key_of(Act::CheckNow),
        Shortcut::parse("Cmd+K"),
        "the table takes the key when prw has kept it"
    );
    assert_eq!(world.checks(), 0, "recording runs nothing");

    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::K);
    world.harness.run_steps(3);
    assert_eq!(world.checks(), 1, "the new key runs Check now");
    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::R);
    world.harness.run_steps(3);
    assert_eq!(world.checks(), 1, "the old key runs nothing");
}

#[test]
fn a_key_held_by_another_action_is_found_before_it_is_saved() {
    let mut world = open("held.json", &[], Ok(kept_ok()));
    world.record("Next view or tool", Modifiers::COMMAND, Key::R);
    assert!(world.keeps().is_empty(), "nothing is kept before Move");
    assert!(
        world
            .harness
            .query_by_label_contains("is the key of Check now.")
            .is_some(),
        "the question names the action that holds the key"
    );

    world.click("Cancel");
    assert!(world.keeps().is_empty(), "Cancel keeps nothing");
    assert!(world
        .harness
        .query_by_label_contains("is the key of")
        .is_none());

    world.record("Next view or tool", Modifiers::COMMAND, Key::R);
    world.click("Move it here");
    assert_eq!(
        world.keeps(),
        [kept(&[("check-now", ""), ("next-tab", "Cmd+R")])],
        "after Move, one keep: the key goes to Next view or tool and Check now has none"
    );
    let table = &world.harness.state().state.settings.keys.table;
    assert_eq!(table.key_of(Act::CheckNow), None);
    assert_eq!(table.key_of(Act::NextTab), Shortcut::parse("Cmd+R"));
}

#[test]
fn reset_a_row_and_reset_all() {
    let mut world = open(
        "reset.json",
        &[("check-now", "Cmd+K"), ("next-tab", "Cmd+J")],
        Ok(kept_ok()),
    );
    world.click("Reset Check now");
    assert_eq!(
        world.keeps(),
        [kept(&[("next-tab", "Cmd+J")])],
        "a row's Reset sends the map without that row"
    );

    world.click("Reset all to default");
    assert_eq!(
        world.keeps(),
        [kept(&[("next-tab", "Cmd+J")]), kept(&[])],
        "Reset all sends no changed key"
    );
    assert!(
        world
            .harness
            .query_by_label_contains("Reset Next view or tool")
            .is_none(),
        "a row that is back on its default has no Reset"
    );
}

#[test]
fn reset_all_waits_while_every_key_is_the_default() {
    let mut world = open("reset-none.json", &[], Ok(kept_ok()));
    world.click("Reset all to default");
    assert!(world.keeps().is_empty(), "nothing to put back");
}

#[test]
fn reset_asks_first_when_another_action_holds_the_default() {
    let mut world = open(
        "reset-held.json",
        &[("check-now", ""), ("next-tab", "Cmd+R")],
        Ok(kept_ok()),
    );
    world.click("Reset Check now");
    assert!(
        world.keeps().is_empty(),
        "Next view or tool holds Cmd+R: it asks"
    );
    assert!(world
        .harness
        .query_by_label_contains("is the key of Next view or tool.")
        .is_some());
    world.click("Move it here");
    assert_eq!(world.keeps(), [kept(&[("next-tab", "")])]);
}

#[test]
fn no_action_runs_while_recording() {
    let mut world = open("recording.json", &[], Ok(kept_ok()));
    world.record("Next view or tool", Modifiers::COMMAND, Key::R);
    assert_eq!(world.checks(), 0, "Cmd+R was recorded, it did not check");

    world.record("Check now", Modifiers::COMMAND, Key::Num8);
    assert!(
        !shown(world.harness.state(), Pane::Logs),
        "Cmd+8 was recorded, it did not show Logs"
    );
    assert!(
        world.keeps().is_empty(),
        "Show view or tool 5 holds Cmd+5: it asks"
    );
}

#[test]
fn the_window_reads_the_keys_once_at_start() {
    let world = open("once.json", &[], Ok(kept_ok()));
    assert_eq!(world.reads.load(Ordering::SeqCst), 1);
}

#[test]
fn a_key_without_cmd_ctrl_or_alt_says_so_and_goes_on_recording() {
    let mut world = open("needs.json", &[], Ok(kept_ok()));
    world.record("Check now", Modifiers::NONE, Key::K);
    assert!(
        world
            .harness
            .query_by_label("A key needs Cmd, Ctrl or Alt.")
            .is_some(),
        "it says what a key needs"
    );
    assert_eq!(world.keeps(), []);

    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::K);
    world.harness.run_steps(3);
    assert_eq!(
        world.keeps(),
        [kept(&[("check-now", "Cmd+K")])],
        "it was still recording"
    );

    world.record("Check now", Modifiers::NONE, Key::Escape);
    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::K);
    world.harness.run_steps(3);
    assert_eq!(
        world.checks(),
        1,
        "Escape stopped recording: the key runs its action again"
    );
}

#[test]
fn a_refusal_shows_under_the_title_and_the_table_stays() {
    let rule = "`Cmd+K` is on check-now and next-tab.";
    let mut world = open("refused.json", &[], Err(rule.into()));
    world.record("Check now", Modifiers::COMMAND, Key::K);
    assert!(
        world.harness.query_by_label(rule).is_some(),
        "the rule is shown"
    );
    assert_eq!(
        world.harness.state().state.settings.keys.table,
        KeyTable::defaults(),
        "the table stays as last read"
    );
    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::R);
    world.harness.run_steps(3);
    assert_eq!(world.checks(), 1, "the default key still works");
}

#[test]
fn a_click_elsewhere_stops_recording() {
    let mut world = open("click-away.json", &[], Ok(kept_ok()));
    world.harness.get_by_label("Key of Check now").click();
    world.harness.run_steps(2);
    world
        .harness
        .get_by_role_and_label(egui::Role::Button, "Accounts")
        .click();
    world.harness.run_steps(3);
    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::R);
    world.harness.run_steps(3);
    assert_eq!(
        world.checks(),
        1,
        "the keys work again once the section is left"
    );
}

#[test]
fn a_recording_of_a_section_that_is_left_is_dropped() {
    let mut world = open("left.json", &[], Ok(kept_ok()));
    world.harness.get_by_label("Key of Check now").click();
    world.harness.run_steps(2);
    world.harness.state_mut().state.settings.section = Section::Accounts;
    world.harness.run_steps(3);
    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::R);
    world.harness.run_steps(3);
    assert_eq!(
        world.checks(),
        1,
        "no section draws the recording, so the keys work again"
    );
}

#[cfg(feature = "plus")]
#[test]
fn shortcuts_names_each_tab_target_and_follows_layout() {
    let mut world = open("tab-names.json", &[], Ok(kept_ok()));
    world.harness.state_mut().state.jira_signed_in = true;
    world.harness.run_steps(4);

    for expected in [
        "Show PR reviews",
        "Show My PRs",
        "Show My tickets",
        "Search everything",
        "Search PRs and tickets",
    ] {
        assert!(
            world.harness.query_by_label(expected).is_some(),
            "expected Shortcuts row {expected:?}"
        );
    }
    for n in 1..=3 {
        assert!(
            world
                .harness
                .query_by_label(&format!("Show view or tool {n}"))
                .is_none(),
            "generic label for tab {n} should be replaced"
        );
    }
    assert!(world.harness.query_by_label("Key of Show My PRs").is_some());

    world.record("Check now", Modifiers::COMMAND, Key::Num2);
    assert!(
        world
            .harness
            .query_by_label_contains("is the key of Show My PRs.")
            .is_some(),
        "conflict line names the target"
    );
    world.click("Cancel");

    world.harness.state_mut().state.jira_signed_in = false;
    world.harness.run_steps(4);
    assert!(world.harness.query_by_label("Show My tickets").is_none());
    let slot3 = prw_window::keys::TabNames::of(&world.harness.state().frame, false)
        .name(3)
        .expect("slot 3 has a tool");
    assert!(
        world
            .harness
            .query_by_label(&format!("Show {slot3}"))
            .is_some(),
        "slot 3 is named after its first tool ({slot3})"
    );

    let before = prw_window::keys::TabNames::of(&world.harness.state().frame, false);
    for slot in prw_window::slot::Slot::ALL {
        world.harness.state_mut().frame.slot_mut(slot).tools.clear();
    }
    world.harness.run_steps(4);
    assert!(
        world
            .harness
            .query_by_label("Show view or tool 9")
            .is_some(),
        "fewer than 9 targets keeps generic label for row 9"
    );
    if let Some(first_tool) = before.name(3) {
        assert!(
            world
                .harness
                .query_by_label(&format!("Show {first_tool}"))
                .is_none(),
            "removed tool is no longer named in Shortcuts"
        );
    }
}
