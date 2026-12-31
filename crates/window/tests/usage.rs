use crate::common;

use common::watching::{usage_world, window, Seen, Watching};
use eframe::egui::{epaint::Shape, Key, Rect, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::usage::Mark;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::usage::{ChartView, UsageSource};
use std::sync::{Arc, Mutex};

struct SlowSave {
    value: String,
    send: std::sync::mpsc::Sender<Result<String, String>>,
}

#[derive(Default)]
struct SlowSaves {
    saves: Mutex<Vec<SlowSave>>,
}

impl prw_window::prw::Prw for SlowSaves {
    fn set_setting(
        &self,
        _key: String,
        value: String,
    ) -> std::sync::mpsc::Receiver<Result<String, String>> {
        let (send, receive) = std::sync::mpsc::channel();
        self.saves.lock().unwrap().push(SlowSave { value, send });
        receive
    }
}

#[test]
fn a_second_step_on_a_limit_while_the_first_still_saves_is_saved_after_it() {
    let prw = SlowSaves::default();
    let mut state = prw_window::usage::UsageState::default();
    let points = prw_window::usage::UsageKey::Points;
    state.save(points, "1".into(), &prw);
    state.save(points, "2".into(), &prw);
    let first = prw.saves.lock().unwrap()[0].send.clone();
    first.send(Ok("Saved.".into())).unwrap();
    state.poll(&prw);
    state.poll(&prw);
    let sent: Vec<String> = prw
        .saves
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.value.clone())
        .collect();
    assert_eq!(
        sent,
        ["1", "2"],
        "the second step is sent once the first lands"
    );
}

#[test]
fn three_steps_while_the_first_saves_send_first_and_newest() {
    let prw = SlowSaves::default();
    let mut state = prw_window::usage::UsageState::default();
    let points = prw_window::usage::UsageKey::Points;
    state.save(points, "1".into(), &prw);
    state.save(points, "2".into(), &prw);
    state.save(points, "3".into(), &prw);
    assert_eq!(state.shown(points), Some("3"));
    assert!(state.is_reading());
    let first = prw.saves.lock().unwrap()[0].send.clone();
    first.send(Ok("Saved.".into())).unwrap();
    state.poll(&prw);
    assert!(state.is_reading(), "the newest value is still saving");
    let second = prw.saves.lock().unwrap()[1].send.clone();
    second.send(Ok("Saved.".into())).unwrap();
    state.poll(&prw);
    state.poll(&prw);
    let sent: Vec<String> = prw
        .saves
        .lock()
        .unwrap()
        .iter()
        .map(|s| s.value.clone())
        .collect();
    assert_eq!(sent, ["1", "3"]);
}

#[test]
fn refused_queued_save_shows_refusal() {
    let prw = SlowSaves::default();
    let mut state = prw_window::usage::UsageState::default();
    let gap = prw_window::usage::UsageKey::Gap;
    state.save(gap, "3".into(), &prw);
    state.save(gap, "4".into(), &prw);
    let first = prw.saves.lock().unwrap()[0].send.clone();
    first.send(Ok("Saved.".into())).unwrap();
    state.poll(&prw);
    let second = prw.saves.lock().unwrap()[1].send.clone();
    second.send(Err("Must be 3 or less".into())).unwrap();
    state.poll(&prw);
    assert_eq!(state.shown(gap), None);
    assert_eq!(
        state.refusals.get(&gap).map(String::as_str),
        Some("Must be 3 or less")
    );
}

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
    harness.get_by_role_and_label(Role::Button, words).click();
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
fn the_world_parses_into_limits_with_their_choices_and_sources() {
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
    assert_eq!(limits.mode, "calendar");
    assert!(!limits.follow_line);
    assert_eq!(limits.points, 10.0);
    assert_eq!(limits.pause_start, 2.0);
    assert_eq!(limits.corner, 1.0);
    assert!(limits.resume);
    assert_eq!(limits.gap, Some(2.4));
    assert_eq!(answer.sources.len(), 1);
    let src = &answer.sources[0];
    assert_eq!(src.id, "claude");
    assert_eq!(src.days.len(), 2);
    assert!(src.five_hour.is_some());
    let labels: Vec<&str> = answer.kinds.iter().map(|k| k.label.as_str()).collect();
    assert_eq!(
        labels,
        ["Reviews", "Planning a ticket", "Building a ticket"]
    );
}

