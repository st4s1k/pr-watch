use crate::common;

use common::watching::{
    cards_world, fix_clock, reviews_world, window, with_row_in, Seen, Watching,
};
use eframe::egui;
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::theme::{self, Tone};
use prw_ui::widgets::Mark;
use prw_window::app::App;
use prw_window::autoreview::AutoReviewLine;
use prw_window::folds::Folds;
use prw_window::keys::Act;
use prw_window::myprs::Cover;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::reviews::{
    Bands, CardGo, CardTone, Checks, Held, PillItem, QueuedLine, ReviewCard, ReviewRowUi,
    ReviewStage, Reviews, ReviewsState, RowKind, RowKindUi, RunTone, Said, REVIEWS_EVERY,
};
use std::sync::{Arc, Mutex};

fn reviews_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(6);
    harness
}

fn reads(seen: &Arc<Mutex<Seen>>) -> usize {
    seen.lock().unwrap().reviews
}

fn presses(seen: &Arc<Mutex<Seen>>) -> Vec<CardAction> {
    seen.lock().unwrap().presses.clone()
}

fn without_rows(bands: Bands) -> Reviews {
    Reviews {
        band: bands,
        cover: None,
    }
}

#[test]
fn the_world_parses_into_bands_with_their_rows_and_words() {
    let answer = reviews_world();
    let names: Vec<&str> = answer.band.bands.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "review_requested",
            "in_review",
            "approved",
            "draft",
            "not_reviewed"
        ]
    );
    assert_eq!(answer.count(), 13, "every PR of the bands");
    let me = &answer.band.bands[0];
    assert_eq!(
        (me.title.as_str(), me.count_words().as_str()),
        ("Review requested", "2")
    );
    assert!(!me.folded);
    assert_eq!(answer.band.bands[1].needs, 1);
    assert!(answer.band.bands[2].folded, "Approved starts folded");

    let first = &me.rows[0];
    assert_eq!(first.key, "api#212");
    assert_eq!(
        (first.number, first.lines),
        (prw_types::PrNumber::new(212), Some(142))
    );
    assert_eq!(first.words, "Lena asked you for a review");
    assert_eq!((first.mark, first.checks), (RowKind::You, Checks::Green));
    assert_eq!(first.url, "https://github.com/acme/api/pull/212");

    let stuck = &answer.band.bands[1].rows[1];
    assert_eq!((stuck.tone, stuck.mark), (RunTone::Stuck, RowKind::Run));
    let failing = &answer.band.bands[1].rows[5];
    assert_eq!(
        (failing.mark, failing.checks, failing.old),
        (RowKind::Fix, Checks::Red, true)
    );
    assert!(answer.cover.is_none());
}

