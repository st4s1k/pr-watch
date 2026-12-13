use crate::common;

use common::watching::{usage_world, window, Seen, Watching};
use eframe::egui::{epaint::Shape, Key, Rect, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::usage::{ChartView, UsageMark};
use std::sync::{Arc, Mutex};

fn usage_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(6);
    harness
}

fn reads(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().usage
}

fn saved(seen: &Arc<Mutex<Seen>>) -> Vec<(String, String)> {
    seen.lock().unwrap().settings.clone()
}

fn pair(key: &str, value: &str) -> (String, String) {
    (key.to_string(), value.to_string())
}

fn open_advanced(harness: &mut Harness<'static, App>) {
    harness.get_by_label("Advanced").scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label("Advanced").click();
    harness.run_steps(3);
}

fn reach<'a>(
    harness: &'a mut Harness<'static, App>,
    role: Role,
    name: &'a str,
) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(role, name).scroll_to_me();
    harness.run_steps(3);
    harness.get_by_role_and_label(role, name)
}

fn pick(harness: &mut Harness<'static, App>, name: &str, words: &str) {
    reach(harness, Role::ComboBox, name).click();
    harness.run_steps(3);
    harness.get_by_label(words).click();
    harness.run_steps(4);
}

#[test]
fn a_limit_list_has_its_none_word_first_then_each_choice_in_percent() {
    let limits = usage_world().limits;
    assert_eq!(
        limits.share_words,
        ["No limit", "5 %", "10 %", "20 %", "30 %", "50 %"]
    );
    assert_eq!(limits.stop_words, ["Off", "70 %", "80 %", "90 %"]);
}

#[test]
fn the_world_parses_into_limits_with_their_choices_the_sessions_and_the_chart_of_each_view() {
    let answer = usage_world();
    assert!(answer.ok && answer.read);
    let limits = &answer.limits;
    assert_eq!(
        (
            limits.week,
            limits.window,
            limits.stop_week,
            limits.stop_window
        ),
        (Some(20.0), Some(10.0), Some(90.0), Some(90.0))
    );
    assert!(limits.resume);
    assert_eq!(limits.gap, Some(2.4));
    assert_eq!(limits.shares, [5, 10, 20, 30, 50]);
    assert_eq!(limits.stops, [70, 80, 90]);
    let labels: Vec<&str> = answer.kinds.iter().map(|k| k.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Reviews", "Planning a ticket", "Building a ticket"]
    );
    let chart = answer.chart.expect("the chart");
    let (week, day) = (&chart.week, &chart.day);
    assert_eq!((week.name.as_str(), day.name.as_str()), ("Week", "Day"));
    assert_eq!(week.now, Some([23.1, 6.4]));
    assert_eq!(week.rings.len(), 3);
    assert!(week.resume.is_some() && week.out.is_none() && week.catch.is_none());
    assert_eq!(day.yticks, [2.0, 4.0, 6.0, 8.0, 10.0]);
    assert_eq!(day.texts.len(), 1);
}

#[test]
fn a_chart_with_no_week_budget_is_null_and_the_marks_of_a_week_that_runs_out_parse() {
    let mut text: serde_json::Value = serde_json::from_str(common::watching::USAGE_WORLD).unwrap();
    text["chart"] = serde_json::Value::Null;
    text["failed"] = serde_json::json!("the plan did not answer");
    let answer = prw_window::usage::UsageAnswer::parse(&text.to_string()).unwrap();
    assert!(answer.chart.is_none(), "a null chart reads as none");
    assert_eq!(answer.failed.as_deref(), Some("the plan did not answer"));
    let mark: UsageMark =
        serde_json::from_str(r#"{"x": 88.5, "time": "Sat 21:10"}"#).expect("a mark");
    assert_eq!(
        (mark.x, mark.y, mark.time.as_str()),
        (88.5, None, "Sat 21:10")
    );
}

#[test]
fn the_pane_draws_the_lines_the_sessions_and_the_controls_prw_gave() {
    let (prw, _) = Watching::new();
    let harness = usage_window("usage-draws.json", prw);
    let answer = usage_world();
    for line in &answer.lines {
        harness.get_by_label(line);
    }
    harness.get_by_label(&answer.head);
    harness.get_by_label(&answer.spend);
    for kind in &answer.kinds {
        harness.get_by_label(&kind.label);
        harness.get_by_label(&kind.facts);
        harness.get_by_label(&kind.share);
    }
    harness.get_by_role_and_label(Role::CheckBox, "Read my plan's usage");
    for name in [
        "PR Watch may use, 5-hour window",
        "PR Watch may use, week",
        "Stop PR Watch at, 5-hour window",
        "Stop PR Watch at, week",
        "Chart view",
    ] {
        harness.get_by_role_and_label(Role::ComboBox, name);
    }
    harness.get_by_label("Budget line");
    harness.get_by_label("Goes on at");
    harness.get_by_label("Use so far");
}

#[test]
fn the_limits_show_what_prw_gave_and_the_gap_its_number() {
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-limits.json", prw);
    open_advanced(&mut harness);
    let value = |name: &str| {
        harness
            .get_by_role_and_label(Role::ComboBox, name)
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .clone()
    };
    assert_eq!(value("PR Watch may use, 5-hour window"), "10 %");
    assert_eq!(value("PR Watch may use, week"), "20 %");
    assert_eq!(value("Stop PR Watch at, 5-hour window"), "90 %");
    assert_eq!(value("Stop PR Watch at, week"), "90 %");
    let gap = harness.get_by_role_and_label(Role::TextInput, "Gap");
    assert_eq!(gap.accesskit_node().value().as_deref(), Some("2.4"));
}

#[test]
fn usage_is_read_as_the_pane_comes_on_screen_and_refresh_reads_once() {
    let (prw, seen) = Watching::new();
    let mut harness = window("usage-reads.json", prw);
    assert_eq!(reads(&seen), 0, "nothing reads it while it is out of sight");
    harness.state_mut().focus_pane(Pane::Usage);
    harness.run_steps(4);
    assert_eq!(reads(&seen), 1, "the pane as it comes on screen");
    harness.run_steps(4);
    assert_eq!(reads(&seen), 1, "not again while it stays");
    harness.get_by_label("Refresh Usage").click();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 2, "Refresh reads once");
}