#[test]
fn the_pane_draws_the_kpis_the_charts_and_the_pace_gate_controls() {
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-draws.json", prw);
    let answer = usage_world();
    harness.get_by_label("Claude subscription");
    assert!(!harness
        .query_all_by_label("5-hour window")
        .collect::<Vec<_>>()
        .is_empty());
    harness.get_by_label("This week");
    assert!(harness.query_all_by_label("Calendar").next().is_some());
    harness.get_by_label("Runs out");
    harness.get_by_label("37.0 %");
    reach(&mut harness, Role::Link, "Model per review ›");
    harness.get_by_label(&answer.spend);
    for kind in &answer.kinds {
        harness.get_by_label(&kind.label);
        harness.get_by_label(&kind.facts);
        harness.get_by_label(&kind.share);
    }
    harness.get_by_role_and_label(Role::Switch, "Read my plan's usage");
    harness.get_by_role_and_label(Role::Switch, "Follow the week's line");
    harness.get_by_role_and_label(Role::Button, "Week");
    harness.get_by_role_and_label(Role::Button, "Day");
    harness.get_by_role_and_label(Role::Button, "5h");
    for name in [
        "PR Watch may use",
        "Spend until",
        "Stop PR Watch at, 5-hour window",
        "Stop PR Watch at, week",
    ] {
        reach(&mut harness, Role::ComboBox, name);
    }
    for name in ["Ahead at most", "Pause from", "Spend now"] {
        harness.get_by_role_and_label(Role::SpinButton, name);
    }
    harness.get_by_role_and_label(Role::Slider, "Corner");
}

#[test]
fn the_limits_show_what_prw_gave_and_the_gap_its_number() {
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-limits.json", prw);
    let value = |harness: &mut Harness<'static, App>, name: &str| {
        reach(harness, Role::ComboBox, name)
            .accesskit_node()
            .value()
            .unwrap_or_default()
            .clone()
    };
    assert_eq!(value(&mut harness, "PR Watch may use"), "Calendar");
    assert_eq!(
        value(&mut harness, "Stop PR Watch at, 5-hour window"),
        "90 %"
    );
    assert_eq!(value(&mut harness, "Stop PR Watch at, week"), "90 %");
    let gap = reach(&mut harness, Role::SpinButton, "Gap");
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
    harness.get_by_label("Claude subscription");
}

#[test]
fn a_plan_that_cannot_be_read_says_why_in_amber_and_keeps_the_sessions() {
    let mut answer = usage_world();
    answer.failed = Some("The plan did not answer since 14:30: 401".into());
    answer.sources.clear();
    let (prw, _) = Watching::new();
    let harness = usage_window(
        "usage-plan-failed.json",
        prw.usage_answers(vec![Ok(answer)]),
    );
    harness.get_by_label("The plan did not answer since 14:30: 401");
    harness.get_by_label("Reviews");
    assert!(
        harness.query_by_label("5h").is_none(),
        "no 5h chart switcher while prw gave no chart or source"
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
        .query_by_role_and_label(Role::Switch, "Read my plan's usage")
        .is_none());
}

#[test]
fn the_read_switch_saves_usage_read_and_shows_the_press_before_prw_answers() {
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-read-off.json", prw);
    harness
        .get_by_role_and_label(Role::Switch, "Read my plan's usage")
        .click();
    harness.run_steps(1);
    assert_eq!(saved(&seen), [pair("usage.read", "false")]);
    let before = reads(&seen);
    harness.run_steps(6);
    assert!(reads(&seen) > before, "the answer reads Usage again");
}

#[test]
fn with_the_read_off_on_claude_only_the_gate_controls_are_greyed() {
    let mut answer = usage_world();
    answer.read = false;
    answer.sources.clear();
    answer.kinds.clear();
    answer.lines = vec!["Turn on the read to see your plan and this in %.".into()];
    let (prw, seen) = Watching::new();
    let mut harness = usage_window(
        "usage-read-off-greyed.json",
        prw.usage_answers(vec![Ok(answer)]),
    );
    let mode = reach(&mut harness, Role::ComboBox, "PR Watch may use");
    assert!(
        mode.accesskit_node().is_disabled(),
        "the gate waits for the read on Claude-only"
    );
    mode.click();
    harness.run_steps(3);
    assert_eq!(saved(&seen), []);
    reach(&mut harness, Role::Switch, "Read my plan's usage").click();
    harness.run_steps(1);
    assert_eq!(saved(&seen), [pair("usage.read", "true")]);
}

