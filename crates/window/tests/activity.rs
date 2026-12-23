use crate::common;
use common::pane_shown;

use common::scrolled_click;
use common::watching::{activity_world, window, Seen, Watching};
use eframe::egui;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::activity::{
    promote_key, undo_key, ActivityAnswer, ActivityAsk, ActivityGo, ActivityKind, ActivityRow,
    ActivityState, RowGo,
};
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};

fn activity_window(name: &str, prw: impl Prw + 'static) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);
    harness
}

fn asked(seen: &Arc<Mutex<Seen>>) -> Vec<ActivityAsk> {
    seen.lock().unwrap().activity.clone()
}

fn first_page() -> ActivityAsk {
    ActivityAsk::default()
}

#[test]
fn activity_world_parses_rows_kinds_repos_and_models() {
    let answer = activity_world();
    assert_eq!(answer.items.len(), 5);
    assert_eq!((answer.page, answer.pages, answer.total), (1, 3, 120));
    let kinds: Vec<Option<ActivityKind>> = answer.items.iter().map(ActivityRow::kind).collect();
    assert_eq!(
        kinds,
        [
            Some(ActivityKind::Review),
            Some(ActivityKind::Guard),
            Some(ActivityKind::Update),
            Some(ActivityKind::Config),
            None
        ],
        "a kind this window does not know has none"
    );
    assert_eq!(answer.count(ActivityKind::Review), 90);
    assert_eq!(answer.all(), 120);
    assert_eq!(answer.repos, ["api", "web"]);
    let first = &answer.items[0];
    assert_eq!(
        (first.repo.as_deref(), first.number),
        (Some("api"), Some(prw_types::PrNumber::new(215)))
    );
    assert_eq!(first.text, "api #215: review pass, changes requested");
    assert!(answer.items[2].repo.is_none() && answer.items[2].url.is_none());
    let facts: Vec<&str> = answer.models.iter().map(|m| m.facts.as_str()).collect();
    assert_eq!(
        facts,
        [
            "9 passes · 2.1 M units a pass · 61 % of the use",
            "3 passes · 1.5 M units a pass · 21 % of the use",
            "1 pass"
        ]
    );
    assert_eq!(answer.models[1].label, "Your first private review");
    assert_eq!(answer.models[1].model, "Opus · high effort");
}

#[test]
fn the_guard_is_listed_only_while_it_has_rows_or_is_picked() {
    let mut answer = activity_world();
    assert!(answer.listed(None).contains(&ActivityKind::Guard));
    answer.kinds.insert("guard".into(), 0);
    let listed = answer.listed(None);
    assert_eq!(
        listed,
        [
            ActivityKind::Review,
            ActivityKind::Update,
            ActivityKind::Config,
            ActivityKind::Press
        ]
    );
    assert!(answer
        .listed(Some(ActivityKind::Guard))
        .contains(&ActivityKind::Guard));
}

#[test]
fn an_ask_says_its_kind_repo_and_page_in_its_query() {
    assert_eq!(first_page().query(), "page=1");
    let ask = ActivityAsk {
        kind: Some(ActivityKind::Review),
        repo: Some("acme/api".into()),
        page: 2,
    };
    assert_eq!(ask.query(), "kind=review&repo=acme%2Fapi&page=2");
}

#[test]
fn the_tab_reads_once_as_it_opens_and_a_filter_reads_page_1() {
    let (prw, seen) = Watching::new();
    let mut state = ActivityState::default();
    state.opened(&prw, false);
    assert!(asked(&seen).is_empty(), "not on screen: no read");
    state.opened(&prw, true);
    state.opened(&prw, true);
    state.poll(&prw);
    assert_eq!(asked(&seen), [first_page()], "once, as it came into view");
    assert_eq!(state.answer().map(|a| a.items.len()), Some(5));

    state.page(&prw, 2);
    state.poll(&prw);
    assert_eq!(state.ask.page, 2, "the page prw answered is the page asked");
    state.pick_kind(&prw, Some(ActivityKind::Review));
    state.poll(&prw);
    state.pick_repo(&prw, Some("api".into()));
    state.poll(&prw);
    let reads = asked(&seen);
    assert_eq!(
        reads[2],
        ActivityAsk {
            kind: Some(ActivityKind::Review),
            repo: None,
            page: 1
        },
        "a kind picked reads its first page"
    );
    assert_eq!(
        reads[3],
        ActivityAsk {
            kind: Some(ActivityKind::Review),
            repo: Some("api".into()),
            page: 1
        },
        "a repo picked reads page 1 with the kind kept"
    );
}