#[test]
fn an_empty_answer_parses_and_a_band_with_no_pr_has_no_count() {
    let answer = serde_json::from_str::<Reviews>(r#"{"band":{"bands":[{"name":"review_requested","title":"Review requested","count":0}],"loading":null,"none":null},"cover":null}"#)
        .expect("an answer with only what it must hold");
    assert_eq!(answer.band.bands[0].count_words(), "");
    assert_eq!(answer.count(), 0);
    let nothing = serde_json::from_str::<Reviews>("{}").expect("no key is an empty answer");
    assert_eq!(nothing.band.bands, []);
}

#[test]
fn a_row_says_how_long_it_waited_and_who_wrote_it() {
    fix_clock();
    let now = prw_types::clock::now();
    let answer = reviews_world();
    let first = &answer.band.bands[0].rows[0];
    assert_eq!(first.age(now).as_deref(), Some("26 min"));
    assert_eq!(first.by(), Some("Lena Kim"));
    let unknown = &answer.band.bands[2].rows[0];
    assert_eq!(unknown.age(now), None, "no time that is known says nothing");
    let bot = &answer.band.bands[4].rows[0];
    assert_eq!(
        bot.by(),
        Some("dependabot"),
        "the login when there is no name"
    );
    assert_eq!(first.size().as_deref(), Some("142 lines"));
    assert_eq!(
        first.label(),
        "Cancel an order once its refund clears, #212, Lena asked you for a review"
    );
}

#[test]
fn a_mark_says_whose_move_it_is_and_a_slow_lock_takes_the_colour() {
    assert!(RowKind::You.mark() == Mark::Ring(Tone::Amber));
    assert!(RowKind::Run.mark() == Mark::Ring(Tone::Blue));
    assert!(RowKind::Fix.mark() == Mark::Diamond);
    assert!(RowKind::Idle.mark() == Mark::Hollow);

    let mut row = reviews_world().band.bands[1].rows[2].clone();
    row.tone = RunTone::Calm;
    assert_eq!(row.words_tone(), Tone::Blue, "a calm review runs in blue");
    row.tone = RunTone::Stuck;
    assert_eq!(row.words_tone(), Tone::Red);
    row.tone = RunTone::Slow;
    assert_eq!(row.words_tone(), Tone::Amber);
    row.tone = RunTone::Paused;
    assert_eq!(row.words_tone(), Tone::Amber);
    let wire: RowKind = serde_json::from_str("\"somebody\"").unwrap();
    assert_eq!(
        wire,
        RowKind::Idle,
        "a word that is not known is nobody's move"
    );
}

#[test]
fn every_row_of_an_open_band_draws_its_title_number_and_words() {
    let (prw, _) = Watching::new();
    let harness = reviews_window("reviews-rows.json", prw);
    let answer = reviews_world();
    for band in &answer.band.bands {
        assert!(
            harness.query_by_label(&band.title).is_some(),
            "the heading of {}",
            band.name
        );
        for row in &band.rows {
            let drawn = harness.query_by_label(&row.label()).is_some();
            assert_eq!(drawn, !band.folded, "the row {} of {}", row.key, band.name);
        }
    }
    assert!(
        harness.query_by_label("PR reviews 13").is_some(),
        "the count at the head"
    );
}

#[test]
fn your_turn_says_its_words_while_it_holds_no_pr() {
    let mut answer = reviews_world();
    answer.band.bands[0].rows.clear();
    answer.band.bands[0].count = 0;
    let (prw, _) = Watching::new();
    let harness = reviews_window(
        "reviews-empty-me.json",
        prw.review_answers(vec![Ok(answer)]),
    );
    assert!(harness
        .query_by_label("Nobody asks you for a review right now")
        .is_some());
    assert!(harness.query_by_label("PR reviews 11").is_some());
}

#[test]
fn no_watched_repo_and_no_card_yet_say_why_and_draw_no_band() {
    let none = Bands {
        none: Some("No repos watched yet. Add one with + on the Repos line.".into()),
        ..Bands::default()
    };
    let (prw, _) = Watching::new();
    let harness = reviews_window(
        "reviews-none.json",
        prw.review_answers(vec![Ok(without_rows(none))]),
    );
    assert!(harness
        .query_by_label("No repos watched yet. Add one with + on the Repos line.")
        .is_some());
    assert!(harness.query_by_label("Review requested").is_none());

    let loading = Bands {
        loading: Some("Checking GitHub for the first time…".into()),
        ..Bands::default()
    };
    let (prw, _) = Watching::new();
    let harness = reviews_window(
        "reviews-loading.json",
        prw.review_answers(vec![Ok(without_rows(loading))]),
    );
    assert!(harness
        .query_by_label("Checking GitHub for the first time…")
        .is_some());
}

#[test]
fn the_pane_reads_once_as_it_shows_and_every_10_s_after() {
    let (prw, seen) = Watching::new();
    let mut state = ReviewsState::default();
    state.poll(&prw, 0.0, false);
    assert_eq!(reads(&seen), 0, "not on screen: no read");
    state.poll(&prw, 1.0, true);
    assert_eq!(reads(&seen), 1, "on screen: a read at once");
    state.poll(&prw, 2.0, true);
    assert_eq!(state.answer().map(Reviews::count), Some(13));
    state.poll(&prw, 2.0 + REVIEWS_EVERY - 1.0, true);
    assert_eq!(reads(&seen), 1, "not due again yet");
    state.poll(&prw, 2.0 + REVIEWS_EVERY, true);
    assert_eq!(reads(&seen), 2, "due: one more");
    state.poll(&prw, 3.0 + REVIEWS_EVERY, false);
    state.poll(&prw, 100.0, false);
    assert_eq!(reads(&seen), 2, "hidden again: nothing by itself");
}

#[test]
fn a_refresh_while_a_read_runs_reads_once_that_one_is_in() {
    let (prw, seen) = Watching::new();
    let mut state = ReviewsState::default();
    state.refresh(&prw);
    state.refresh(&prw);
    assert_eq!(reads(&seen), 1, "one read runs at a time");
    state.poll(&prw, 0.0, false);
    assert_eq!(
        reads(&seen),
        2,
        "the second press is read once the first is in"
    );
    state.poll(&prw, 0.0, false);
    state.poll(&prw, 0.0, false);
    assert_eq!(reads(&seen), 2, "and no more");
}

fn band_open(state: &ReviewsState, name: &str) -> bool {
    let answer = state.answer().expect("an answer is in");
    let band = answer.band.bands.iter().find(|b| b.name == name).unwrap();
    !band.folded || state.take_shown_band(name)
}

#[test]
fn a_link_to_a_card_waits_for_an_answer_read_after_it() {
    let (prw, seen) = Watching::new();
    let prw = prw.review_answers(vec![
        Ok(with_row_in("in_review", false)),
        Ok(with_row_in("approved", true)),
    ]);
    let mut state = ReviewsState::default();
    state.poll(&prw, 1.0, true);
    state.poll(&prw, 1.1, true);
    assert_eq!(
        reads(&seen),
        1,
        "the old answer is in, with the PR in In review"
    );

    state.show("web#78");
    assert!(
        !state.takes_scroll("web#78"),
        "the old answer is no reason to scroll"
    );
    state.poll(&prw, 2.0, true);
    assert_eq!(
        reads(&seen),
        2,
        "a read is asked at once, though none is due"
    );
    state.poll(&prw, 2.1, true);
    assert!(
        band_open(&state, "approved"),
        "the band the PR stands in now opens"
    );
    assert!(state.takes_scroll("web#78"), "and the pane scrolls to it");
    assert!(!state.takes_scroll("web#78"), "once");
}

#[test]
fn a_read_in_flight_when_a_link_is_pressed_is_not_the_answer_it_waits_for() {
    let (prw, seen) = Watching::new();
    seen.lock().unwrap().holding_reviews = true;
    let mut state = ReviewsState::default();
    state.poll(&prw, 1.0, true);
    state.show("web#78");
    let held = seen.lock().unwrap().held_reviews.remove(0);
    held.send(Ok(with_row_in("in_review", false))).unwrap();
    state.poll(&prw, 1.1, true);
    assert!(!state.takes_scroll("web#78"), "it left before the link");
    assert_eq!(reads(&seen), 2, "the link has its own read");

    let held = seen.lock().unwrap().held_reviews.remove(0);
    held.send(Ok(with_row_in("approved", true))).unwrap();
    state.poll(&prw, 1.2, true);
    assert!(band_open(&state, "approved"));
    assert!(state.takes_scroll("web#78"));
}

#[test]
fn a_link_to_a_card_that_no_band_holds_in_the_fresh_answer_is_let_go() {
    let (prw, _) = Watching::new();
    let mut gone = with_row_in("in_review", false);
    gone.band.bands.iter_mut().for_each(|b| b.rows.clear());
    let prw = prw.review_answers(vec![Ok(with_row_in("in_review", false)), Ok(gone)]);
    let mut state = ReviewsState::default();
    state.poll(&prw, 1.0, true);
    state.poll(&prw, 1.1, true);
    state.show("web#78");
    state.poll(&prw, 2.0, true);
    state.poll(&prw, 2.1, true);
    assert!(
        !state.takes_scroll("web#78"),
        "nothing to show: the wish is gone"
    );
}

#[cfg(feature = "plus")]
#[test]
fn the_window_reads_as_the_pane_comes_on_screen_and_refresh_reads_once() {
    let (prw, seen) = Watching::new();
    let mut harness = window("reviews-reads.json", prw);
    assert_eq!(reads(&seen), 0, "the default layout has no PR reviews tab");
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(6);
    assert_eq!(reads(&seen), 1, "one read as it comes on screen");

    harness.get_by_label("Refresh PR reviews").click();
    harness.run_steps(6);
    assert_eq!(reads(&seen), 2, "one read for the press");
}

#[test]
fn a_failed_read_keeps_the_rows_and_says_why() {
    let (prw, _) = Watching::new();
    let prw = prw.review_answers(vec![Ok(reviews_world()), Err("prw serve is gone".into())]);
    let mut harness = reviews_window("reviews-failed.json", prw);
    assert!(harness
        .query_by_label("PR reviews did not answer: prw serve is gone")
        .is_none());
    harness.get_by_label("Refresh PR reviews").click();
    harness.run_steps(6);
    assert!(
        harness
            .query_by_label(&reviews_world().band.bands[0].rows[0].label())
            .is_some(),
        "the rows stay"
    );
    assert!(harness
        .query_by_label("PR reviews did not answer: prw serve is gone")
        .is_some());
    assert_eq!(
        harness.state().state.reviews.failed(),
        Some("prw serve is gone")
    );
}

#[test]
fn a_band_press_stays_when_an_older_read_lands() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("reviews-press-late.json", prw.holding_presses());
    let approved = reviews_world().band.bands[2].rows[0].label();

    seen.lock().unwrap().holding_reviews = true;
    harness.get_by_label("Refresh PR reviews").click();
    harness.run_steps(4);
    harness.get_by_label("Approved").click();
    harness.run_steps(4);
    assert!(harness.query_by_label(&approved).is_some(), "open at once");

    let late = seen.lock().unwrap().held_reviews.remove(0);
    late.send(Ok(reviews_world())).unwrap();
    harness.run_steps(4);
    assert!(
        harness.query_by_label(&approved).is_some(),
        "the older answer does not fold it again"
    );
}

#[test]
fn a_band_press_sends_nothing_to_prw() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("reviews-press.json", prw.holding_presses());
    let reads_before = reads(&seen);
    harness.get_by_label("Approved").click();
    harness.run_steps(4);
    harness.get_by_label("Review requested").click();
    harness.run_steps(4);
    assert!(presses(&seen).is_empty(), "no call for a band");
    assert_eq!(reads(&seen), reads_before, "and no read after it");
}

#[test]
fn a_press_on_one_band_changes_no_other_band() {
    let (prw, _seen) = Watching::new();
    let mut harness = reviews_window("reviews-bands.json", prw.holding_presses());
    let approved = reviews_world().band.bands[2].rows[0].label();
    let requested = reviews_world().band.bands[0].rows[0].label();
    assert!(harness.query_by_label(&requested).is_some());
    harness.get_by_label("Approved").click();
    harness.run_steps(4);
    assert!(harness.query_by_label(&approved).is_some());
    assert!(
        harness.query_by_label(&requested).is_some(),
        "Review requested is as it was"
    );

    harness.get_by_label("Review requested").click();
    harness.run_steps(4);
    assert!(
        harness.query_by_label(&requested).is_none(),
        "Review requested is folded now"
    );
    assert!(
        harness.query_by_label(&approved).is_some(),
        "Approved is as it was"
    );
}

