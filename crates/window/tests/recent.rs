// The Recent pane in the new window, a tab of the strip under the panes: what happened, five a page, newest first
// (`GET /api/recent`, paged and worded by `prw`). A line is its kind's icon, its words and "14:41 · 5 min ago" with
// "· by James Okafor"; a line with an address opens that PR, an update line opens the Update available dialog. The types are
// tested alone (a kind each, the line under the words), then the window over a `prw` that records what it was asked: the
// pager shows only past one page, the page is kept across reads, goes back to 1 when another repo is picked and falls to the
// last page when pages go. Drawn headless by egui_kittest.
mod common;

use common::watching::{fix_clock, recent_world, window, Answer, Seen, Watching};
use egui_kittest::{kittest::Queryable, Harness};
use prw_core::clock;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::recent::{Doer, RecentAnswer, RecentAsk, RecentItem, RecentKind};
use std::sync::{Arc, Mutex};

/// The window with Recent shown and read, with all the room the panes beside it leave.
fn open(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    for pane in [Pane::List, Pane::Detail, Pane::Logs, Pane::Sessions] {
        harness.state_mut().close_pane(pane);
    }
    harness.state_mut().focus_pane(Pane::Recent);
    harness.run_steps(8);
    harness
}

fn asked(seen: &Arc<Mutex<Seen>>) -> Vec<RecentAsk> {
    seen.lock().unwrap().recent.clone()
}

const NEW: &str = "api#215: new \u{2192} in_review (check)";
const CUT: &str = "api#209: in_review \u{2192} check_failing (check) on Foo.java";

#[test]
fn the_world_has_five_lines_of_a_page_of_three_with_a_kind_each() {
    let world = recent_world();
    assert_eq!((world.page, world.pages, world.total), (1, 3, 12));
    let kinds: Vec<RecentKind> = world.items.iter().map(RecentItem::kind).collect();
    assert_eq!(
        kinds,
        [
            RecentKind::New,
            RecentKind::Push,
            RecentKind::Failed,
            RecentKind::Released,
            RecentKind::Update
        ]
    );
}

#[test]
fn each_kind_of_line_has_its_own_icon_and_colour_and_an_unknown_one_is_plain() {
    let words = [
        "new",
        "push",
        "reply",
        "resolved",
        "main",
        "released",
        "failed",
        "recovered",
        "update",
    ];
    let looks: Vec<_> = words
        .iter()
        .map(|word| {
            let kind = RecentKind::of(word);
            (format!("{:?}", kind.icon()), format!("{:?}", kind.tone()))
        })
        .collect();
    let mut seen = looks.clone();
    seen.sort();
    seen.dedup();
    assert!(
        seen.len() >= 7,
        "the kinds do not all look alike: {looks:?}"
    );
    assert_eq!(RecentKind::of("event"), RecentKind::Other);
    assert_eq!(RecentKind::of("nonsense"), RecentKind::Other);
}

#[test]
fn a_line_says_when_it_happened_and_who_did_it_unless_its_words_name_them() {
    fix_clock();
    let now = clock::now();
    let mut item = recent_world().items[0].clone();
    assert_eq!(
        item.when(now),
        "14:41 \u{b7} 5 min ago \u{b7} by Lena Kim"
    );
    item.author = Some(Doer {
        said: true,
        ..item.author.clone().unwrap()
    });
    assert_eq!(
        item.when(now),
        "14:41 \u{b7} 5 min ago",
        "the words name them"
    );
    item.author = Some(Doer {
        login: "lena".into(),
        name: None,
        said: false,
    });
    assert_eq!(item.when(now), "14:41 \u{b7} 5 min ago \u{b7} by lena");
    item.author = None;
    assert_eq!(item.when(now), "14:41 \u{b7} 5 min ago");
}

#[test]
fn the_pane_lists_each_line_and_a_cut_path_keeps_its_whole_text_on_hover() {
    let (prw, _) = with_world();
    let mut harness = open("recent-lines.json", prw);
    harness.get_by_label(NEW);
    harness.get_by_label(CUT);
    harness.get_by_label("web#80: held \u{2192} in_review (you)");
    harness.get_by_label("pr-watch updated v1.261.16 \u{2192} v1.261.17");
    harness.get_by_label(CUT).hover();
    harness.run_steps(8);
    assert!(
        harness
            .query_by_label_contains("src/main/java/Foo.java")
            .is_some(),
        "the whole text is on hover"
    );
}

#[test]
fn a_pane_with_no_line_says_nothing_yet() {
    let (prw, _) = with_world();
    let prw = prw.recent_answers(vec![Ok(RecentAnswer {
        items: vec![],
        page: 1,
        pages: 1,
        total: 0,
    })]);
    let harness = open("recent-empty.json", prw);
    harness.get_by_label("Nothing yet");
    assert!(harness.query_by_label("Older").is_none());
}