#[test]
fn a_pick_made_while_a_read_runs_is_asked_after_it_and_not_undone_by_it() {
    let (prw, seen) = Watching::new();
    let mut state = ActivityState::default();
    state.page(&prw, 3);
    state.pick_kind(&prw, Some(ActivityKind::Update));
    assert_eq!(asked(&seen).len(), 1, "one read at a time");
    state.poll(&prw);
    assert_eq!(
        asked(&seen)[1],
        ActivityAsk {
            kind: Some(ActivityKind::Update),
            repo: None,
            page: 1
        },
        "the pick goes out when the first read is in"
    );
    assert_eq!(
        state.ask.page, 1,
        "the older answer did not bring page 3 back"
    );
}

#[test]
fn older_asks_the_next_page() {
    let (prw, seen) = Watching::new();
    let mut harness = activity_window("activity-older.json", prw);
    assert_eq!(asked(&seen), [first_page()]);
    assert!(
        harness.query_by_label("Page 1 of 3").is_some(),
        "more than one page: the pager"
    );
    scrolled_click(&mut harness, "Older");
    harness.run_steps(6);
    let reads = asked(&seen);
    assert_eq!(reads.len(), 2);
    assert_eq!(
        reads[1],
        ActivityAsk {
            page: 2,
            ..first_page()
        }
    );
    assert!(harness.query_by_label("Page 2 of 3").is_some());
    let newer = harness.get_by_label("Newer").rect();
    let first = harness
        .get_by_label("api #215: review pass, changes requested")
        .rect();
    let expected = first.min.x + prw_window::logrow::LogRow::text_left();
    assert!(
        (newer.min.x - expected).abs() <= 1.0,
        "Newer left {} must match first row text left {}",
        newer.min.x,
        expected
    );
    harness.get_by_label("Newer").click();
    harness.run_steps(6);
    assert_eq!(asked(&seen)[2], first_page(), "Newer goes back a page");
}

#[test]
fn one_page_has_no_pager() {
    let mut one = activity_world();
    one.pages = 1;
    let (prw, _) = Watching::new();
    let prw = prw.activity_answers(vec![Ok(one)]);
    let harness = activity_window("activity-one-page.json", prw);
    harness.get_by_label("api #215: review pass, changes requested");
    assert!(harness.query_by_label_contains("Page 1 of").is_none());
    assert!(harness.query_by_label("Older").is_none());
}

#[test]
fn a_failed_read_keeps_the_rows_and_says_why() {
    let (prw, _) = Watching::new();
    let prw = prw.activity_answers(vec![
        Ok(activity_world()),
        Err("prw serve is not running".into()),
        Ok(activity_world()),
    ]);
    let mut harness = activity_window("activity-failed.json", prw);
    let row = "api #215: review pass, changes requested";
    assert!(harness.query_by_label(row).is_some());
    harness.get_by_label("Refresh Activity").click();
    harness.run_steps(6);
    assert!(harness
        .query_by_label("Activity did not answer: prw serve is not running")
        .is_some());
    assert!(harness.query_by_label(row).is_some(), "the last rows stay");
    harness.get_by_label("Refresh Activity").click();
    harness.run_steps(6);
    assert!(harness.state().state.activity.failed().is_none());
    assert!(harness
        .query_by_label_contains("Activity did not answer")
        .is_none());
}

