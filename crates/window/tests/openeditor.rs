use crate::common::watching::Watching;
use crate::common::{watching::Seen, Told};
use crate::settingsrepos::{
    has, kept, posts, press, press_nth, repos_window_tab, type_in, world, HeldPrw, ADDRESS,
};
use eframe::egui::{vec2, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::repostool::{PresetEditor, PresetWanted, ReposAct, ReposPressOutcome, ReposState};
use prw_window::settings::ReposTab;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

type Window = Harness<'static, App>;

const DISCARD: &str = "Discard them";
const NEW_GROUP: &str = "Your new group is not saved.";
const NEW_PRESET: &str = "Your new preset is not saved.";

fn field(window: &Window, name: &str) -> String {
    window
        .get_by_role_and_label(Role::TextInput, name)
        .value()
        .unwrap_or_default()
}

fn asks(window: &Window) -> bool {
    has(window, DISCARD)
}

fn groups(name: &str) -> Window {
    let (prw, _) = Watching::new();
    repos_window_tab(name, ReposTab::GroupsPresets, prw)
}

fn typed_new_group(name: &str) -> Window {
    let mut window = groups(name);
    press(&mut window, "+ Add group");
    type_in(&mut window, Role::TextInput, "Group name", "web");
    window
}

fn blank_preset() -> Value {
    json!({"heading": "New preset", "host": "github.com"})
}

struct Presets {
    window: Window,
    seen: Arc<Mutex<Seen>>,
}

impl Presets {
    fn typed(name: &str, next: &Value) -> Self {
        let mut presets = Self::opened(name, next);
        type_in(&mut presets.window, Role::TextInput, "Title", "Mobile");
        presets
    }

    fn opened(name: &str, next: &Value) -> Self {
        let (prw, seen) = Watching::new();
        let answer = |editor: &Value| kept(&json!({ "editor": editor }));
        let prw = prw.tool_post_answers(ADDRESS, vec![answer(&blank_preset()), answer(next)]);
        let mut window = repos_window_tab(name, ReposTab::GroupsPresets, prw);
        press(&mut window, "+ Add preset");
        Presets { window, seen }
    }

    fn reads(&self) -> Vec<String> {
        posts(&self.seen)
            .iter()
            .filter(|post| post["do"] == "preset.open")
            .map(|post| post["how"].as_str().unwrap().to_string())
            .collect()
    }
}

#[test]
fn a_typed_group_stands_and_a_question_shows_when_another_is_opened() {
    let mut window = typed_new_group("editor-group-asks.json");
    press(&mut window, "Edit");
    assert_eq!(field(&window, "Group name"), "web");
    assert!(has(&window, NEW_GROUP));
    assert!(has(&window, "ann, bob"), "the pressed group is still a row");
    assert!(asks(&window));
}

#[test]
fn discard_opens_the_group_that_was_pressed() {
    let mut window = typed_new_group("editor-group-discard.json");
    press(&mut window, "Edit");
    press(&mut window, DISCARD);
    assert_eq!(field(&window, "Group name"), "core");
    assert!(!asks(&window));
}

#[test]
fn cancel_of_the_question_keeps_the_typed_group() {
    let mut window = typed_new_group("editor-group-cancel.json");
    press(&mut window, "Edit");
    press_nth(&mut window, "Cancel", 1);
    assert_eq!(field(&window, "Group name"), "web");
    assert!(!asks(&window));
}

#[test]
fn an_unchanged_group_editor_is_replaced_without_a_question() {
    let mut window = groups("editor-group-unchanged.json");
    press(&mut window, "Edit");
    press(&mut window, "+ Add group");
    assert_eq!(field(&window, "Group name"), "");
    assert!(!asks(&window));
}

#[test]
fn a_login_typed_and_not_added_yet_counts_as_a_change_of_the_group() {
    let mut window = groups("editor-group-typing.json");
    press(&mut window, "Edit");
    let login = "Add a GitHub login to this group";
    type_in(&mut window, Role::TextInput, login, "cy");
    press(&mut window, "+ Add group");
    assert_eq!(field(&window, login), "cy");
    assert!(has(&window, "Your changes to core are not saved."));
}

#[test]
fn the_editors_own_cancel_forgets_the_waiting_press() {
    let mut window = typed_new_group("editor-group-own-cancel.json");
    press(&mut window, "Edit");
    press_nth(&mut window, "Cancel", 0);
    assert!(!has(&window, "Save group"), "no editor is open");
    press(&mut window, "+ Add group");
    assert!(!asks(&window));
}

#[test]
fn a_saved_group_closes_its_editor_and_forgets_the_waiting_press() {
    let mut window = typed_new_group("editor-group-saved.json");
    press(&mut window, "Edit");
    press(&mut window, "Save group");
    assert!(!has(&window, "Save group"), "no editor is open");
    press(&mut window, "+ Add group");
    assert!(!asks(&window));
}

#[test]
fn a_typed_preset_stands_and_nothing_is_read_until_the_question_is_answered() {
    let core = json!({"heading": "Edit Core", "was": "Core", "title": "Core"});
    let copy = json!({"heading": "New preset", "title": "Core copy"});
    for (link, at, how, next, title) in [
        ("Edit", 1, "edit", core, "Core"),
        ("Duplicate", 0, "copy", copy, "Core copy"),
    ] {
        let file = format!("editor-preset-{how}.json");
        let mut presets = Presets::typed(&file, &next);
        press_nth(&mut presets.window, link, at);
        assert_eq!(field(&presets.window, "Title"), "Mobile", "{link}");
        assert!(has(&presets.window, NEW_PRESET), "{link}");
        assert_eq!(presets.reads(), ["blank"], "{link}");

        press_nth(&mut presets.window, "Cancel", 1);
        assert_eq!(field(&presets.window, "Title"), "Mobile", "{link}");
        assert!(!asks(&presets.window), "{link}");
        assert_eq!(presets.reads(), ["blank"], "{link}");

        press_nth(&mut presets.window, link, at);
        press(&mut presets.window, DISCARD);
        assert_eq!(presets.reads(), ["blank", how], "{link}");
        assert_eq!(field(&presets.window, "Title"), title, "{link}");
        assert!(!asks(&presets.window), "{link}");
    }
}

#[test]
fn an_unchanged_preset_editor_is_replaced_without_a_question() {
    let core = json!({"heading": "Edit Core", "was": "Core", "title": "Core"});
    let mut presets = Presets::opened("editor-preset-unchanged.json", &core);
    press_nth(&mut presets.window, "Edit", 1);
    assert_eq!(presets.reads(), ["blank", "edit"]);
    assert_eq!(field(&presets.window, "Title"), "Core");
    assert!(!asks(&presets.window));
}

#[test]
fn the_question_is_brought_into_view_when_its_editor_is_off_screen() {
    let mut shown = world();
    let named = |n: usize| json!({"name": format!("team-{n}"), "logins": ["ann"], "repos": []});
    shown["groups"] = (0..30).map(named).collect();
    let (prw, _) = Watching::new();
    let told = Told {
        ok: true,
        body: shown,
    };
    let prw = prw.tool_read_answers(ADDRESS, vec![told]);
    let mut window = repos_window_tab("editor-in-view.json", ReposTab::GroupsPresets, prw);
    window.set_size(vec2(1100.0, 420.0));
    press(&mut window, "+ Add group");
    type_in(&mut window, Role::TextInput, "Group name", "web");
    window
        .get_all_by_label("Edit")
        .next()
        .unwrap()
        .scroll_to_me();
    window.run_steps(30);
    let screen = window.ctx.content_rect();
    let editor = window.get_by_label("Save group").rect();
    assert!(!screen.contains_rect(editor), "the editor is off screen");

    window.get_all_by_label("Edit").next().unwrap().click();
    window.run_steps(30);
    for words in [NEW_GROUP, DISCARD] {
        let rect = window.get_by_label(words).rect();
        assert!(screen.contains_rect(rect), "{words} at {rect:?}");
    }
}

fn preset(was: &str, title: &str) -> PresetEditor {
    PresetEditor {
        was: was.into(),
        title: title.into(),
        ..PresetEditor::default()
    }
}

fn read(title: &str) -> PresetWanted {
    PresetWanted::Read {
        how: "edit".into(),
        title: title.into(),
    }
}

fn answered(ok: bool, editor: Option<PresetEditor>) -> ReposPressOutcome {
    ReposPressOutcome {
        ok,
        editor,
        ..ReposPressOutcome::default()
    }
}

struct LateAnswer {
    state: ReposState,
    prw: HeldPrw,
}

impl LateAnswer {
    fn sent(key: &str, open: PresetEditor, act: ReposAct) -> Self {
        let mut late = LateAnswer {
            state: ReposState::default(),
            prw: HeldPrw::default(),
        };
        late.state.preset.open(open);
        late.state.send(key, act, &late.prw);
        late
    }

    fn reading_core() -> Self {
        let mut late = Self::sent(
            "preset open",
            preset("", ""),
            ReposAct::PresetOpen {
                how: "edit".into(),
                title: "Core".into(),
            },
        );
        late.type_title("Mobile");
        late
    }

    fn saving_core() -> Self {
        let editor = preset("Core", "Core two");
        let act = ReposAct::PresetSave {
            editor: editor.clone(),
        };
        Self::sent("preset save", editor, act)
    }

    fn type_title(&mut self, title: &str) {
        self.state.preset.now_mut().unwrap().title = title.into();
    }

    fn lands(&mut self, outcome: ReposPressOutcome) {
        self.prw.settle(outcome);
        self.state.poll(&self.prw);
    }

    fn title(&self) -> Option<&str> {
        self.state.preset.now().map(|open| open.title.as_str())
    }
}

#[test]
fn a_preset_read_that_answers_after_typing_began_asks_and_keeps_the_typed_words() {
    let mut late = LateAnswer::reading_core();
    late.lands(answered(true, Some(preset("Core", "Core"))));
    assert_eq!(late.title(), Some("Mobile"));
    assert!(late.state.preset.is_asking());
}

#[test]
fn a_preset_read_that_answers_under_an_open_question_does_not_change_what_discard_opens() {
    let mut late = LateAnswer::reading_core();
    assert_eq!(late.state.open_preset(read("Web")), None);
    late.lands(answered(true, Some(preset("Core", "Core"))));
    let wanted = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&wanted);
    let mut question = Harness::new_ui(move |ui| {
        if let Some(press) = late.state.preset.ask(ui) {
            *kept.lock().unwrap() = Some(press);
        }
    });
    question.get_by_label(DISCARD).click();
    question.run();
    let opened = wanted.lock().unwrap().take();
    assert!(
        matches!(opened, Some(PresetWanted::Read { title, .. }) if title == "Web"),
        "Discard opens the last press"
    );
}

