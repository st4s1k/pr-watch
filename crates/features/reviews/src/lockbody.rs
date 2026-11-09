//! The body of a pass's lock. While the pass runs: one line of words, one row per step and the fold of the
//! questions it checks (`running`). Once it ended: one line, the rows and the closed fold of what it checked
//! (`finished`). Its times say UTC first, the time every reader of the PR shares, then the maintainer's own zone. The
//! actions stay on the card.
use prw_core::clock;

use crate::lock::STEPS;
use crate::lockqa::{self, Plan, Source};
use crate::lockrows::rows;

/// "08:57 UTC (11:57 GMT+3)": UTC, the time every reader of the PR shares (the dashboard reads the "Updated HH:MM UTC"
/// part back), then the same moment on this Mac's clock. UTC alone when the Mac runs on UTC.
pub fn utc_time(secs: i64) -> String {
    zoned(secs, clock::local_offset(secs))
}

/// `utc_time` for a zone `offset` seconds ahead of UTC.
fn zoned(secs: i64, offset: i64) -> String {
    let utc = format!("{} UTC", &clock::stamp(secs)[11..16]);
    let minutes = offset / 60;
    if minutes == 0 {
        return utc;
    }
    let local = (secs + minutes * 60).rem_euclid(clock::DAY) / 60;
    let (hours, rest) = (minutes.abs() / 60, minutes.abs() % 60);
    let zone = if rest == 0 {
        format!("{hours}")
    } else {
        format!("{hours}:{rest:02}")
    };
    format!(
        "{utc} ({:02}:{:02} GMT{}{zone})",
        local / 60,
        local % 60,
        if minutes > 0 { '+' } else { '-' }
    )
}

fn plural(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

/// Where a running pass is: its step, the words about it, what it waits for, the steps it skips with why in a few words,
/// and the minutes since it began.
pub struct Running<'a> {
    pub step: usize,
    pub detail: &'a str,
    pub waiting: &'a str,
    pub skips: &'a [(usize, String)],
    pub minutes: i64,
}

fn headline(pass: &Running, repos: &[Source]) -> String {
    let mut words = vec![
        "**Reviewing**".to_string(),
        format!("step {} of {}", pass.step, STEPS.len()),
    ];
    if !pass.detail.is_empty() {
        words.push(pass.detail.to_string());
    }
    words.push(if pass.minutes >= 1 {
        format!("{} min", pass.minutes)
    } else {
        "under 1 min".into()
    });
    let mut skips = pass.skips.to_vec();
    skips.sort();
    words.extend(
        skips
            .iter()
            .map(|(step, short)| format!("{} skipped ({})", STEPS[step - 1], lockqa::plain(short))),
    );
    let mut line = words.join(" · ");
    if !pass.waiting.is_empty() {
        line.push_str(&format!("  \n⏳ **Waiting for:** {}", pass.waiting));
    }
    let now = if pass.waiting.is_empty() {
        "now"
    } else {
        "waits"
    };
    let states: Vec<(&str, Option<&str>)> = (1..=STEPS.len())
        .map(|number| {
            let why = pass
                .skips
                .iter()
                .find(|(one, _)| *one == number)
                .map(|(_, why)| why.as_str());
            if why.is_some() {
                ("skipped", why)
            } else if number == pass.step {
                (now, None)
            } else if number < pass.step {
                ("done", None)
            } else {
                ("next", None)
            }
        })
        .collect();
    format!("{line}\n\n{}", rows(&states, repos))
}

/// The lock while the pass runs: the line and the bar, the fold of the questions so far, and when it was updated.
pub fn running(pass: &Running, plan: &Plan, repos: &[Source], now: i64) -> String {
    let mut body = headline(pass, repos);
    let checking = lockqa::checked_fold(plan, true);
    if !checking.is_empty() {
        body.push_str(&format!("\n\n{checking}"));
    }
    format!("{body}\n\nUpdated {}.", utc_time(now))
}

/// How a pass ended, for the lock's last body: the commit reviewed, the open comments (`None` when not known), the steps
/// it skipped (numbers from 1, each with why) and when it finished.
pub struct Ended<'a> {
    pub head: &'a str,
    pub comments: Option<usize>,
    pub skipped: &'a [(usize, String)],
    pub at: i64,
    /// The plan's limit stopped the pass, and the app starts it again after this reset.
    pub goes_on: Option<i64>,
}