#[test]
fn pace_gate_controls_and_hard_stops_save_usage_keys() {
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-picks.json", prw);
    pick(&mut harness, "PR Watch may use", "Workdays");
    pick(&mut harness, "Stop PR Watch at, week", "80 %");
    pick(&mut harness, "Stop PR Watch at, 5-hour window", "Off");
    assert_eq!(
        saved(&seen),
        [
            pair("usage.mode", "workdays"),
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
    let face = reach(&mut harness, Role::ComboBox, "Stop PR Watch at, week")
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
    reach(&mut harness, Role::Switch, "Resume").click();
    harness.run_steps(2);
    assert_eq!(saved(&seen), [pair("usage.resume", "false")]);
}

#[test]
fn the_gap_saves_when_it_is_left_with_a_new_number_and_not_while_it_is_typed_or_when_unchanged() {
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-gap.json", prw);
    reach(&mut harness, Role::SpinButton, "Gap").click();
    harness.run_steps(2);
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert!(saved(&seen).is_empty(), "left as it was: nothing to save");
    reach(&mut harness, Role::SpinButton, "Gap").click();
    harness.run_steps(2);
    harness
        .get_by_role_and_label(Role::SpinButton, "Gap")
        .type_text("2.5");
    harness.run_steps(3);
    assert!(saved(&seen).is_empty(), "typing sends nothing");
    harness.key_press(Key::Enter);
    harness.run_steps(3);
    assert_eq!(saved(&seen), [pair("usage.gap", "2.5")]);
}

#[test]
fn the_gap_is_greyed_while_the_resume_row_is_off() {
    let mut answer = usage_world();
    answer.limits.resume = false;
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-gap-off.json", prw.usage_answers(vec![Ok(answer)]));
    let gap = reach(&mut harness, Role::SpinButton, "Gap");
    assert!(gap.accesskit_node().is_disabled());
}

#[test]
fn the_chart_switches_between_week_day_and_5h_and_navigates_days() {
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-views.json", prw);
    assert_eq!(harness.state().state.usage.view, ChartView::Week);
    harness.get_by_label("Day").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.usage.view, ChartView::Day);
    harness.get_by_label("Mon 23");
    harness.get_by_label("The week allowed 14.2 % that day: 85.0 % left over 6 days.");
    harness.get_by_label("Sun").click();
    harness.run_steps(4);
    harness.get_by_label("Sun 22");
    harness.get_by_label("5h").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.usage.view, ChartView::FiveHour);
    harness.get_by_label("52 % of 5h window used (PR Watch 20 %, Your sessions 32 %) · 2 % over 5h pace · Resets 15:00");
    harness.get_by_role_and_label(Role::Button, "Week").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.usage.view, ChartView::Week);
}

#[test]
fn antigravity_only_state_renders_full_kpis_charts_and_enabled_gate_controls_without_claude_switch()
{
    let mut answer = usage_world();
    answer.providers.claude = false;
    answer.providers.agy = true;
    answer.read = false;
    let mut agy: UsageSource = answer.sources[0].clone();
    agy.id = "agy-claude".into();
    agy.name = "Antigravity Claude".into();
    agy.kpis.week.value = "41.0 %".into();
    agy.summary = "41.0 % week used · 52 % 5h used · resets Sun 00:00".into();
    answer.sources = vec![agy];
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-agy-only.json", prw.usage_answers(vec![Ok(answer)]));
    assert!(harness
        .query_by_role_and_label(Role::Switch, "Read my plan's usage")
        .is_none());
    harness.get_by_label("Antigravity Claude");
    harness.get_by_label("41.0 %");
    harness.get_by_role_and_label(Role::Button, "Week");
    harness.get_by_role_and_label(Role::Button, "Day");
    harness.get_by_role_and_label(Role::Button, "5h");
    let mode = reach(&mut harness, Role::ComboBox, "PR Watch may use");
    assert!(!mode.accesskit_node().is_disabled());
    pick(&mut harness, "PR Watch may use", "Workdays");
    assert_eq!(saved(&seen), [pair("usage.mode", "workdays")]);
}

