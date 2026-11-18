//! The body of a pass's lock. While the pass runs: one line of words, the stepper of the six steps, the fold of the
//! questions it checks and the open list of the steps (`running`). Once it ended: the same, with the open fold of
//! what it checked (`finished`). Its times say UTC first, the time every reader of the PR shares, then the maintainer's own zone. The
//! actions stay on the card.
use prw_core::clock;
use prw_settings::refs::Kind;

use crate::lock::STEPS;
use crate::lockqa::{Plan, Source};

const COLOURS: [(&str, &str); 5] = [
    ("done", "#2da44e"),
    ("now", "#0969da"),
    ("waits", "#bf8700"),
    ("next", "#8c959f"),
    ("skipped", "#8c959f"),
];
/// As wide as "Comments", the longest name: every gap is equal.
const BAR: &str = "\\rule{72px}{6px}";

/// What each step does, by step.
const HOW: [&str; 6] = [
    "holds the merge while the review runs.",
    "reads the story and its criteria, and writes the questions this change must answer.",
    "reads every changed file at the PR head and adds the questions the change raises.",
    "answers each question from the code, searches the rest, and tries to disprove each problem before saying it.",
    "posts one comment per problem, on its line, with a fix.",
    "gives its verdict, says what it did not check, and takes the lock off.",
];
/// The step (from 1) whose two lines name what it reads.
const TICKET: usize = 2;
const READS: &str = "Reads decision records, contracts and library code the change touches, and sibling services for house style.";
const NO_REPOS: &str = "No reference repos set; reads sibling services for house style.";

/// Where a running pass is: its step, the words about it, what it waits for, the steps it skips with why in a few words,
/// and the minutes since it began.
pub struct Running<'a> {
    pub step: usize,
    pub detail: &'a str,
    pub waiting: &'a str,
    pub skips: &'a [(usize, String)],
    pub minutes: i64,
}

impl Running<'_> {
    fn headline(&self) -> String {
        let mut words = vec![
            "**Reviewing**".to_string(),
            format!("step {} of {}", self.step, STEPS.len()),
        ];
        if !self.detail.is_empty() {
            words.push(Plan::plain(self.detail));
        }
        words.push(if self.minutes >= 1 {
            format!("{} min", self.minutes)
        } else {
            "under 1 min".into()
        });
        let mut skips = self.skips.to_vec();
        skips.sort();
        words.extend(
            skips.iter().map(|(step, short)| {
                format!("{} skipped ({})", STEPS[step - 1], Plan::plain(short))
            }),
        );
        let mut line = words.join(" · ");
        if !self.waiting.is_empty() {
            line.push_str(&format!(
                "  \n⏳ **Waiting for:** {}",
                Plan::plain(self.waiting)
            ));
        }
        line
    }

    /// The six steps of a running pass: skipped with why, done, the one it is at (now or waits) and the next ones.
    fn running_states(&self) -> Vec<(&'static str, Option<&str>)> {
        let now = if self.waiting.is_empty() {
            "now"
        } else {
            "waits"
        };
        (1..=STEPS.len())
            .map(|number| {
                let why = self
                    .skips
                    .iter()
                    .find(|(one, _)| *one == number)
                    .map(|(_, why)| why.as_str());
                if why.is_some() {
                    ("skipped", why)
                } else if number == self.step {
                    (now, None)
                } else if number < self.step {
                    ("done", None)
                } else {
                    ("next", None)
                }
            })
            .collect()
    }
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
    /// Why this pass ends with no approval, when its level refuses one ("Comments only: no approval").
    pub no_approval: Option<&'a str>,
}

/// The body of a pass's lock.
pub struct LockBody;