/// The finished lock: "**Reviewed** 4600d2e · 1 comment · 1 step skipped · finished 09:06 UTC (12:06 GMT+3)" ("nothing
/// to fix" with no comment), the rows, then the closed fold of what the pass checked, none without a question, a search or
/// a limit.
pub fn finished(ended: &Ended, plan: &Plan, repos: &[Source]) -> String {
    let mut words = vec![if ended.head.is_empty() {
        "**Reviewed**".to_string()
    } else {
        format!("**Reviewed** {}", &ended.head[..ended.head.len().min(7)])
    }];
    match ended.comments {
        Some(0) => words.push("nothing to fix".into()),
        Some(count) => words.push(plural(count, "comment")),
        None => {}
    }
    if !ended.skipped.is_empty() {
        words.push(format!("{} skipped", plural(ended.skipped.len(), "step")));
    }
    words.push(format!("finished {}", utc_time(ended.at)));
    with_fold(words, &ended_states(ended, |_| "done"), plan, repos)
}

/// The lock of a pass that ended early at `step`: "**Stopped at step 3 · not reviewed** 4600d2e · stopped 09:06 UTC
/// (12:06 GMT+3)", then "goes on after 18:00 UTC (21:00 GMT+3)" when the plan's limit stopped it. The steps before it
/// are done or skipped with their why; it and the ones after it stay grey.
pub fn stopped(step: usize, ended: &Ended, plan: &Plan, repos: &[Source]) -> String {
    let mut words = vec![format!("**Stopped at step {step} · not reviewed**")];
    if !ended.head.is_empty() {
        words.push(ended.head[..ended.head.len().min(7)].to_string());
    }
    words.push(format!("stopped {}", utc_time(ended.at)));
    if let Some(reset) = ended.goes_on {
        words.push(format!("goes on after {}", utc_time(reset)));
    }
    let states = ended_states(ended, |number| if number < step { "done" } else { "next" });
    with_fold(words, &states, plan, repos)
}

/// The six steps of an ended pass: a skipped one with its why, the others as `otherwise` says by step.
fn ended_states<'a>(
    ended: &'a Ended,
    otherwise: impl Fn(usize) -> &'static str,
) -> Vec<(&'static str, Option<&'a str>)> {
    (1..=STEPS.len())
        .map(
            |number| match ended.skipped.iter().find(|(step, _)| *step == number) {
                Some((_, why)) => ("skipped", Some(why.as_str())),
                None => (otherwise(number), None),
            },
        )
        .collect()
}

/// The headline words, the rows, then the closed fold of what the pass checked (none without a question, a search or a
/// limit).
fn with_fold(
    words: Vec<String>,
    states: &[(&str, Option<&str>)],
    plan: &Plan,
    repos: &[Source],
) -> String {
    let top = format!("{}\n\n{}", words.join(" · "), rows(states, repos));
    let checked = lockqa::checked_fold(plan, false);
    if checked.is_empty() {
        top
    } else {
        format!("{top}\n\n{checked}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOMENT: i64 = 1_791_000_000; // 2026-10-03 04:00:00 UTC

    #[test]
    fn a_stopped_lock_shows_the_steps_after_the_stop_as_to_come_and_keeps_its_own_skips() {
        let skipped = [(2, "no ticket".to_string())];
        let ended = Ended {
            head: "206fde1000",
            comments: None,
            skipped: &skipped,
            at: MOMENT,
            goes_on: None,
        };
        let body = stopped(3, &ended, &Plan::default(), &[]);
        assert!(body.contains("Ticket · skipped (no ticket)."), "{body}");
        assert!(body.contains("Lock · holds"), "{body}");
        assert!(body.contains("Code · reads"), "{body}");
        assert_eq!(
            body.matches("skipped").count(),
            1,
            "only the session's own skip:\n{body}"
        );
    }

    #[test]
    fn its_times_say_utc_first_and_the_zone_after() {
        assert_eq!(zoned(MOMENT, 3 * 3600), "04:00 UTC (07:00 GMT+3)");
        assert_eq!(
            zoned(MOMENT, -(5 * 3600 + 1800)),
            "04:00 UTC (22:30 GMT-5:30)",
            "a half hour zone, across midnight"
        );
        assert_eq!(
            zoned(MOMENT, 0),
            "04:00 UTC",
            "UTC alone when the zone is UTC"
        );
    }
}
