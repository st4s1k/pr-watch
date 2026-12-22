use std::time::Instant;

use super::*;
use prw_types::fresh_dir;

fn state(name: &str) -> StateDir {
    let dir = fresh_dir(&format!("prw-spans-{name}"));
    StateDir::new(dir)
}

const TEST_BUDGETS: &[Budget] = &[Budget {
    span: "slow.thing",
    words: "A slow thing",
    limit: "1 ms",
    ms: 1.0,
}];

fn count_hook(state: &StateDir, over: &Over) {
    Logs::new(state).line("hooked", over.words);
}

fn hooked(state: &StateDir) -> usize {
    std::fs::read_to_string(state.log("hooked")).map_or(0, |text| text.lines().count())
}

fn with_hook<T>(state: &StateDir, work: impl FnOnce() -> T) -> T {
    let layer = Spans {
        budgets: TEST_BUDGETS,
        hook: Some(count_hook),
        ..Spans::new(state)
    }
    .layer();
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), work)
}

#[test]
fn a_closed_span_writes_one_line_with_its_name_time_and_result() {
    let state = state("closed");
    let ((), lines) = Spans::caught(&state, || {
        let span = tracing::info_span!(target: "spans", "github.call", what = "api pulls", ok = tracing::field::Empty)
            .entered();
        span.record("ok", true);
    });
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "github.call");
    assert_eq!(lines[0]["what"], "api pulls");
    assert_eq!(lines[0]["ok"], true);
    assert!(lines[0]["ms"].as_f64().is_some());
}

#[test]
fn an_event_with_ms_writes_its_line() {
    let state = state("event");
    let ((), lines) = Spans::caught(&state, || {
        tracing::info!(target: "spans", span = "window.frame", ms = 23.5);
    });
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "window.frame");
    assert_eq!(lines[0]["ms"], 23.5);
}

#[test]
fn another_target_writes_no_span_line() {
    let state = state("other");
    let ((), lines) = Spans::caught(&state, || {
        tracing::info!(target: "prw_review::press", span = "x", ms = 1.0);
        drop(tracing::info_span!("elsewhere").entered());
    });
    assert_eq!(lines.len(), 0);
}

#[test]
fn two_spans_over_budget_in_one_hour_call_the_hook_once() {
    let state = state("over");
    with_hook(&state, || {
        tracing::info!(target: "spans", span = "slow.thing", ms = 5.0);
        tracing::info!(target: "spans", span = "slow.thing", ms = 6.0);
    });
    assert_eq!(hooked(&state), 1);
}

#[test]
fn a_span_under_its_budget_calls_no_hook() {
    let state = state("under");
    with_hook(&state, || {
        tracing::info!(target: "spans", span = "slow.thing", ms = 0.5);
        tracing::info!(target: "spans", span = "no.budget", ms = 900.0);
    });
    assert_eq!(hooked(&state), 0);
}

#[test]
fn a_written_span_costs_under_1_ms() {
    let state = state("cost");
    let cpu_began = prw_types::computer::Computer::thread_cpu();
    let wall_began = Instant::now();
    let ((), lines) = Spans::caught(&state, || {
        for _ in 0..1000 {
            let span = tracing::info_span!(target: "spans", "github.call", what = "api pulls", ok = tracing::field::Empty)
                .entered();
            span.record("ok", true);
        }
    });
    let elapsed = match (cpu_began, prw_types::computer::Computer::thread_cpu()) {
        (Some(start), Some(end)) => end.saturating_sub(start),
        _ => wall_began.elapsed(),
    };
    let each = elapsed.as_secs_f64() * 1000.0 / 1000.0;
    assert_eq!(lines.len(), 1000);
    assert!(each <= 1.0, "a written span cost {each} ms");
}

fn step_hook(state: &StateDir, over: &Over) {
    let step = over.step.as_ref().map(|(name, ms)| format!("{name} {ms}"));
    Logs::new(state).line("hooked", &step.unwrap_or_default());
}

#[test]
fn an_over_budget_span_hands_its_slowest_step_to_the_hook() {
    let state = state("step");
    let layer = Spans {
        budgets: TEST_BUDGETS,
        hook: Some(step_hook),
        ..Spans::new(&state)
    }
    .layer();
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), || {
        tracing::info!(target: "spans", span = "slow.thing", ms = 5.0, step = "bars", step_ms = 4.0);
    });
    let text = std::fs::read_to_string(state.log("hooked")).unwrap();
    assert!(text.trim_end().ends_with("bars 4"), "{text}");
}

fn pane_hook(state: &StateDir, over: &Over) {
    let pane = over.pane.as_ref().map(|(name, ms)| format!("{name} {ms}"));
    Logs::new(state).line("hooked", &pane.unwrap_or_else(|| "none".into()));
}

fn hooked_pane(name: &str, fields: impl FnOnce()) -> String {
    let state = state(name);
    let layer = Spans {
        budgets: TEST_BUDGETS,
        hook: Some(pane_hook),
        ..Spans::new(&state)
    }
    .layer();
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), fields);
    std::fs::read_to_string(state.log("hooked")).unwrap()
}

#[test]
fn an_over_budget_span_hands_its_pane_to_the_hook() {
    let text = hooked_pane("pane", || {
        tracing::info!(target: "spans", span = "slow.thing", ms = 5.0, pane = "Sessions", pane_ms = 4.0);
    });
    assert!(text.trim_end().ends_with("Sessions 4"), "{text}");
}

#[test]
fn an_over_budget_span_without_a_pane_hands_none() {
    let text = hooked_pane("nopane", || {
        tracing::info!(target: "spans", span = "slow.thing", ms = 5.0);
    });
    assert!(text.trim_end().ends_with("none"), "{text}");
}

fn own_hook(state: &StateDir, over: &Over) {
    Logs::new(state).line("hooked", &format!("own {:?}", over.own_ms));
}

#[test]
fn a_span_slowed_by_a_busy_computer_is_written_and_leaves_the_report_of_the_hour_free() {
    let state = state("busy");
    with_hook(&state, || {
        tracing::info!(target: "spans", span = "slow.thing", ms = 5.0, own_ms = 0.5, busy = true);
        assert_eq!(hooked(&state), 0, "the computer was busy, not the span");
        tracing::info!(target: "spans", span = "slow.thing", ms = 5.0, own_ms = 3.0, busy = true);
        assert_eq!(hooked(&state), 1, "the span worked over its budget");
    });
    let lines = Spans::parsed(&std::fs::read_to_string(state.log(SPANS)).unwrap());
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["own_ms"], 0.5);
    assert_eq!(lines[0]["busy"], true);
}

#[test]
fn a_span_that_waits_on_a_calm_computer_hands_its_own_time_to_the_hook() {
    let state = state("calm");
    let layer = Spans {
        budgets: TEST_BUDGETS,
        hook: Some(own_hook),
        ..Spans::new(&state)
    }
    .layer();
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), || {
        tracing::info!(target: "spans", span = "slow.thing", ms = 5.0, own_ms = 0.5, busy = false);
    });
    let text = std::fs::read_to_string(state.log("hooked")).unwrap();
    assert!(text.trim_end().ends_with("own Some(0.5)"), "{text}");
}
