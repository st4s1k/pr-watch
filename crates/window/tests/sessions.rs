use crate::common;

use common::scrolled_click;
use common::watching::{
    ended_screen_world, fix_clock, screen_world, sessions_world, window, window_sized, Seen,
    Watching,
};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_window::app::App;
use prw_window::keys::Act;
use prw_window::pane::Pane;
use prw_window::prw::CardAction;
use prw_window::screendialog::ScreenDialog;
use prw_window::sessionkeys::SessionKeys;
use prw_window::sessions::{
    Screen, ScreenSize, ScreenView, SessionRow, SessionsAnswer, SessionsState,
};
use prw_window::sessions::{SCREEN_EVERY, SESSIONS_CLOSED_EVERY, SESSIONS_EVERY};
use std::sync::{Arc, Mutex};

fn sessions_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Sessions);
    harness.run_steps(6);
    harness
}

fn pages(seen: &Arc<Mutex<Seen>>) -> Vec<usize> {
    seen.lock().unwrap().sessions.clone()
}

fn screens(seen: &Arc<Mutex<Seen>>) -> Vec<String> {
    seen.lock().unwrap().screens.clone()
}

fn status_item(harness: &Harness<'static, App>, name: &str) -> Option<String> {
    harness
        .query_all_by_label_contains(name)
        .find(|node| node.accesskit_node().role() == eframe::egui::Role::Button)
        .and_then(|node| node.accesskit_node().label())
}

#[test]
fn the_world_parses_into_rows_with_their_words_and_counts() {
    let answer = sessions_world();
    assert_eq!(answer.rows.len(), 5);
    assert_eq!(
        (answer.page, answer.pages, answer.live, answer.rogue),
        (1, 2, 3, 1)
    );
    let first = &answer.rows[0];
    assert_eq!(
        (
            first.name.as_str(),
            first.facts.as_str(),
            first.state.as_str()
        ),
        ("api #212 · review", "running · started 14:41", "running")
    );
    assert_eq!(first.watchlog, ["Find: 4 of 6 files read"]);
    assert!(first.opens(), "a session of PR Watch's opens its screen");
    assert!(!answer.rows[3].opens(), "a session of yours does not");
    assert_eq!(answer.live_words(), "3 live sessions");
    assert_eq!(answer.count_name(), "Sessions: 3 live sessions, 1 rogue");
    let none = SessionsAnswer {
        live: 1,
        ..SessionsAnswer::default()
    };
    assert_eq!(none.count_name(), "Sessions: 1 live session");
}

#[test]
fn every_row_draws_its_name_facts_and_what_it_does() {
    let (prw, _) = Watching::new();
    let harness = sessions_window("sessions-rows.json", prw);
    for row in &sessions_world().rows {
        for part in [&row.name, &row.facts, &row.detail] {
            assert!(
                part.is_empty() || harness.query_by_label_contains(part).is_some(),
                "the row of {} draws {part}",
                row.name
            );
        }
    }
    assert!(harness.query_by_label("3 live sessions").is_some());
    assert!(
        harness.query_by_label("1 rogue").is_some(),
        "the rogue count has its own words"
    );
    assert!(
        harness.query_by_label_contains("pr-watch.db").is_none(),
        "the pane does not say where it reads from"
    );
}

#[test]
fn a_row_says_how_long_it_has_run() {
    fix_clock();
    let now = prw_types::clock::now();
    let answer = sessions_world();
    let ran: Vec<String> = answer.rows.iter().map(|row| row.ran(now)).collect();
    assert_eq!(
        ran,
        ["5 min", "3 h", "16 min", "26 min", "32 min"],
        "a live one to now, an ended one to its end"
    );
    let unread = SessionRow {
        started_at: Some("not a time".into()),
        ..SessionRow::default()
    };
    assert_eq!(unread.ran(now), "", "no time that reads says nothing");
    let died = SessionRow {
        state: "ended".into(),
        started_at: Some("2026-11-23T13:30:00Z".into()),
        ..SessionRow::default()
    };
    assert_eq!(died.ran(now), "", "an ended one with no end says nothing");
}

fn read_ended_at(prw: &Watching, at: f64, shown: bool) -> SessionsState {
    let mut state = SessionsState::default();
    state.poll(prw, at, shown);
    state.poll(prw, at, shown);
    assert!(state.answer().is_some() && !state.is_listing());
    state
}

#[test]
fn the_open_pane_reads_every_5_s_and_a_round_adds_none() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-open-rounds.json", prw);
    let start = harness.ctx.input(|i| i.time);
    let rounds = seen.lock().unwrap().my_prs_reads;
    let first = pages(&seen).len();
    assert!(first >= 1, "the open pane read at once");
    for second in 1..=30 {
        harness.input_mut().time = Some(start + f64::from(second));
        harness.state_mut().read_my_prs();
        harness.run_steps(2);
    }
    assert!(
        seen.lock().unwrap().my_prs_reads >= rounds + 20,
        "a round ran nearly every second"
    );
    let reads = pages(&seen).len() - first;
    assert!(
        (5..=6).contains(&reads),
        "a read every 5 s and none more in 30 s, got {reads}"
    );

    let (prw, seen) = Watching::new();
    let mut state = read_ended_at(&prw, 0.0, true);
    state.poll(&prw, SESSIONS_EVERY - 0.1, true);
    assert_eq!(pages(&seen), [1], "not due yet");
    state.poll(&prw, SESSIONS_EVERY, true);
    assert_eq!(pages(&seen), [1, 1], "5 s after the last read ended");
}

#[test]
fn with_the_pane_closed_a_round_reads_no_sessions() {
    let (prw, seen) = Watching::new();
    let mut harness = window("sessions-round.json", prw);
    assert!(!harness.state().on_screen(Pane::Sessions));
    let start = harness.ctx.input(|i| i.time);
    assert_eq!(pages(&seen), [1], "one read at the start, for the count");
    let rounds = seen.lock().unwrap().my_prs_reads;
    for second in [10.5, 20.5, 28.0] {
        harness.input_mut().time = Some(start + second);
        harness.run_steps(4);
    }
    assert_eq!(
        seen.lock().unwrap().my_prs_reads,
        rounds + 2,
        "the rounds at 10 s and 20 s ran"
    );
    assert_eq!(pages(&seen), [1], "the rounds read no sessions");
    harness.input_mut().time = Some(start + 31.0);
    harness.run_steps(4);
    assert_eq!(pages(&seen), [1, 1], "30 s after the first read: one read");
}

#[test]
fn check_now_reads_the_sessions_again_with_the_pane_closed() {
    let (prw, seen) = Watching::new();
    let mut harness = window("sessions-check.json", prw.answering_checks());
    assert!(!harness.state().on_screen(Pane::Sessions));
    let before = pages(&seen).len();
    assert_eq!(before, 1, "the first read is done");
    harness.state_mut().act(Act::CheckNow);
    harness.run_steps(6);
    assert_eq!(seen.lock().unwrap().checks, 1, "one check asked");
    assert_eq!(
        pages(&seen).len(),
        before + 1,
        "the sessions read once for it"
    );
}

#[test]
fn a_check_now_without_an_answer_reads_no_sessions() {
    let (prw, seen) = Watching::new();
    let mut harness = window("sessions-check-dropped.json", prw);
    let before = pages(&seen).len();
    harness.state_mut().act(Act::CheckNow);
    harness.run_steps(6);
    assert!(harness
        .query_by_label_contains("Check now ended without an answer")
        .is_some());
    assert_eq!(pages(&seen).len(), before, "no sessions read for it");
}

#[test]
fn with_the_pane_closed_the_sessions_are_read_every_30_s() {
    let (prw, seen) = Watching::new();
    let mut state = SessionsState::default();
    state.poll(&prw, 0.0, false);
    assert_eq!(pages(&seen), [1], "no answer yet: a read at once");
    state.poll(&prw, 2.0, false);
    assert_eq!(state.answer().map(|a| a.rogue), Some(1));
    for at in [10.0, 20.0, 31.9] {
        state.poll(&prw, at, false);
    }
    assert_eq!(pages(&seen), [1], "nothing before 30 s after it ended");
    state.poll(&prw, 32.0, false);
    assert_eq!(pages(&seen), [1, 1], "30 s after the read ended");
}

#[test]
fn with_the_pane_closed_the_wait_runs_to_the_30_s_read() {
    let (prw, _) = Watching::new();
    let state = read_ended_at(&prw, 2.0, false);
    assert_eq!(state.next_wait(12.0, false), Some(20.0));
    assert_eq!(state.next_wait(40.0, false), Some(0.0));
    assert_eq!(
        state.next_wait(12.0, true),
        Some(0.0),
        "the open pane's 5 s"
    );
    let mut reading = SessionsState::default();
    reading.poll(&prw, 0.0, false);
    assert_eq!(
        reading.next_wait(0.0, false),
        None,
        "no wait while a read runs"
    );
}

