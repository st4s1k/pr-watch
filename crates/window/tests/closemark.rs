use crate::common;

use common::watching::{fields_world, usage_world, window, window_sized, Watching};
use eframe::egui::{vec2, Key, Modifiers, Rect, Role};
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::fields::Fields;
use prw_window::pane::Pane;
use prw_window::settings::Section;

type Window = Harness<'static, App>;

const STEP: f32 = 20.0;
const MOST_STEPS: usize = 400;

fn settings(name: &str, section: Section, width: f32) -> Window {
    let mut harness = window_sized(name, Watching::new().0, vec2(width, 600.0));
    harness.state_mut().open_setting(section);
    harness.run_steps(8);
    harness
}

fn usage(name: &str, prw: Watching) -> Window {
    let mut answer = usage_world();
    answer.providers.agy = true;
    let mut other = answer.sources[0].clone();
    other.id = "agy-gemini".into();
    other.name = "Antigravity Gemini".into();
    answer.sources.push(other);
    let mut harness = window(name, prw.usage_answers(vec![Ok(answer)]));
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(8);
    harness
}

fn welcome(name: &str) -> Window {
    let mut harness = crate::welcome::all_missing(name);
    harness.set_size(vec2(700.0, 320.0));
    harness.run_steps(8);
    harness
}

fn close_mark(harness: &Window) -> Rect {
    harness.get_by_role_and_label(Role::Button, "Close").rect()
}

fn pressable(harness: &Window, modal: Rect) -> Vec<Rect> {
    let mark = close_mark(harness);
    harness.ctx.viewport(|viewport| {
        let widgets = &viewport.prev_pass.widgets;
        let (_, dialog) = widgets
            .layers()
            .find(|(_, all)| all.iter().any(|one| one.rect == mark))
            .expect("the dialog's layer");
        dialog
            .iter()
            .filter(|one| one.enabled && one.sense.senses_click() && one.rect != mark)
            .map(|one| one.interact_rect)
            .filter(|rect| rect.is_positive() && !rect.contains_rect(modal))
            .collect()
    })
}

fn at_each_step(harness: &mut Window, pane: Pane, mut look: impl FnMut(&Window, &[Rect])) {
    let modal = harness.state().pane_rect(pane).expect("the open dialog");
    let mut before = pressable(harness, modal);
    look(harness, &before);
    for step in 0..MOST_STEPS {
        common::wheel(harness, modal.center(), -STEP);
        let now = pressable(harness, modal);
        look(harness, &now);
        if now == before {
            assert!(step > 1, "{pane:?} has too few rows to scroll");
            return;
        }
        before = now;
    }
    panic!("{pane:?} still scrolls after {MOST_STEPS} steps");
}

fn to_the_end(harness: &mut Window, pane: Pane) {
    at_each_step(harness, pane, |_, _| {});
}

fn nothing_scrolls_under_the_mark(name: &str, pane: Pane, mut harness: Window) {
    let mark = close_mark(&harness);
    at_each_step(&mut harness, pane, |_, presses| {
        let under: Vec<&Rect> = presses.iter().filter(|one| one.intersects(mark)).collect();
        assert!(under.is_empty(), "{name}: {under:?} under Close {mark:?}");
    });
}

#[test]
fn nothing_you_can_press_scrolls_under_the_close_mark() {
    let rules = crate::rulestable::rules_page("closemark-rules", 1100.0);
    nothing_scrolls_under_the_mark("Rules", Pane::Settings, rules);
    let claude = settings("closemark-claude.json", Section::Claude, 1100.0);
    nothing_scrolls_under_the_mark("Claude Code", Pane::Settings, claude);
    let narrow = settings("closemark-narrow.json", Section::Claude, 480.0);
    nothing_scrolls_under_the_mark("narrow Claude Code", Pane::Settings, narrow);
    let usage = usage("closemark-usage.json", Watching::new().0);
    nothing_scrolls_under_the_mark("Usage", Pane::Usage, usage);
    let welcome = welcome("closemark-welcome.json");
    nothing_scrolls_under_the_mark("Welcome", Pane::Welcome, welcome);
}

#[test]
fn search_settings_stays_on_screen_and_finds_after_a_scroll() {
    let (prw, seen) = Watching::new();
    let mut harness = window_sized("closemark-find.json", prw, vec2(1100.0, 600.0));
    harness.state_mut().open_setting(Section::Claude);
    harness.run_steps(8);
    let find = |harness: &Window| {
        harness
            .get_by_role_and_label(Role::SearchInput, "Search settings")
            .rect()
    };
    let start = find(&harness);
    to_the_end(&mut harness, Pane::Settings);
    assert_eq!(find(&harness), start);

    let field = harness.get_by_role_and_label(Role::SearchInput, "Search settings");
    field.click();
    field.type_text("merge");
    harness.run_steps(6);
    assert_eq!(
        seen.lock().unwrap().finds.last().map(String::as_str),
        Some("merge")
    );
}

#[test]
fn found_settings_start_at_the_top_and_a_cleared_search_goes_back() {
    let nothing: Fields =
        serde_json::from_str(r#"{"sections": {}}"#).expect("an answer with no setting");
    let answers = vec![
        Ok(fields_world()),
        Ok(fields_world()),
        Ok(nothing),
        Ok(fields_world()),
    ];
    let prw = Watching::new().0.field_answers(answers);
    let mut harness = window_sized("closemark-top.json", prw, vec2(1100.0, 400.0));
    harness.state_mut().open_setting(Section::Claude);
    harness.run_steps(8);
    let page_top = |harness: &Window| harness.get_by_label(Section::Claude.about()).rect().top();
    let start = page_top(&harness);
    to_the_end(&mut harness, Pane::Settings);
    let scrolled = page_top(&harness);
    assert!(scrolled < start - STEP, "{scrolled} from {start}");

    let field = harness.get_by_role_and_label(Role::SearchInput, "Search settings");
    field.click();
    field.type_text("m");
    harness.run_steps(6);
    assert_eq!(page_top(&harness), start, "a long found list");
    harness
        .get_by_role_and_label(Role::SearchInput, "Search settings")
        .type_text("zebra");
    harness.run_steps(6);
    assert_eq!(page_top(&harness), start, "nothing found");
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.key_press(Key::Backspace);
    harness.run_steps(8);
    assert_eq!(page_top(&harness), scrolled, "the search is cleared");
}

#[test]
fn refresh_usage_stays_after_a_scroll_and_reads_once() {
    let (prw, seen) = Watching::new();
    let mut harness = usage("closemark-refresh.json", prw);
    let start = harness.get_by_label("Refresh Usage").rect();
    to_the_end(&mut harness, Pane::Usage);
    assert_eq!(harness.get_by_label("Refresh Usage").rect(), start);

    let before = seen.lock().unwrap().usage;
    harness.get_by_label("Refresh Usage").click();
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().usage, before + 1);
}

#[test]
fn a_narrow_settings_page_keeps_its_back_link_then_the_field_above_the_rows() {
    let mut harness = settings("closemark-order.json", Section::Claude, 480.0);
    at_each_step(&mut harness, Pane::Settings, |harness, presses| {
        let back = harness.get_by_label("\u{2039} Settings").rect();
        let field = harness
            .get_by_role_and_label(Role::SearchInput, "Search settings")
            .rect();
        assert!(back.bottom() <= field.top(), "{back:?} above {field:?}");
        for row in presses {
            assert!(
                *row == back || *row == field || row.top() >= field.bottom(),
                "{row:?} is above the end of {field:?}"
            );
        }
    });
}