#[test]
fn dual_provider_state_switches_sources_and_lists_secondary_source_summary() {
    let mut answer = usage_world();
    answer.providers.claude = true;
    answer.providers.agy = true;
    let mut gemini = answer.sources[0].clone();
    gemini.id = "agy-gemini".into();
    gemini.name = "Antigravity Gemini".into();
    gemini.kpis.week.value = "18.0 %".into();
    gemini.summary = "18.0 % week used · resets Sun 00:00".into();
    gemini.five_hour = None;
    gemini.kpis.five_hour = None;
    answer.sources.push(gemini);
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-dual.json", prw.usage_answers(vec![Ok(answer)]));
    harness.get_by_label("37.0 %");
    harness.get_by_label("18.0 % week used · resets Sun 00:00");
    pick(&mut harness, "Active source", "Antigravity Gemini");
    harness.get_by_label("18.0 %");
    harness.get_by_label("37.0 % week used · 52 % 5h used · resets Sun 00:00");
    assert!(harness.query_by_label("5h").is_none());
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

#[test]
fn usage_pane_draws_head_above_sentence_without_overlap_at_1280_and_520() {
    #[derive(Default)]
    struct PendingUsage(
        Mutex<Vec<std::sync::mpsc::Sender<Result<prw_window::usage::UsageAnswer, String>>>>,
    );

    impl prw_window::prw::Prw for PendingUsage {
        fn usage(
            &self,
        ) -> std::sync::mpsc::Receiver<Result<prw_window::usage::UsageAnswer, String>> {
            let (tx, rx) = std::sync::mpsc::channel();
            self.0.lock().unwrap().push(tx);
            rx
        }
    }

    for (name, width) in [
        ("usage-head-1280.json", 1280.0),
        ("usage-head-520.json", 520.0),
    ] {
        let (prw, _) = Watching::new();
        let mut harness =
            common::watching::window_sized(name, prw, eframe::egui::vec2(width, 900.0));
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().focus_pane(Pane::Usage);
        harness.run_steps(6);

        let head = harness
            .query_all_by_label("Usage")
            .find(|node| {
                let r = node.rect();
                painted(&harness, "Usage").iter().any(|p| p.intersects(r))
            })
            .expect("Usage head painted in Usage pane")
            .rect();
        let sentence = harness
            .get_by_label("How much of your plan PR Watch uses. Your own sessions are never held.")
            .rect();
        let refresh = harness.get_by_label("Refresh Usage").rect();
        assert!(
            head.top() < sentence.top(),
            "w={width}: Usage head {head:?} must sit above sentence {sentence:?}"
        );
        assert!(
            head.right() <= refresh.left(),
            "w={width}: Usage head {head:?} must sit left of refresh {refresh:?}"
        );
        assert!(
            !head.intersects(sentence)
                && !head.intersects(refresh)
                && !sentence.intersects(refresh),
            "w={width}: head/sentence/refresh rects must not intersect: {head:?} {sentence:?} {refresh:?}"
        );
    }

    let mut loading =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1280.0, 900.0))
            .build_eframe(move |_cc| {
                App::new(
                    common::watching::fresh("usage-head-loading.json"),
                    Box::new(PendingUsage::default()),
                )
            });
    loading.run_steps(3);
    loading.state_mut().close_pane(Pane::List);
    loading.state_mut().close_pane(Pane::Detail);
    loading.state_mut().focus_pane(Pane::Usage);
    loading.run_steps(3);
    assert!(
        !painted(&loading, "Usage").is_empty(),
        "Usage head must also show while loading"
    );
    loading.get_by_label("Reading Usage\u{2026}");
}

fn legend_of(week: &prw_window::usage::WeekSeries) -> Vec<prw_ui::usage::Swatch> {
    let mut got = None;
    let mut h = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(eframe::egui::vec2(400.0, 80.0))
        .build_ui(|ui| {
            got = Some(prw_window::usagechart::SourceChartView::week_legend(
                ui, week,
            ));
        });
    h.run_steps(1);
    drop(h);
    got.unwrap()
}

#[test]
fn the_week_legend_shows_each_line_as_it_is_drawn() {
    let mut week = usage_world().sources[0].week.clone();
    week.week_line = vec![[40.0, 37.0], [100.0, 100.0]];
    let swatches = legend_of(&week);
    let kind = |name: &str| swatches.iter().find(|s| s.name == name).map(|s| s.kind);
    assert_eq!(kind("PR Watch"), Some(Mark::Line));
    assert_eq!(kind("The week's line"), Some(Mark::Dashed));
    assert!(kind("Your sessions").is_none());
}

