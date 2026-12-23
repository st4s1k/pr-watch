use crate::common;
use crate::screen::Screen;

use common::watching::{errors_world, events_world, fix_clock, window, Seen, Watching};
use eframe::egui::{accesskit::Role, Key, Modifiers};
use egui_kittest::{kittest::Queryable, Harness};
use prw_types::clock;
use prw_window::app::App;
use prw_window::errors::{Reveal, Severity};
use prw_window::logs::{
    LogFilter, LogLine, LogName, LogsAnswer, LogsAsk, LogsState, Which, LOGS_EVERY, SCROLLED_DOWN,
};
use prw_window::pane::Pane;
use std::sync::{Arc, Mutex};

fn asked(seen: &Arc<Mutex<Seen>>) -> Vec<LogsAsk> {
    seen.lock().unwrap().logs.clone()
}

fn ask(name: LogName, which: Which) -> LogsAsk {
    LogsAsk { name, which }
}

fn event(n: i64, at: &str, repo: &str, text: &str) -> LogLine {
    LogLine {
        n,
        at: at.into(),
        repo: Some(repo.into()),
        number: Some(prw_types::PrNumber::new(7)),
        kind: "update".into(),
        text: text.into(),
        ..LogLine::default()
    }
}

fn lines(lines: Vec<LogLine>, end: i64) -> LogsAnswer {
    LogsAnswer {
        name: "events".into(),
        file: "events.log".into(),
        lines,
        end,
        ..LogsAnswer::default()
    }
}

fn followed(next: Vec<Result<LogsAnswer, String>>) -> (LogsState, Watching, Arc<Mutex<Seen>>) {
    fix_clock();
    let (prw, seen) = Watching::new();
    let prw = prw.log_answers(LogName::Events, [vec![Ok(events_world())], next].concat());
    let mut state = LogsState::default();
    state.poll(&prw, 0.0, true);
    state.poll(&prw, 0.1, true);
    (state, prw, seen)
}

fn texts(state: &LogsState) -> Vec<String> {
    state
        .follow()
        .lines
        .iter()
        .map(|line| line.text.clone())
        .collect()
}

#[test]
fn the_logs_worlds_parse_into_lines() {
    let events = events_world();
    assert_eq!(
        (events.file.as_str(), events.end, events.older, events.total),
        ("events.log", 820, true, Some(5))
    );
    assert_eq!(events.lines.len(), 5);
    let first = &events.lines[0];
    assert_eq!(
        (first.n, first.repo.as_deref(), first.number),
        (120, Some("web"), Some(prw_types::PrNumber::new(81)))
    );
    assert!(events.lines[4].repo.is_none() && events.lines[4].url.is_none());
    let errors = errors_world();
    assert_eq!(errors.file, "pr-watch.db");
    let critical = &errors.lines[1];
    assert_eq!(
        (
            critical.severity.as_str(),
            critical.source.as_str(),
            critical.message.as_str()
        ),
        ("critical", "loop", "GitHub rejected the token")
    );
    assert_eq!(
        critical.detail.as_deref(),
        Some("HTTP 401\nbody: Bad credentials")
    );
    assert!(errors.lines[0].detail.is_none());
}

#[test]
fn an_ask_says_its_log_and_which_lines() {
    assert_eq!(ask(LogName::Events, Which::Last).query(), "name=events");
    assert_eq!(
        ask(LogName::Errors, Which::After(12)).query(),
        "name=errors&after=12"
    );
    assert_eq!(
        ask(LogName::Events, Which::Before(-3)).query(),
        "name=events&before=-3"
    );
}