#[test]
fn a_row_opens_its_link_or_settings_and_an_update_nothing() {
    let answer = activity_world();
    let go: Vec<Option<RowGo>> = answer.items.iter().map(ActivityRow::go).collect();
    assert_eq!(
        go,
        [
            Some(RowGo::Open("https://github.com/acme/api/pull/215")),
            Some(RowGo::Open("https://github.com/acme/web/pull/80")),
            None,
            Some(RowGo::Settings),
            None
        ]
    );

    let (prw, _) = Watching::new();
    let mut harness = activity_window("activity-rows.json", prw);
    let first = "api #215: review pass, changes requested";
    let list = harness.get_by_label(first).rect().center();
    crate::common::wheel_until(&mut harness, list, "Updated to v1.261.17", true);
    scrolled_click(&mut harness, "Updated to v1.261.17");
    harness.step();
    assert!(
        !pane_shown(&harness, Pane::Settings),
        "an update opens nothing"
    );
    assert_eq!(opened_urls(&harness), Vec::<String>::new());

    crate::common::wheel_until(&mut harness, list, first, false);
    scrolled_click(&mut harness, first);
    harness.step();
    assert_eq!(
        opened_urls(&harness),
        ["https://github.com/acme/api/pull/215"]
    );

    crate::common::wheel_until(&mut harness, list, "Settings changed: auto review on", true);
    scrolled_click(&mut harness, "Settings changed: auto review on");
    harness.run_steps(4);
    assert!(
        pane_shown(&harness, Pane::Settings),
        "a settings change shows Settings"
    );
}

fn opened_urls(harness: &Harness<'static, App>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_models_fold_lists_each_line_and_stays_as_you_leave_it() {
    let (prw, _) = Watching::new();
    let mut harness = activity_window("activity-models.json", prw);
    assert!(
        !harness.state().state.activity.models_open,
        "folded at start"
    );
    assert!(harness
        .query_by_label("Full review of others' PRs · Opus")
        .is_none());
    harness.get_by_label("Models this week").click();
    harness.run_steps(3);
    assert!(harness.state().state.activity.models_open);
    assert!(harness
        .query_by_label("Full review of others' PRs · Opus")
        .is_some());
    assert!(harness.query_by_label("2.1 M units a pass").is_some());
    harness.get_by_label("Models this week").click();
    harness.run_steps(3);
    assert!(!harness.state().state.activity.models_open);
    assert!(harness
        .query_by_label("Full review of others' PRs · Opus")
        .is_none());
    harness.get_by_label("Refresh Activity").click();
    harness.run_steps(6);
    assert!(
        !harness.state().state.activity.models_open,
        "a read does not open it again"
    );
}

#[test]
fn the_foot_counts_every_action_whatever_the_filters() {
    let (prw, _) = Watching::new();
    let harness = activity_window("activity-foot.json", prw);
    assert!(harness
        .query_by_label("120 actions · newest first")
        .is_some());
}

#[test]
fn an_empty_page_says_whether_a_filter_hid_it() {
    let empty = ActivityAnswer {
        page: 1,
        pages: 1,
        ..ActivityAnswer::default()
    };
    let (prw, _) = Watching::new();
    let prw = prw.activity_answers(vec![Ok(empty)]);
    let mut harness = activity_window("activity-empty.json", prw);
    assert!(harness
        .query_by_label("Nothing yet. Each review pass, update and settings change shows here.")
        .is_some());
    assert!(harness.query_by_label_contains("0 actions").is_none());
    harness.state_mut().state.activity.ask.kind = Some(ActivityKind::Update);
    harness.run_steps(3);
    assert!(harness
        .query_by_label("Nothing matches these filters.")
        .is_some());
}

#[test]
fn status_bar_activity_opens_the_tab() {
    let (prw, seen) = Watching::new();
    let mut harness = window("activity-status.json", prw);
    assert!(
        !pane_shown(&harness, Pane::Activity),
        "the default layout has no Activity tab"
    );
    assert!(asked(&seen).is_empty(), "nothing on screen: no read");
    harness.get_by_label("Activity").click();
    harness.run_steps(6);
    assert!(
        pane_shown(&harness, Pane::Activity),
        "the click shows the Activity tab"
    );
    assert_eq!(asked(&seen), [first_page()], "and it is read once");
    assert!(harness
        .query_by_label("api #215: review pass, changes requested")
        .is_some());
}