#[test]
fn a_failed_read_keeps_the_answer_and_says_why() {
    let (prw, seen) = Watching::new();
    let prw = prw.usage_answers(vec![
        Ok(usage_world()),
        Err("prw serve is not running".into()),
    ]);
    let mut harness = usage_window("usage-failed.json", prw);
    harness.get_by_label("Refresh Usage").click();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 2);
    harness.get_by_label("Usage did not answer: prw serve is not running");
    harness.get_by_label(&usage_world().lines[0]);
}

#[test]
fn a_plan_that_cannot_be_read_says_why_in_amber_and_keeps_the_sessions() {
    let mut answer = usage_world();
    answer.failed = Some("The plan did not answer since 14:30: 401".into());
    answer.chart = None;
    let (prw, _) = Watching::new();
    let harness = usage_window(
        "usage-plan-failed.json",
        prw.usage_answers(vec![Ok(answer)]),
    );
    harness.get_by_label("The plan did not answer since 14:30: 401");
    harness.get_by_label("Reviews");
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "Chart view")
            .is_none(),
        "no chart while prw gave none"
    );
}

#[test]
fn an_answer_prw_could_not_work_out_says_so_and_draws_no_controls() {
    let mut answer = usage_world();
    answer.ok = false;
    answer.message = "the usage read did not finish".into();
    let (prw, _) = Watching::new();
    let harness = usage_window("usage-not-ok.json", prw.usage_answers(vec![Ok(answer)]));
    harness.get_by_label("the usage read did not finish");
    assert!(harness
        .query_by_role_and_label(Role::CheckBox, "Read my plan's usage")
        .is_none());
}

#[test]
fn the_read_switch_saves_usage_read_and_shows_the_press_before_prw_answers() {
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-read-off.json", prw);
    harness
        .get_by_role_and_label(Role::CheckBox, "Read my plan's usage")
        .click();
    harness.run_steps(1);
    assert_eq!(saved(&seen), [pair("usage.read", "false")]);
    let before = reads(&seen);
    harness.run_steps(6);
    assert!(reads(&seen) > before, "the answer reads Usage again");
}

#[test]
fn with_the_read_off_the_limits_are_greyed_and_send_nothing() {
    let mut answer = usage_world();
    answer.read = false;
    answer.chart = None;
    answer.kinds.clear();
    answer.lines = vec!["Turn on the read to see your plan and this in %.".into()];
    let (prw, seen) = Watching::new();
    let mut harness = usage_window(
        "usage-read-off-greyed.json",
        prw.usage_answers(vec![Ok(answer)]),
    );
    let week = harness.get_by_role_and_label(Role::ComboBox, "PR Watch may use, week");
    assert!(
        week.accesskit_node().is_disabled(),
        "the budget waits for the read"
    );
    week.click();
    harness.run_steps(3);
    assert_eq!(saved(&seen), []);
    harness
        .get_by_role_and_label(Role::CheckBox, "Read my plan's usage")
        .click();
    harness.run_steps(1);
    assert_eq!(saved(&seen), [pair("usage.read", "true")]);
}

#[test]
fn each_list_saves_its_key_with_the_number_picked_and_none_clears_it() {
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-picks.json", prw);
    pick(&mut harness, "PR Watch may use, week", "30 %");
    pick(&mut harness, "PR Watch may use, 5-hour window", "No limit");
    pick(&mut harness, "Stop PR Watch at, week", "80 %");
    pick(&mut harness, "Stop PR Watch at, 5-hour window", "Off");
    assert_eq!(
        saved(&seen),
        [
            pair("usage.week", "30"),
            pair("usage.window", ""),
            pair("usage.stop_week", "80"),
            pair("usage.stop_window", ""),
        ]
    );
}