#[test]
fn the_first_read_asks_the_last_lines_then_follows_after_end() {
    fix_clock();
    let (prw, seen) = Watching::new();
    let mut state = LogsState::default();
    state.poll(&prw, 0.0, false);
    assert!(asked(&seen).is_empty(), "off screen: no read");
    state.poll(&prw, 1.0, true);
    assert_eq!(asked(&seen), [ask(LogName::Events, Which::Last)]);
    state.poll(&prw, 1.1, true);
    assert_eq!(state.follow().lines.len(), 5);
    assert_eq!(state.follow().total, 5);
    assert_eq!(asked(&seen).len(), 1, "no follow before its time");
    state.poll(&prw, 1.0 + LOGS_EVERY - 0.1, true);
    assert_eq!(asked(&seen).len(), 1);
    state.poll(&prw, 1.1 + LOGS_EVERY, true);
    assert_eq!(
        asked(&seen)[1],
        ask(LogName::Events, Which::After(820)),
        "a follow asks after the end of the last answer"
    );
    state.poll(&prw, 1.2 + LOGS_EVERY, false);
    state.poll(&prw, 9.0 + 2.0 * LOGS_EVERY, false);
    assert_eq!(asked(&seen).len(), 2, "off screen again: no follow");
}

#[test]
fn a_new_line_follows_on_top_and_moves_the_end() {
    let (mut state, prw, seen) = followed(vec![Ok(lines(
        vec![event(
            820,
            "2026-11-23T14:45:00Z",
            "web",
            "new push by James Okafor",
        )],
        900,
    ))]);
    state.poll(&prw, 4.0, true);
    state.poll(&prw, 4.1, true);
    assert_eq!(state.follow().lines.len(), 6);
    assert_eq!(state.follow().total, 6, "the count grows with the lines");
    state.poll(&prw, 8.0, true);
    assert_eq!(asked(&seen)[2], ask(LogName::Events, Which::After(900)));
    let (days, follow) = state.days(clock::now());
    let first = days[0].lines(&follow.lines).next().unwrap();
    assert_eq!(first.text, "new push by James Okafor");
}

#[test]
fn a_reset_answer_replaces_the_rows() {
    let fresh = LogsAnswer {
        reset: true,
        total: Some(1),
        ..lines(
            vec![event(0, "2026-11-23T14:44:00Z", "web", "a new file")],
            60,
        )
    };
    let (mut state, prw, _) = followed(vec![Ok(fresh)]);
    state.scroll.offset = 200.0;
    state.poll(&prw, 4.0, true);
    state.poll(&prw, 4.1, true);
    assert_eq!(texts(&state), ["a new file"]);
    assert_eq!(state.follow().total, 1);
    assert_eq!(state.follow().fresh, 0);
    assert_eq!(
        state.scroll.to,
        Some(0.0),
        "the list goes to its newest row"
    );
}

#[test]
fn show_older_asks_before_the_first_n_and_puts_them_under() {
    let older = LogsAnswer {
        older: false,
        ..lines(
            vec![
                event(10, "2026-11-18T08:00:00Z", "web", "old one"),
                event(60, "2026-11-18T09:00:00Z", "web", "old two"),
            ],
            0,
        )
    };
    let (mut state, prw, seen) = followed(vec![Ok(older)]);
    assert!(state.follow().older);
    state.older(&prw);
    assert_eq!(
        asked(&seen)[1],
        ask(LogName::Events, Which::Before(120)),
        "before the first line read"
    );
    state.poll(&prw, 0.2, true);
    assert_eq!(
        texts(&state)[..3],
        ["old one", "old two", "new PR by Lena Kim"],
        "they stand before the lines read, which shows them under"
    );
    assert!(!state.follow().older, "no older line is left");
    let before = asked(&seen).len();
    state.older(&prw);
    assert_eq!(
        asked(&seen).len(),
        before,
        "nothing asked with no older line kept"
    );
}

#[test]
fn a_follow_while_scrolled_down_counts_only_shown_new_rows() {
    let new = lines(
        vec![
            event(820, "2026-11-23T14:43:00Z", "web", "new push"),
            event(830, "2026-11-23T14:44:00Z", "api", "new comment"),
            event(840, "2026-11-23T14:45:00Z", "web", "new review"),
        ],
        900,
    );
    let (mut state, prw, _) = followed(vec![Ok(new.clone()), Ok(new)]);
    state.filter.repo = Some("web".into());
    state.scroll.offset = SCROLLED_DOWN + 100.0;
    state.poll(&prw, 4.0, true);
    state.poll(&prw, 4.1, true);
    assert_eq!(
        state.follow().fresh,
        2,
        "the two of the repo shown, not the third"
    );
    assert!(state.scroll.held, "the view holds still under them");

    state.to_newest();
    assert_eq!(state.follow().fresh, 0);
    assert_eq!(state.scroll.to, Some(0.0));

    state.scroll.offset = 0.0;
    state.scroll.held = false;
    state.poll(&prw, 8.0, true);
    state.poll(&prw, 8.1, true);
    assert_eq!(state.follow().fresh, 0, "at the top the new rows are seen");
    assert!(!state.scroll.held);
}

