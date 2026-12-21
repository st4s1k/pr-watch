use super::*;

#[test]
fn next_step_moves_on_event() {
    assert_eq!(RereadPlan::next_step(false, true, false), NextStep::Move);
}

#[test]
fn next_step_watches_only_when_idle_and_not_waiting() {
    assert_eq!(
        RereadPlan::next_step(true, false, false),
        NextStep::KeepOnly
    );
    assert_eq!(
        RereadPlan::next_step(false, false, true),
        NextStep::KeepOnly
    );
    assert_eq!(
        RereadPlan::next_step(false, false, false),
        NextStep::WakeWatch
    );
}

#[test]
fn watch_started_and_failed_keep_looking() {
    assert_eq!(
        RereadPlan::watch_started(),
        WatchResult {
            suffix: ", the watch looks at it".into(),
            looking: true,
        }
    );
    assert_eq!(
        RereadPlan::watch_failed("no cli"),
        WatchResult {
            suffix: ", the watch did not start: no cli".into(),
            looking: true,
        }
    );
}

#[test]
fn watch_parked_stops_looking_and_formats_park_or_err() {
    let why = RereadPlan::watch_park_why("2 times");
    assert_eq!(
        RereadPlan::watch_parked(&why, None),
        WatchResult {
            suffix: ", Your call: the watch looked at it 2 times".into(),
            looking: false,
        }
    );
    assert_eq!(
        RereadPlan::watch_parked(&why, Some("locked")),
        WatchResult {
            suffix: ", not sent to Your call: locked".into(),
            looking: false,
        }
    );
}

#[test]
fn line_and_waiting_words_format_reason() {
    assert_eq!(
        RereadPlan::line("PRJ-1", RereadPlan::waiting_words()),
        "PRJ-1: read again at its limit: Jira reopened it: it waits for Start or its chat"
    );
}

#[test]
fn the_move_why_is_its_line_without_the_ticket_key() {
    let words = "Jira reopened it";
    assert_eq!(
        RereadPlan::line("PRJ-1", words),
        format!("PRJ-1: {}", RereadPlan::move_why(words))
    );
}