#[test]
fn a_list_shows_what_was_picked_until_prw_answers_and_a_refused_one_says_its_rule() {
    let (prw, _) = Watching::new();
    let prw = prw.setting_answers(vec![Err("70, 80 or 90 %, or empty for off".into())]);
    let mut harness = usage_window("usage-refused.json", prw);
    pick(&mut harness, "Stop PR Watch at, week", "70 %");
    harness.get_by_label("70, 80 or 90 %, or empty for off");
    let face = harness
        .get_by_role_and_label(Role::ComboBox, "Stop PR Watch at, week")
        .accesskit_node()
        .value()
        .unwrap_or_default()
        .clone();
    assert_eq!(face, "90 %", "a refused limit shows the saved one again");
}

#[test]
fn the_resume_switch_saves_usage_resume() {
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-resume.json", prw);
    open_advanced(&mut harness);
    reach(&mut harness, Role::CheckBox, "Resume").click();
    harness.run_steps(2);
    assert_eq!(saved(&seen), [pair("usage.resume", "false")]);
}

#[test]
fn the_gap_saves_when_it_is_left_with_a_new_number_and_not_while_it_is_typed_or_when_unchanged() {
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-gap.json", prw);
    open_advanced(&mut harness);
    reach(&mut harness, Role::TextInput, "Gap").click();
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert!(saved(&seen).is_empty(), "left as it was: nothing to save");
    reach(&mut harness, Role::TextInput, "Gap").click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::TextInput, "Gap")
        .type_text("5");
    harness.run_steps(3);
    assert!(saved(&seen).is_empty(), "typing sends nothing");
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert_eq!(saved(&seen), [pair("usage.gap", "2.45")]);
}

#[test]
fn the_gap_is_greyed_while_the_resume_row_is_off() {
    let mut answer = usage_world();
    answer.limits.resume = false;
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-gap-off.json", prw.usage_answers(vec![Ok(answer)]));
    open_advanced(&mut harness);
    let gap = harness.get_by_role_and_label(Role::TextInput, "Gap");
    assert!(gap.accesskit_node().is_disabled());
}

#[test]
fn the_chart_has_a_week_and_a_day_and_the_day_says_its_words() {
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-views.json", prw);
    assert_eq!(harness.state().state.usage.view, ChartView::Week);
    let day = &usage_world().chart.unwrap().day;
    assert!(harness.query_by_label(&day.texts[0]).is_none());
    pick(&mut harness, "Chart view", "Day");
    assert_eq!(harness.state().state.usage.view, ChartView::Day);
    harness.get_by_label(&day.texts[0]);
}

#[test]
fn a_week_that_runs_out_says_so_in_red_words_under_the_picture() {
    let mut answer = usage_world();
    let chart = answer.chart.as_mut().unwrap();
    chart.week.out = Some(UsageMark {
        x: 88.0,
        y: None,
        time: "Sat 21:10".into(),
    });
    chart.week.texts = vec!["runs out · Sat 21:10 · at its usual pace, 4 % an hour".into()];
    let (prw, _) = Watching::new();
    let harness = usage_window("usage-runs-out.json", prw.usage_answers(vec![Ok(answer)]));
    harness.get_by_label("runs out · Sat 21:10 · at its usual pace, 4 % an hour");
}

fn painted(harness: &Harness<'static, App>, words: &str) -> Vec<Rect> {
    harness
        .output()
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == words => Some(text.visual_bounding_rect()),
            _ => None,
        })
        .collect()
}

fn apart(harness: &Harness<'static, App>, floor: &str, first: &str) {
    let (floors, firsts) = (painted(harness, floor), painted(harness, first));
    assert!(!floors.is_empty(), "{floor} is painted");
    assert!(!firsts.is_empty(), "{first} is painted");
    for a in &floors {
        for b in &firsts {
            assert!(!a.intersects(*b), "{floor} {a:?} sits over {first} {b:?}");
        }
    }
}

#[test]
fn the_floor_label_stays_and_clears_the_first_tick_in_week_and_day() {
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-floor.json", prw);
    harness
        .get_by_role_and_label(Role::ComboBox, "Chart view")
        .scroll_to_me();
    harness.run_steps(3);
    apart(&harness, "0 %", "Sun");
    pick(&mut harness, "Chart view", "Day");
    apart(&harness, "2 %", "00");
}

#[test]
fn usage_pane_drops_its_duplicate_heading_and_keeps_refresh_on_the_first_row() {
    let (prw, _) = Watching::new();
    let harness = usage_window("usage-no-heading.json", prw);
    assert!(
        painted(&harness, "Usage").is_empty(),
        "the pane does not repeat the window's Usage title"
    );
    let first = harness
        .get_by_label(
            "How much of your Claude plan PR Watch uses. Your own sessions are never held.",
        )
        .rect();
    let refresh = harness.get_by_label("Refresh Usage").rect();
    assert!(
        (refresh.center().y - first.center().y).abs() < 20.0,
        "Refresh sits on the first row: first {first:?}, refresh {refresh:?}"
    );
}