#[test]
fn a_failed_follow_keeps_the_rows_and_says_why() {
    let (mut state, prw, seen) = followed(vec![
        Err("prw serve is not running".into()),
        Ok(lines(vec![], 820)),
    ]);
    state.poll(&prw, 4.0, true);
    state.poll(&prw, 4.1, true);
    assert_eq!(
        state.follow().failed.as_deref(),
        Some("prw serve is not running")
    );
    assert_eq!(state.follow().lines.len(), 5, "the rows stay");
    let reads = asked(&seen).len();
    state.poll(&prw, 4.2, true);
    assert_eq!(
        asked(&seen).len(),
        reads,
        "it asks again after its time, not at once"
    );
    state.poll(&prw, 4.1 + LOGS_EVERY, true);
    assert_eq!(asked(&seen).len(), reads + 1);
    state.poll(&prw, 4.2 + LOGS_EVERY, true);
    assert!(state.follow().failed.is_none(), "an answer clears it");
}

#[test]
fn a_first_read_that_failed_asks_the_last_lines_again() {
    fix_clock();
    let (prw, seen) = Watching::new();
    let prw = prw.log_answers(
        LogName::Events,
        vec![Err("no serve".into()), Ok(events_world())],
    );
    let mut state = LogsState::default();
    state.poll(&prw, 0.0, true);
    state.poll(&prw, 0.1, true);
    assert!(!state.follow().is_loaded());
    state.poll(&prw, 0.2 + LOGS_EVERY, true);
    assert_eq!(
        asked(&seen),
        [
            ask(LogName::Events, Which::Last),
            ask(LogName::Events, Which::Last)
        ],
        "the file from its start again, not a follow"
    );
}

#[test]
fn rows_come_newest_first_under_their_day() {
    let (mut state, _, _) = followed(vec![]);
    let (days, follow) = state.days(clock::now());
    let all = &follow.lines;
    let names: Vec<&str> = days.iter().map(|day| day.name.as_str()).collect();
    assert_eq!(names, ["Today", "Yesterday", "Friday 20 Nov"]);
    let today: Vec<&str> = days[0].lines(all).map(|l| l.text.as_str()).collect();
    assert_eq!(
        today,
        [
            "check done: 2 repos, 15 open, 1 new",
            "new PR by Lena Kim",
            "comment from James Okafor"
        ]
    );
    assert_eq!(days[1].lines(all).count(), 1);
    assert_eq!(
        days[2].lines(all).next().unwrap().text,
        "new PR by Lena Kim"
    );
}

#[test]
fn the_filters_let_through_by_repo_words_severity_and_source() {
    let events = events_world().lines;
    let by = |filter: &LogFilter| -> Vec<i64> {
        events
            .iter()
            .filter(|line| filter.shows(LogName::Events, line))
            .map(|line| line.n)
            .collect()
    };
    let repo = |name: &str| LogFilter {
        repo: Some(name.into()),
        ..LogFilter::default()
    };
    let words = |text: &str| LogFilter {
        words: text.into(),
        ..LogFilter::default()
    };
    assert_eq!(by(&LogFilter::default()), [120, 260, 400, 540, 700]);
    assert_eq!(by(&repo("api")), [400, 540]);
    assert_eq!(by(&words("#209")), [400], "a PR number");
    assert_eq!(by(&words("james")), [260, 400], "a person, in any case");
    assert_eq!(by(&words("new okafor")), [260], "every word must be there");
    assert_eq!(by(&words("api lena")), [540], "the repo is searched too");
    assert_eq!(by(&words("nothing like this")), Vec::<i64>::new());

    let errors = errors_world().lines;
    let by = |filter: &LogFilter| -> Vec<i64> {
        errors
            .iter()
            .filter(|line| filter.shows(LogName::Errors, line))
            .map(|line| line.n)
            .collect()
    };
    let severity = |severity| LogFilter {
        severity: Some(severity),
        ..LogFilter::default()
    };
    let source = |name: &str| LogFilter {
        source: Some(name.into()),
        ..LogFilter::default()
    };
    assert_eq!(by(&severity(Severity::Critical)), [11]);
    assert_eq!(by(&source("reviews")), [10]);
    let both = LogFilter {
        severity: Some(Severity::Warning),
        source: Some("loop".into()),
        ..LogFilter::default()
    };
    assert_eq!(by(&both), Vec::<i64>::new());
    assert_eq!(
        by(&words("web")),
        [10, 11, 12],
        "the words of Events do not filter the errors"
    );
}