#[test]
fn week_legend_pause_swatch_uses_violet() {
    let swatches = legend_of(&usage_world().sources[0].week);
    let pause = swatches
        .iter()
        .find(|s| s.name == "Pause")
        .expect("Pause swatch");
    assert_eq!(pause.colour, prw_ui::theme::SPRING_NIGHT.violet);
}

#[test]
fn spend_until_clears_spend_end_and_updates_combo_face() {
    let mut before = usage_world();
    before.limits.spend = 10.0;
    before.limits.spend_end = Some(1_795_445_400);
    let mut after = usage_world();
    after.limits.spend = 10.0;
    after.limits.spend_end = None;
    after.limits.spend_at = None;
    let (prw, seen) = Watching::new();
    let mut harness = usage_window(
        "usage-spend-end.json",
        prw.usage_answers(vec![Ok(before), Ok(after)]),
    );
    assert_eq!(
        reach(&mut harness, Role::ComboBox, "Spend until")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("14:50")
    );
    pick(&mut harness, "Spend until", "reset");
    assert_eq!(saved(&seen), [pair("usage.spend_at", "")]);
    let face = reach(&mut harness, Role::ComboBox, "Spend until")
        .accesskit_node()
        .value()
        .unwrap_or_default()
        .clone();
    assert_eq!(face, "reset");
}

#[test]
fn pause_start_uses_multiplier_units_and_follow_line_hides_no_op_controls() {
    let (prw, _) = Watching::new();
    let harness = usage_window("usage-pause-unit.json", prw);
    let pause_start = harness.get_by_role_and_label(Role::SpinButton, "Pause from");
    assert_eq!(pause_start.accesskit_node().value().as_deref(), Some("2"));

    let mut follow = usage_world();
    follow.limits.follow_line = true;
    let (prw2, _) = Watching::new();
    let follow_h = usage_window(
        "usage-follow-hides.json",
        prw2.usage_answers(vec![Ok(follow)]),
    );
    for hidden in ["Ahead at most", "Pause from", "Spend now"] {
        assert!(
            follow_h
                .query_by_role_and_label(Role::SpinButton, hidden)
                .is_none(),
            "{hidden} should be hidden when follow_line is true"
        );
    }
    assert!(follow_h
        .query_by_role_and_label(Role::Slider, "Corner")
        .is_none());
    follow_h.get_by_role_and_label(Role::Switch, "Resume");
}

#[test]
fn partial_day_renders_with_start_hour_and_exact_active_5h_span() {
    let mut answer = usage_world();
    let src = &mut answer.sources[0];
    let day = &mut src.days[0];
    day.start = 1_795_219_200 + 9 * 3600;
    day.end = day.start + 15 * 3600;
    day.start_hour = 9;
    day.today = true;
    day.hours = (0..15)
        .map(|h| prw_window::usage::DayHourRow {
            hour: h,
            total: 1.0,
            prwatch: 0.4,
            sessions: 0.6,
        })
        .collect();
    if let Some(fh) = &mut src.five_hour {
        fh.start = day.start + 2 * 3600;
        fh.end = fh.start + 5 * 3600;
    }
    src.days.truncate(1);
    let parsed = src.days[0].clone();
    assert_eq!(
        (parsed.start_hour, parsed.end - parsed.start),
        (9, 15 * 3600)
    );

    let (prw, _) = Watching::new();
    let mut harness = usage_window(
        "usage-partial-day.json",
        prw.usage_answers(vec![Ok(answer)]),
    );
    harness.get_by_role_and_label(Role::Button, "Day").click();
    harness.run_steps(4);
    assert_ne!(painted(&harness, "09"), []);
}

#[test]
fn ahead_of_calendar_has_single_percent_and_spend_until_uses_reset() {
    let (prw, _) = Watching::new();
    let mut harness = usage_window("usage-ahead-reset.json", prw);
    assert_eq!(
        harness
            .query_all_by_label_contains("ahead of calendar")
            .count(),
        1,
        "ahead of calendar appears once"
    );
    assert_eq!(
        reach(&mut harness, Role::ComboBox, "Spend until")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("reset")
    );
}