#[test]
fn opening_the_pane_reads_at_once_unless_the_last_read_is_under_5_s_old() {
    let (prw, seen) = Watching::new();
    let mut state = read_ended_at(&prw, 0.0, false);
    state.poll(&prw, 12.0, true);
    assert_eq!(pages(&seen), [1, 1], "opened 12 s after: a read at once");

    let (prw, seen) = Watching::new();
    let mut state = read_ended_at(&prw, 0.0, false);
    state.poll(&prw, 2.0, true);
    state.poll(&prw, 4.9, true);
    assert_eq!(pages(&seen), [1], "opened 2 s after: no read yet");
    state.poll(&prw, 5.0, true);
    assert_eq!(pages(&seen), [1, 1], "the read comes at 5 s");
}

#[test]
fn a_refresh_with_the_pane_closed_reads_at_once() {
    let (prw, seen) = Watching::new();
    let mut state = read_ended_at(&prw, 0.0, false);
    state.refresh(&prw);
    assert_eq!(pages(&seen), [1, 1], "a press reads at once");
}

#[test]
fn a_failed_read_keeps_the_rows_and_says_why() {
    let (prw, _) = Watching::new();
    let prw = prw.session_answers(vec![Ok(sessions_world()), Err("prw serve is gone".into())]);
    let mut harness = sessions_window("sessions-failed.json", prw);
    assert!(harness
        .query_by_label_contains("api #212 · review")
        .is_some());
    harness.get_by_label("Refresh Sessions").click();
    harness.run_steps(6);
    assert!(
        harness
            .query_by_label_contains("api #212 · review")
            .is_some(),
        "the rows stay"
    );
    assert!(harness
        .query_by_label("Sessions did not answer: prw serve is gone")
        .is_some());
    assert_eq!(
        harness.state().state.sessions.failed(),
        Some("prw serve is gone")
    );
}

#[test]
fn older_asks_the_next_page() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-pages.json", prw);
    assert!(harness.query_by_label("Page 1 of 2").is_some());
    assert!(harness.query_by_label("Newer").is_some() && harness.query_by_label("Older").is_some());
    let before = pages(&seen).len();
    scrolled_click(&mut harness, "Older");
    harness.run_steps(6);
    let asked = pages(&seen);
    assert_eq!(asked[before..], [2], "one read, of page 2");
    assert!(harness.query_by_label("Page 2 of 2").is_some());
}

#[test]
fn a_list_of_one_page_has_no_pager() {
    let one_page = SessionsAnswer {
        pages: 1,
        ..sessions_world()
    };
    let (prw, _) = Watching::new();
    let prw = prw.session_answers(vec![Ok(one_page)]);
    let harness = sessions_window("sessions-one-page.json", prw);
    assert!(harness.query_by_label("Older").is_none());
    assert!(harness.query_by_label("Page 1 of 1").is_none());
}

#[test]
fn no_session_says_so() {
    let (prw, _) = Watching::new();
    let prw = prw.session_answers(vec![Ok(SessionsAnswer {
        page: 1,
        pages: 1,
        ..SessionsAnswer::default()
    })]);
    let harness = sessions_window("sessions-none.json", prw);
    assert!(harness.query_by_label_contains("No session yet.").is_some());
}

#[test]
fn a_row_click_opens_its_screen_and_reads_it() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-open.json", prw);
    assert!(
        screens(&seen).is_empty(),
        "no screen is read before a click"
    );
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(4);
    assert_eq!(screens(&seen), ["review-api-212"], "its id, once");
    assert!(
        harness.state().state.sessions.screen.is_some(),
        "the dialog is open"
    );
    assert!(harness.query_by_label("View only · live").is_some());
    assert!(harness.query_by_label_contains("running tests").is_some());
    assert!(harness
        .query_by_label("Updates every 2 s while open.")
        .is_some());
    assert!(
        harness.query_by_label_contains("Keys are").is_none(),
        "the head already says View only"
    );
}

#[test]
fn a_session_of_yours_opens_no_screen() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-yours.json", prw);
    harness.get_by_label_contains("my chat · /work/api").click();
    harness.run_steps(4);
    assert_eq!(screens(&seen), Vec::<String>::new());
    assert!(harness.state().state.sessions.screen.is_none());
}

fn opened(prw: &Watching) -> SessionsState {
    let mut state = SessionsState::default();
    state.open(prw, "review-api-212".into(), "api #212 · review".into());
    state.screen.as_mut().unwrap().fit(130, 40);
    state.poll(prw, 0.0, false);
    state.poll(prw, 0.0, false);
    state
}

#[test]
fn a_live_screen_is_read_every_2_s_and_an_ended_one_once() {
    let (prw, seen) = Watching::new();
    let mut state = opened(&prw);
    state.poll(&prw, 0.0, false);
    assert_eq!(screens(&seen).len(), 1, "read at once");
    assert!(state.screen.as_ref().is_some_and(ScreenView::is_live));
    state.poll(&prw, SCREEN_EVERY - 0.5, false);
    assert_eq!(screens(&seen).len(), 1, "not due yet");
    state.poll(&prw, SCREEN_EVERY, false);
    assert_eq!(screens(&seen).len(), 2, "read again after 2 s");
    state.poll(&prw, SCREEN_EVERY + 0.1, false);
    assert_eq!(screens(&seen).len(), 2, "the answer taken, none asked");
    assert!(
        state.next_wait(SCREEN_EVERY + 0.1, false).is_some(),
        "a live screen has a next read"
    );

    let (prw, seen) = Watching::new();
    let prw = prw.screen_answers(vec![Ok(ended_screen_world())]);
    let mut state = opened(&prw);
    for now in [0.0, 2.0, 4.0, 60.0] {
        state.poll(&prw, now, false);
    }
    assert_eq!(screens(&seen).len(), 1, "an ended one, once");
    assert_eq!(state.next_wait(60.0, false), None);
}

#[test]
fn a_failed_read_of_a_screen_keeps_the_last_one_and_says_why() {
    let (prw, _) = Watching::new();
    let prw = prw.screen_answers(vec![Ok(screen_world()), Err("prw serve is gone".into())]);
    let mut state = opened(&prw);
    state.poll(&prw, 0.0, false);
    state.poll(&prw, SCREEN_EVERY, false);
    state.poll(&prw, SCREEN_EVERY + 0.1, false);
    let view = state.screen.as_ref().unwrap();
    assert_eq!(view.failed.as_deref(), Some("prw serve is gone"));
    assert_eq!(
        view.screen,
        Some(screen_world()),
        "the screen read before stays"
    );
}

#[test]
fn a_failed_first_read_of_a_screen_is_asked_again() {
    let (prw, seen) = Watching::new();
    let prw = prw.screen_answers(vec![Err("prw serve is gone".into()), Ok(screen_world())]);
    let mut state = opened(&prw);
    state.poll(&prw, 0.0, false);
    let view = state.screen.as_ref().unwrap();
    assert_eq!(view.failed.as_deref(), Some("prw serve is gone"));
    assert_eq!(view.screen, None, "no screen came yet");
    assert_eq!(
        state.next_wait(0.0, false),
        Some(SCREEN_EVERY),
        "a read of it is due"
    );
    state.poll(&prw, SCREEN_EVERY, false);
    assert_eq!(screens(&seen).len(), 2, "asked again after 2 s");
    state.poll(&prw, SCREEN_EVERY + 0.1, false);
    let view = state.screen.as_ref().unwrap();
    assert_eq!(view.failed, None, "the answer takes the failure away");
    assert_eq!(view.screen, Some(screen_world()));
}

#[test]
fn a_session_of_yours_says_its_name_and_folder_once() {
    let answer = sessions_world();
    let yours = &answer.rows[3];
    assert_eq!(
        yours.under_name().collect::<Vec<_>>(),
        ["since 14:20"],
        "the name has what it is; only its facts go under it"
    );
    assert_eq!(
        yours.label(),
        "my chat · /work/api · process 4321, since 14:20",
        "a screen reader hears it once"
    );
    let ours = &answer.rows[0];
    assert_eq!(
        ours.under_name().collect::<Vec<_>>(),
        [
            "running · started 14:41",
            "Reading the diff · Bash",
            "Find: 4 of 6 files read"
        ],
        "a session of PR Watch's keeps what it does"
    );
}

#[test]
fn a_session_with_no_screen_says_so() {
    let (prw, _) = Watching::new();
    let prw = prw.screen_answers(vec![Err("No screen for this session.".into())]);
    let mut harness = sessions_window("sessions-no-screen.json", prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(4);
    assert!(harness
        .query_by_label("No screen for this session.")
        .is_some());
    assert!(harness.query_by_label("View only").is_some());
    assert!(
        harness
            .query_by_label_contains("Updates every 2 s while open")
            .is_none(),
        "no foot for a screen that is not there"
    );
}

#[test]
fn an_ended_screen_says_when_it_ended_and_is_not_live() {
    let (prw, _) = Watching::new();
    let prw = prw.screen_answers(vec![Ok(ended_screen_world())]);
    let mut harness = sessions_window("sessions-ended-screen.json", prw);
    harness
        .get_by_label_contains("api #209 · review")
        .scroll_to_me();
    harness.run_steps(3);
    harness.get_by_label_contains("api #209 · review").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("View only · ended").is_some());
    assert!(harness
        .query_by_label("Ended 14:02. This is its last screen.")
        .is_some());
    let said = painted_texts(&harness);
    assert_eq!(
        said.iter()
            .filter(|(words, _)| words.contains("last screen"))
            .count(),
        1,
        "the foot alone says that it ended and when"
    );
}

