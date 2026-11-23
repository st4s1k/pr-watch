// The PR reviews pane in the new window: the open PRs of others in the bands `prw` works out, a two-line row each
// (`GET /api/reviews`), each band folding at its heading. The types are tested alone (the world's bands and rows, how long a
// row waited, whose move a mark says, the reads the state asks for), then the window over a `prw` that records what it was
// asked: the pane draws every row of an open band, reads once as it shows, a band press goes out once and flips at once, a
// failed read keeps the rows and says why. Drawn headless by egui_kittest; nothing opens a window.
mod common;

use common::watching::{fix_clock, reviews_world, window, Seen, Watching};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme::Tone;
use prw_ui::widgets::Mark;
use prw_window::app::App;
use prw_window::keys::Act;
use prw_window::myprs::Cover;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::reviews::{Bands, Checks, Reviews, ReviewsState, RowKind, RunTone, REVIEWS_EVERY};
use std::sync::{Arc, Mutex};

/// The window with the PR reviews pane shown and read, with all the room the panes beside it leave.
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

/// The world with these words where its rows would stand: a pane that says why there is none.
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
        ["me", "reviewing", "queued", "author", "done", "skipped"]
    );
    assert_eq!(answer.count(), 13, "every PR of the bands");
    let me = &answer.band.bands[0];
    assert_eq!(
        (me.title.as_str(), me.count_words().as_str()),
        ("Your turn", "2")
    );
    assert!(!me.folded);
    assert!(answer.band.bands[4].folded, "Quiet starts folded");

    let first = &me.rows[0];
    assert_eq!(first.key, "api#212");
    assert_eq!((first.number, first.lines), (212, Some(142)));
    assert_eq!(first.words, "Lena asked you for a review");
    assert_eq!((first.mark, first.checks), (RowKind::You, Checks::Green));
    assert_eq!(first.url, "https://github.com/acme/api/pull/212");

    let stuck = &answer.band.bands[1].rows[1];
    assert_eq!((stuck.tone, stuck.mark), (RunTone::Stuck, RowKind::Run));
    let failing = &answer.band.bands[3].rows[0];
    assert_eq!(
        (failing.mark, failing.checks, failing.old),
        (RowKind::Fix, Checks::Red, true)
    );
    assert!(answer.cover.is_none());
}

#[test]
fn an_empty_answer_parses_and_a_band_with_no_pr_has_no_count() {
    let answer = Reviews::parse(r#"{"band":{"bands":[{"name":"me","title":"Your turn","count":0}],"loading":null,"none":null},"cover":null}"#)
        .expect("an answer with only what it must hold");
    assert_eq!(answer.band.bands[0].count_words(), "");
    assert_eq!(answer.count(), 0);
    let nothing = Reviews::parse("{}").expect("no key is an empty answer");
    assert!(nothing.band.bands.is_empty());
}

#[test]
fn a_row_says_how_long_it_waited_and_who_wrote_it() {
    fix_clock(); // 14:46 on 23 November 2026
    let now = prw_core::clock::now();
    let answer = reviews_world();
    let first = &answer.band.bands[0].rows[0];
    assert_eq!(first.age(now).as_deref(), Some("26 min"));
    assert_eq!(first.by(), Some("Lena Kim"));
    let unknown = &answer.band.bands[4].rows[2];
    assert_eq!(unknown.age(now), None, "no time that is known says nothing");
    let bot = &answer.band.bands[5].rows[0];
    assert_eq!(
        bot.by(),
        Some("dependabot"),
        "the login when there is no name"
    );
    assert_eq!(
        first.tip(),
        "Cancel an order once its refund clears · 142 lines"
    );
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

    let mut row = reviews_world().band.bands[1].rows[0].clone();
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
        .query_by_label("Nothing needs you right now")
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
    assert!(harness.query_by_label("Your turn").is_none());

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
    assert_eq!(state.answer.as_ref().map(Reviews::count), Some(13));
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
        harness.state().state.reviews.failed.as_deref(),
        Some("prw serve is gone")
    );
}

