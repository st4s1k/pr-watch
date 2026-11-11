//! The body of a pass's lock. While the pass runs: one line of words, the stepper of the six steps, the fold of the
//! questions it checks and the open list of the steps (`running`). Once it ended: the same, with the open fold of
//! what it checked (`finished`). Its times say UTC first, the time every reader of the PR shares, then the maintainer's own zone. The
//! actions stay on the card.
use prw_core::clock;

use crate::lock::STEPS;
use crate::lockqa::{self, Plan, Source};
use crate::lockrows::how;

const COLOURS: [(&str, &str); 5] = [
    ("done", "#2da44e"),
    ("now", "#0969da"),
    ("waits", "#bf8700"),
    ("next", "#8c959f"),
    ("skipped", "#8c959f"),
];
/// As wide as "Comments", the longest name: every gap is equal.
const BAR: &str = "\\rule{72px}{6px}";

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

/// The math line of the six steps (`states[i]` is step i+1's state and why), one bar per step and its name under it, both
/// in the state's colour. GitHub strips inline SVG and data: images but draws math, and \color works in it.
fn stepper(states: &[(&str, Option<&str>)]) -> String {
    let colour = |state: &str| {
        COLOURS
            .iter()
            .find(|(name, _)| *name == state)
            .map_or("", |(_, hex)| hex)
    };
    let line = |show: &dyn Fn(&str) -> String| {
        states
            .iter()
            .zip(STEPS)
            .map(|((state, _), name)| format!("\\color{{{}}}{{{}}}", colour(state), show(name)))
            .collect::<Vec<_>>()
            .join(" & ")
    };
    format!(
        "$`\\begin{{array}}{{{}}}{} \\cr {}\\end{{array}}`$",
        "l".repeat(states.len()),
        line(&|_| BAR.to_string()),
        line(&|name| format!("\\textsf{{{name}}}"))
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

fn headline(pass: &Running) -> String {
    let mut words = vec![
        "**Reviewing**".to_string(),
        format!("step {} of {}", pass.step, STEPS.len()),
    ];
    if !pass.detail.is_empty() {
        words.push(lockqa::plain(pass.detail));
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
        line.push_str(&format!(
            "  \n⏳ **Waiting for:** {}",
            lockqa::plain(pass.waiting)
        ));
    }
    line
}

/// The six steps of a running pass: skipped with why, done, the one it is at (now or waits) and the next ones.
fn running_states<'a>(pass: &'a Running) -> Vec<(&'static str, Option<&'a str>)> {
    let now = if pass.waiting.is_empty() {
        "now"
    } else {
        "waits"
    };
    (1..=STEPS.len())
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
        .collect()
}

/// The lock while the pass runs: the line, the stepper, the fold of the questions so far, the list of the steps, and
/// when it was updated.
pub fn running(pass: &Running, plan: &Plan, repos: &[Source], now: i64) -> String {
    let body = parts(&headline(pass), &running_states(pass), plan, true, repos);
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
/// to fix" with no comment), the stepper, the open fold of what the pass checked (none without a question, a search or a limit), then the list,
/// closed when there is a checked fold.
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
    parts(
        &words.join(" · "),
        &ended_states(ended, |_| "done"),
        plan,
        false,
        repos,
    )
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
    parts(&words.join(" · "), &states, plan, false, repos)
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

/// The line, the stepper, the fold of what the pass checked (none without a question, a search or a limit; closed while
/// `running`, open after), then the list of the six steps: open while `running` or with nothing checked.
fn parts(
    line: &str,
    states: &[(&str, Option<&str>)],
    plan: &Plan,
    running: bool,
    repos: &[Source],
) -> String {
    let checked = lockqa::checked_fold(plan, running);
    let how_open = running || checked.is_empty();
    let mut parts = vec![line.to_string(), stepper(states)];
    if !checked.is_empty() {
        parts.push(checked);
    }
    parts.push(how(states, repos, how_open));
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use prw_settings::refs::Kind;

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
        assert!(body.contains("**Ticket** · skipped (no ticket)."), "{body}");
        assert!(body.contains("**Lock** · holds"), "{body}");
        assert!(body.contains("**Code** · reads"), "{body}");
        assert_eq!(
            body.matches("skipped").count(),
            1,
            "only the session's own skip:\n{body}"
        );
    }

    #[test]
    fn the_progress_line_shows_a_detail_and_a_wait_as_plain_text() {
        let pass = Running {
            step: 3,
            detail: "reading @Transactional on List<Order>",
            waiting: "the $build of List<Order>",
            skips: &[],
            minutes: 2,
        };
        let body = running(&pass, &Plan::default(), &[], MOMENT);
        assert!(
            body.contains("reading @\u{2060}Transactional on List&lt;Order&gt;"),
            "{body}"
        );
        assert!(
            body.contains("**Waiting for:** the &#36;build of List&lt;Order&gt;"),
            "{body}"
        );
        assert!(!body.contains("List<Order>"), "{body}");
    }

    const CHECKED_OPEN: &str = "<details open><summary><b>What the review checked";
    const CHECKED_SHUT: &str = "<details><summary><b>What the review is checking";
    const HOW_OPEN: &str = "<details open><summary><b>How this review works";
    const HOW_SHUT: &str = "<details><summary><b>How this review works";

    fn limited() -> Plan {
        Plan {
            limits: vec!["The `test` check was still running.".into()],
            ..Plan::default()
        }
    }

    fn ended_at<'a>(skipped: &'a [(usize, String)]) -> Ended<'a> {
        Ended {
            head: "206fde1000",
            comments: Some(0),
            skipped,
            at: MOMENT,
            goes_on: None,
        }
    }

    #[test]
    fn a_running_lock_opens_how_this_review_works_and_keeps_what_it_checks_closed() {
        let pass = Running {
            step: 3,
            detail: "reading",
            waiting: "",
            skips: &[],
            minutes: 2,
        };
        let body = running(&pass, &limited(), &[], MOMENT);
        assert!(body.contains(CHECKED_SHUT), "{body}");
        assert!(body.contains(HOW_OPEN), "{body}");
    }

    #[test]
    fn a_finished_lock_with_a_checked_list_opens_it_and_closes_how_this_review_works() {
        let body = finished(&ended_at(&[]), &limited(), &[]);
        assert!(body.contains(CHECKED_OPEN), "{body}");
        assert!(body.contains(HOW_SHUT), "{body}");
        let body = stopped(3, &ended_at(&[]), &limited(), &[]);
        assert!(body.contains(CHECKED_OPEN), "{body}");
        assert!(body.contains(HOW_SHUT), "{body}");
    }

    #[test]
    fn a_finished_lock_with_nothing_checked_has_no_fold_and_leaves_how_this_review_works_open() {
        let body = finished(&ended_at(&[]), &Plan::default(), &[]);
        assert!(!body.contains("What the review"), "{body}");
        assert!(body.contains(HOW_OPEN), "{body}");
    }

    /// GitHub's math filter, as copied in jose-villegas/autana scripts/gates/check-math.mjs (dev/topics/phantom-macro.md,
    /// 2026-11-09).
    const REFUSED: [&str; 15] = [
        "phantom",
        "hphantom",
        "vphantom",
        "operatorname",
        "colorbox",
        "fcolorbox",
        "definecolor",
        "DeclareMathOperator",
        "DeclarePairedDelimiters",
        "newtagform",
        "renewtagform",
        "Newextarrow",
        "mathchoice",
        "unicode",
        "mmlToken",
    ];

    #[test]
    fn no_lock_body_holds_a_macro_github_refuses() {
        let repos = [Source {
            name: "architecture".into(),
            kind: Kind::Git,
            sha: "a1b2c3d4e5f6".into(),
            error: None,
            web: None,
        }];
        let skips = [(2, "no ticket".to_string())];
        let pass = |step, waiting, skips| Running {
            step,
            detail: "reading",
            waiting,
            skips,
            minutes: 2,
        };
        let skipped = [(2, "no ticket".to_string())];
        let ended = Ended {
            head: "206fde1000",
            comments: Some(1),
            skipped: &skips,
            at: MOMENT,
            goes_on: None,
        };
        let plan = Plan::default();
        let bodies = [
            running(&pass(1, "", &[]), &plan, &[], MOMENT),
            running(&pass(3, "", &[]), &plan, &repos, MOMENT),
            running(&pass(2, "the ticket", &[]), &plan, &repos, MOMENT),
            running(&pass(3, "", &skipped), &plan, &repos, MOMENT),
            finished(&ended, &plan, &repos),
            stopped(3, &ended, &plan, &repos),
        ];
        for body in bodies {
            for macro_name in REFUSED {
                assert!(
                    !body.contains(&format!("\\{macro_name}")),
                    "{macro_name}:\n{body}"
                );
            }
        }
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