#[test]
fn escape_closes_the_screen() {
    let (prw, _) = Watching::new();
    let mut harness = sessions_window("sessions-escape.json", prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(4);
    assert!(harness.state().state.sessions.screen.is_some());
    harness.key_press(eframe::egui::Key::Escape);
    harness.run_steps(4);
    assert!(
        harness.state().state.sessions.screen.is_none(),
        "Escape closes it"
    );
}

#[test]
fn a_closed_screen_is_not_read_again() {
    let (prw, seen) = Watching::new();
    let mut state = opened(&prw);
    state.poll(&prw, 0.0, false);
    state.close_screen(&prw);
    state.poll(&prw, SCREEN_EVERY * 3.0, false);
    assert_eq!(screens(&seen).len(), 1, "a closed screen is not read again");
    assert_eq!(
        state.next_wait(10.0, false),
        Some(SESSIONS_CLOSED_EVERY - 10.0),
        "only the list's own read is left to wait for"
    );
}

fn sizes(seen: &Arc<Mutex<Seen>>) -> Vec<(String, u16, u16)> {
    seen.lock().unwrap().sizes.clone()
}

fn api_212(cols: u16, rows: u16) -> (String, u16, u16) {
    ("review-api-212".into(), cols, rows)
}

#[test]
fn a_live_screen_is_sized_once_for_each_size_its_dialog_asks_and_gets_its_own_size_back_on_close() {
    let (prw, seen) = Watching::new();
    let mut state = SessionsState::default();
    state.open(&prw, "review-api-212".into(), "api #212 · review".into());
    state.poll(&prw, 0.0, false);
    assert!(
        sizes(&seen).is_empty(),
        "no size asked before the dialog has one"
    );
    state.screen.as_mut().unwrap().fit(130, 40);
    state.poll(&prw, 0.1, false);
    state.poll(&prw, 0.2, false);
    state.poll(&prw, SCREEN_EVERY * 2.0, false);
    assert_eq!(sizes(&seen), [api_212(130, 40)], "once, not every 2 s");
    state.screen.as_mut().unwrap().fit(130, 40);
    state.poll(&prw, SCREEN_EVERY * 3.0, false);
    assert_eq!(sizes(&seen).len(), 1, "the same size is not asked again");
    state.screen.as_mut().unwrap().fit(140, 42);
    state.poll(&prw, SCREEN_EVERY * 4.0, false);
    assert_eq!(sizes(&seen), [api_212(130, 40), api_212(140, 42)]);
    state.close_screen(&prw);
    assert_eq!(
        sizes(&seen).last(),
        Some(&api_212(80, 24)),
        "the size it had before the first sizing, not the one before the last"
    );
    assert_eq!(sizes(&seen).len(), 3);
}

#[test]
fn a_screen_that_is_not_live_is_not_sized_and_has_no_size_to_give_back() {
    let (prw, seen) = Watching::new();
    let prw = prw
        .screen_answers(vec![Ok(ended_screen_world())])
        .refusing_sizes();
    let mut state = SessionsState::default();
    state.open(&prw, "review-api-212".into(), "api #212 · review".into());
    state.screen.as_mut().unwrap().fit(130, 40);
    state.poll(&prw, 0.0, false);
    state.poll(&prw, 0.1, false);
    state.close_screen(&prw);
    assert_eq!(
        sizes(&seen),
        [api_212(130, 40)],
        "asked before the read, refused, nothing goes back"
    );

    let (prw, seen) = Watching::new();
    let mut state = SessionsState::default();
    state.open(&prw, "review-api-212".into(), "api #212 · review".into());
    state.close_screen(&prw);
    assert!(
        sizes(&seen).is_empty(),
        "nothing was sized, nothing goes back"
    );
}

#[test]
fn the_dialog_sizes_the_session_to_its_own_columns_and_rows_and_gives_them_back_on_escape() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-size.json", prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(8);
    let asked = sizes(&seen);
    assert_eq!(asked.len(), 1, "once, however many frames: {asked:?}");
    let (id, cols, rows) = asked[0].clone();
    assert_eq!(id, "review-api-212");
    let font = eframe::egui::FontId::monospace(prw_ui::theme::CODE_SIZE);
    let (width, height) = harness
        .ctx
        .fonts_mut(|fonts| (fonts.glyph_width(&font, 'm'), fonts.row_height(&font)));
    let dialog = harness.ctx.content_rect().size() * prw_ui::theme::SCREEN_SHARE;
    let (across, down) = (f32::from(cols) * width, f32::from(rows) * height);
    assert!(
        across <= dialog.x && across > dialog.x * 0.8,
        "{cols} columns of {width} fill the {} px of the dialog",
        dialog.x
    );
    assert!(
        down <= dialog.y && down > dialog.y * 0.6,
        "{rows} rows of {height} fill the {} px of the dialog",
        dialog.y
    );
    harness.key_press(eframe::egui::Key::Escape);
    harness.run_steps(4);
    assert_eq!(
        sizes(&seen).last(),
        Some(&api_212(80, 24)),
        "Escape gives the session its own size back"
    );
    assert_eq!(sizes(&seen).len(), 2);
}

#[test]
fn a_refused_size_says_the_screen_is_at_the_sessions_own_size_and_gives_nothing_back() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-size-refused.json", prw.refusing_sizes());
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(8);
    assert_eq!(sizes(&seen).len(), 1, "asked once, not again every frame");
    assert!(harness
        .query_by_label_contains("Shown at the session's own size.")
        .is_some());
    harness.get_by_label("Close the screen").click();
    harness.run_steps(4);
    assert_eq!(sizes(&seen).len(), 1, "no size was taken, none goes back");
}

fn keys(seen: &Arc<Mutex<Seen>>) -> String {
    let seen = seen.lock().unwrap();
    assert!(
        seen.keys.iter().all(|(id, _)| id == "review-api-212"),
        "{:?}",
        seen.keys
    );
    seen.keys.iter().map(|(_, keys)| keys.as_str()).collect()
}

fn input_on(harness: &Harness<'static, App>) -> bool {
    harness
        .get_by_role_and_label(eframe::egui::Role::CheckBox, "Allow input")
        .accesskit_node()
        .toggled()
        == Some(eframe::egui::accesskit::Toggled::True)
}

fn open_screen(name: &str) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window(name, prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(6);
    (harness, seen)
}

fn type_keys(harness: &mut Harness<'static, App>) {
    harness.event(eframe::egui::Event::Text("ls".into()));
    harness.key_press(eframe::egui::Key::Tab);
    harness.key_press(eframe::egui::Key::Escape);
    harness.key_press(eframe::egui::Key::Enter);
    harness.run_steps(6);
}

const WHY: &str = "A key can approve a tool, answer a question or stop the review.";

#[test]
fn allow_input_is_off_when_the_dialog_opens_and_sends_no_key() {
    let (mut harness, seen) = open_screen("sessions-input-off.json");
    assert!(!input_on(&harness));
    assert!(harness
        .query_by_label("Updates every 2 s while open.")
        .is_some());
    harness.event(eframe::egui::Event::Text("ls".into()));
    harness.key_press(eframe::egui::Key::Enter);
    harness.run_steps(4);
    assert_eq!(keys(&seen), "", "no key goes while it is off");
}

#[test]
fn allow_input_asks_first_and_says_why_it_is_a_bad_idea() {
    let (mut harness, seen) = open_screen("sessions-input-asks.json");
    harness
        .get_by_role_and_label(eframe::egui::Role::CheckBox, "Allow input")
        .click();
    harness.run_steps(4);
    for line in [
        WHY,
        "Esc interrupts the session.",
        "A key sent by mistake changes the PR's review.",
        "Your own terminal is the safe way. Run prw attach there.",
    ] {
        assert!(harness.query_by_label(line).is_some(), "{line}");
    }
    assert!(!input_on(&harness), "off until the question is answered");
    harness.event(eframe::egui::Event::Text("ls".into()));
    harness.run_steps(4);
    assert_eq!(keys(&seen), "", "no key goes while it asks");
}

#[test]
fn cancel_leaves_allow_input_off() {
    let (mut harness, seen) = open_screen("sessions-input-cancel.json");
    harness
        .get_by_role_and_label(eframe::egui::Role::CheckBox, "Allow input")
        .click();
    harness.run_steps(4);
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert!(
        harness.query_by_label(WHY).is_none(),
        "the question is gone"
    );
    assert!(!input_on(&harness));
    assert!(
        harness.state().state.sessions.screen.is_some(),
        "the screen stays"
    );
    type_keys(&mut harness);
    assert_eq!(keys(&seen), "");
}

#[test]
fn allowed_input_sends_every_key_typed_in_the_dialog_esc_and_tab_too() {
    let (mut harness, seen) = open_screen("sessions-input-on.json");
    harness
        .get_by_role_and_label(eframe::egui::Role::CheckBox, "Allow input")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Allow input")
        .click();
    harness.run_steps(4);
    assert!(input_on(&harness));
    assert!(harness
        .query_by_label("Keys are sent. Updates every 2 s while open.")
        .is_some());
    type_keys(&mut harness);
    assert_eq!(keys(&seen), "ls\t\u{1b}\r");
    assert!(
        harness.state().state.sessions.screen.is_some(),
        "Escape goes to the session and leaves the dialog open"
    );
}