#[test]
fn gap_uses_stepper_with_default_when_unset() {
    let mut answer = usage_world();
    answer.limits.gap = None;
    let (prw, seen) = Watching::new();
    let mut harness = usage_window(
        "usage-gap-stepper.json",
        prw.usage_answers(vec![Ok(answer)]),
    );
    let gap = reach(&mut harness, Role::SpinButton, "Gap");
    assert_eq!(gap.accesskit_node().value().as_deref(), Some("0"));
    harness.get_by_role_and_label(Role::Button, "Gap down");
    harness
        .get_by_role_and_label(Role::Button, "Gap up")
        .click();
    harness.run_steps(3);
    assert_eq!(saved(&seen), [pair("usage.gap", "0.1")]);
}

#[test]
fn light_week_legend_and_plot_use_mark_and_guide_colours() {
    use eframe::egui::epaint::ColorMode;
    use eframe::egui::Color32;
    use prw_ui::themes::LIGHT;
    use prw_window::usage::UsageDrawCache;
    use prw_window::usagechart::SourceChartView;
    use std::cell::RefCell;

    struct Tone {
        name: &'static str,
        mark: Color32,
        ink: Color32,
    }

    fn has_mark(shape: &Shape, colour: Color32) -> bool {
        match shape {
            Shape::Vec(list) => list.iter().any(|child| has_mark(child, colour)),
            Shape::Path(path) => path.stroke.color == ColorMode::Solid(colour),
            Shape::LineSegment { stroke, .. } => stroke.color == colour,
            Shape::Circle(circle) => circle.fill == colour,
            _ => false,
        }
    }

    for tone in [
        Tone {
            name: "green",
            mark: LIGHT.green_mark,
            ink: LIGHT.green,
        },
        Tone {
            name: "amber",
            mark: LIGHT.amber_mark,
            ink: LIGHT.amber,
        },
        Tone {
            name: "red",
            mark: LIGHT.red_mark,
            ink: LIGHT.red,
        },
    ] {
        let mut src = usage_world().sources[0].clone();
        src.week.week_tone = tone.name.into();
        src.week.steps = vec![[0.0, 20.0], [100.0, 20.0]];
        src.week.week_line = vec![[40.0, 37.0], [100.0, 100.0]];
        src.week.zig = vec![[40.0, 37.0], [100.0, 90.0]];
        src.week.tags = vec![prw_window::usage::AxisTagRow {
            words: "37 %".into(),
            tone: tone.name.into(),
            y: 37.0,
        }];
        let mut got = None;
        let cache = RefCell::new(UsageDrawCache::default());
        let mut h = prw_ui::kit_harness::builder(&LIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(640.0, 320.0))
            .build_ui(|ui| {
                got = Some(SourceChartView::week_legend(ui, &src.week));
                let view = SourceChartView {
                    source: &src,
                    view: ChartView::Week,
                    day_start: None,
                    lit_line: None,
                    cache: &cache,
                };
                let _ = view.show(ui);
            });
        h.run_steps(2);
        let tag_coloured = h
            .output()
            .shapes
            .iter()
            .any(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text() == "37 %" => text
                    .galley
                    .job
                    .sections
                    .iter()
                    .any(|s| s.format.color == tone.ink),
                _ => false,
            });
        assert!(
            tag_coloured,
            "tone={}: 37 % axis tag must use text ink {:?}",
            tone.name, tone.ink
        );
        let line_coloured = h
            .output()
            .shapes
            .iter()
            .any(|clipped| has_mark(&clipped.shape, tone.mark));
        assert!(
            line_coloured,
            "tone={}: week plot must use mark colour {:?}",
            tone.name, tone.mark
        );
        drop(h);
        let swatches = got.unwrap();
        let colour = |name: &str| {
            swatches
                .iter()
                .find(|s| s.name == name)
                .map_or_else(|| panic!("missing swatch {name}"), |s| s.colour)
        };
        assert_eq!(
            colour("Week used"),
            tone.mark,
            "tone={}: Week used",
            tone.name
        );
        assert_eq!(
            colour("At this pace"),
            tone.mark,
            "tone={}: At this pace",
            tone.name
        );
        assert_eq!(colour("Calendar"), LIGHT.guide);
        assert_eq!(colour("Pause"), LIGHT.violet_mark);
        assert_eq!(colour("Go on"), LIGHT.green_mark);
        assert_eq!(colour("Workdays"), LIGHT.red_mark);
        assert_eq!(colour("PR Watch"), LIGHT.prwatch_mark);
        assert_eq!(colour("The week's line"), LIGHT.blue_mark);
    }
}