#[test]
fn a_band_starts_as_prw_folds_it_and_a_press_wins() {
    let (prw, _seen) = Watching::new();
    let mut harness = reviews_window("reviews-band-start.json", prw.holding_presses());
    let approved = reviews_world().band.bands[2].rows[0].label();
    assert!(
        harness.query_by_label(&approved).is_none(),
        "Approved starts folded"
    );

    harness.get_by_label("Approved").click();
    harness.run_steps(4);
    harness.get_by_label("Refresh PR reviews").click();
    harness.run_steps(4);
    assert!(
        harness.query_by_label(&approved).is_some(),
        "the press wins over the start"
    );
}

#[test]
fn check_now_reads_the_reviews_again_while_the_pane_shows() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("reviews-check.json", prw.answering_checks());
    let before = reads(&seen);
    harness.state_mut().act(Act::CheckNow);
    harness.run_steps(6);
    assert_eq!(seen.lock().unwrap().checks, 1, "one check asked");
    assert_eq!(reads(&seen), before + 1, "and the pane read once for it");
}

#[test]
fn retry_on_the_offline_cover_runs_a_check() {
    let mut offline = reviews_world();
    offline.cover = Some(Cover {
        line: "Can't reach github.com · VPN or network?".into(),
        sub: "checked again at the next check · last read 14:41 (5 min)".into(),
        retry: true,
        spin: false,
    });
    let (prw, seen) = Watching::new();
    let prw = prw.review_answers(vec![Ok(offline)]).answering_checks();
    let mut harness = reviews_window("reviews-offline.json", prw);
    assert!(harness
        .query_by_label_contains("Can't reach github.com")
        .is_some());
    harness.get_by_label("Retry").click();
    harness.run_steps(4);
    assert_eq!(seen.lock().unwrap().checks, 1, "Retry asks for a check");
}

#[test]
fn the_tab_opens_beside_my_prs_and_the_view_menu_lists_it() {
    assert!(
        Pane::Reviews.in_view_menu(false),
        "PR reviews needs no Jira"
    );
    assert_eq!(
        Pane::Reviews.main_view(),
        Some(prw_window::mainview::MainView::Reviews)
    );
    assert_eq!(Pane::Reviews.title(), "PR reviews");

    let (prw, _) = Watching::new();
    let mut harness = window("reviews-tab.json", prw);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(3);
    assert!(harness.state().on_screen(Pane::Reviews));
}

fn cards_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let prw = prw.review_answers(vec![Ok(cards_world())]);
    reviews_window(name, prw)
}

const AUTHOR_ROW: &str = "Cap the daily orders per customer, #209, Checks failed · Inês fixes them";
const HEAD: &str = "5baf4e2c0a1b2c3d4e5f60718293a4b5c6d7e8f9";

fn approve_press() -> CardAction {
    CardAction::Approve {
        key: "api#220".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(220),
        head: HEAD.into(),
    }
}

#[test]
fn each_card_parses() {
    let answer = cards_world();
    let author = answer.band.bands[1].rows[3].card.as_ref().unwrap();
    assert_eq!(author.pills.len(), 7);
    assert_eq!(
        author.pills[0].tone,
        CardTone::Plain,
        "a change request is a plain pill"
    );
    assert_eq!(author.pills[1].url, None, "a conflict has no page");
    assert_eq!(author.pills[2].tone, CardTone::Red);
    assert_eq!(author.pills[3].tone, CardTone::Amber);
    let pills = |all: bool| {
        let line = author.pill_line(all);
        line.iter()
            .filter(|item| matches!(item, PillItem::Pill(_)))
            .count()
    };
    assert_eq!(pills(false), 5, "the first three checks");
    assert_eq!(pills(true), 7, "every check");
    let more = author.more.as_ref().unwrap();
    assert_eq!(
        (more.words.as_str(), more.less.as_str()),
        ("+2 more", "Show less")
    );
    assert_eq!(more.tone, CardTone::Red);
    assert_eq!(more.less_tip, "Show the first 3 only");
    let tones: Vec<CardTone> = author.line.iter().map(|said| said.tone).collect();
    assert_eq!(
        tones,
        [
            CardTone::Amber,
            CardTone::Muted,
            CardTone::Muted,
            CardTone::Muted,
            CardTone::Muted
        ]
    );
    assert_eq!(author.approve.as_ref().unwrap().words, "Approve again");
    assert!(author.gone.starts_with("Your approval of 9f8e7d6"));

    let running = answer.band.bands[1].rows[1].card.as_ref().unwrap();
    let run = running.run.as_ref().unwrap();
    assert_eq!(run.meta.len(), 2);
    assert_eq!(run.run.steps.len(), 9);
    assert!(run.run.presses[1].ask.is_some(), "Stop asks first");
    assert_eq!(run.run.session.as_ref().unwrap().id, "review-web-81");
    assert!(running.pills[0].busy, "checks that run spin");

    let ready = answer.band.bands[1].rows[0].card.as_ref().unwrap();
    assert_eq!(ready.approve.as_ref().unwrap().head, HEAD);
    assert!(
        answer.band.bands[2].rows[0].card.is_none(),
        "an Approved row has no card"
    );
}