#[test]
fn a_my_prs_round_reads_activity_no_more_while_the_tab_shows() {
    let (prw, seen) = Watching::new();
    let mut harness = window("activity-no-round.json", prw);
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);
    assert_eq!(
        asked(&seen),
        [first_page()],
        "one read as the tab came on screen"
    );
    for _ in 0..3 {
        harness.state_mut().read_my_prs();
        harness.run_steps(6);
    }
    assert_eq!(
        asked(&seen).len(),
        1,
        "three rounds of My PRs read Activity no more"
    );
    harness.get_by_label("Refresh Activity").click();
    harness.run_steps(6);
    assert_eq!(asked(&seen).len(), 2, "the refresh icon still reads it");
}

#[test]
fn models_fold_starts_closed_with_short_note_and_rows_in_view_at_520x900() {
    let (prw, _) = Watching::new();
    let mut harness = common::watching::window_sized(
        "activity-folded-520.json",
        prw,
        eframe::egui::vec2(520.0, 900.0),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);

    harness.get_by_label("Models this week");
    assert!(
        harness
            .query_by_label("Full review of others' PRs · Opus")
            .is_none(),
        "Models this week must start folded"
    );
    let first_row = harness
        .get_by_label("api #215: review pass, changes requested")
        .rect();
    assert!(
        first_row.bottom() <= 900.0,
        "first Activity row {first_row:?} must be visible at 520x900"
    );

    harness.get_by_label("Models this week").click();
    harness.run_steps(3);
    harness.get_by_label("Last 7 days, in plan units");
    assert!(
        harness
            .query_by_label_contains("The shares are of")
            .is_none(),
        "long models note must be replaced"
    );
}

#[test]
fn models_table_aligns_columns_right_and_truncates_name_at_640() {
    let mut answer = activity_world();
    answer.models[0].label = "Full review of others' pull requests with a very long label".into();
    answer.models[0].cells = vec![
        "9 passes".into(),
        "2.1 M units a pass".into(),
        "61 % of the use".into(),
    ];
    answer.models[1].cells = vec![
        "3 passes".into(),
        "1.5 M units a pass".into(),
        "21 % of the use".into(),
    ];
    answer.models[2].cells = vec!["1 pass".into(), String::new(), String::new()];
    let (prw, _) = Watching::new();
    let mut harness = common::watching::window_sized(
        "activity-models-grid.json",
        prw.activity_answers(vec![Ok(answer)]),
        eframe::egui::vec2(640.0, 900.0),
    );
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);

    harness.get_by_label("Models this week").click();
    harness.run_steps(3);

    let p1 = harness.get_by_label("9 passes").rect();
    let p2 = harness.get_by_label("3 passes").rect();
    let p3 = harness.get_by_label("1 pass").rect();
    assert!(
        (p1.right() - p2.right()).abs() <= 1.0 && (p2.right() - p3.right()).abs() <= 1.0,
        "passes column must right-align: {p1:?} {p2:?} {p3:?}"
    );
    let u1 = harness.get_by_label("2.1 M units a pass").rect();
    let u2 = harness.get_by_label("1.5 M units a pass").rect();
    assert!(
        (u1.right() - u2.right()).abs() <= 1.0,
        "units column must right-align: {u1:?} {u2:?}"
    );
    let s1 = harness.get_by_label("61 % of the use").rect();
    let s2 = harness.get_by_label("21 % of the use").rect();
    assert!(
        (s1.right() - s2.right()).abs() <= 1.0,
        "share column must right-align: {s1:?} {s2:?}"
    );
    assert!(s1.right() <= 640.0, "share column overflows 640 px: {s1:?}");

    harness
        .get_by_label_contains("Full review of others' pull requests")
        .hover();
    harness.run_steps(10);
    assert_eq!(
        harness
            .query_all_by_label(
                "Full review of others' pull requests with a very long label · Opus"
            )
            .count(),
        2,
        "truncated model name must show whole on hover"
    );
}

