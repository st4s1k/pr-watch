// The Activity tab in the new window: what PR Watch did under your name, as `prw` keeps it (`GET /api/activity`). The types
// are tested alone (the world's rows, the kinds listed, what a row opens, the reads the state asks for), then the window
// over a `prw` that records what it was asked: the status bar and the sidebar open it, a page is asked once, a failed read
// keeps the rows. Drawn headless by egui_kittest; nothing opens a window.
mod common;

use common::watching::{activity_world, fix_clock, window, Seen, Watching};
use eframe::egui;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::activity::{
    ActivityAnswer, ActivityAsk, ActivityKind, ActivityRow, ActivityState, RowGo,
};
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::state::SidebarView;
use std::sync::{Arc, Mutex};

fn shown(harness: &Harness<'static, App>, pane: Pane) -> bool {
    harness.state().tree.tiles.find_pane(&pane).is_some()
}

/// The window with the Activity tab shown and read.
fn activity_window(name: &str, prw: Watching) -> Harness<'static, App> {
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
    assert_eq!(answer.path, "/home/user/.pr-watch");
    let first = &answer.items[0];
    assert_eq!(
        (first.repo.as_deref(), first.number),
        (Some("api"), Some(215))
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
            ActivityKind::Config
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
    assert_eq!(state.answer.as_ref().map(|a| a.items.len()), Some(5));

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
    harness.get_by_label("Older").click();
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
    assert!(harness.state().state.activity.failed.is_none());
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
            Some(RowGo::Open("https://github.com/acme/api/pull/215".into())),
            Some(RowGo::Open("https://github.com/acme/web/pull/80".into())),
            None,
            Some(RowGo::Settings),
            None
        ]
    );

    let (prw, _) = Watching::new();
    let mut harness = activity_window("activity-rows.json", prw);
    harness.get_by_label("Updated to v1.261.17").click();
    harness.step();
    assert!(!shown(&harness, Pane::Settings), "an update opens nothing");
    assert!(opened_urls(&harness).is_empty());

    harness
        .get_by_label("api #215: review pass, changes requested")
        .click();
    harness.step();
    assert_eq!(
        opened_urls(&harness),
        ["https://github.com/acme/api/pull/215"]
    );

    harness
        .get_by_label("Settings changed: auto review on")
        .click();
    harness.run_steps(4);
    assert!(
        shown(&harness, Pane::Settings),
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
    assert!(harness.state().state.activity.models_open, "open at start");
    assert!(harness
        .query_by_label("Full review of others' PRs · Opus")
        .is_some());
    assert!(harness
        .query_by_label("9 passes · 2.1 M units a pass · 61 % of the use")
        .is_some());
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
        !shown(&harness, Pane::Activity),
        "the default layout has no Activity tab"
    );
    assert!(asked(&seen).is_empty(), "nothing on screen: no read");
    // the status bar's item, not the icon bar's button: only that one says whether it is picked
    harness
        .query_all_by_label("Activity")
        .find(|node| node.accesskit_node().toggled().is_none())
        .expect("the status bar's Activity item")
        .click();
    harness.run_steps(6);
    assert!(
        shown(&harness, Pane::Activity),
        "the click shows the Activity tab"
    );
    assert_eq!(asked(&seen), [first_page()], "and it is read once");
    assert!(harness
        .query_by_label("api #215: review pass, changes requested")
        .is_some());
}

#[test]
fn the_sidebars_activity_view_lists_the_newest_rows() {
    fix_clock();
    let mut many = activity_world();
    many.items = (1..=10)
        .map(|n| ActivityRow {
            at: "2026-11-23T14:30:00Z".into(),
            kind: "review".into(),
            text: format!("Row {n}"),
            ..ActivityRow::default()
        })
        .collect();
    let (prw, seen) = Watching::new();
    let prw = prw.activity_answers(vec![Ok(many)]);
    let mut harness = window("activity-sidebar.json", prw);
    harness.state_mut().state.sidebar = SidebarView::Activity;
    harness.run_steps(6);
    assert_eq!(
        asked(&seen),
        [first_page()],
        "the view on screen reads it once"
    );
    assert!(harness.query_by_label("Row 1").is_some());
    assert!(
        harness.query_by_label("Row 8").is_some(),
        "the newest eight"
    );
    assert!(harness.query_by_label("Row 9").is_none());
    assert!(!shown(&harness, Pane::Activity));
    harness.get_by_label("Row 2").click();
    harness.run_steps(6);
    assert!(shown(&harness, Pane::Activity), "a click shows the tab");
}