#[test]
fn more_stands_right_after_the_failing_checks() {
    let pill = |words: &str, folded: bool| {
        format!(r#"{{"words":"{words}","tone":"red","folded":{folded}}}"#)
    };
    let pills = [
        pill("Conflicts", false),
        pill("test", false),
        pill("lint", false),
        pill("build", false),
        pill("e2e", true),
        pill("Checks running", false),
        pill("→ release", false),
    ]
    .join(",");
    let more = r#"{"words":"+1 more","less":"Show less","tip":"e2e","lessTip":"","tone":"red"}"#;
    let json = format!(
        r#"{{"band":{{"bands":[{{"name":"author","title":"Author's turn","count":1,"rows":[{{"key":"api#1","card":{{"pills":[{pills}],"more":{more}}}}}]}}]}}}}"#
    );
    let card = serde_json::from_str::<Reviews>(&json).unwrap().band.bands[0].rows[0]
        .card
        .clone()
        .unwrap();
    let words = |all: bool| -> Vec<String> {
        card.pill_line(all)
            .into_iter()
            .map(|item| match item {
                PillItem::Pill(pill) => pill.words.clone(),
                PillItem::More(more) if all => more.less.clone(),
                PillItem::More(more) => more.words.clone(),
            })
            .collect()
    };
    assert_eq!(
        words(false),
        [
            "Conflicts",
            "test",
            "lint",
            "build",
            "+1 more",
            "Checks running",
            "→ release"
        ],
        "after the last failing check and before the pills that follow them"
    );
    assert_eq!(
        words(true),
        [
            "Conflicts",
            "test",
            "lint",
            "build",
            "e2e",
            "Show less",
            "Checks running",
            "→ release"
        ],
        "Show less stands in the same place"
    );
}

#[test]
fn a_lock_seen_only_on_github_carries_its_facts() {
    let lock = serde_json::from_str::<Reviews>(
        r#"{"band":{"bands":[{"name":"reviewing","title":"Reviewing now","count":1,"rows":[{"key":"api#1","card":{"pills":[],"more":null,"notes":"","line":[],"session":[],"gone":"","approve":null,"run":{"meta":[{"words":"26 actions","tone":"","tip":""},{"words":"by session 35fba710","tone":"","tip":""}],"steps":[],"presses":[],"session":null}}}]}]}}"#,
    )
    .unwrap();
    let row = &lock.band.bands[0].rows[0];
    let run = row
        .card
        .as_ref()
        .and_then(|card| card.run.as_ref())
        .unwrap();
    assert_eq!(run.meta.len(), 2);
    assert!(run.run.steps.is_empty(), "and there is no step to draw");
}

fn toggled(harness: &Harness<'static, App>, row: &str) -> Option<egui::accesskit::Toggled> {
    harness.get_by_label(row).accesskit_node().toggled()
}

fn picked<'a>(harness: &'a Harness<'static, App>) -> Option<&'a str> {
    harness.state().state.reviews.picked()
}

fn pick(harness: &mut Harness<'static, App>, row: &str) {
    harness.get_by_label(row).click();
    harness.run_steps(4);
}

fn open_detail(harness: &mut Harness<'static, App>, key: &str) {
    harness
        .get_by_label(&format!("Open Detail for {key}"))
        .click();
    harness.run_steps(4);
}

#[test]
fn a_click_on_a_row_picks_it_and_opens_no_card() {
    use egui::accesskit::Toggled;
    let (prw, _) = Watching::new();
    let mut harness = cards_window("reviews-pick.json", prw);
    assert_eq!(toggled(&harness, AUTHOR_ROW), Some(Toggled::False));
    assert!(!harness.state().on_screen(Pane::Detail));
    assert!(
        harness.query_by_label("Stages").is_none(),
        "list rows carry no Stages button"
    );

    pick(&mut harness, AUTHOR_ROW);
    assert_eq!(picked(&harness), Some("api#209"));
    assert_eq!(toggled(&harness, AUTHOR_ROW), Some(Toggled::True));
    assert!(
        !harness.state().on_screen(Pane::Detail),
        "single-click selects without opening a closed Detail"
    );

    open_detail(&mut harness, "api#209");
    assert!(harness.state().on_screen(Pane::Detail));
    let detail = harness.state().pane_rect(Pane::Detail).unwrap();
    for words in ["Conflicts", "Approve again", "What it did", "Stages"] {
        let rect = harness.get_by_label(words).rect();
        assert!(detail.contains_rect(rect), "{words} {rect:?} in {detail:?}");
    }
    let did = harness.get_by_label("What it did").rect();
    let stages = harness.get_by_label("Stages").rect();
    assert!(
        stages.left() > did.right(),
        "Stages stands after What it did: did={did:?}, stages={stages:?}"
    );

    pick(&mut harness, AUTHOR_ROW);
    assert_eq!(
        picked(&harness),
        Some("api#209"),
        "a second click keeps the pick"
    );
}

#[test]
fn a_pr_that_needs_you_opens_no_card_by_itself() {
    let (prw, _) = Watching::new();
    let mut harness = cards_window("reviews-no-self.json", prw);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(4);
    assert_eq!(cards_world().band.bands[1].needs, 1);
    assert_eq!(picked(&harness), None);
    for words in [
        "Approve",
        "Opus",
        "review done · open for questions until 15:40",
    ] {
        assert!(harness.query_by_label(words).is_none(), "{words}");
    }
    harness.get_by_label("Pick a pull request in PR reviews");
}

#[test]
fn a_review_card_with_no_stage_or_a_null_one_still_reads() {
    for card in ["{}", r#"{"stage":null}"#] {
        let card = serde_json::from_str::<ReviewCard>(card).unwrap();
        assert_eq!(card.stage, ReviewStage::default());
    }
}

#[test]
fn every_review_card_of_the_worlds_says_its_stage() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/worlds");
    let mut cards = 0;
    let mut silent = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if !file.starts_with("reviews") {
            continue;
        }
        let world: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let bands = world["band"]["bands"].as_array().unwrap();
        for row in bands.iter().flat_map(|b| b["rows"].as_array().unwrap()) {
            let Some(card) = row.get("card").filter(|card| !card.is_null()) else {
                continue;
            };
            cards += 1;
            if !card["stage"].is_object() {
                silent.push(format!("{file}: {}", row["key"]));
            }
        }
    }
    assert!(cards > 0, "the worlds have review cards");
    assert!(
        silent.is_empty(),
        "PR Watch sends a stage with every card, these have none: {silent:#?}"
    );
}

fn said(words: &str) -> Said {
    Said {
        words: words.into(),
        ..Said::default()
    }
}

fn every_part() -> Reviews {
    let mut world = cards_world();
    let running = world.band.bands[1].rows[1].card.clone().unwrap();
    let card = world.band.bands[1].rows[3].card.as_mut().unwrap();
    card.notes = "stopped before its verdict".into();
    card.run = running.run;
    card.stage = running.stage;
    card.queued = Some(QueuedLine {
        words: "Queued for a third try".into(),
        held: Some(Held {
            prompt: "the prompt".into(),
            key: "api#209".into(),
            copy: said("Copy as prompt"),
            mine: said("Open in my session"),
        }),
        ..QueuedLine::default()
    });
    card.session = vec![said("open for questions")];
    card.stops = vec!["the time limit ran out".into()];
    card.resume = Some(CardGo {
        words: "Resume".into(),
        ..CardGo::default()
    });
    world
}

#[test]
fn detail_holds_every_part_of_the_card_in_order() {
    let (prw, _) = Watching::new();
    let mut harness = reviews_window(
        "reviews-every-part.json",
        prw.review_answers(vec![Ok(every_part())]),
    );
    harness.set_size(egui::vec2(1600.0, 1400.0));
    harness.step();
    open_detail(&mut harness, "api#209");
    let detail = harness.state().pane_rect(Pane::Detail).unwrap();
    let top_in_detail = |words: &str| {
        harness
            .query_all_by_label(words)
            .find(|node| detail.contains_rect(node.rect()))
            .unwrap_or_else(|| panic!("{words} not in Detail"))
            .rect()
            .top()
    };
    let order = [
        "Cap the daily orders per customer",
        "api #209 ↗",
        "by Inês Duarte · 64 lines",
        "Queued",
        "Approve again",
        "Open blockers",
        "Conflicts",
        "Queued for a third try",
        "Try 1 stopped",
        "12 actions",
        "reading 4 files · working",
        "Open terminal",
    ];
    let tops: Vec<(&str, f32)> = order.map(|words| (words, top_in_detail(words))).to_vec();
    for pair in tops.windows(2) {
        assert!(pair[0].1 < pair[1].1, "{:?} above {:?}", pair[0], pair[1]);
    }
    for words in [
        "Copy as prompt",
        "Open in my session",
        "Resume",
        "Move to Not reviewed",
        "What it did",
        "Stages",
        "Pause",
        "Stop",
    ] {
        harness.get_by_label(words);
    }
    for fold in ["Description", "Reviewers", "Settled"] {
        harness
            .get_by_role_and_label(egui::Role::Button, fold)
            .click();
        harness.run_steps(2);
    }
    for hidden_in_folds in [
        "stopped before its verdict",
        "open for questions",
        "Your approval of 9f8e7d6 was dropped by this review: its findings stand",
        "2 findings",
    ] {
        harness.get_by_label(hidden_in_folds);
    }
}