#[test]
fn allow_input_is_off_again_when_the_dialog_opens_again() {
    let (mut harness, _) = open_screen("sessions-input-again.json");
    harness
        .get_by_role_and_label(eframe::egui::Role::CheckBox, "Allow input")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Allow input")
        .click();
    harness.run_steps(4);
    harness.get_by_label("Close the screen").click();
    harness.run_steps(4);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(6);
    assert!(!input_on(&harness));
}

#[test]
fn each_key_becomes_the_bytes_a_terminal_sends() {
    use eframe::egui::{Event, Key, Modifiers};
    let key = |key: Key, modifiers: Modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let none = Modifiers::NONE;
    let events = [
        Event::Text("é a".into()),
        key(Key::Enter, none),
        key(Key::Tab, none),
        key(Key::Tab, Modifiers::SHIFT),
        key(Key::Escape, none),
        key(Key::Backspace, none),
        key(Key::ArrowUp, none),
        key(Key::ArrowDown, none),
        key(Key::ArrowRight, none),
        key(Key::ArrowLeft, none),
        key(Key::C, Modifiers::CTRL),
        key(Key::A, none),
        Event::Paste("pasted".into()),
    ];
    assert_eq!(
        SessionKeys::of(&events),
        "é a\r\t\u{1b}[Z\u{1b}\u{7f}\u{1b}[A\u{1b}[B\u{1b}[C\u{1b}[D\u{3}pasted"
    );
}

#[test]
fn the_close_button_gives_the_session_its_own_size_back() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-size-close.json", prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(8);
    harness.get_by_label("Close the screen").click();
    harness.run_steps(4);
    assert_eq!(sizes(&seen).last(), Some(&api_212(80, 24)));
}

#[test]
fn the_close_button_closes_the_screen() {
    let (prw, _) = Watching::new();
    let mut harness = sessions_window("sessions-close.json", prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(4);
    harness.get_by_label("Close the screen").click();
    harness.run_steps(4);
    assert!(harness.state().state.sessions.screen.is_none());
}

#[test]
fn the_status_bar_counts_live_sessions_red_with_rogue_ones() {
    let (prw, _) = Watching::new();
    let harness = window("sessions-status.json", prw);
    assert_eq!(
        status_item(&harness, "Sessions: ").as_deref(),
        Some("Sessions: 3 live sessions, 1 rogue"),
        "the rogue one is in the name"
    );

    let quiet = SessionsAnswer {
        rogue: 0,
        ..sessions_world()
    };
    let (prw, _) = Watching::new();
    let harness = window(
        "sessions-status-quiet.json",
        prw.session_answers(vec![Ok(quiet)]),
    );
    assert_eq!(
        status_item(&harness, "Sessions: ").as_deref(),
        Some("Sessions: 3 live sessions")
    );

    let none = SessionsAnswer {
        live: 0,
        rogue: 0,
        ..sessions_world()
    };
    let (prw, _) = Watching::new();
    let harness = window(
        "sessions-status-none.json",
        prw.session_answers(vec![Ok(none)]),
    );
    assert!(
        status_item(&harness, "Sessions: ").is_none(),
        "no count at 0"
    );
    assert_eq!(
        status_item(&harness, "Sessions").as_deref(),
        Some("Sessions"),
        "the item is there, with no count"
    );
}

#[test]
fn the_status_bars_sessions_item_opens_the_pane() {
    let (prw, _) = Watching::new();
    let mut harness = window("sessions-status-opens.json", prw);
    harness.state_mut().close_pane(Pane::Sessions);
    harness.run_steps(2);
    assert!(!harness.state().on_screen(Pane::Sessions));
    harness.get_by_label_contains("Sessions: ").click();
    harness.run_steps(4);
    assert!(harness.state().on_screen(Pane::Sessions));
}

fn pressed(seen: &Arc<Mutex<Seen>>) -> Vec<CardAction> {
    seen.lock().unwrap().presses.clone()
}

fn session_press(id: &str, repo: Option<&str>, pr: Option<u64>, word: &str) -> CardAction {
    CardAction::Session {
        id: id.into(),
        repo: repo.map(String::from),
        pr: pr.map(prw_types::PrNumber::new),
        key: String::new(),
        word: word.into(),
    }
}

fn link(harness: &Harness<'static, App>, words: &str) -> usize {
    harness
        .query_all_by_role_and_label(eframe::egui::Role::Link, words)
        .count()
}

fn click_link(harness: &mut Harness<'static, App>, words: &str, nth: usize) {
    nth_link(harness, words, nth).scroll_to_me();
    harness.run_steps(3);
    nth_link(harness, words, nth).click();
}

fn nth_link<'a>(
    harness: &'a Harness<'static, App>,
    words: &'a str,
    nth: usize,
) -> egui_kittest::Node<'a> {
    let mut found: Vec<_> = harness
        .get_all_by_role_and_label(eframe::egui::Role::Link, words)
        .collect();
    found.sort_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y));
    found.swap_remove(nth)
}

#[test]
fn a_rows_presses_parse_and_each_row_draws_its_own() {
    let answer = sessions_world();
    let words = |n: usize| -> Vec<&str> {
        answer.rows[n]
            .presses
            .iter()
            .map(|press| press.words.as_str())
            .collect()
    };
    assert_eq!(words(0), ["Export", "Stop"]);
    assert_eq!(words(1), ["End session", "Export"]);
    assert_eq!(words(2), ["End it"]);
    assert!(
        answer.rows[3].presses.is_empty(),
        "a session of yours has none"
    );
    assert_eq!(words(4), ["Export"]);
    let first = &answer.rows[0];
    assert_eq!(
        (first.repo.as_deref(), first.pr),
        (Some("api"), Some(prw_types::PrNumber::new(212))),
        "a review names its PR"
    );
    assert!(first.presses[0].ask.is_none(), "Export asks nothing");
    assert!(first.presses[1].ask.is_some(), "Stop asks first");

    let (prw, _) = Watching::new();
    let harness = sessions_window("sessions-presses.json", prw);
    assert_eq!(link(&harness, "Stop"), 1);
    assert_eq!(link(&harness, "End session"), 1);
    assert_eq!(link(&harness, "End it"), 1);
    assert_eq!(
        link(&harness, "Export"),
        3,
        "one on each row that has a history"
    );
}

#[test]
fn stop_asks_first_and_sends_nothing_until_the_red_button() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-stop.json", prw);
    let question = "Stop the review of api #212?";
    click_link(&mut harness, "Stop", 0);
    harness.run_steps(3);
    harness.get_by_label(question);
    assert!(
        pressed(&seen).is_empty(),
        "nothing is sent before the answer"
    );
    assert!(
        screens(&seen).is_empty(),
        "the press is no click on the row: its screen stays shut"
    );

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label(question).is_none());
    assert!(pressed(&seen).is_empty(), "Cancel sends nothing");

    click_link(&mut harness, "Stop", 0);
    harness.run_steps(3);
    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Stop")
        .click();
    harness.run_steps(4);
    assert_eq!(
        pressed(&seen),
        [session_press(
            "review-api-212",
            Some("api"),
            Some(212),
            "review-stop"
        )],
        "once, by word, naming its PR"
    );
}

#[test]
fn end_it_asks_first_and_names_the_host() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-end-it.json", prw);
    click_link(&mut harness, "End it", 0);
    harness.run_steps(3);
    harness.get_by_label("End api #12 · review?");
    harness.get_by_label(
        "Its window closes, or its process stops, now. Nothing of it is kept. This cannot be undone.",
    );
    assert_eq!(pressed(&seen), []);

    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "End it")
        .click();
    harness.run_steps(4);
    assert_eq!(
        pressed(&seen),
        [session_press(
            "review-api-12",
            Some("api"),
            Some(12),
            "end-rogue"
        )]
    );
}

#[test]
fn end_session_and_export_send_at_once_without_a_question() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-end-session.json", prw);
    click_link(&mut harness, "End session", 0);
    harness.run_steps(4);
    click_link(&mut harness, "Export", 2);
    harness.run_steps(4);
    assert_eq!(
        pressed(&seen),
        [
            session_press("review-web-77", Some("web"), Some(77), "review-close"),
            session_press("review-api-209", Some("api"), Some(209), "export"),
        ],
        "End session of the open review, Export of the ended one (the third row with a history)"
    );
}

#[test]
fn a_press_is_sent_once_while_it_is_in_flight_and_a_finished_one_reads_sessions_again() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-in-flight.json", prw.holding_presses());
    click_link(&mut harness, "End session", 0);
    harness.run_steps(3);
    harness.get_by_label("Ending\u{2026}");
    assert_eq!(link(&harness, "End session"), 0, "no second press");
    assert_eq!(pressed(&seen).len(), 1);

    let before = pages(&seen).len();
    let held = seen.lock().unwrap().held.remove(0);
    held.send(Ok("Ended it".into())).unwrap();
    harness.run_steps(6);
    assert_eq!(
        pages(&seen).len(),
        before + 1,
        "the answer reads the list again, once"
    );
    assert_eq!(link(&harness, "End session"), 1);
    assert!(harness.query_by_label("Ending\u{2026}").is_none());
}