#[test]
fn in_a_narrow_pane_each_model_stands_whole_over_its_facts() {
    let (prw, _) = Watching::new();
    let size = eframe::egui::vec2(480.0, 900.0);
    let mut harness = common::watching::window_sized("activity-models-narrow.json", prw, size);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().state.activity.models_open = true;
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);
    let pane = harness.state().pane_rect(Pane::Activity).unwrap();
    for line in activity_world().models {
        let name = harness
            .get_by_label(&format!("{} · {}", line.label, line.model))
            .rect();
        let facts = harness.get_by_label(&line.facts).rect();
        assert!(
            facts.top() >= name.bottom() - 0.5 && (facts.left() - name.left()).abs() <= 0.5,
            "{facts:?} stands under {name:?}"
        );
        assert!(
            facts.right() <= pane.right() && name.right() <= pane.right(),
            "{name:?} and {facts:?} end inside {pane:?}"
        );
    }
}

#[test]
fn open_rows_mark_arrow_and_settings_rows_do_not() {
    fn collect_text(shape: &eframe::egui::Shape, out: &mut Vec<String>) {
        match shape {
            eframe::egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
            eframe::egui::Shape::Vec(items) => {
                for item in items {
                    collect_text(item, out);
                }
            }
            _ => {}
        }
    }
    let (prw, _) = Watching::new();
    let harness = activity_window("activity-external-arrow.json", prw);
    harness.get_by_label("api #215: review pass, changes requested");
    let mut painted = Vec::new();
    for clipped in &harness.output().shapes {
        collect_text(&clipped.shape, &mut painted);
    }
    assert!(
        painted
            .iter()
            .any(|t| t == "api #215: review pass, changes requested\u{a0}\u{2197}"),
        "RowGo::Open row must paint external arrow"
    );
    assert!(
        !painted
            .iter()
            .any(|t| t == "Settings changed: auto review on\u{a0}\u{2197}"),
        "RowGo::Settings row must not paint external arrow"
    );
}

#[test]
fn activity_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("Activity").draws_fewer_rows_than_it_holds();
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LearnedCall {
    Undo(String),
    Promote { rev_id: String, accept: bool },
}

impl LearnedCall {
    fn undo(rev_id: &str) -> Self {
        LearnedCall::Undo(rev_id.to_string())
    }

    fn promote(rev_id: &str, accept: bool) -> Self {
        LearnedCall::Promote {
            rev_id: rev_id.to_string(),
            accept,
        }
    }

    fn go(&self) -> ActivityGo {
        match self.clone() {
            LearnedCall::Undo(rev_id) => ActivityGo::UndoLearned(rev_id),
            LearnedCall::Promote { rev_id, accept } => {
                ActivityGo::PromoteLearned { rev_id, accept }
            }
        }
    }
}

const REV_A_ROW: &str = "api: added parameterized SQL rule";
const REV_B_ROW: &str = "web: added error wrapping rule";

fn learned_row(rev_id: &str, text: &str) -> ActivityRow {
    ActivityRow {
        at: "2026-11-23T14:00:00Z".into(),
        kind: "learned".into(),
        text: text.into(),
        rev_id: Some(rev_id.into()),
        promote_id: Some(rev_id.into()),
        ..ActivityRow::default()
    }
}

fn learned_world() -> ActivityAnswer {
    let mut world = activity_world();
    world.items.splice(
        1..1,
        [
            learned_row("rev-a", REV_A_ROW),
            learned_row("rev-b", REV_B_ROW),
        ],
    );
    world
}

type PressAnswer = Result<String, String>;

#[derive(Clone, Default)]
struct HeldPrw {
    calls: Arc<Mutex<Vec<LearnedCall>>>,
    held: Arc<Mutex<Vec<SyncSender<PressAnswer>>>>,
    reads: Arc<Mutex<usize>>,
}

impl HeldPrw {
    fn hold(&self, call: LearnedCall) -> Receiver<PressAnswer> {
        let (send, receive) = sync_channel(1);
        self.calls.lock().unwrap().push(call);
        self.held.lock().unwrap().push(send);
        receive
    }