impl LockBody {
    /// "08:57 UTC (11:57 GMT+3)": UTC, the time every reader of the PR shares (the dashboard reads the "Updated HH:MM UTC"
    /// part back), then the same moment on this Mac's clock. UTC alone when the Mac runs on UTC.
    pub fn utc_time(secs: i64) -> String {
        Self::zoned(secs, clock::local_offset(secs))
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

    /// The lock while the pass runs: the line, the stepper, the fold of the questions so far, the list of the steps, and
    /// when it was updated.
    pub fn running(pass: &Running, plan: &Plan, repos: &[Source], now: i64) -> String {
        let body = Self::parts(&pass.headline(), &pass.running_states(), plan, true, repos);
        format!("{body}\n\nUpdated {}.", Self::utc_time(now))
    }

    /// The finished lock: "**Reviewed** 4600d2e · 1 comment · 1 step skipped · finished 09:06 UTC (12:06 GMT+3)" ("nothing
    /// to fix" with no comment; "Comments only: no approval" and its like come after the skipped part), the stepper, the open fold of what the pass checked (none without a question, a search or a limit), then the list,
    /// closed when there is a checked fold.
    pub fn finished(ended: &Ended, plan: &Plan, repos: &[Source]) -> String {
        let mut words = vec![if ended.head.is_empty() {
            "**Reviewed**".to_string()
        } else {
            format!("**Reviewed** {}", &ended.head[..ended.head.len().min(7)])
        }];
        match ended.comments {
            Some(0) => words.push("nothing to fix".into()),
            Some(count) => words.push(Self::plural(count, "comment")),
            None => {}
        }
        if !ended.skipped.is_empty() {
            words.push(format!(
                "{} skipped",
                Self::plural(ended.skipped.len(), "step")
            ));
        }
        words.extend(ended.no_approval.map(String::from));
        words.push(format!("finished {}", Self::utc_time(ended.at)));
        Self::parts(
            &words.join(" · "),
            &Self::ended_states(ended, |_| "done"),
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
        words.push(format!("stopped {}", Self::utc_time(ended.at)));
        if let Some(reset) = ended.goes_on {
            words.push(format!("goes on after {}", Self::utc_time(reset)));
        }
        let states =
            Self::ended_states(ended, |number| if number < step { "done" } else { "next" });
        Self::parts(&words.join(" · "), &states, plan, false, repos)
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
        let checked = plan.checked_fold(running);
        let how_open = running || checked.is_empty();
        let mut parts = vec![line.to_string(), Self::stepper(states)];
        if !checked.is_empty() {
            parts.push(checked);
        }
        parts.push(Self::how(states, repos, how_open));
        parts.join("\n\n")
    }

    /// "architecture at [a1b2c3d](link)"; a failed fetch says so, and which commit it reads when it has one. No link
    /// without a GitHub address.
    fn source_words(repo: &Source) -> String {
        let (name, sha) = (Plan::plain(&repo.name), &repo.sha[..repo.sha.len().min(7)]);
        let (join, read) = match repo.kind {
            Kind::Git => (
                "at ",
                match &repo.web {
                    Some(web) if !sha.is_empty() => format!("[{sha}]({web}/commit/{})", repo.sha),
                    _ => sha.to_string(),
                },
            ),
            Kind::Docs => ("", format!("{} {sha}", Kind::Docs.word())),
        };
        match &repo.error {
            Some(error) if sha.is_empty() => format!("{name} not fetched ({})", Plan::plain(error)),
            Some(error) => format!("{name} not fetched ({}), reads {read}", Plan::plain(error)),
            None if sha.is_empty() => format!("{name} not fetched"),
            None => format!("{name} {join}{read}"),
        }
    }

    fn ticket_lines(repos: &[Source]) -> Vec<String> {
        let mut lines = vec![format!("   {READS}")];
        if repos.is_empty() {
            lines.push(format!("   {NO_REPOS}"));
        } else {
            lines.push("   Reference repos, at their latest main:".into());
            lines.extend(
                repos
                    .iter()
                    .map(|repo| format!("   - {}", Self::source_words(repo))),
            );
        }
        lines
    }

    /// The fold of the six steps as a numbered list, open when `open`. `states[i]` is step i+1's (state, why): done, now, waits, next or
    /// skipped. Plain Markdown, no math: GitHub's math refuses some macros.
    pub(crate) fn how(states: &[(&str, Option<&str>)], repos: &[Source], open: bool) -> String {
        let mut lines = Vec::new();
        for (at, (state, why)) in states.iter().enumerate() {
            let (number, name) = (at + 1, STEPS[at]);
            lines.push(match (*state, why) {
                ("skipped", Some(why)) => {
                    format!("{number}. **{name}** · skipped ({}).", Plan::plain(why))
                }
                ("skipped", None) => format!("{number}. **{name}** · skipped."),
                _ => format!("{number}. **{name}** · {}", HOW[at]),
            });
            if number == TICKET && ["done", "now", "waits"].contains(state) {
                lines.extend(Self::ticket_lines(repos));
            }
        }
        let tag = if open { "<details open>" } else { "<details>" };
        format!(
            "{tag}<summary><b>How this review works</b></summary>\n\n{}\n\n</details>",
            lines.join("\n")
        )
    }
}

#[cfg(test)]
#[path = "tests/lockbody.rs"]
mod tests;
