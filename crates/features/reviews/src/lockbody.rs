use prw_pr::lockline::Heading;
use prw_settings::refs::Kind;
use prw_types::clock;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt::Write as _;

use crate::lock::STEPS;
use crate::lockqa::{Plan, Source};

const COLOURS: [(&str, &str); 6] = [
    ("done", "#2da44e"),
    ("now", "#0969da"),
    ("waits", "#bf8700"),
    ("stopped", "#cf222e"),
    ("next", "#8c959f"),
    ("skipped", "#8c959f"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopCause {
    UsageLimit,
    TimeLimitRetry,
    TimeLimitFinal,
    NoAnswer,
    AppError,
    NewCommits,
    Interrupted,
    StopPressed,
    PrOver,
    Unknown,
}

impl StopCause {
    #[cfg(test)]
    pub const ALL: [Self; 10] = [
        Self::UsageLimit,
        Self::TimeLimitRetry,
        Self::TimeLimitFinal,
        Self::NoAnswer,
        Self::AppError,
        Self::NewCommits,
        Self::Interrupted,
        Self::StopPressed,
        Self::PrOver,
        Self::Unknown,
    ];

    pub fn words(self, goes_on: Option<i64>) -> String {
        match self {
            Self::UsageLimit => match goes_on {
                Some(reset) => format!(
                    "AI usage limit. It goes on after {}.",
                    LockBody::utc_time(reset)
                ),
                None => "AI usage limit. It goes on after the reset.".into(),
            },
            Self::TimeLimitRetry => {
                "The session stopped answering. It tries once more by itself.".into()
            }
            Self::TimeLimitFinal => {
                "The review hit its time limit twice. A new push starts another review.".into()
            }
            Self::NoAnswer => {
                "The session stopped answering. A new push starts another review.".into()
            }
            Self::AppError => {
                "An error in PR Watch stopped this pass. A new push starts another review.".into()
            }
            Self::NewCommits => "New commits arrived. The next review covers them.".into(),
            Self::Interrupted => {
                "PR Watch quit mid-review. A new push starts another review.".into()
            }
            Self::StopPressed => {
                "The reviewer stopped this pass. A new push starts another review.".into()
            }
            Self::PrOver => "The PR was merged or closed during the review.".into(),
            Self::Unknown => "The review stopped early. A new push starts another review.".into(),
        }
    }

    pub fn retries(self) -> bool {
        match self {
            Self::StopPressed
            | Self::UsageLimit
            | Self::NewCommits
            | Self::TimeLimitRetry
            | Self::PrOver => false,
            Self::TimeLimitFinal
            | Self::NoAnswer
            | Self::AppError
            | Self::Interrupted
            | Self::Unknown => true,
        }
    }

    pub fn waits_for_a_push(self) -> bool {
        match self {
            Self::UsageLimit | Self::NewCommits | Self::PrOver => false,
            Self::TimeLimitRetry
            | Self::TimeLimitFinal
            | Self::NoAnswer
            | Self::AppError
            | Self::Interrupted
            | Self::StopPressed
            | Self::Unknown => true,
        }
    }

    pub fn short(self, step: Option<&str>) -> String {
        let in_step = |base: &str| match step {
            Some(step) => format!("{base} in {step}"),
            None => base.to_string(),
        };
        match self {
            Self::TimeLimitFinal | Self::TimeLimitRetry => in_step("the time limit ran out"),
            Self::NoAnswer => in_step("the session stopped answering"),
            Self::AppError => in_step("an error in PR Watch"),
            Self::Interrupted => match step {
                Some(step) => format!("PR Watch quit in {step}"),
                None => "PR Watch quit mid-review".to_string(),
            },
            Self::Unknown => match step {
                Some(step) => format!("its session closed in {step}"),
                None => "its session closed before the Verdict step".to_string(),
            },
            Self::StopPressed => "stopped by you".to_string(),
            Self::PrOver => "its PR was merged or closed".to_string(),
            Self::UsageLimit => "AI usage limit".to_string(),
            Self::NewCommits => "new commits arrived".to_string(),
        }
    }
}
const BAR: &str = "\\rule{72px}{6px}";

const HOW: [&str; 6] = [
    "holds the merge while the review runs.",
    "reads the story and its criteria, and writes the questions this change must answer.",
    "reads every changed file at the PR head and adds the questions the change raises.",
    "answers each question from the code, searches the rest, and tries to disprove each problem before saying it.",
    "posts one comment per problem, on its line, with a fix.",
    "gives its verdict, says what it did not check, and takes the lock off.",
];
const TICKET: usize = 2;
const READS: &str = "Reads decision records, contracts and library code the change touches, and sibling services for house style.";
const NO_REPOS: &str = "No reference repos set; reads sibling services for house style.";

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
            Heading::running(),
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
            let _ = write!(
                line,
                "  \n⏳ **Waiting for:** {}",
                Plan::plain(self.waiting)
            );
        }
        line
    }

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