#[test]
fn a_press_after_the_typed_words_were_taken_back_forgets_the_waiting_one() {
    let mut late = LateAnswer::reading_core();
    assert_eq!(late.state.open_preset(read("Web")), None);
    late.type_title("");
    assert!(late.state.open_preset(read("Core")).is_some());
    assert!(!late.state.preset.is_asking());
    late.lands(answered(true, Some(preset("Core", "Core"))));
    assert_eq!(late.title(), Some("Core"));
}

#[test]
fn a_late_save_answer_leaves_the_editor_opened_since_alone() {
    for ok in [true, false] {
        let mut late = LateAnswer::saving_core();
        late.state.preset.open(preset("Web", "Web"));
        late.type_title("Web two");
        late.lands(answered(ok, Some(preset("Core", "Core two"))));
        let web = preset("Web", "Web two");
        assert_eq!(late.state.preset.now(), Some(&web), "ok: {ok}");
    }
}

#[test]
fn a_refused_save_keeps_what_was_typed_since_and_takes_what_it_must_save_over() {
    let mut late = LateAnswer::saving_core();
    late.state.preset.now_mut().unwrap().base = "old".into();
    late.type_title("Core three");
    late.lands(answered(false, Some(preset("", "Core two"))));
    assert_eq!(late.state.preset.now(), Some(&preset("", "Core three")));
}