#[test]
fn a_refused_press_says_why_and_reads_nothing_new_of_the_row() {
    let (prw, seen) = Watching::new();
    let mut harness = sessions_window("sessions-refused.json", prw.holding_presses());
    let before = link(&harness, "Export");
    click_link(&mut harness, "Export", 0);
    harness.run_steps(3);
    assert_eq!(link(&harness, "Export"), before - 1);
    let held = seen.lock().unwrap().held.remove(0);
    held.send(Err(
        "nothing to export: Claude Code no longer has its session".into(),
    ))
    .unwrap();
    harness.run_steps(6);
    assert_eq!(
        harness
            .query_all_by_label_contains("nothing to export")
            .count(),
        2,
        "on the row and in the status bar"
    );
    assert_eq!(link(&harness, "Export"), before);
}

#[test]
fn the_screen_dialog_picture_with_claude_codes_symbols_over_its_whole_width() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let line = |text: &str| serde_json::json!([{"text": text, "fg": "text", "bg": "ground", "bold": false, "dim": false, "italic": false, "under": false}]);
    let rule = "─".repeat(150);
    let rows = [
        "✻ Inferring… (12s · ↓ 1.4k tokens · esc to interrupt)",
        "✢ ✳ ∗ ✻ the spinner as it turns",
        "⏺ Read(crates/window/src/screendialog.rs)",
        "  ⎿  Read 184 lines",
        "▸ the session is drawn at the dialog's own width",
        &rule,
    ];
    let world = serde_json::json!({"ok": true, "live": true, "ended": "", "rows": rows.iter().map(|text| line(text)).collect::<Vec<_>>()});
    let (prw, _) = Watching::new();
    let prw = prw.screen_answers(vec![Ok(
        serde_json::from_str::<prw_window::sessions::Screen>(&world.to_string()).unwrap(),
    )]);
    let mut harness = sessions_window("sessions-picture.json", prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(8);
    let image = harness.render().expect("draw the window");
    std::fs::create_dir_all(&folder).unwrap();
    image
        .save(std::path::Path::new(&folder).join("screen-symbols.png"))
        .unwrap();
}

#[test]
fn the_allow_input_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = std::path::Path::new(&folder);
    std::fs::create_dir_all(folder).unwrap();
    let (prw, _) = Watching::new();
    let mut harness = sessions_window("sessions-input-pictures.json", prw.refusing_sizes());
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(8);
    let save = |harness: &mut Harness<'static, App>, name: &str| {
        harness
            .render()
            .expect("draw the window")
            .save(folder.join(name))
            .unwrap();
    };
    save(&mut harness, "1-off-own-size.png");
    harness
        .get_by_role_and_label(eframe::egui::Role::CheckBox, "Allow input")
        .click();
    harness.run_steps(6);
    save(&mut harness, "2-asks-first.png");
    harness
        .get_by_role_and_label(eframe::egui::Role::Button, "Allow input")
        .click();
    harness.run_steps(6);
    save(&mut harness, "3-keys-are-sent.png");
}

fn printed(history: usize, shown: usize) -> Screen {
    printed_from(0, history, shown)
}

fn printed_from(first: usize, history: usize, shown: usize) -> Screen {
    let rows: Vec<_> = (first..first + history + shown)
        .map(|n| serde_json::json!([{"text": format!("row {n}"), "fg": "text", "bg": "ground"}]))
        .collect();
    let world = serde_json::json!({"live": true, "ended": "", "history": history, "rows": rows});
    serde_json::from_str::<Screen>(&world.to_string()).unwrap()
}

fn added(from: usize, new: usize, kept: usize, shown: usize) -> Screen {
    let mut screen = printed_from(from, new, shown);
    screen.adds = true;
    screen.kept = kept;
    screen
}

fn viewing(name: &str, screen: Screen) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    seen.lock().unwrap().screen_now = Some(screen);
    let mut harness = sessions_window(name, prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(8);
    (harness, seen)
}

fn drawn(harness: &Harness<'static, App>) -> Vec<usize> {
    let mut rows: Vec<usize> = harness
        .query_all_by_label_contains("row ")
        .filter_map(|node| node.accesskit_node().value())
        .filter_map(|words| words.strip_prefix("row ")?.parse().ok())
        .collect();
    rows.sort_unstable();
    rows
}

fn wheel(harness: &mut Harness<'static, App>, up: f32) {
    let middle = harness.ctx.content_rect().center();
    harness.event(eframe::egui::Event::PointerMoved(middle));
    harness.event(eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: eframe::egui::vec2(0.0, up),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Wheel,
        modifiers: eframe::egui::Modifiers::NONE,
    });
    harness.run_steps(30);
}

fn row_height(harness: &Harness<'static, App>) -> f32 {
    let font = eframe::egui::FontId::monospace(prw_ui::theme::CODE_SIZE);
    harness.ctx.fonts_mut(|fonts| fonts.row_height(&font))
}

#[test]
fn with_history_the_screen_starts_at_the_bottom_and_scrolls_back() {
    let (mut harness, seen) = viewing("sessions-history.json", printed(100, 20));
    let at_open = drawn(&harness);
    assert_eq!(at_open.last(), Some(&119), "{at_open:?}");
    assert!(!at_open.contains(&0), "{at_open:?}");
    wheel(&mut harness, 100_000.0);
    assert_eq!(drawn(&harness).first(), Some(&0));
    assert!(
        seen.lock().unwrap().keys.is_empty(),
        "scrolling sends no key"
    );

    let (mut harness, _) = viewing("sessions-no-history.json", printed(0, 20));
    let before = harness.get_by_label("row 0").rect();
    wheel(&mut harness, 100_000.0);
    assert_eq!(harness.get_by_label("row 0").rect(), before);
    assert_eq!(drawn(&harness), (0..20).collect::<Vec<_>>());
}

#[test]
fn a_screen_scrolled_up_stays_on_its_lines_across_reads() {
    let (mut harness, seen) = viewing("sessions-scrolled-up.json", printed(100, 20));
    let up = 3.0 * row_height(&harness);
    wheel(&mut harness, up);
    let kept = drawn(&harness);
    assert!(!kept.contains(&119), "scrolled up: {kept:?}");
    let reads = screens(&seen).len();
    seen.lock().unwrap().screen_now = Some(printed(102, 20));
    harness.run_steps(12);
    assert!(screens(&seen).len() > reads, "a new read landed");
    assert_eq!(drawn(&harness).first(), kept.first());

    wheel(&mut harness, -100_000.0);
    assert_eq!(drawn(&harness).last(), Some(&121));
    seen.lock().unwrap().screen_now = Some(printed(104, 20));
    harness.run_steps(12);
    assert_eq!(drawn(&harness).last(), Some(&123), "it follows again");
}

#[test]
fn a_screen_scrolled_up_stays_on_its_lines_when_the_oldest_ones_drop() {
    let (mut harness, seen) = viewing("sessions-full-history.json", printed(100, 20));
    let up = 3.0 * row_height(&harness);
    wheel(&mut harness, up);
    let kept = drawn(&harness);
    let top = harness.get_by_label(&format!("row {}", kept[2])).rect();
    seen.lock().unwrap().screen_now = Some(added(100, 2, 100, 20));
    harness.run_steps(12);
    assert_eq!(drawn(&harness), kept);
    let now = harness.get_by_label(&format!("row {}", kept[2])).rect();
    assert!((now.top() - top.top()).abs() < 1.0, "{now:?}, was {top:?}");
}

#[test]
fn the_first_read_waits_for_the_resize_to_the_dialogs_columns() {
    for (name, answer) in [
        (
            "sessions-held-size.json",
            Ok(ScreenSize { cols: 80, rows: 24 }),
        ),
        (
            "sessions-held-refusal.json",
            Err("no size taken".to_string()),
        ),
    ] {
        let (prw, seen) = Watching::new();
        let mut harness = sessions_window(name, prw.holding_sizes());
        harness.get_by_label_contains("api #212 · review").click();
        harness.run_steps(12);
        assert_eq!(sizes(&seen).len(), 1, "the size is asked first");
        let font = eframe::egui::FontId::monospace(prw_ui::theme::CODE_SIZE);
        let width = harness.ctx.fonts_mut(|fonts| fonts.glyph_width(&font, 'm'));
        let dialog = harness.ctx.content_rect().width() * prw_ui::theme::SCREEN_SHARE;
        assert!(f32::from(sizes(&seen)[0].1) * width > dialog * 0.8);
        assert!(screens(&seen).is_empty(), "no read while it is pending");
        assert!(harness.query_by_label("Sizing…").is_some());
        let held = seen.lock().unwrap().held_sizes.remove(0);
        held.send(answer).unwrap();
        harness.run_steps(2);
        assert_eq!(screens(&seen).len(), 1, "read at once, not 2 s later");
        harness.run_steps(2);
        assert!(harness.query_by_label("Sizing…").is_none());
    }
}