#[test]
fn the_pager_shows_only_past_one_page() {
    let (prw, _) = with_world();
    let one = RecentAnswer {
        pages: 1,
        total: 5,
        ..recent_world()
    };
    let harness = open("recent-one-page.json", prw.recent_answers(vec![Ok(one)]));
    assert!(harness.query_by_label("Older").is_none());
    assert!(harness.query_by_label("Newer").is_none());
    let (prw, _) = with_world();
    let harness = open("recent-pages.json", prw);
    harness.get_by_label("Page 1 of 3");
    harness.get_by_label("Older");
}

#[test]
fn older_asks_the_next_page_and_the_page_is_kept_across_reads() {
    let (prw, seen) = with_world();
    let mut harness = open("recent-page-kept.json", prw);
    harness.get_by_label("Older").click();
    harness.run_steps(6);
    harness.get_by_label("Page 2 of 3");
    assert_eq!(asked(&seen).last().unwrap().page, 2);
    // the round that reads My PRs reads Recent again: the page it asks is the one on show
    harness.state_mut().read_my_prs();
    harness.run_steps(8);
    assert_eq!(asked(&seen).last().unwrap().page, 2, "the page is kept");
    harness.get_by_label("Page 2 of 3");
    harness.get_by_label("Newer").click();
    harness.run_steps(6);
    assert_eq!(asked(&seen).last().unwrap().page, 1);
}

#[test]
fn another_repo_picked_goes_back_to_page_one_and_asks_for_that_repo() {
    let (prw, seen) = with_world();
    let mut harness = open("recent-repo.json", prw);
    harness.get_by_label("Older").click();
    harness.run_steps(6);
    assert_eq!(asked(&seen).last().unwrap().page, 2);
    harness.state_mut().state.repo_filter = Some("web".into());
    harness.run_steps(8);
    let last = asked(&seen).last().unwrap().clone();
    assert_eq!(
        last,
        RecentAsk {
            repo: Some("web".into()),
            page: 1
        }
    );
    harness.get_by_label("Page 1 of 3");
}

#[test]
fn the_page_falls_to_the_last_when_pages_go() {
    let (prw, seen) = with_world();
    let mut harness = open("recent-falls.json", prw);
    for _ in 0..2 {
        harness.get_by_label("Older").click();
        harness.run_steps(6);
    }
    harness.get_by_label("Page 3 of 3");
    // fewer pages now: prw answers the last of them, and that is the page asked from here on
    seen.lock().unwrap().recent_pages = Some(2);
    harness.state_mut().read_my_prs();
    harness.run_steps(8);
    harness.get_by_label("Page 2 of 2");
    harness.state_mut().read_my_prs();
    harness.run_steps(8);
    assert_eq!(
        asked(&seen).last().unwrap().page,
        2,
        "the page it fell to is kept"
    );
}

#[test]
fn a_failed_read_keeps_the_lines_and_says_why() {
    let (prw, _) = with_world();
    let answers: Vec<Answer<RecentAnswer>> =
        vec![Ok(recent_world()), Err("prw serve is not running".into())];
    let mut harness = open("recent-failed.json", prw.recent_answers(answers));
    harness.state_mut().read_my_prs();
    harness.run_steps(8);
    harness.get_by_label(NEW);
    harness.get_by_label("Recent did not answer: prw serve is not running");
}

#[test]
fn an_update_line_opens_the_update_available_dialog() {
    let (prw, _) = with_world();
    let mut harness = open("recent-update.json", prw);
    assert!(harness.query_by_label("Update available").is_none());
    harness
        .get_by_label("pr-watch updated v1.261.16 \u{2192} v1.261.17")
        .click();
    harness.run_steps(8);
    harness.get_by_label("Update available");
}

#[test]
fn a_line_with_an_address_is_a_link_and_one_without_is_not() {
    let (prw, _) = with_world();
    let harness = open("recent-links.json", prw);
    harness.get_by_role_and_label(eframe::egui::Role::Link, NEW);
    // the update line has no address: its press opens the dialog, so it is a link too, but a plain "other" line is not
    let (prw, _) = with_world();
    let plain = RecentAnswer {
        items: vec![RecentItem {
            at: "2026-11-23T14:00:00Z".into(),
            kind: "other".into(),
            what: "web held it".into(),
            ..RecentItem::default()
        }],
        page: 1,
        pages: 1,
        total: 1,
    };
    let harness = open("recent-plain.json", prw.recent_answers(vec![Ok(plain)]));
    assert!(harness
        .query_by_role_and_label(eframe::egui::Role::Link, "web held it")
        .is_none());
    harness.get_by_label("web held it");
}

/// A `prw` that answers Recent with the world, as the first page of three.
fn with_world() -> (Watching, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    (prw.recent_answers(vec![]), seen)
}