#[test]
fn the_sidebars_view_reads_the_newest_page_apart_from_the_tabs_page() {
    let (prw, seen) = Watching::new();
    let mut state = ActivityState::default();
    state.ask.kind = Some(ActivityKind::Config);
    state.ask.page = 2;
    state.newest.opened(&prw, false);
    assert!(asked(&seen).is_empty(), "not on screen: no read");
    state.newest.opened(&prw, true);
    state.newest.opened(&prw, true);
    assert_eq!(
        asked(&seen),
        [first_page()],
        "the newest page with no filter, whatever the tab picked, and one read as it came into view"
    );
    state.newest.poll();
    assert_eq!(state.newest.answer.as_ref().map(|a| a.items.len()), Some(5));
    assert!(state.answer.is_none(), "the tab's answer is its own");
    assert_eq!(
        (state.ask.kind, state.ask.page),
        (Some(ActivityKind::Config), 2),
        "and the tab keeps what it picked"
    );
    state.newest.opened(&prw, false);
    assert_eq!(asked(&seen).len(), 1, "not while it is off screen");
    state.newest.opened(&prw, true);
    assert_eq!(asked(&seen).len(), 2, "and once more as it comes back");
}

#[test]
fn a_failed_read_of_the_sidebars_view_keeps_its_rows() {
    let (prw, _) = Watching::new();
    let prw = prw.activity_answers(vec![Ok(activity_world()), Err("no answer".into())]);
    let mut state = ActivityState::default();
    state.newest.opened(&prw, true);
    state.newest.poll();
    state.newest.opened(&prw, false);
    state.newest.opened(&prw, true);
    state.newest.poll();
    assert_eq!(state.newest.answer.as_ref().map(|a| a.items.len()), Some(5));
    assert!(!state.newest.is_reading());
}

#[test]
fn the_sidebars_view_shows_the_newest_rows_beside_the_tab_with_its_own() {
    fix_clock();
    let side = ActivityAnswer {
        items: (1..=3)
            .map(|n| ActivityRow {
                at: "2026-11-23T14:30:00Z".into(),
                kind: "review".into(),
                text: format!("Newest {n}"),
                ..ActivityRow::default()
            })
            .collect(),
        ..ActivityAnswer::default()
    };
    let (prw, seen) = Watching::new();
    // the tab is read first in a frame, then the sidebar's view
    let prw = prw.activity_answers(vec![Ok(activity_world()), Ok(side)]);
    let mut harness = window("activity-both.json", prw);
    harness.state_mut().state.sidebar = SidebarView::Activity;
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);
    assert_eq!(asked(&seen), [first_page(), first_page()]);
    assert!(
        harness.query_by_label("Newest 1").is_some(),
        "the sidebar lists the newest page"
    );
    assert!(
        harness
            .query_by_label("api #215: review pass, changes requested")
            .is_some(),
        "the tab lists its own page"
    );
}

#[test]
fn a_my_prs_round_reads_activity_no_more_while_the_tab_and_the_view_show() {
    // each read of Activity opens the Claude Code log of every pass of the week for "Models this week", so only
    // coming into view and a press read it; the My PRs round (every 10 s, Check now) does not
    let (prw, seen) = Watching::new();
    let mut harness = window("activity-no-round.json", prw);
    harness.state_mut().state.sidebar = SidebarView::Activity;
    harness.state_mut().focus_pane(Pane::Activity);
    harness.run_steps(6);
    assert_eq!(
        asked(&seen),
        [first_page(), first_page()],
        "one read for the tab and one for the view as they came on screen"
    );
    for _ in 0..3 {
        harness.state_mut().read_my_prs();
        harness.run_steps(6);
    }
    assert_eq!(
        asked(&seen).len(),
        2,
        "three rounds of My PRs read Activity no more"
    );
    harness.get_by_label("Refresh Activity").click();
    harness.run_steps(6);
    assert_eq!(asked(&seen).len(), 3, "the refresh icon still reads it");
}