#[test]
fn only_the_rows_in_view_are_drawn() {
    let view = |top: f32, bottom: f32| {
        eframe::egui::Rect::from_min_max(
            eframe::egui::pos2(0.0, top),
            eframe::egui::pos2(100.0, bottom),
        )
    };
    assert_eq!(ScreenDialog::in_view(view(0.0, 220.0), 22.0, 5020), 0..11);
    assert_eq!(
        ScreenDialog::in_view(view(2200.0, 2420.0), 22.0, 5020),
        99..111
    );

    let (harness, _) = viewing("sessions-5000.json", printed(5000, 20));
    let rows = drawn(&harness);
    assert_eq!(rows.last(), Some(&5019));
    assert!(rows.len() < 100, "{} rows built", rows.len());
}

#[test]
fn a_read_asks_only_for_the_lines_after_the_ones_it_has() {
    let mut first = printed(100, 20);
    first.cursor = "0.100".into();
    let (mut harness, seen) = viewing("sessions-since.json", first);
    let mut more = added(100, 2, 102, 20);
    more.cursor = "0.102".into();
    seen.lock().unwrap().screen_now = Some(more);
    harness.run_steps(12);
    assert_eq!(drawn(&harness).last(), Some(&121));
    wheel(&mut harness, 100_000.0);
    assert_eq!(drawn(&harness).first(), Some(&0), "the old lines stay");
    let sinces = seen.lock().unwrap().sinces.clone();
    assert_eq!(sinces[0], "");
    assert!(sinces.contains(&"0.100".to_string()), "{sinces:?}");
    assert_eq!(sinces.last().unwrap(), "0.102");
}

#[test]
fn a_cut_session_line_shows_in_full_on_hover() {
    let mut answer = sessions_world();
    let long_detail =
        "Reading the diff across every module · Bash · checking all six files in detail";
    answer.rows[0].detail = long_detail.to_string();
    let line = format!("{long_detail} · Find: 4 of 6 files read");
    let (prw, _) = Watching::new();
    let prw = prw.session_answers(vec![Ok(answer)]);
    let mut harness = window_sized("sessions-cut.json", prw, eframe::egui::vec2(420.0, 600.0));
    harness.state_mut().frame.left_labels = false;
    harness.state_mut().frame.right_labels = false;
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Sessions);
    harness.run_steps(6);
    assert!(
        harness.query_by_label(&line).is_none(),
        "line 2 is cut and not shown whole"
    );
    let row = harness.get_by_label_contains("api #212 · review").rect();
    let second = row.top() + prw_ui::theme::ROW_PAD + 1.5 * prw_ui::theme::ROW;
    harness.hover_at(eframe::egui::pos2(row.left() + 40.0, second));
    harness.run_steps(8);
    assert!(
        harness.query_by_label_contains(&line).is_some(),
        "the hover shows the cut line whole"
    );
}

fn collect_session_text_rects(
    shape: &eframe::egui::Shape,
    out: &mut Vec<(String, eframe::egui::Rect)>,
) {
    match shape {
        eframe::egui::Shape::Vec(items) => {
            for item in items {
                collect_session_text_rects(item, out);
            }
        }
        eframe::egui::Shape::Text(text) => {
            out.push((text.galley.text().to_owned(), text.visual_bounding_rect()));
        }
        _ => {}
    }
}

#[test]
fn session_row_keeps_both_lines_inside_its_rect_in_every_theme() {
    fix_clock();
    let answer = sessions_world();
    let row = &answer.rows[0];
    let now = prw_types::clock::now();
    for scheme in prw_ui::themes::Scheme::ALL {
        for wide in [360.0_f32, 240.0_f32] {
            let palette = scheme.palette;
            let row_copy = row.clone();
            let mut harness = prw_ui::kit_harness::builder(palette, crate::common::setup)
                .with_size(eframe::egui::vec2(wide, 120.0))
                .build_ui(move |ui| {
                    let pending = prw_window::pending::Pending::default();
                    let slots =
                        prw_window::sessionrow::Slots::of(ui, std::slice::from_ref(&row_copy), now);
                    let _ = prw_window::sessionrow::SessionRowView {
                        row: &row_copy,
                        now,
                        pending: &pending,
                        slots: &slots,
                    }
                    .show(ui);
                });
            harness.ctx.all_styles_mut(|style| {
                if let Some(font) = style.text_styles.get_mut(&eframe::egui::TextStyle::Body) {
                    font.size = prw_ui::theme::BODY + 6.0;
                }
            });
            harness.run_steps(2);
            let row_rect = harness.get_by_label_contains("api #212").rect();
            let export = harness.get_by_label("Export").rect();
            let stop = harness.get_by_label("Stop").rect();
            let pad = prw_ui::theme::ROW_PAD;
            let body_h = harness
                .ctx
                .global_style()
                .text_styles
                .get(&eframe::egui::TextStyle::Body)
                .map_or(prw_ui::theme::ROW, |f| f.size)
                .max(prw_ui::theme::ROW);
            assert!(
                row_rect.height() >= 2.0 * body_h + 2.0 * pad,
                "{} (w={wide}): row height {} leaves no room for scaled body + pad",
                scheme.name,
                row_rect.height()
            );
            assert!(
                export.top() >= row_rect.top() + pad - 0.5
                    && export.bottom() <= row_rect.bottom() - pad + 0.5
                    && stop.top() >= row_rect.top() + pad - 0.5
                    && stop.bottom() <= row_rect.bottom() - pad + 0.5,
                "{} (w={wide}): presses ({export:?}, {stop:?}) lack vertical pad inside {row_rect:?}",
                scheme.name
            );
            let mut texts = Vec::new();
            for clipped in &harness.output().shapes {
                collect_session_text_rects(&clipped.shape, &mut texts);
            }
            let first = texts
                .iter()
                .find(|(text, _)| {
                    text.contains("api #212") || text.starts_with("a…") || text == "…"
                })
                .expect("line 1 text painted")
                .1;
            let second = texts
                .iter()
                .find(|(text, _)| text.contains("Reading") || text == "…")
                .expect("line 2 text painted")
                .1;
            assert!(
                row_rect.top() <= first.top() && first.bottom() <= row_rect.bottom(),
                "{} (w={wide}): line 1 ({first:?}) clipped outside row ({row_rect:?})",
                scheme.name
            );
            assert!(
                !first.shrink(0.5).intersects(stop),
                "{} (w={wide}): line 1 ({first:?}) overlaps Stop ({stop:?})",
                scheme.name
            );
            assert!(
                [export, stop]
                    .iter()
                    .all(|press| !second.shrink(0.5).intersects(*press)),
                "{} (w={wide}): line 2 ({second:?}) overlaps a press ({export:?}, {stop:?})",
                scheme.name
            );
            assert!(
                row_rect.top() <= second.top() && second.bottom() <= row_rect.bottom(),
                "{} (w={wide}): line 2 ({second:?}) clipped outside row ({row_rect:?})",
                scheme.name
            );
            assert!(
                first.bottom() <= second.top() + 0.5,
                "{} (w={wide}): line 1 ({first:?}) overlaps line 2 ({second:?})",
                scheme.name
            );
        }
    }
}

#[test]
fn a_cut_name_or_state_shows_state_on_hover_and_uncut_shows_nothing() {
    fix_clock();
    let now = prw_types::clock::now();
    let mut row = sessions_world().rows[0].clone();
    row.name = "api #212 · very long session title that truncates".into();
    row.facts = "running".into();
    row.detail.clear();
    row.watchlog.clear();
    row.presses.clear();

    let mut narrow =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(170.0, 100.0))
            .build_ui({
                let row = row.clone();
                move |ui| {
                    let pending = prw_window::pending::Pending::default();
                    let slots = prw_window::sessionrow::Slots::default();
                    let _ = prw_window::sessionrow::SessionRowView {
                        row: &row,
                        now,
                        pending: &pending,
                        slots: &slots,
                    }
                    .show(ui);
                }
            });
    narrow.run_steps(2);
    narrow.get_by_label_contains(&row.name).hover();
    narrow.run_steps(10);
    assert!(
        narrow
            .query_by_label(&format!("{}\nrunning", row.name))
            .is_some(),
        "cut name hover must include name and state"
    );

    let mut state_row = row.clone();
    state_row.name = "api #2".into();
    state_row.facts = "very long state label that gets clipped".into();
    let mut state_cut_h =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(210.0, 100.0))
            .build_ui({
                let state_row = state_row.clone();
                move |ui| {
                    let pending = prw_window::pending::Pending::default();
                    let slots = prw_window::sessionrow::Slots::default();
                    let _ = prw_window::sessionrow::SessionRowView {
                        row: &state_row,
                        now,
                        pending: &pending,
                        slots: &slots,
                    }
                    .show(ui);
                }
            });
    state_cut_h.run_steps(2);
    state_cut_h.get_by_label_contains("api #2").hover();
    state_cut_h.run_steps(10);
    assert!(
        state_cut_h
            .query_by_label("very long state label that gets clipped")
            .is_some(),
        "state cut alone must show state on hover"
    );

    let mut wide_row = row.clone();
    wide_row.name = "api #2".into();
    wide_row.facts = "running".into();
    let mut wide = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
        .with_size(eframe::egui::vec2(600.0, 100.0))
        .build_ui(move |ui| {
            let pending = prw_window::pending::Pending::default();
            let slots = prw_window::sessionrow::Slots::default();
            let _ = prw_window::sessionrow::SessionRowView {
                row: &wide_row,
                now,
                pending: &pending,
                slots: &slots,
            }
            .show(ui);
        });
    wide.run_steps(2);
    wide.get_by_label_contains("api #2").hover();
    wide.run_steps(10);
    assert!(
        wide.query_by_label("running").is_none(),
        "uncut row must have no hover tooltip"
    );
}