#[test]
fn a_band_press_goes_out_once_and_flips_at_once() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("reviews-press.json", prw.holding_presses());
    let quiet = reviews_world().band.bands[4].rows[0].label();
    assert!(
        harness.query_by_label(&quiet).is_none(),
        "Quiet starts folded"
    );

    harness.get_by_label("Quiet").click();
    harness.run_steps(4);
    assert_eq!(
        presses(&seen),
        [CardAction::Band {
            band: "done".into(),
            open: true
        }],
        "the band and the state the press gives it, once"
    );
    assert!(
        harness.query_by_label(&quiet).is_some(),
        "its rows show before prw answers"
    );

    harness.get_by_label("Your turn").click();
    harness.run_steps(4);
    assert_eq!(
        presses(&seen).len(),
        2,
        "a press on another band is its own"
    );
    let me = reviews_world().band.bands[0].rows[0].label();
    assert!(
        harness.query_by_label(&me).is_none(),
        "Your turn is folded now"
    );
}

#[test]
fn a_refused_band_press_goes_back() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("reviews-refused.json", prw.holding_presses());
    let quiet = reviews_world().band.bands[4].rows[0].label();
    harness.get_by_label("Quiet").click();
    harness.run_steps(4);
    assert!(harness.query_by_label(&quiet).is_some());

    let refuse = seen.lock().unwrap().held.remove(0);
    refuse.send(Err("prw serve is gone".into())).unwrap();
    harness.run_steps(4);
    assert!(
        harness.query_by_label(&quiet).is_none(),
        "the fold is as it was: prw kept nothing"
    );
}

#[test]
fn a_read_that_lands_after_a_band_press_does_not_undo_it() {
    let (prw, seen) = Watching::new();
    let mut harness = reviews_window("reviews-press-late.json", prw.holding_presses());
    let quiet = reviews_world().band.bands[4].rows[0].label();
    let mut kept_open = reviews_world();
    kept_open.band.bands[4].folded = false;

    // a read is on its way (it left before the press, so it has not seen the press kept) ...
    seen.lock().unwrap().holding_reviews = true;
    harness.get_by_label("Refresh PR reviews").click();
    harness.run_steps(4);
    let reads_before = reads(&seen);
    harness.get_by_label("Quiet").click();
    harness.run_steps(4);
    assert!(harness.query_by_label(&quiet).is_some(), "open at once");

    // ... and lands with Quiet still folded: it takes the rows away
    let late = seen.lock().unwrap().held_reviews.remove(0);
    late.send(Ok(reviews_world())).unwrap();
    harness.run_steps(4);
    assert!(
        harness.query_by_label(&quiet).is_none(),
        "the stale answer folds it again, until the fresh one"
    );

    // `prw` keeps the fold and answers the press: the window reads PR reviews again, and that answer stands
    let kept = seen.lock().unwrap().held.remove(0);
    kept.send(Ok("Done".into())).unwrap();
    harness.run_steps(4);
    assert_eq!(
        reads(&seen),
        reads_before + 1,
        "one read once the press is kept"
    );
    let fresh = seen.lock().unwrap().held_reviews.remove(0);
    fresh.send(Ok(kept_open)).unwrap();
    harness.run_steps(4);
    assert!(
        harness.query_by_label(&quiet).is_some(),
        "what `prw` kept is what shows"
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
    assert!(Pane::Reviews.opens_in_the_main_tabs());
    assert_eq!(Pane::Reviews.title(), "PR reviews");

    let (prw, _) = Watching::new();
    let mut harness = window("reviews-tab.json", prw);
    harness.state_mut().focus_pane(Pane::Reviews);
    harness.run_steps(3);
    let tiles = &harness.state().tree.tiles;
    let group = |pane: Pane| tiles.find_pane(&pane).and_then(|id| tiles.parent_of(id));
    assert!(group(Pane::Reviews).is_some());
    assert_eq!(
        group(Pane::Reviews),
        group(Pane::List),
        "a tab of the group My PRs is in"
    );
}