#[test]
fn usage_pane_is_a_docked_non_dev_tool_with_daily_budget_and_no_builds() {
    assert_eq!(Pane::Usage.modal_size(), None);
    let tool = Pane::Usage.tool().expect("Pane::Usage has a docked tool");
    assert!(!tool.is_dev());
    assert_eq!(tool.default_slot(), prw_window::slot::Slot::RightTop);
    assert_eq!(tool.pane(), Pane::Usage);

    let swatches = legend_of(&usage_world().sources[0].week);
    let daily = swatches
        .iter()
        .find(|s| s.name == "Daily budget")
        .expect("Daily budget swatch on app Week legend");
    assert_eq!(daily.kind, Mark::Stepped);
    assert_eq!(daily.colour, prw_ui::theme::SPRING_NIGHT.amber_mark);
    assert!(
        swatches.iter().all(|s| s.name != "Builds"),
        "app Usage must not show Builds series"
    );

    let (prw, _) = Watching::new();
    let mut harness = window("usage-rail-open.json", prw);
    assert!(!harness.state().on_screen(Pane::Usage));
    harness
        .query_all_by_label("Usage")
        .find(|n| n.accesskit_node().toggled().is_some())
        .expect("Usage button on right rail")
        .click();
    harness.run_steps(6);
    assert!(harness.state().on_screen(Pane::Usage));
    assert_eq!(harness.state().frame.modal, None);
    assert_eq!(harness.state().frame.right_top.open, Some(tool));
    harness.get_by_label("Daily budget");
    assert!(harness.query_by_label("Builds").is_none());

    harness.state_mut().close_pane(Pane::Usage);
    harness.run_steps(4);
    assert!(!harness.state().on_screen(Pane::Usage));
    harness
        .state_mut()
        .menu_action(prw_window::menuaction::MenuAction::Show(Pane::Usage));
    harness.run_steps(4);
    assert!(harness.state().on_screen(Pane::Usage));
    assert_eq!(harness.state().frame.modal, None);
}

#[test]
fn refresh_usage_still_fires_when_a_gate_line_was_lit() {
    let (prw, seen) = Watching::new();
    let mut harness = usage_window("usage-refresh-while-lit.json", prw);
    let pos = harness.get_by_label("Refresh Usage").rect().center();
    let before = reads(&seen);
    harness.hover_at(pos);
    harness.step();
    harness.event(eframe::egui::Event::PointerButton {
        pos,
        button: eframe::egui::PointerButton::Primary,
        pressed: true,
        modifiers: eframe::egui::Modifiers::NONE,
    });
    harness.step();
    harness.state_mut().state.usage.lit_line = Some("pause".into());
    harness.event(eframe::egui::Event::PointerButton {
        pos,
        button: eframe::egui::PointerButton::Primary,
        pressed: false,
        modifiers: eframe::egui::Modifiers::NONE,
    });
    harness.run_steps(4);
    assert_eq!(
        reads(&seen),
        before + 1,
        "Refresh Usage must not be overwritten by HoverLine(None)"
    );
}

#[test]
fn docked_usage_rereads_periodically_while_open_and_stops_when_closed() {
    let first = usage_world();
    let mut second = usage_world();
    second.sources[0].kpis.week.value = "44.0 %".into();
    let (prw, seen) = Watching::new();
    let mut harness = usage_window(
        "usage-periodic-reread.json",
        prw.usage_answers(vec![Ok(first), Ok(second)]),
    );
    assert_eq!(reads(&seen), 1);
    harness.get_by_label("37.0 %");

    let start = harness.ctx.input(|i| i.time);
    assert!(
        harness
            .state()
            .state
            .usage
            .next_wait(start, true)
            .is_some_and(|w| w > 0.0 && w <= prw_window::usage::USAGE_EVERY),
        "open Usage schedules the next timed repaint"
    );
    assert_eq!(harness.state().state.usage.next_wait(start, false), None);

    harness.input_mut().time = Some(start + 30.0);
    harness.step();
    assert_eq!(reads(&seen), 1, "not due again yet");

    harness.input_mut().time = Some(start + 61.0);
    harness.step();
    harness.input_mut().time = Some(start + 62.0);
    harness.step();
    assert_eq!(reads(&seen), 2, "docked Usage re-reads once due");
    harness.get_by_label("44.0 %");

    harness.state_mut().close_pane(Pane::Usage);
    harness.run_steps(2);
    harness.input_mut().time = Some(start + 200.0);
    harness.step();
    harness.input_mut().time = Some(start + 265.0);
    harness.step();
    assert_eq!(reads(&seen), 2, "closed Usage stops periodic re-reads");
}