#[test]
fn empty_sessions_pane_centres_text_on_bg_ground_with_session_wording() {
    let (prw, _) = Watching::new();
    let prw = prw.session_answers(vec![Ok(SessionsAnswer {
        page: 1,
        pages: 1,
        ..SessionsAnswer::default()
    })]);
    let harness = sessions_window("sessions-empty-centre.json", prw);
    let pane = harness.state().pane_rect(Pane::Sessions).unwrap();
    let empty = harness
        .get_by_label_contains("Each session PR Watch starts")
        .rect();
    assert!(
        (empty.center().x - pane.center().x).abs() <= 1.0,
        "empty text center {} != pane center {}",
        empty.center().x,
        pane.center().x
    );
    let t = prw_ui::theme::tokens(&harness.ctx);
    let has_bg = harness.output().shapes.iter().any(|c| match &c.shape {
        eframe::egui::Shape::Rect(r) => r.rect.contains(pane.center()) && r.fill == t.bg,
        _ => false,
    });
    assert!(has_bg, "Sessions pane ground must use t.bg");
}

#[test]
fn one_line_and_two_line_rows_fit_their_height_with_equal_gaps() {
    let mut answer = sessions_world();
    answer.rows.truncate(2);
    answer.rows[0].detail.clear();
    answer.rows[0].watchlog.clear();
    answer.rows[0].facts = "running · started 14:41".into();
    answer.rows[1].detail = "Reading the diff".into();
    answer.rows[1].watchlog.clear();
    answer.rows[1].facts = "running · started 14:40".into();
    answer.rows.push(SessionRow {
        id: "review-web-99".into(),
        name: "web #99 · review".into(),
        facts: "ended · started 14:10".into(),
        tone: "grey".into(),
        state: "ended".into(),
        started_at: Some("2026-11-23T14:10:00Z".into()),
        ended_at: Some("2026-11-23T14:20:00Z".into()),
        ..SessionRow::default()
    });
    let (prw, _) = Watching::new();
    let harness = sessions_window(
        "sessions-row-heights.json",
        prw.session_answers(vec![Ok(answer)]),
    );
    let line_h = harness
        .ctx
        .global_style()
        .text_styles
        .get(&eframe::egui::TextStyle::Body)
        .map_or(prw_ui::theme::ROW, |f| f.size)
        .max(prw_ui::theme::ROW);
    let one_line = line_h + 2.0 * prw_ui::theme::ROW_PAD;
    let two_line = 2.0 * line_h + 2.0 * prw_ui::theme::ROW_PAD;

    let r0 = harness.get_by_label_contains("api #212 · review").rect();
    let r1 = harness
        .get_by_label_contains("web #77 · private review")
        .rect();
    let r2 = harness.get_by_label_contains("web #99 · review").rect();
    assert!(
        (r0.height() - one_line).abs() <= 0.5,
        "1-line row height {} != {one_line}",
        r0.height()
    );
    assert!(
        (r1.height() - two_line).abs() <= 0.5,
        "2-line row height {} != {two_line}",
        r1.height()
    );
    let gap01 = r1.top() - r0.bottom();
    let gap12 = r2.top() - r1.bottom();
    assert!(
        (gap01 - gap12).abs() <= 0.5,
        "row gaps differ: {gap01} vs {gap12}"
    );
}

#[test]
fn press_slots_align_across_rows_and_hold_x_when_busy() {
    let mut answer = sessions_world();
    let end = answer.rows[1].presses[0].clone();
    let export = answer.rows[0].presses[0].clone();
    let stop = answer.rows[0].presses[1].clone();
    let end_it = answer.rows[2].presses[0].clone();

    answer.rows[0].presses = vec![end, export.clone(), stop.clone()];
    answer.rows[1].presses = vec![export];
    answer.rows[2].presses = vec![stop];
    answer.rows[3].presses = vec![end_it];
    answer.rows.truncate(4);

    let (prw, _) = Watching::new();
    let mut harness = sessions_window(
        "sessions-press-slots.json",
        prw.holding_presses().session_answers(vec![Ok(answer)]),
    );
    let end_r = harness.get_by_label("End session").rect();
    let exports: Vec<_> = harness
        .get_all_by_label("Export")
        .map(|n| n.rect())
        .collect();
    let stops: Vec<_> = harness.get_all_by_label("Stop").map(|n| n.rect()).collect();
    let end_it_r = harness.get_by_label("End it").rect();

    assert_eq!(exports.len(), 2);
    assert_eq!(stops.len(), 2);
    assert!(
        (exports[0].left() - exports[1].left()).abs() <= 0.5,
        "Export x must match across rows: {exports:?}"
    );
    assert!(
        (stops[0].left() - stops[1].left()).abs() <= 0.5,
        "Stop x must match across rows: {stops:?}"
    );
    assert!(
        end_r.right() < exports[0].left()
            && exports[0].right() < stops[0].left()
            && stops[0].right() < end_it_r.left(),
        "slot order End session < Export < Stop < End it broken: {end_r:?} {exports:?} {stops:?} {end_it_r:?}"
    );

    let stop0_before = stops[0];
    let stop1_before = stops[1];
    harness.get_all_by_label("Export").next().unwrap().click();
    harness.run_steps(3);
    harness.get_by_label("Exporting\u{2026}");
    let stops_after: Vec<_> = harness.get_all_by_label("Stop").map(|n| n.rect()).collect();
    assert!(
        (stops_after[0].left() - stop0_before.left()).abs() <= 0.5
            && (stops_after[1].left() - stop1_before.left()).abs() <= 0.5,
        "Exporting… must not move Stop: before {stop0_before:?} {stop1_before:?}, after {stops_after:?}"
    );
}

#[test]
fn narrow_session_row_never_paints_presses_over_status_dot() {
    fix_clock();
    let answer = sessions_world();
    let mut row = answer.rows[0].clone();
    let end = answer.rows[1].presses[0].clone();
    let export = answer.rows[0].presses[0].clone();
    let stop = answer.rows[0].presses[1].clone();
    row.presses = vec![end, export, stop];
    let now = prw_types::clock::now();
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(150.0, 80.0))
            .build_ui(move |ui| {
                let pending = prw_window::pending::Pending::default();
                let slots = prw_window::sessionrow::Slots::of(ui, std::slice::from_ref(&row), now);
                let _ = prw_window::sessionrow::SessionRowView {
                    row: &row,
                    now,
                    pending: &pending,
                    slots: &slots,
                }
                .show(ui);
            });
    harness.run_steps(2);
    let row_rect = harness.get_by_label_contains("api #212").rect();
    let min_left =
        row_rect.left() + prw_ui::theme::PAD + prw_ui::theme::ICON_BOX + prw_ui::theme::SMALL_GAP;
    for label in ["End session", "Export", "Stop"] {
        if let Some(node) = harness.query_by_label(label) {
            let r = node.rect();
            assert!(
                r.left() <= r.right(),
                "{label} has inverted rect {r:?} at narrow width"
            );
            assert!(
                r.left() >= min_left - 0.5,
                "{label} painted left of dot/text margin ({} < {min_left}): {r:?}",
                r.left()
            );
        }
    }
}

#[test]
fn sessions_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("Sessions").draws_fewer_rows_than_it_holds();
}

fn painted_texts(harness: &Harness<'static, App>) -> Vec<(String, eframe::egui::Rect)> {
    let mut texts = Vec::new();
    for clipped in &harness.output().shapes {
        collect_session_text_rects(&clipped.shape, &mut texts);
    }
    texts
}

fn painted_at(harness: &Harness<'static, App>, words: &str) -> eframe::egui::Rect {
    painted_texts(harness)
        .into_iter()
        .find_map(|(text, rect)| (text == words).then_some(rect))
        .unwrap_or_else(|| panic!("{words:?} is not painted whole"))
}

fn whole_width(harness: &Harness<'static, App>, words: &str, font: eframe::egui::FontId) -> f32 {
    harness.ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(words.into(), font, eframe::egui::Color32::WHITE)
            .size()
            .x
    })
}

fn assert_texts_apart(harness: &Harness<'static, App>) {
    let window = harness.ctx.content_rect();
    let faults = prw_ui::collision::check(&harness.ctx, &harness.output().shapes, window);
    assert!(faults.is_empty(), "{faults:?}");
}

fn narrow_sessions(name: &str, prw: Watching) -> Harness<'static, App> {
    sessions_at(480.0, name, prw)
}

fn sessions_at(width: f32, name: &str, prw: Watching) -> Harness<'static, App> {
    let size = eframe::egui::vec2(width, 900.0);
    let mut harness = common::watching::window_sized(name, prw, size);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(Pane::Sessions);
    harness.run_steps(6);
    harness
}