#[test]
fn a_switch_to_errors_reads_it_at_once() {
    let (mut state, prw, seen) = followed(vec![]);
    state.pick(&prw, LogName::Errors);
    assert_eq!(
        asked(&seen),
        [
            ask(LogName::Events, Which::Last),
            ask(LogName::Errors, Which::Last)
        ]
    );
    state.poll(&prw, 0.2, true);
    assert_eq!(state.picked, LogName::Errors);
    assert_eq!(state.follow().lines.len(), 3);
    state.poll(&prw, 0.3 + LOGS_EVERY, true);
    assert_eq!(
        asked(&seen)[2],
        ask(LogName::Errors, Which::After(12)),
        "only the picked log follows"
    );
    state.pick(&prw, LogName::Events);
    assert_eq!(
        asked(&seen)[3],
        ask(LogName::Events, Which::After(820)),
        "back on Events its rows are where they were, and it follows from there"
    );
    assert_eq!(state.events.lines.len(), 5);
}

#[test]
fn a_read_in_flight_on_the_log_left_behind_is_still_taken() {
    let late = lines(
        vec![event(820, "2026-11-23T14:43:00Z", "web", "late one")],
        900,
    );
    let (mut state, prw, seen) = followed(vec![Ok(late)]);
    state.poll(&prw, 0.1 + LOGS_EVERY, true);
    assert_eq!(
        asked(&seen)[1],
        ask(LogName::Events, Which::After(820)),
        "a follow runs on Events"
    );
    state.pick(&prw, LogName::Errors);
    state.poll(&prw, 4.0, true);
    assert!(
        !state.is_reading(),
        "no read stays in flight: the window would repaint for good"
    );
    assert_eq!(
        state.events.lines.last().map(|line| line.text.as_str()),
        Some("late one"),
        "the line the log left behind was asked for is kept"
    );
    assert_eq!(state.picked, LogName::Errors);
    assert_eq!(
        state.scroll.to,
        Some(0.0),
        "the picked log's answer scrolls"
    );
}

fn logs_window(name: &str, prw: Watching) -> Harness<'static, App> {
    let mut harness = window(name, prw);
    harness.state_mut().focus_pane(Pane::Logs);
    harness.run_steps(6);
    harness
}

#[test]
fn the_pane_reads_only_while_it_is_on_screen() {
    let (prw, seen) = Watching::new();
    let mut harness = window("logs-screen.json", prw);
    assert!(
        asked(&seen).is_empty(),
        "the default layout shows Recent, not Logs"
    );
    harness.state_mut().focus_pane(Pane::Logs);
    harness.run_steps(6);
    assert_eq!(asked(&seen), [ask(LogName::Events, Which::Last)]);
    assert!(harness
        .query_by_label("check done: 2 repos, 15 open, 1 new")
        .is_some());
    harness.state_mut().focus_pane(Pane::Sessions);
    harness.run_steps(6);
    harness.state_mut().focus_pane(Pane::Logs);
    harness.run_steps(6);
    assert_eq!(
        asked(&seen)[1],
        ask(LogName::Events, Which::After(820)),
        "back on screen it reads at once, from where it was"
    );
}