#[test]
fn week_hover_never_draws_allowed_and_ignores_future_days() {
    use eframe::egui::epaint::ColorMode;
    use eframe::egui::{pos2, Color32, Event, Modifiers, PointerButton};
    use prw_ui::theme;
    use prw_ui::theme::SPRING_NIGHT;
    use prw_window::usage::UsageDrawCache;
    use prw_window::usagechart::SourceChartView;
    use prw_window::usagepane::UsageGo;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    fn count_shapes(
        shapes: &[eframe::egui::epaint::ClippedShape],
        hover_fill: Color32,
        muted: Color32,
    ) -> (usize, usize) {
        fn walk(shape: &Shape, hover_fill: Color32, muted: Color32, counts: &mut (usize, usize)) {
            match shape {
                Shape::Vec(list) => {
                    for child in list {
                        walk(child, hover_fill, muted, counts);
                    }
                }
                Shape::Rect(rect) if rect.fill == hover_fill => {
                    counts.0 += 1;
                }
                Shape::LineSegment { stroke, .. }
                    if stroke.color == muted && (stroke.width - 1.5).abs() < 0.05 =>
                {
                    counts.1 += 1;
                }
                Shape::Path(path)
                    if path.stroke.color == ColorMode::Solid(muted)
                        && (path.stroke.width - 1.5).abs() < 0.05 =>
                {
                    counts.1 += 1;
                }
                _ => {}
            }
        }
        let mut counts = (0, 0);
        for clipped in shapes {
            walk(&clipped.shape, hover_fill, muted, &mut counts);
        }
        counts
    }

    let src = usage_world().sources[0].clone();
    assert!(src.days[0].allowed.len() >= 2 && src.days[1].allowed.len() >= 2);
    let cache = RefCell::new(UsageDrawCache::default());
    let plot_rect = Rc::new(Cell::new(Rect::NOTHING));
    let clicked_day = Rc::new(Cell::new(None::<i64>));
    let rect_slot = Rc::clone(&plot_rect);
    let day_slot = Rc::clone(&clicked_day);
    let mut h = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(eframe::egui::vec2(640.0, 320.0))
        .build_ui(move |ui| {
            let scoped = ui.scope(|ui| {
                let view = SourceChartView {
                    source: &src,
                    view: ChartView::Week,
                    day_start: None,
                    lit_line: None,
                    cache: &cache,
                };
                view.show(ui)
            });
            rect_slot.set(scoped.response.rect);
            if let Some(UsageGo::Day(day)) = scoped.inner {
                day_slot.set(Some(day));
            }
        });
    h.run_steps(2);
    let rect = plot_rect.get();
    let hover_fill = theme::day_hover(&SPRING_NIGHT);
    let (base_hover, base_allowed) =
        count_shapes(&h.output().shapes, hover_fill, SPRING_NIGHT.muted);
    assert_eq!(base_hover, 0);
    assert_eq!(base_allowed, 0);

    let elapsed_pos = pos2(rect.left() + rect.width() * 0.22, rect.center().y);
    h.hover_at(elapsed_pos);
    h.run_steps(3);
    let (elapsed_hover, elapsed_allowed) =
        count_shapes(&h.output().shapes, hover_fill, SPRING_NIGHT.muted);
    assert!(
        elapsed_hover > 0,
        "elapsed day band must highlight on hover"
    );
    assert_eq!(
        elapsed_allowed, 0,
        "week hover must not draw unlisted plot.allowed dashed line"
    );

    let future_pos = pos2(rect.left() + rect.width() * 0.75, rect.center().y);
    h.hover_at(future_pos);
    h.run_steps(3);
    let (future_hover, future_allowed) =
        count_shapes(&h.output().shapes, hover_fill, SPRING_NIGHT.muted);
    assert_eq!(future_hover, 0, "future day must not highlight on hover");
    assert_eq!(future_allowed, 0);

    clicked_day.set(None);
    h.event(Event::PointerButton {
        pos: future_pos,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    h.event(Event::PointerButton {
        pos: future_pos,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
    assert_eq!(
        clicked_day.get(),
        None,
        "clicking a future day must not switch to Day view"
    );
}