#[test]
fn a_narrow_list_shows_each_name_whole_with_its_presses_under_it() {
    let (prw, _) = Watching::new();
    let harness = narrow_sessions("sessions-narrow.json", prw);
    let name = painted_at(&harness, "web #77 · private review");
    for words in ["web #77 · private review", "api #12 · review"] {
        let bold = prw_ui::theme::semibold(prw_ui::theme::BODY);
        let whole = whole_width(&harness, words, bold);
        let painted = painted_at(&harness, words).width();
        assert!(painted >= whole - 3.0, "{words}: {painted} of {whole} px");
    }
    let end = harness.get_by_label("End session").rect();
    let row = harness
        .get_by_label_contains("web #77 · private review")
        .rect();
    assert!(end.top() >= name.bottom(), "{end:?} is under {name:?}");
    assert!(
        (end.left() - name.left()).abs() <= 1.5,
        "{end:?} starts where {name:?} does"
    );
    assert!(row.contains_rect(end), "{end:?} is inside its row {row:?}");
    assert_texts_apart(&harness);
}

fn refuse(harness: &mut Harness<'static, App>, seen: &Arc<Mutex<Seen>>, press: &str, why: &str) {
    click_link(harness, press, 0);
    harness.run_steps(3);
    let held = seen.lock().unwrap().held.remove(0);
    held.send(Err(why.into())).unwrap();
    harness.run_steps(6);
}

#[test]
fn a_press_under_a_narrow_row_stays_where_it_is_while_its_neighbour_is_sent() {
    for width in [380.0, 480.0] {
        let (prw, _) = Watching::new();
        let name = format!("sessions-narrow-held-{width}.json");
        let mut harness = sessions_at(width, &name, prw.holding_presses());
        let left_in = |harness: &Harness<'static, App>, row: &str, press: &str| {
            let row = harness.get_by_label_contains(row).rect();
            harness
                .get_all_by_label(press)
                .map(|node| node.rect())
                .find(|rect| row.contains_rect(*rect))
                .unwrap_or_else(|| panic!("{press} inside {row:?} at {width} px"))
                .left()
        };
        for (row, press, sent, neighbour) in [
            ("api #212 · review", "Export", "Exporting…", "Stop"),
            (
                "web #77 · private review",
                "End session",
                "Ending…",
                "Export",
            ),
        ] {
            let before = [press, neighbour].map(|word| left_in(&harness, row, word));
            click_link(&mut harness, press, 0);
            harness.run_steps(3);
            let while_sent = [sent, neighbour].map(|word| left_in(&harness, row, word));
            for (was, is) in before.into_iter().zip(while_sent) {
                assert!(
                    (was - is).abs() <= 0.5,
                    "{width} px: {sent} moved a press from {was} to {is}"
                );
            }
        }
    }
}

#[test]
fn a_refused_press_leaves_the_name_readable_at_every_width() {
    let name = "api #212 · review";
    let reason = "nothing to export: Claude Code no longer has its session, nor its history file";
    for width in [480.0, 600.0, 700.0, 1000.0] {
        let (prw, seen) = Watching::new();
        let mut answer = sessions_world();
        answer.rows.truncate(1);
        let prw = prw.holding_presses().session_answers(vec![Ok(answer)]);
        let file = format!("sessions-refused-{width}.json");
        let mut harness = sessions_at(width, &file, prw);
        refuse(&mut harness, &seen, "Export", reason);
        let row = harness.get_by_label_contains(name).rect();
        let width_in_row = |words: &str| {
            painted_texts(&harness)
                .into_iter()
                .find(|(text, rect)| text == words && row.contains_rect(*rect))
                .unwrap_or_else(|| panic!("{width} px: {words:?} inside {row:?}"))
                .1
                .width()
        };
        let name_w = width_in_row(name);
        let whole_name = whole_width(&harness, name, prw_ui::theme::semibold(prw_ui::theme::BODY));
        assert!(
            name_w >= whole_name.min(prw_ui::theme::KIT_CUT_WIDTH) - 3.0,
            "{width} px: {name_w} px of {whole_name} px are left for the name"
        );
        assert_texts_apart(&harness);
        let body = prw_ui::theme::regular(prw_ui::theme::BODY);
        if width_in_row(reason) >= whole_width(&harness, reason, body) - 3.0 {
            continue;
        }
        let why = harness
            .get_all_by_label(reason)
            .map(|node| node.rect())
            .find(|rect| row.contains_rect(*rect))
            .expect("the cut reason, inside its row");
        let before = harness.query_all_by_label(reason).count();
        harness.hover_at(why.center());
        harness.run_steps(10);
        assert_eq!(
            harness.query_all_by_label(reason).count(),
            before + 1,
            "{width} px: a cut reason shows whole on hover"
        );
    }
}

#[test]
fn two_refused_presses_of_a_narrow_row_each_have_a_line() {
    let (prw, seen) = Watching::new();
    let mut answer = sessions_world();
    answer.rows.remove(0);
    let prw = prw.holding_presses().session_answers(vec![Ok(answer)]);
    let mut harness = narrow_sessions("sessions-refused-twice.json", prw);
    let whys = ["no history of it to export", "it answers a question now"];
    click_link(&mut harness, "End session", 0);
    click_link(&mut harness, "Export", 0);
    harness.run_steps(3);
    let held = std::mem::take(&mut seen.lock().unwrap().held);
    for (press, why) in held.into_iter().zip([whys[1], whys[0]]) {
        press.send(Err(why.into())).unwrap();
    }
    harness.run_steps(6);
    let row = harness
        .get_by_label_contains("web #77 · private review")
        .rect();
    let body = prw_ui::theme::regular(prw_ui::theme::BODY);
    let [export, end] = whys.map(|why| {
        let painted = painted_texts(&harness)
            .into_iter()
            .find(|(text, rect)| text == why && row.contains_rect(*rect))
            .unwrap_or_else(|| panic!("{why:?} inside {row:?}"))
            .1;
        let whole = whole_width(&harness, why, body.clone());
        assert!(
            painted.width() >= whole - 3.0,
            "{why:?} whole: {painted:?}, {whole} px"
        );
        painted
    });
    assert!(
        export.top() >= end.bottom() || end.top() >= export.bottom(),
        "{export:?} and {end:?}"
    );
    assert_texts_apart(&harness);
}

#[test]
fn a_refused_press_on_a_narrow_row_says_why_on_one_line_of_its_own() {
    let (prw, seen) = Watching::new();
    let mut harness = narrow_sessions("sessions-narrow-refused.json", prw.holding_presses());
    let before = harness.get_by_label_contains("api #212 · review").rect();
    let why = "nothing to export: Claude Code no longer has its session";
    refuse(&mut harness, &seen, "Export", why);
    let row = harness.get_by_label_contains("api #212 · review").rect();
    let why = harness
        .query_all_by_label_contains("nothing to export")
        .map(|node| node.rect())
        .find(|rect| row.contains_rect(*rect))
        .expect("the reason, inside its row");
    let stop = harness
        .get_all_by_label("Stop")
        .map(|node| node.rect())
        .find(|rect| row.contains_rect(*rect))
        .expect("Stop, inside its row");
    assert!(
        why.top() >= stop.bottom() - 0.5,
        "{why:?} is under {stop:?}"
    );
    let line = row.height() - before.height();
    assert!(
        line > 0.0 && why.height() <= line,
        "one line of {line} px holds {why:?}"
    );
}

#[test]
fn the_dot_before_the_rogue_count_has_a_space_on_each_side() {
    let (prw, _) = Watching::new();
    let harness = sessions_window("sessions-count-dot.json", prw);
    let live = harness.get_by_label("3 live sessions").rect();
    let rogue = harness.get_by_label("1 rogue").rect();
    let body = prw_ui::theme::regular(prw_ui::theme::BODY);
    let spaced = whole_width(&harness, " · ", body);
    let gap = rogue.left() - live.right();
    assert!((gap - spaced).abs() <= 1.0, "{gap} px, not {spaced} px");
}

#[test]
fn a_coloured_cell_paints_nothing_on_the_line_above() {
    let (prw, _) = Watching::new();
    let mut harness = sessions_window("sessions-cell-ground.json", prw);
    harness.get_by_label_contains("api #212 · review").click();
    harness.run_steps(4);
    assert_texts_apart(&harness);
}

#[test]
fn sessions_errors_activity_and_logs_start_at_the_same_height() {
    let (prw, _) = Watching::new();
    let mut harness = sessions_window("sessions-first-lines.json", prw);
    let first_line = |harness: &Harness<'static, App>, pane: Pane, words: &str| {
        let rect = harness.state().pane_rect(pane).expect("an open pane");
        painted_texts(harness)
            .into_iter()
            .find(|(text, at)| text == words && rect.contains_rect(*at))
            .map_or_else(
                || panic!("{words:?} in {pane:?}"),
                |(_, at)| at.center().y - rect.top(),
            )
    };
    let sessions = first_line(&harness, Pane::Sessions, "3 live sessions");
    for (pane, words) in [
        (Pane::Errors, "Logs folder"),
        (Pane::Activity, "Kind"),
        (Pane::Logs, "Repo"),
    ] {
        harness.state_mut().focus_pane(pane);
        harness.run_steps(6);
        let line = first_line(&harness, pane, words);
        assert!(
            (line - sessions).abs() <= 2.5,
            "{pane:?} starts at {line} px, Sessions at {sessions} px"
        );
    }
}