#[test]
fn each_secondary_fold_of_review_detail_opens_closes_and_keeps_its_state() {
    let mut world = every_part();
    world.band.bands[1].rows[3]
        .card
        .as_mut()
        .unwrap()
        .auto_review = Some(AutoReviewLine {
        on: false,
        words: "From the repo rule".into(),
    });
    let (prw, _) = Watching::new();
    let mut harness = reviews_window(
        "reviews-fold-heads.json",
        prw.review_answers(vec![Ok(world)]),
    );
    harness.set_size(egui::vec2(1600.0, 1400.0));
    harness.step();
    open_detail(&mut harness, "api#209");
    let heads = [
        (
            "Description",
            "description",
            egui::Role::Label,
            "stopped before its verdict",
        ),
        (
            "Reviewers",
            "reviewers",
            egui::Role::Label,
            "open for questions",
        ),
        ("Settled", "settled", egui::Role::Label, "2 findings"),
        (
            "Auto review",
            "auto_review",
            egui::Role::CheckBox,
            "Auto review",
        ),
    ];
    for (head, part, role, inside) in heads {
        let shown = |harness: &Harness<'static, App>| {
            let detail = harness.state().pane_rect(Pane::Detail).unwrap();
            harness
                .query_all_by_role_and_label(role, inside)
                .any(|node| detail.contains_rect(node.rect()))
        };
        let kept = |harness: &Harness<'static, App>| {
            harness
                .state()
                .state
                .folds
                .open(&Folds::review_part("api#209", part), false)
        };
        assert!(!shown(&harness), "{head} starts closed");
        for open in [true, false] {
            harness
                .get_by_role_and_label(egui::Role::Button, head)
                .click();
            harness.run_steps(2);
            assert_eq!(shown(&harness), open, "{head} shows its content: {open}");
            assert_eq!(kept(&harness), open, "{head} keeps its state: {open}");
        }
    }
}

#[test]
fn detail_of_a_pr_with_only_a_title_and_an_author_draws_no_other_line() {
    let bare = serde_json::from_str::<Reviews>(
        r#"{"band":{"bands":[{"name":"in_review","title":"In review","count":1,"rows":[{"key":"api#7","repo":"api","number":7,"title":"Bare","author":"lena"}]}]}}"#,
    )
    .unwrap();
    let row = bare.band.bands[0].rows[0].label();
    let (prw, _) = Watching::new();
    let mut harness = reviews_window("reviews-bare.json", prw.review_answers(vec![Ok(bare)]));
    let _ = row;
    open_detail(&mut harness, "api#7");
    harness.get_by_label("Bare");
    harness.get_by_label("api #7 ↗");
    let by = harness.get_by_label("by lena").rect();
    let detail = harness.state().pane_rect(Pane::Detail).unwrap();
    let below: Vec<String> = harness
        .root()
        .children_recursive()
        .filter(|node| node.accesskit_node().bounding_box().is_some())
        .filter(|node| {
            let rect = node.rect();
            detail.contains_rect(rect) && rect.top() >= by.bottom()
        })
        .filter_map(|node| node.accesskit_node().value())
        .collect();
    assert_eq!(below, Vec::<String>::new());
}

#[test]
fn detail_follows_the_picked_pr_and_empties_when_it_leaves() {
    let mut changed = cards_world();
    let card = changed.band.bands[1].rows[3].card.as_mut().unwrap();
    card.notes = "a fresh note".into();
    let mut gone = cards_world();
    gone.band.bands[1].rows.remove(3);
    let (prw, _) = Watching::new();
    let mut harness = reviews_window(
        "reviews-follow.json",
        prw.review_answers(vec![Ok(cards_world()), Ok(changed), Ok(gone)]),
    );
    open_detail(&mut harness, "api#209");
    harness
        .get_by_role_and_label(egui::Role::Button, "Description")
        .click();
    harness.run_steps(2);
    assert!(harness.query_by_label("a fresh note").is_none());

    harness.get_by_label("Refresh PR reviews").click();
    harness.run_steps(6);
    harness.get_by_label("a fresh note");

    harness.get_by_label("Refresh PR reviews").click();
    harness.run_steps(6);
    harness.get_by_label("Pick a pull request in PR reviews");
    assert!(harness.query_by_label("Approve again").is_none());
}

#[test]
fn a_queued_card_says_what_it_waits_for() {
    let (prw, _) = Watching::new();
    let mut harness = cards_window("reviews-queued.json", prw);
    open_detail(&mut harness, "api#216");
    harness
        .get_by_role_and_label(egui::Role::Button, "Description")
        .click();
    harness.run_steps(2);
    harness.get_by_label("waits: 2 of your 3 comments unanswered · starts by 15:10 at the latest");
}

#[test]
fn the_pr_number_opens_its_page_and_picks_nothing() {
    let (prw, _) = Watching::new();
    let mut harness = cards_window("reviews-number.json", prw);
    harness.get_by_label("#209 ↗").click();
    harness.run_steps(4);
    assert_eq!(picked(&harness), None, "the link is no click on the row");
}

#[test]
fn approve_is_sent_once_with_its_head() {
    let (prw, seen) = Watching::new();
    let mut harness = cards_window("reviews-approve.json", prw.holding_presses());
    open_detail(&mut harness, "api#220");
    harness
        .get_by_role_and_label(egui::Role::Link, "Approve")
        .click();
    harness.step();
    harness.step();
    harness.get_by_label("Approving\u{2026}");
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Approve")
        .is_none());
    assert_eq!(
        presses(&seen),
        [approve_press()],
        "once while it is in flight, at the head `prw` named"
    );
}

#[test]
fn a_refused_approve_puts_the_link_back_with_its_reason() {
    let (prw, seen) = Watching::new();
    let mut harness = cards_window("reviews-approve-refused.json", prw.holding_presses());
    open_detail(&mut harness, "api#220");
    harness
        .get_by_role_and_label(egui::Role::Link, "Approve")
        .click();
    harness.run_steps(4);
    let answer = seen.lock().unwrap().held.remove(0);
    answer.send(Err("no token".into())).unwrap();
    harness.run_steps(6);
    harness.get_by_role_and_label(egui::Role::Link, "Approve");
    assert!(harness.query_by_label("Approving\u{2026}").is_none());
    assert_eq!(
        harness.query_all_by_label("no token").count(),
        2,
        "in the card's bar and in the status bar"
    );
}

#[test]
fn approve_again_is_the_same_press_on_its_own_pr() {
    let (prw, seen) = Watching::new();
    let mut harness = cards_window("reviews-approve-again.json", prw.holding_presses());
    open_detail(&mut harness, "api#209");
    harness.get_by_label("Your approval of 9f8e7d6 was dropped by this review: its findings stand");
    harness
        .get_by_role_and_label(egui::Role::Link, "Approve again")
        .click();
    harness.run_steps(4);
    assert_eq!(
        presses(&seen),
        [CardAction::Approve {
            key: "api#209".into(),
            repo: "api".into(),
            number: prw_types::PrNumber::new(209),
            head: "9f8e7d6c5b4a3f2e1d0c9b8a7f6e5d4c3b2a1908".into(),
        }]
    );
}

#[test]
fn a_finished_approve_reads_reviews_again() {
    let (prw, seen) = Watching::new();
    let mut harness = cards_window("reviews-approved.json", prw.holding_presses());
    open_detail(&mut harness, "api#220");
    harness
        .get_by_role_and_label(egui::Role::Link, "Approve")
        .click();
    harness.run_steps(4);
    let before = reads(&seen);
    assert_eq!(before, 1, "no read yet for a press that waits");

    let answer = seen.lock().unwrap().held.remove(0);
    answer.send(Ok("Approved".into())).unwrap();
    harness.run_steps(4);
    assert_eq!(
        reads(&seen),
        before + 1,
        "the card shows what `prw` kept now"
    );
}