#[test]
fn errors_have_one_place() {
    let (prw, _) = Watching::new();
    let mut harness = logs_window("logs-one-place.json", prw);
    assert_eq!(
        harness.query_all_by_label_contains("Errors · ").count(),
        0,
        "Logs holds no second way to the Errors panel"
    );
    harness.get_by_label("Errors: 2 open").click();
    harness.run_steps(6);
    assert!(
        harness.state().on_screen(Pane::Errors),
        "the icon bar's Errors opens it"
    );
}

#[test]
fn show_the_file_posts_its_log_once() {
    let (prw, seen) = Watching::new();
    let mut harness = logs_window("logs-file.json", prw);
    assert!(harness
        .query_by_label("events.log · 5 lines · newest first")
        .is_some());
    harness.get_by_label("Show the file").click();
    harness.run_steps(6);
    assert_eq!(
        seen.lock().unwrap().revealed,
        [Reveal::Log(LogName::Events)]
    );
    assert_eq!(harness.state().said.words(), None);
}

#[test]
fn show_older_is_a_button_while_older_lines_are_kept() {
    let (prw, seen) = Watching::new();
    let mut harness = logs_window("logs-older.json", prw);
    harness.state_mut().state.logs.scroll.to = Some(10_000.0);
    harness.run_steps(3);
    harness.get_by_label("Show older").click();
    harness.run_steps(6);
    assert_eq!(asked(&seen)[1], ask(LogName::Events, Which::Before(120)));
}

#[test]
fn the_view_holds_still_under_new_rows_and_the_new_link_takes_you_up() {
    let new = lines(
        vec![
            event(820, "2026-11-23T14:44:00Z", "web", "new push"),
            event(830, "2026-11-23T14:45:00Z", "web", "new review"),
        ],
        900,
    );
    let (prw, seen) = Watching::new();
    let prw = prw.log_answers(LogName::Events, vec![Ok(events_world()), Ok(new)]);
    let mut harness = logs_window("logs-hold.json", prw);
    harness.state_mut().state.logs.scroll.to = Some(60.0);
    harness.run_steps(3);
    let before = harness.state().state.logs.scroll;
    assert!(before.is_down(), "scrolled down: {before:?}");

    let mut steps = 0;
    while asked(&seen).len() < 2 && steps < 400 {
        harness.step();
        steps += 1;
    }
    harness.run_steps(6);
    assert_eq!(asked(&seen)[1], ask(LogName::Events, Which::After(820)));
    assert_eq!(harness.state().state.logs.events.fresh, 2);
    assert!(harness.query_by_label("2 new").is_some());
    let after = harness.state().state.logs.scroll;
    assert!(
        after.offset > before.offset + 40.0,
        "the view moved down with the content, to hold still: {before:?} then {after:?}"
    );
    assert!(!after.held, "and holds no more");

    harness.get_by_label("2 new").click();
    harness.run_steps(6);
    assert_eq!(
        harness.state().state.logs.scroll.offset,
        0.0,
        "up to the newest row"
    );
    assert_eq!(harness.state().state.logs.events.fresh, 0);
    assert!(harness.query_by_label("2 new").is_none());
}

fn shown_ns(state: &mut LogsState, now: i64) -> Vec<i64> {
    let (days, follow) = state.days(now);
    days.iter()
        .flat_map(|day| day.lines(&follow.lines).map(|line| line.n))
        .collect()
}

#[test]
fn the_kept_days_show_a_new_line_and_a_changed_filter() {
    let new = lines(
        vec![event(
            820,
            "2026-11-23T14:45:00Z",
            "web",
            "new push by James Okafor",
        )],
        900,
    );
    let (mut state, prw, _) = followed(vec![Ok(new)]);
    let now = clock::now();
    assert_eq!(shown_ns(&mut state, now), [700, 540, 400, 260, 120]);
    state.poll(&prw, 4.0, true);
    state.poll(&prw, 4.1, true);
    assert_eq!(shown_ns(&mut state, now), [820, 700, 540, 400, 260, 120]);
    state.filter.repo = Some("api".into());
    assert_eq!(shown_ns(&mut state, now), [540, 400]);
}