pub struct Ended<'a> {
    pub head: &'a str,
    pub comments: Option<usize>,
    pub skipped: &'a [(usize, String)],
    pub at: i64,
    pub goes_on: Option<i64>,
    pub no_approval: Option<&'a str>,
}

pub struct LockBody;

impl LockBody {
    pub(crate) fn ours(body: &str) -> bool {
        prw_pr::lockline::of(body).is_some()
    }

    pub fn utc_time(secs: i64) -> String {
        Self::zoned(secs, clock::local_offset(secs))
    }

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

    pub fn running(pass: &Running, plan: &Plan, repos: &[Source], now: i64) -> String {
        let body = Self::parts(&pass.headline(), &pass.running_states(), plan, true, repos);
        format!("{body}\n\nUpdated {}.", Self::utc_time(now))
    }

    pub fn finished(ended: &Ended, plan: &Plan, repos: &[Source]) -> String {
        let mut words = vec![Heading::finished(&ended.head[..ended.head.len().min(7)])];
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

    pub fn stopped(
        step: usize,
        cause: StopCause,
        ended: &Ended,
        plan: &Plan,
        repos: &[Source],
    ) -> String {
        let mut words = vec![Heading::stopped(step)];
        if !ended.head.is_empty() {
            words.push(ended.head[..ended.head.len().min(7)].to_string());
        }
        words.push(format!("stopped {}", Self::utc_time(ended.at)));
        let line = format!("{}  \n{}", words.join(" · "), cause.words(ended.goes_on));
        let states = Self::ended_states(ended, |number| match number.cmp(&step) {
            Ordering::Less => "done",
            Ordering::Equal => "stopped",
            Ordering::Greater => "next",
        });
        Self::parts(&line, &states, plan, false, repos)
    }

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
            Kind::Confluence => {
                let version = match &repo.date {
                    Some(date) if !date.is_empty() => {
                        format!("page version {} of {date}", repo.sha)
                    }
                    _ => format!("page version {}", repo.sha),
                };
                (
                    "",
                    match &repo.web {
                        Some(web) if !repo.sha.is_empty() => format!("[{version}]({web})"),
                        _ => version,
                    },
                )
            }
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
        let (read, reference): (Vec<&Source>, Vec<&Source>) =
            repos.iter().partition(|repo| repo.used);
        let listed = |heading: &str, group: Vec<&Source>| -> Vec<String> {
            let mut out = vec![format!("   {heading}")];
            out.extend(
                group
                    .iter()
                    .map(|repo| format!("   - {}", Self::source_words(repo))),
            );
            out
        };
        if reference.is_empty() {
            lines.push(format!("   {NO_REPOS}"));
        } else {
            lines.extend(listed("Reference repos, at their latest main:", reference));
        }
        if !read.is_empty() {
            lines.extend(listed(
                "Repos this review read, at the commit it read:",
                read,
            ));
        }
        lines
    }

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
