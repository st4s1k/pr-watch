use prw_core::config::Settings;
use prw_core::errorreport::ErrorSeverity;
use prw_core::notifier::Notifier;
use prw_core::started::Started;
use prw_core::{log, process, reach};
use prw_errors::Report;
use prw_pr::check::{Check, Progress, Report as CheckReport};
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;

use crate::events;
use crate::gauge::Gauge;
use crate::loginends::LoginEndsNotice;
use crate::logins::Logins;
use crate::net::Place;
use crate::probes::Probes;
use crate::steps::Steps;
use crate::teller::Teller;

#[derive(Debug, PartialEq, Eq)]
pub struct Checked {
    pub said: String,
    pub ok: bool,
    pub again: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Paused(Place),
    Answers,
    Checked(Checked),
}

impl Outcome {
    pub fn failed(said: String) -> Outcome {
        Outcome::Checked(Checked {
            said,
            ok: false,
            again: false,
        })
    }

    pub fn reported(state_dir: &StateDir, repo: Option<&str>, why: &str) {
        let mut error = Report::new("watcher", "error", why);
        error.repo = repo.map(String::from);
        error.fix_hint = Some("It is tried again at the next check.".into());
        error.send(state_dir);
    }

    fn still_failing(state_dir: &StateDir, repo: &str, line: &str) {
        if !reach::refuses_sign_in(line) {
            return Self::reported(state_dir, Some(repo), line);
        }
        let mut error = Report::new("watcher", ErrorSeverity::Critical.word(), line);
        error.repo = Some(repo.into());
        error.fix_hint = Some("Sign in to GitHub again in Settings › Accounts.".into());
        error.send(state_dir);
    }

    pub fn stuck(state_dir: &StateDir, step: Option<String>, why: &str) {
        let mut error = Report::new("watcher", "error", why);
        error.detail = step;
        error.fix_hint = Some(
            "The next check comes after the restart. In Manual, press Check now again.".into(),
        );
        error.send(state_dir);
    }

    fn keep_errors(state_dir: &StateDir, report: &CheckReport) {
        for (repo, why) in &report.failed {
            Self::reported(state_dir, Some(repo), why);
        }
        for (repo, line) in &report.stuck {
            Self::still_failing(state_dir, repo, line);
        }
        for repo in &report.worked {
            prw_errors::Record::recovered_repo(state_dir, "watcher", repo);
        }
        prw_errors::Record::recovered_unnamed(state_dir, "watcher");
        prw_errors::Record::announce_recovered(state_dir);
    }

    fn told(
        state_dir: &StateDir,
        clock: &dyn Clock,
        notifier: &dyn Notifier,
        steps: &Steps,
        report: &CheckReport,
        logins: &dyn Logins,
    ) -> Self {
        if !process::is_halted() {
            Self::keep_errors(state_dir, report);
        }
        let again = report.again();
        let found = events::of(report);
        let teller = Teller::new(Settings::of(state_dir), clock.now(), notifier);
        teller.events(&found);
        teller.main(&report.main);
        LoginEndsNotice::tell(state_dir, clock.now(), &teller, logins);
        log::action(&steps.finish(report, &found, clock.now()));
        let told = |lines: Vec<&str>| lines.join("; ");
        let (said, ok) = if !report.failed.is_empty() {
            (
                told(report.failed.iter().map(|(_, why)| why.as_str()).collect()),
                false,
            )
        } else if found.is_empty() {
            ("nothing new".to_string(), true)
        } else {
            (
                told(found.iter().map(|event| event.text.as_str()).collect()),
                true,
            )
        };
        Self::Checked(Checked { said, ok, again })
    }

    fn away(state_dir: &StateDir, checker: &dyn Check, probes: &Probes<'_>) -> Option<Place> {
        probes.logins.look_again_at_misses();
        let place = Place::waiting_for(state_dir, probes)?;
        checker.offline();
        Some(place)
    }

    pub fn look(state_dir: &StateDir, checker: &dyn Check, probes: &Probes<'_>) -> Self {
        Self::away(state_dir, checker, probes).map_or(Self::Answers, Self::Paused)
    }

    pub fn run(
        state_dir: &StateDir,
        checker: &dyn Check,
        clock: &dyn Clock,
        notifier: &dyn Notifier,
        probes: &Probes<'_>,
        gauge: &Gauge,
    ) -> Self {
        if let Some(place) = Self::away(state_dir, checker, probes) {
            return Self::Paused(place);
        }
        let span = tracing::info_span!(
            target: "spans",
            "check.round",
            ok = tracing::field::Empty,
            v = Started::version(),
            cpu_ms = tracing::field::Empty,
            child_cpu_ms = tracing::field::Empty,
            rest_ms = tracing::field::Empty,
            rest_cpu_ms = tracing::field::Empty,
            rest_child_cpu_ms = tracing::field::Empty,
            mem_mb = tracing::field::Empty,
        )
        .entered();
        let lap = gauge.lap(&span);
        let steps = Steps::new(state_dir);
        steps.begin(clock.now());
        let mut active_step =
            Some(tracing::info_span!(target: "spans", "check.step", step = "github").entered());
        let report = checker.check(&mut |progress| {
            let next_step = match &progress {
                Progress::JiraStarted => None,
                Progress::Read { .. } => Some("act"),
                Progress::Act { .. } => Some("jira"),
            };
            if let Some(step_name) = next_step {
                active_step.take();
                active_step = Some(
                    tracing::info_span!(target: "spans", "check.step", step = step_name).entered(),
                );
            }
            Steps::new(state_dir).progressed(progress);
        });
        drop(active_step);
        let outcome = match report {
            Err(failure) if process::is_halted() => {
                steps.failed(&failure.line, clock.now());
                Self::failed(failure.line)
            }
            Err(failure) => {
                log::action(&format!("check: failed: {}", failure.line));
                Self::reported(state_dir, None, &failure.line);
                steps.failed(&failure.line, clock.now());
                Self::failed(failure.line)
            }
            Ok(report) if Place::all_servers_gone(state_dir, &report.gone_servers) => {
                steps.paused(&Place::GitHub.text(), clock.now());
                checker.offline();
                Self::Paused(Place::GitHub)
            }
            Ok(report) => Self::told(state_dir, clock, notifier, &steps, &report, probes.logins),
        };
        lap.end();
        span.record(
            "ok",
            matches!(&outcome, Self::Checked(checked) if checked.ok),
        );
        outcome
    }
}

#[cfg(test)]
#[path = "tests/round.rs"]
mod tests;