#[test]
fn the_kept_days_follow_the_log_picked() {
    let (mut state, prw, _) = followed(vec![]);
    let now = clock::now();
    assert_eq!(shown_ns(&mut state, now), [700, 540, 400, 260, 120]);
    state.pick(&prw, LogName::Errors);
    state.poll(&prw, 0.2, true);
    assert_eq!(shown_ns(&mut state, now), [12, 11, 10]);
}

#[test]
fn the_kept_days_are_named_again_after_midnight() {
    let (mut state, _, _) = followed(vec![]);
    let now = clock::now();
    assert_eq!(state.days(now).0[0].name, "Today");
    assert_eq!(state.days(now + clock::DAY).0[0].name, "Yesterday");
}

#[test]
fn days_follows_a_switch_and_a_shrinking_reset_without_stale_indices() {
    let fresh = LogsAnswer {
        reset: true,
        total: Some(1),
        ..lines(
            vec![event(0, "2026-11-23T14:44:00Z", "web", "a new file")],
            60,
        )
    };
    let (mut state, prw, _) = followed(vec![Ok(fresh)]);
    let now = clock::now();
    assert_eq!(shown_ns(&mut state, now), [700, 540, 400, 260, 120]);
    state.poll(&prw, 4.0, true);
    state.poll(&prw, 4.1, true);
    assert_eq!(shown_ns(&mut state, now), [0]);
    state.pick(&prw, LogName::Errors);
    assert_eq!(shown_ns(&mut state, now), Vec::<i64>::new());
    state.poll(&prw, 4.2, true);
    assert_eq!(shown_ns(&mut state, now), [12, 11, 10]);
}

#[test]
fn the_filter_choices_are_all_then_each_repo_once_in_order() {
    let new = lines(
        vec![event(820, "2026-11-23T14:45:00Z", "docs", "new push")],
        900,
    );
    let (mut state, prw, _) = followed(vec![Ok(new)]);
    assert_eq!(state.events.names, ["All", "api", "web"]);
    assert_eq!(state.errors.names, ["All"], "an unread log offers no name");
    state.poll(&prw, 4.0, true);
    state.poll(&prw, 4.1, true);
    assert_eq!(state.events.names, ["All", "api", "docs", "web"]);
    state.pick(&prw, LogName::Errors);
    state.poll(&prw, 4.2, true);
    assert_eq!(state.errors.names, ["All", "loop", "reviews", "updates"]);
}

#[test]
fn an_empty_follow_or_older_answer_keeps_the_version() {
    let (mut state, prw, _) = followed(vec![
        Ok(lines(vec![], 820)),
        Ok(LogsAnswer {
            older: false,
            ..lines(vec![], 0)
        }),
        Ok(LogsAnswer {
            reset: true,
            total: Some(0),
            ..lines(vec![], 0)
        }),
    ]);
    let before = state.events.version();
    state.poll(&prw, 4.0, true);
    state.poll(&prw, 4.1, true);
    assert_eq!(state.events.version(), before);
    assert_eq!(state.events.names, ["All", "api", "web"]);

    state.older(&prw);
    state.poll(&prw, 4.2, true);
    assert!(!state.events.older);
    assert_eq!(state.events.version(), before);

    state.poll(&prw, 4.2 + LOGS_EVERY, true);
    state.poll(&prw, 4.3 + LOGS_EVERY, true);
    assert!(state.events.version() > before);
    assert_eq!(state.events.lines, []);
    assert_eq!(state.events.names, ["All"]);
}

#[test]
fn a_line_says_its_time_its_age_and_what_else() {
    fix_clock();
    let now = clock::now();
    let line = event(1, "2026-11-23T14:41:00Z", "acme/api", "merged");
    assert_eq!(
        line.when(now, ["acme/api"]),
        "14:41 \u{b7} 5 min ago \u{b7} acme/api"
    );
    assert_eq!(
        line.when(now, ["", "acme/api", ""]),
        "14:41 \u{b7} 5 min ago \u{b7} acme/api",
        "an empty part is left out"
    );
    assert_eq!(line.when(now, []), "14:41 \u{b7} 5 min ago");
    let unread = event(2, "last Tuesday", "acme/api", "merged");
    assert_eq!(
        unread.when(now, ["acme/api"]),
        "last Tuesday \u{b7} acme/api",
        "a time that does not read gives the log's own words"
    );
}