#[test]
fn more_shows_every_check_and_show_less_folds_them() {
    let (prw, _) = Watching::new();
    let mut harness = cards_window("reviews-more.json", prw);
    open_detail(&mut harness, "api#209");
    harness.get_by_label("build");
    assert!(
        harness.query_by_label("e2e").is_none(),
        "only the first three"
    );
    assert!(harness.query_by_label("Show less").is_none());

    harness.get_by_label("+2 more").click();
    harness.run_steps(4);
    harness.get_by_label("e2e");
    harness.get_by_label("PR Size Labeler");
    harness.get_by_label("Show less");
    assert!(harness.query_by_label("+2 more").is_none());

    harness.get_by_label("Show less").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("e2e").is_none(), "folded again");
    harness.get_by_label("+2 more");
    assert_eq!(picked(&harness), Some("api#209"), "the pick stays");
}

#[test]
fn a_running_card_pauses_and_stop_asks_first() {
    let (prw, seen) = Watching::new();
    let mut harness = cards_window("reviews-running.json", prw.holding_presses());
    open_detail(&mut harness, "web#81");
    harness.get_by_label("12 actions");
    harness.get_by_label("reading 4 files · working");

    let pause = || CardAction::Press {
        key: "web#81".into(),
        repo: "web".into(),
        number: prw_types::PrNumber::new(81),
        word: "review-pause".into(),
        auto: false,
        ask: prw_types::AskFor::Full,
    };
    harness
        .get_by_role_and_label(egui::Role::Link, "Pause")
        .click();
    harness.run_steps(2);
    harness.get_by_label("Pausing\u{2026}");
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Pause")
        .is_none());
    assert_eq!(presses(&seen), [pause()], "Pause goes out once");

    let question = "Stop the review of web #81?";
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(4);
    harness.get_by_label(question);
    assert_eq!(presses(&seen).len(), 1, "nothing is sent before the answer");
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert!(harness.query_by_label(question).is_none());
    assert_eq!(presses(&seen).len(), 1, "Cancel sends nothing");

    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(4);
    assert_eq!(
        presses(&seen)[1],
        CardAction::Press {
            key: "web#81".into(),
            repo: "web".into(),
            number: prw_types::PrNumber::new(81),
            word: "review-stop".into(),
            auto: false,
            ask: prw_types::AskFor::Full,
        },
        "the red button sends Stop"
    );
    harness.get_by_label("Stopping\u{2026}");
}

#[test]
fn open_terminal_on_a_running_card_shows_its_screen() {
    let (prw, seen) = Watching::new();
    let mut harness = cards_window("reviews-terminal.json", prw);
    open_detail(&mut harness, "web#81");
    assert!(
        seen.lock().unwrap().screens.is_empty(),
        "nothing is read before the press"
    );

    harness
        .get_by_role_and_label(egui::Role::Link, "Open terminal")
        .click();
    harness.run_steps(4);
    assert_eq!(
        seen.lock().unwrap().screens,
        ["review-web-81"],
        "its screen is read once, by the session's id"
    );
    let shown = harness.state().state.sessions.screen.as_ref();
    assert_eq!(
        shown.map(|view| (view.id.as_str(), view.name.as_str())),
        Some(("review-web-81", "web #81: its review session"))
    );
    assert!(
        presses(&seen).is_empty(),
        "Open terminal presses nothing of prw's"
    );
}

#[test]
fn a_row_with_no_card_shows_its_head_in_detail() {
    let (prw, _) = Watching::new();
    let mut harness = cards_window("reviews-no-card.json", prw);
    harness.get_by_label("Approved").click();
    harness.run_steps(4);
    open_detail(&mut harness, "api#201");
    assert_eq!(picked(&harness), Some("api#201"));
    harness.get_by_label("api #201 ↗");
}

#[test]
fn a_pass_ending_in_the_store_shows_ended_within_one_second() {
    fix_clock();
    let since = prw_types::clock::now();
    let reviewing = Reviews {
        band: Bands {
            bands: vec![prw_window::reviews::ReviewBand {
                name: "reviewing".into(),
                title: "Reviewing now".into(),
                count: 1,
                rows: vec![prw_window::reviews::ReviewRow {
                    key: "auth#276".into(),
                    repo: "auth".into(),
                    number: prw_types::PrNumber::new(276),
                    title: "Fix verdict lag".into(),
                    mark: RowKind::Run,
                    words: "Verdict".into(),
                    pass: Some(prw_window::reviews::PassState {
                        state: "reviewing".into(),
                        since,
                    }),
                    ..prw_window::reviews::ReviewRow::default()
                }],
                ..prw_window::reviews::ReviewBand::default()
            }],
            ..Bands::default()
        },
        cover: None,
    };
    let ended = Reviews {
        band: Bands {
            bands: vec![prw_window::reviews::ReviewBand {
                name: "ready".into(),
                title: "Ready for your approval".into(),
                count: 1,
                rows: vec![prw_window::reviews::ReviewRow {
                    key: "auth#276".into(),
                    repo: "auth".into(),
                    number: prw_types::PrNumber::new(276),
                    title: "Fix verdict lag".into(),
                    mark: RowKind::You,
                    words: "Ready to approve".into(),
                    pass: Some(prw_window::reviews::PassState {
                        state: "ended".into(),
                        since,
                    }),
                    ..prw_window::reviews::ReviewRow::default()
                }],
                ..prw_window::reviews::ReviewBand::default()
            }],
            ..Bands::default()
        },
        cover: None,
    };
    let (prw, seen) = Watching::new();
    let (prw, notify) = prw.with_changes();
    let prw = prw.review_answers(vec![Ok(reviewing), Ok(ended)]);
    let mut harness = reviews_window("reviews-ended-fast.json", prw);
    assert!(harness
        .query_by_label("Fix verdict lag, #276, Verdict")
        .is_some());

    notify.send(()).unwrap();
    harness.input_mut().predicted_dt = 0.25;
    harness.step();
    harness.step();

    assert!(harness
        .query_by_label("Fix verdict lag, #276, Ready to approve")
        .is_some());
    let lags = seen.lock().unwrap().lags.clone();
    assert_eq!(
        lags,
        vec![
            ("auth#276".into(), "reviewing".into(), 0),
            ("auth#276".into(), "ended".into(), 0),
        ]
    );
}

#[cfg(feature = "plus")]
fn passing(state: &str, since: i64) -> Reviews {
    let body = format!(
        r#"{{"band":{{"bands":[{{"name":"reviewing","count":1,"rows":[{{"key":"auth#317","title":"Late","number":317,"pass":{{"state":"{state}","since":{since}}}}}]}}]}}}}"#
    );
    serde_json::from_str::<Reviews>(&body).unwrap()
}