    fn pressed(&self, presses: &[LearnedCall]) -> ActivityState {
        let mut state = ActivityState::default();
        for press in presses {
            assert!(state.go(press.go(), self).is_none());
        }
        state
    }

    fn calls(&self) -> Vec<LearnedCall> {
        self.calls.lock().unwrap().clone()
    }

    fn answer(&self, press: usize, result: PressAnswer) {
        self.held.lock().unwrap()[press].send(result).unwrap();
    }

    fn reads(&self) -> usize {
        *self.reads.lock().unwrap()
    }
}

impl Prw for HeldPrw {
    fn activity(&self, _ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        *self.reads.lock().unwrap() += 1;
        let (send, receive) = sync_channel(1);
        send.send(Ok(learned_world())).unwrap();
        receive
    }

    fn undo_learned(&self, rev_id: String) -> Receiver<PressAnswer> {
        self.hold(LearnedCall::Undo(rev_id))
    }

    fn promote_learned(&self, rev_id: String, accept: bool) -> Receiver<PressAnswer> {
        self.hold(LearnedCall::Promote { rev_id, accept })
    }
}

#[test]
fn a_move_to_every_repo_goes_out_while_another_rows_undo_is_on_its_way() {
    let prw = HeldPrw::default();
    let presses = [
        LearnedCall::undo("rev-a"),
        LearnedCall::promote("rev-b", true),
    ];
    prw.pressed(&presses);
    assert_eq!(prw.calls(), presses);
}

#[test]
fn an_undo_goes_out_while_another_rows_dismiss_is_on_its_way() {
    let prw = HeldPrw::default();
    let presses = [
        LearnedCall::promote("rev-b", false),
        LearnedCall::undo("rev-a"),
    ];
    prw.pressed(&presses);
    assert_eq!(prw.calls(), presses);
}

#[test]
fn the_same_undo_pressed_twice_before_its_answer_goes_out_once() {
    let prw = HeldPrw::default();
    prw.pressed(&[LearnedCall::undo("rev-a"), LearnedCall::undo("rev-a")]);
    assert_eq!(prw.calls(), [LearnedCall::undo("rev-a")]);
}

#[test]
fn two_learned_presses_that_went_well_read_the_list_again() {
    let prw = HeldPrw::default();
    let mut state = prw.pressed(&[
        LearnedCall::undo("rev-a"),
        LearnedCall::promote("rev-b", true),
    ]);
    assert_eq!(prw.reads(), 0);
    prw.answer(0, Ok("undone".into()));
    prw.answer(1, Ok("moved".into()));
    state.poll(&prw);
    assert!(prw.reads() >= 1, "the list is read again");
    state.poll(&prw);
    assert!(state.answer().is_some());
    assert_eq!(state.failed(), None);
}

#[test]
fn a_learned_press_that_failed_says_why() {
    let prw = HeldPrw::default();
    let mut state = prw.pressed(&[LearnedCall::undo("rev-a")]);
    prw.answer(0, Err(GONE.into()));
    state.poll(&prw);
    let said = state.presses.said(&undo_key("rev-a"));
    assert_eq!(
        said.map(|said| (said.ok, said.words.as_str())),
        Some((false, GONE))
    );
    assert_eq!(state.presses.said(&promote_key("rev-a")), None);
    assert_eq!(state.failed(), None, "the list itself did not fail");
    assert_eq!(prw.reads(), 0);
}

const GONE: &str = "the rule file is gone";

#[derive(Clone, Copy)]
enum LearnedPlace {
    RevA,
    RevB,
}

fn learned_link<'h>(
    harness: &'h Harness<'static, App>,
    place: LearnedPlace,
    label: &'h str,
) -> egui_kittest::Node<'h> {
    harness
        .query_all_by_label(label)
        .nth(place as usize)
        .expect("each learned row has its links")
}