#[test]
fn the_same_words_pasted_over_the_filter_leave_the_list_where_it_is() {
    let (prw, _) = Watching::new();
    let mut harness = logs_window("logs-same-words.json", prw);
    harness.state_mut().state.logs.filter.words = "e".into();
    harness.state_mut().state.logs.scroll.to = Some(60.0);
    harness.run_steps(3);
    let before = harness.state().state.logs.scroll;
    assert!(before.is_down(), "scrolled down: {before:?}");
    harness.get_by_role(Role::TextInput).focus();
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    harness.get_by_role(Role::TextInput).type_text("e");
    harness.run_steps(6);
    let logs = &harness.state().state.logs;
    assert_eq!(logs.filter.words, "e");
    assert!(
        logs.scroll.is_down(),
        "the same words are no change: {:?}",
        logs.scroll
    );
}

#[test]
fn a_log_row_shows_its_lines_on_hover_only_when_cut() {
    let row = |full| prw_window::logrow::LogRow {
        icon: prw_ui::icons::Icon::Check,
        tone: prw_ui::theme::Tone::Muted,
        what: std::borrow::Cow::Borrowed("api #212 merged"),
        when: "14:02 · 3 min ago".into(),
        full,
        link: false,
        leaves: false,
    };
    assert_eq!(row("").cut_words(), None, "no time, no hint");
    assert_eq!(
        row("api #212 merged").cut_words(),
        None,
        "the row's own words are not said again"
    );
    assert_eq!(
        row("api #212 merged by the merge pass").cut_words(),
        Some("api #212 merged by the merge pass"),
        "a shortened row shows its full words alone"
    );
}

#[test]
fn events_rows_paint_distinct_icons_and_tones_for_new_push_and_check() {
    fn collect_meshes(
        shape: &eframe::egui::Shape,
        area: eframe::egui::Rect,
        out: &mut Vec<(eframe::egui::TextureId, eframe::egui::Color32, f32)>,
    ) {
        match shape {
            eframe::egui::Shape::Mesh(mesh) => {
                let bounds = mesh.calc_bounds();
                if area.contains(bounds.center()) && bounds.height() <= 20.0 {
                    if let Some(v) = mesh.vertices.first() {
                        out.push((mesh.texture_id, v.color, bounds.top()));
                    }
                }
            }
            eframe::egui::Shape::Rect(rect)
                if rect.fill_texture_id() != eframe::egui::TextureId::default()
                    && area.contains(rect.rect.center())
                    && rect.rect.height() <= 20.0 =>
            {
                out.push((rect.fill_texture_id(), rect.fill, rect.rect.top()));
            }
            eframe::egui::Shape::Vec(items) => {
                for item in items {
                    collect_meshes(item, area, out);
                }
            }
            _ => {}
        }
    }
    let (prw, _) = Watching::new();
    let answer = LogsAnswer {
        name: "events".into(),
        file: "events.log".into(),
        end: 100,
        lines: vec![
            LogLine {
                n: 1,
                at: "2026-11-23T14:41:00Z".into(),
                repo: Some("web".into()),
                number: Some(prw_types::PrNumber::new(10)),
                kind: "new".into(),
                text: "new PR by Lena Kim".into(),
                ..LogLine::default()
            },
            LogLine {
                n: 2,
                at: "2026-11-23T14:42:00Z".into(),
                repo: Some("web".into()),
                number: Some(prw_types::PrNumber::new(11)),
                kind: "push".into(),
                text: "pushed abc1234".into(),
                ..LogLine::default()
            },
            LogLine {
                n: 3,
                at: "2026-11-23T14:43:00Z".into(),
                kind: "check".into(),
                text: "check done: 2 repos".into(),
                ..LogLine::default()
            },
        ],
        ..LogsAnswer::default()
    };
    let mut harness = logs_window(
        "logs-event-looks.json",
        prw.log_answers(LogName::Events, vec![Ok(answer)]),
    );
    let t = prw_ui::theme::tokens(&harness.ctx);
    let pane = harness.state().pane_rect(Pane::Logs).unwrap();
    let mut meshes = Vec::new();
    for row_label in [
        "web #10: new PR by Lena Kim",
        "web #11: pushed abc1234",
        "check done: 2 repos",
    ] {
        let row_rect = harness.get_by_label(row_label).rect();
        let icon_area = eframe::egui::Rect::from_min_max(
            row_rect.left_top(),
            eframe::egui::pos2(row_rect.left() + 40.0, row_rect.bottom()),
        );
        let mut row_meshes = Vec::new();
        for clipped in &harness.output().shapes {
            collect_meshes(&clipped.shape, icon_area, &mut row_meshes);
        }
        assert!(
            pane.contains(row_rect.center()) && !row_meshes.is_empty(),
            "missing icon mesh for {row_label}"
        );
        meshes.push(row_meshes[0]);
    }
    assert_eq!(meshes[0].1, t.blue, "new PR uses blue tone");
    assert_eq!(meshes[1].1, t.blue, "push uses blue tone");
    assert_eq!(meshes[2].1, t.muted, "check done uses muted tone");
    assert_ne!(
        meshes[0].0, meshes[1].0,
        "new PR and push have different icons"
    );
    assert_ne!(
        meshes[1].0, meshes[2].0,
        "push and check have different icons"
    );
    assert_ne!(
        meshes[0].0, meshes[2].0,
        "new PR and check have different icons"
    );
    let _ = &mut harness;
}