#[cfg(feature = "plus")]
fn lags_after_looking_away(
    name: &str,
    away: impl FnOnce(&mut Harness<'static, App>),
    back: impl FnOnce(&mut Harness<'static, App>),
) -> Vec<(String, String, i64)> {
    fix_clock();
    let since = prw_types::clock::now() - 1553;
    let (prw, seen) = Watching::new();
    let (prw, notify) = prw.with_changes();
    let prw = prw.review_answers(vec![
        Ok(passing("ending", since - 1)),
        Ok(passing("ended", since)),
    ]);
    let mut harness = reviews_window(name, prw);
    away(&mut harness);
    harness.run_steps(2);
    back(&mut harness);
    harness.run_steps(2);
    notify.send(()).unwrap();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 2, "the change was read");
    let lags = seen.lock().unwrap().lags.clone();
    lags
}

#[cfg(feature = "plus")]
#[test]
fn a_pass_that_ended_while_reviews_was_not_on_screen_is_not_a_lag() {
    let lags = lags_after_looking_away(
        "reviews-lag-away.json",
        |harness| harness.state_mut().focus_pane(Pane::List),
        |harness| harness.state_mut().focus_pane(Pane::Reviews),
    );
    assert_eq!(lags, vec![]);
}

#[cfg(feature = "plus")]
fn minimize(harness: &mut Harness<'static, App>, minimized: bool) {
    let viewports = &mut harness.input_mut().viewports;
    let root = viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
    root.minimized = Some(minimized);
}

#[cfg(feature = "plus")]
fn focus(harness: &mut Harness<'static, App>, focused: bool) {
    let viewports = &mut harness.input_mut().viewports;
    let root = viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
    root.focused = Some(focused);
}

#[cfg(feature = "plus")]
#[test]
fn a_pass_that_ended_while_the_window_was_minimized_is_not_a_lag() {
    let lags = lags_after_looking_away(
        "reviews-lag-minimized.json",
        |harness| minimize(harness, true),
        |harness| minimize(harness, false),
    );
    assert_eq!(lags, vec![]);
}

#[cfg(feature = "plus")]
#[test]
fn a_pass_that_ended_while_the_window_was_unfocused_is_not_a_lag() {
    fix_clock();
    let since = prw_types::clock::now();
    let (prw, seen) = Watching::new();
    let (prw, notify) = prw.with_changes();
    let prw = prw.review_answers(vec![
        Ok(passing("ending", since - 1)),
        Ok(passing("ended", since)),
    ]);
    let mut harness = reviews_window("reviews-lag-unfocused.json", prw);
    focus(&mut harness, false);
    harness.run_steps(2);
    prw_types::clock::fix("2026-11-23T14:46:11Z");
    focus(&mut harness, true);
    harness.run_steps(2);
    notify.send(()).unwrap();
    harness.run_steps(4);
    assert_eq!(reads(&seen), 2, "the change was read");
    let lags = seen.lock().unwrap().lags.clone();
    assert_eq!(lags, vec![]);
}

#[test]
fn a_shown_reviews_pane_draws_again_while_its_read_is_out() {
    let (prw, seen) = Watching::new();
    seen.lock().unwrap().holding_reviews = true;
    let mut reviews = prw_window::reviews::ReviewsState::default();
    reviews.poll(&prw, 0.0, true);
    assert_eq!(
        reviews.next_wait(0.0, true),
        Some(prw_window::reviews::REVIEWS_EVERY)
    );
    assert_eq!(reviews.next_wait(0.0, false), None);
}

#[test]
fn a_review_row_hover_does_not_repeat_the_row() {
    let first = reviews_world().band.bands[0].rows[0].clone();
    let hover = |width: f32| {
        let (prw, _) = Watching::new();
        let mut harness = reviews_window("reviews-hover.json", prw);
        harness.state_mut().frame.left_labels = false;
        harness.state_mut().frame.right_labels = false;
        harness.set_size(egui::vec2(width, 700.0));
        harness.run_steps(4);
        let row = harness.get_by_label(&first.label()).rect();
        harness.hover_at(egui::pos2(row.center().x, row.top() + theme::ROW / 2.0));
        harness.run_steps(8);
        let title = harness.query_all_by_label(&first.title).count();
        let words = harness.query_all_by_label(&first.words).count();
        (title, words)
    };
    assert_eq!(
        hover(1600.0),
        (0, 1),
        "wide row keeps title off tooltip while prose moves to hover"
    );
    assert_eq!(hover(300.0), (1, 1), "the cut title and words show in full");
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn in_review_counts_need_you_when_folded() {
    let render_folded = |needs: usize, suffix: &str| {
        let mut world = cards_world();
        world.band.bands[1].needs = needs;
        let (prw, _) = Watching::new();
        let mut harness = reviews_window(
            &format!("reviews-needs-{suffix}.json"),
            prw.review_answers(vec![Ok(world)]),
        );
        harness.get_by_label("In review").click();
        harness.run_steps(4);
        assert!(harness.query_by_label("Approve").is_none());
        harness.render().expect("render reviews pane")
    };
    let with_needs = render_folded(1, "with");
    let without_needs = render_folded(0, "without");
    assert_ne!(
        with_needs.as_raw(),
        without_needs.as_raw(),
        "folded In review renders the '1 needs you' header note"
    );
    assert_eq!(prw_window::reviewspane::ReviewsPane::needs_words(0), None);
    assert_eq!(
        prw_window::reviewspane::ReviewsPane::needs_words(1).as_deref(),
        Some("1 needs you")
    );
    assert_eq!(
        prw_window::reviewspane::ReviewsPane::needs_words(2).as_deref(),
        Some("2 need you")
    );
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn panels_two_and_three_draw_in_dark_and_light() {
    use prw_ui::themes::Scheme;
    for dark in [true, false] {
        let palette = Scheme::default_for(dark).palette;
        let stopped =
            serde_json::from_str::<Reviews>(common::fixed::REVIEWS_STOPPED_WORLD).unwrap();
        let (prw, _) = Watching::new();
        let mut harness = reviews_window(
            &format!("reviews-themes-{dark}.json"),
            prw.review_answers(vec![Ok(cards_world()), Ok(stopped)]),
        );
        theme::install(&harness.ctx, palette);
        harness.run_steps(4);
        harness.get_by_label("Review requested");
        harness.get_by_label("In review");
        harness.get_by_label("Ready to approve");
        harness.get_by_label("Reviewing");
        harness.get_by_label("Queued");
        harness.get_by_label("Changes asked");
        open_detail(&mut harness, "api#209");
        harness.get_by_label("Move to Not reviewed");
        let _ = harness.render().expect("render panel 2");
        harness.get_by_label("Refresh PR reviews").click();
        harness.run_steps(4);
        harness.get_by_label("Stopped");
        open_detail(&mut harness, "api#212");
        harness.get_by_label("Try 1 stopped");
        harness.get_by_label("Try 2 stopped");
        harness.get_by_label("Resume");
        let _ = harness.render().expect("render panel 3");
    }
}

#[test]
fn pr_reviews_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("PR reviews").draws_fewer_rows_than_it_holds();
}

#[test]
fn a_review_picked_out_of_view_is_scrolled_in() {
    let long =
        crate::long::Long::world(common::fixed::REVIEWS_WORLD, &[("/band/bands/1/rows", 60)]);
    let prs = serde_json::from_str::<prw_window::myprs::MyPrs>(common::fixed::WORLD)
        .expect("a my-prs world");
    let prw = common::fixed::Fixed::new(prs, common::fixed::TICKETS_WORLD, long);
    let mut harness = crate::screen::window("reviews-scroll-in", prw, |app| {
        crate::screen::only(app, Pane::Reviews);
    });
    harness.run_steps(8);
    let row = {
        let answer = harness.state().state.reviews.answer();
        answer.expect("an answer is in").band.bands[1].rows[50].clone()
    };
    assert!(
        harness.query_by_label(&row.label()).is_none(),
        "row 50 starts out of view, not drawn"
    );
    harness.state_mut().state.reviews.show(&row.key);
    harness.run_steps(8);
    harness.get_by_label(&row.label());
}

#[test]
fn calm_review_row_is_52px_with_four_fields_max_one_blocker_and_hover_details() {
    use prw_ui::themes::Scheme;
    let world = cards_world();
    let row_conflict = &world.band.bands[1].rows[3];
    let mut red_ci_only = world.band.bands[0].rows[0].clone();
    red_ci_only.checks = Checks::Red;
    for dark in [true, false] {
        let mut only_ci = serde_json::from_str::<Reviews>("{}").unwrap();
        only_ci.band.bands.push(prw_window::reviews::ReviewBand {
            name: "in_review".into(),
            title: "In review".into(),
            count: 2,
            rows: vec![row_conflict.clone(), red_ci_only.clone()],
            ..Default::default()
        });
        let (prw, _) = Watching::new();
        let mut harness = reviews_window(
            &format!("calm-review-row-{dark}.json"),
            prw.review_answers(vec![Ok(only_ci)]),
        );
        theme::install(&harness.ctx, Scheme::default_for(dark).palette);
        harness.run_steps(4);

        let rect = harness.get_by_label(&row_conflict.label()).rect();
        assert!(
            (rect.height() - 52.0).abs() <= 0.5,
            "calm review row height should be 52 px, got {}",
            rect.height()
        );
        assert!(
            harness.query_by_label("Conflict").is_some(),
            "conflict badge shows when Conflicts pill exists"
        );
        assert!(
            harness.query_by_label("CI failed").is_some(),
            "CI failed badge shows when checks fail without conflict"
        );
        assert!(
            harness.query_by_label_contains("64 lines").is_none(),
            "line count must not clutter line 2"
        );
        assert!(
            harness.query_by_label(&row_conflict.words).is_none(),
            "prose words must not clutter line 2"
        );

        harness.hover_at(rect.center());
        harness.run_steps(6);
        assert!(
            harness.query_by_label("64 lines").is_some(),
            "hover tooltip surfaces line count"
        );
        assert!(
            harness.query_by_label(&row_conflict.words).is_some(),
            "hover tooltip surfaces prose words"
        );
    }
}

#[test]
fn review_detail_shows_others_pr_stages_open_blockers_and_collapsed_secondary_folds() {
    use prw_ui::themes::Scheme;
    for dark in [true, false] {
        let (prw, _) = Watching::new();
        let mut harness = reviews_window(
            &format!("calm-review-detail-{dark}.json"),
            prw.review_answers(vec![Ok(cards_world())]),
        );
        theme::install(&harness.ctx, Scheme::default_for(dark).palette);
        harness.run_steps(4);

        open_detail(&mut harness, "api#209");
        let detail = harness.state().pane_rect(Pane::Detail).unwrap();
        for stage in ["Queued", "Review", "Changes asked", "Merge"] {
            assert!(
                harness
                    .query_all_by_label(stage)
                    .any(|n| detail.contains_rect(n.rect())),
                "others'-PR stage {stage} in Detail"
            );
        }
        assert!(
            !harness
                .query_all_by_label("Approved")
                .any(|n| detail.contains_rect(n.rect())),
            "Approve again with active findings must not show Approved in stage strip"
        );
        assert_eq!(
            harness
                .query_all_by_label("Changes asked")
                .filter(|n| detail.contains_rect(n.rect()))
                .count(),
            3,
            "Changes asked renders as header tag, stage 3, and GitHub change-request pill"
        );
        assert!(
            !harness
                .query_all_by_label("Fix")
                .any(|n| detail.contains_rect(n.rect())),
            "others'-PR Detail must not show Fix stage"
        );
        assert!(
            !harness
                .query_all_by_label("Push")
                .any(|n| detail.contains_rect(n.rect())),
            "others'-PR Detail must not show Push stage"
        );
        assert!(
            harness
                .query_all_by_label("Open blockers")
                .any(|n| detail.contains_rect(n.rect())),
            "Open blockers surfaced at top"
        );
        for fold in ["Settled", "Auto review"] {
            harness.get_by_role_and_label(egui::Role::Button, fold);
        }
        assert!(
            harness
                .query_by_role_and_label(egui::Role::CheckBox, "Auto review")
                .is_none(),
            "Auto review switch starts folded"
        );
        harness
            .get_by_role_and_label(egui::Role::Button, "Auto review")
            .click();
        harness.run_steps(4);
        harness.get_by_role_and_label(egui::Role::CheckBox, "Auto review");

        open_detail(&mut harness, "api#220");
        let detail = harness.state().pane_rect(Pane::Detail).unwrap();
        assert_eq!(
            harness
                .query_all_by_label("Ready to approve")
                .filter(|n| detail.contains_rect(n.rect()))
                .count(),
            1,
            "verdict pill shows once in ReviewStages, not duplicated in head"
        );
    }
}

#[test]
fn review_detail_draws_the_servers_stage_for_findings_and_clean_new_commits() {
    let world = serde_json::from_str::<Reviews>(
        r#"{"band":{"bands":[{"name":"in_review","title":"In review","count":2,"rows":[
            {"key":"shop#41","repo":"shop","number":41,"title":"Show the delivery date",
             "author":"lena","mark":"idle","tag":{"words":"New commits","tone":"amber"},
             "card":{"line":[{"words":"Nothing found","tone":"green"},{"words":"3f9c2a1"}],
                     "stage":{"at":"review","verdict":"Approved","tone":"amber","live":false,"done":false}}},
            {"key":"shop#42","repo":"shop","number":42,"title":"Check the shipping fee",
             "author":"omar","mark":"idle","tag":{"words":"New commits","tone":"amber"},
             "card":{"line":[{"words":"2 findings","tone":"amber"},{"words":"7a1b2c3"}],
                     "stage":{"at":"verdict","verdict":"Changes asked","tone":"red","live":false,"done":false}}}
        ]}]}}"#,
    )
    .unwrap();
    let (prw, _) = Watching::new();
    let mut harness = reviews_window(
        "reviews-server-stage.json",
        prw.review_answers(vec![Ok(world.clone()), Ok(world)]),
    );
    harness.run_steps(4);

    open_detail(&mut harness, "shop#41");
    let detail = harness.state().pane_rect(Pane::Detail).unwrap();
    assert!(
        !harness
            .query_all_by_label_contains("Changes")
            .any(|n| detail.contains_rect(n.rect())),
        "clean review followed by new commits must not show Changes asked"
    );
    assert!(
        harness
            .query_all_by_label("Approved")
            .any(|n| detail.contains_rect(n.rect())),
        "clean review followed by new commits keeps Approved as the verdict stage"
    );

    open_detail(&mut harness, "shop#42");
    let detail = harness.state().pane_rect(Pane::Detail).unwrap();
    assert!(
        harness
            .query_all_by_label("Changes asked")
            .any(|n| detail.contains_rect(n.rect())),
        "review with findings still shows Changes asked"
    );
}

#[test]
fn a_link_opens_the_band_of_its_pr_though_you_folded_that_band() {
    let world = cards_world();
    let row = world.band.bands[1].rows[0].clone();
    let (prw, _) = Watching::new();
    let mut harness = reviews_window(
        "reviews-link-into-folded-band.json",
        prw.review_answers(vec![Ok(world.clone()), Ok(world.clone()), Ok(world)]),
    );
    harness.run_steps(4);
    let band = prw_window::folds::Folds::band("in_review");
    harness.state_mut().state.folds.keep(&band, false);
    harness.run_steps(4);
    assert!(
        harness.query_by_label(&row.label()).is_none(),
        "you folded In review"
    );
    harness.state_mut().state.reviews.show(&row.key);
    harness.run_steps(8);
    assert!(
        harness.query_by_label(&row.label()).is_some(),
        "a link to {} opens the band it stands in",
        row.key
    );
}