fn press_learned(harness: &mut Harness<'static, App>, place: LearnedPlace, label: &str) {
    learned_link(harness, place, label).scroll_to_me();
    harness.run_steps(3);
    learned_link(harness, place, label).click();
    harness.run_steps(4);
}

fn is_off(harness: &Harness<'static, App>, place: LearnedPlace, label: &str) -> bool {
    learned_link(harness, place, label)
        .accesskit_node()
        .is_disabled()
}

#[test]
fn a_refused_undo_says_why_once_under_its_own_row() {
    let prw = HeldPrw::default();
    let mut harness = activity_window("activity-undo-refused.json", prw.clone());
    press_learned(&mut harness, LearnedPlace::RevA, "Undo");
    prw.answer(0, Err(GONE.into()));
    harness.run_steps(4);
    let said = harness.get_by_label(GONE).rect();
    let links = learned_link(&harness, LearnedPlace::RevA, "Undo").rect();
    let next = harness.get_by_label(REV_B_ROW).rect();
    assert!(
        links.bottom() <= said.top() && said.bottom() <= next.top(),
        "{said:?} is under its links {links:?} and above the next row {next:?}"
    );
    assert!(harness.ctx.content_rect().contains_rect(said));
    assert!(harness
        .query_by_label_contains("Activity did not answer")
        .is_none());
}

#[test]
fn a_refusal_stays_said_when_another_rows_press_goes_well() {
    let prw = HeldPrw::default();
    let mut harness = activity_window("activity-two-presses.json", prw.clone());
    press_learned(&mut harness, LearnedPlace::RevA, "Undo");
    press_learned(&mut harness, LearnedPlace::RevB, "Move to Every repo");
    assert_eq!(
        prw.calls(),
        [
            LearnedCall::undo("rev-a"),
            LearnedCall::promote("rev-b", true)
        ]
    );
    let reads = prw.reads();
    prw.answer(0, Err(GONE.into()));
    prw.answer(1, Ok("moved".into()));
    harness.run_steps(6);
    assert_eq!(prw.reads(), reads + 1, "the list is read again");
    assert!(harness.query_by_label(GONE).is_some());
}

#[test]
fn a_move_on_its_way_holds_its_rows_move_and_dismiss_and_nothing_else() {
    let prw = HeldPrw::default();
    let mut harness = activity_window("activity-move-waits.json", prw.clone());
    press_learned(&mut harness, LearnedPlace::RevA, "Move to Every repo");
    assert!(is_off(&harness, LearnedPlace::RevA, "Move to Every repo"));
    assert!(is_off(&harness, LearnedPlace::RevA, "Dismiss"));
    assert!(!is_off(&harness, LearnedPlace::RevA, "Undo"));
    assert!(!is_off(&harness, LearnedPlace::RevB, "Dismiss"));
    press_learned(&mut harness, LearnedPlace::RevA, "Dismiss");
    assert_eq!(prw.calls(), [LearnedCall::promote("rev-a", true)]);
    prw.answer(0, Err(GONE.into()));
    harness.run_steps(4);
    assert!(!is_off(&harness, LearnedPlace::RevA, "Move to Every repo"));
    assert!(!is_off(&harness, LearnedPlace::RevA, "Dismiss"));
}

#[test]
fn the_pane_opened_again_forgets_a_refusal_and_keeps_a_press_on_its_way() {
    let prw = HeldPrw::default();
    let mut harness = activity_window("activity-reopened.json", prw.clone());
    press_learned(&mut harness, LearnedPlace::RevA, "Undo");
    press_learned(&mut harness, LearnedPlace::RevB, "Dismiss");
    prw.answer(0, Err(GONE.into()));
    harness.run_steps(4);
    assert!(harness.query_by_label(GONE).is_some());
    harness.state_mut().close_pane(Pane::Activity);
    harness.run_steps(4);
    assert!(!pane_shown(&harness, Pane::Activity));
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);
    assert!(harness.query_by_label(GONE).is_none());
    assert!(!is_off(&harness, LearnedPlace::RevA, "Undo"));
    assert!(is_off(&harness, LearnedPlace::RevB, "Dismiss"));
}