#[test]
fn external_url_rows_mark_arrow_on_painted_text_keeping_plain_label() {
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
    let harness = logs_window("logs-external-arrow.json", prw);
    harness.get_by_label("web #81: new PR by Lena Kim");
    assert!(
        harness
            .query_by_label("web #81: new PR by Lena Kim\u{a0}\u{2197}")
            .is_none(),
        "accessible label must stay plain without arrow"
    );
    let mut painted = Vec::new();
    for clipped in &harness.output().shapes {
        collect_text(&clipped.shape, &mut painted);
    }
    assert!(
        painted
            .iter()
            .any(|t| t == "web #81: new PR by Lena Kim\u{a0}\u{2197}"),
        "URL row must paint external arrow, got {painted:?}"
    );
    assert!(
        !painted
            .iter()
            .any(|t| t == "check done: 2 repos, 15 open, 1 new\u{a0}\u{2197}"),
        "non-URL row must not paint arrow"
    );
}

#[test]
fn logs_draws_fewer_lines_than_it_holds() {
    Screen::named("Logs").draws_fewer_rows_than_it_holds();
}

#[test]
fn a_rows_details_stand_on_the_ground_of_code_in_every_theme() {
    for scheme in prw_ui::themes::Scheme::ALL {
        let mut harness = prw_ui::kit_harness::builder(scheme.palette, crate::common::setup)
            .with_size(eframe::egui::vec2(400.0, 100.0))
            .build_ui(|ui| prw_window::logrow::detail_box(ui, "HTTP 401"));
        harness.run_steps(2);
        let words = harness.get_by_label("HTTP 401").rect();
        let holds = harness.output().shapes.iter().any(|clipped| {
            matches!(&clipped.shape, eframe::egui::Shape::Rect(ground)
                if ground.rect.contains_rect(words) && ground.fill == scheme.palette.code_bg)
        });
        assert!(holds, "{}: the box shows on the page", scheme.name);
    }
}

#[test]
fn an_error_of_no_weight_has_the_quiet_tone_it_has_in_errors() {
    let (prw, _) = Watching::new();
    let mut harness = logs_window("logs-info-tone.json", prw);
    harness.state_mut().state.logs.picked = LogName::Errors;
    harness.run_steps(6);
    let row = harness.get_by_label("The update check was late").rect();
    let quiet = prw_ui::theme::tokens(&harness.ctx).muted;
    let quiet_icon = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, eframe::egui::Shape::Rect(icon)
            if icon.brush.is_some() && row.contains_rect(icon.rect) && icon.fill == quiet)
    });
    assert!(quiet_icon, "Info is quiet, as in the Errors pane");
}
