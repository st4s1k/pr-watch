use prw_core::cli::providers::Providers;
use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::started::Started;
use prw_core::{log, process};
use prw_errors::Report;
use prw_pr::check::{Check, Progress, Report as Checked};
use prw_types::clocks::Clock;
use prw_types::statedir::StateDir;

use crate::events;
use crate::gauge::Gauge;
use crate::loginends::LoginEndsNotice;
use crate::net::Place;
use crate::steps::Steps;
use crate::teller::Teller;

pub struct Outcome {
    pub said: String,
    pub paused: Option<Place>,
    pub ok: bool,
    pub again: bool,
}

impl Outcome {
    pub fn failed(said: String) -> Outcome {
        Outcome {
            said,
            paused: None,
            ok: false,
            again: false,
        }
    }

    pub fn reported(state_dir: &StateDir, repo: Option<&str>, why: &str) {
        let mut error = Report::new("watcher", "error", why);
        error.repo = repo.map(String::from);
        error.fix_hint = Some("It is tried again at the next check.".into());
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

    fn paused(place: Place) -> Outcome {
        Outcome {
            said: place.text(),
            paused: Some(place),
            ok: false,
            again: false,
        }
    }

    fn told(
        state_dir: &StateDir,
        clock: &dyn Clock,
        notifier: &dyn Notifier,
        steps: &Steps,
        report: &Checked,
    ) -> Self {
        for (repo, why) in &report.failed {
            Self::reported(state_dir, Some(repo), why);
        }
        for (repo, line) in &report.stuck {
            Self::reported(state_dir, Some(repo), line);
        }
        for repo in &report.worked {
            prw_errors::Record::recovered_repo(state_dir, "watcher", repo);
        }
        prw_errors::Record::recovered_unnamed(state_dir, "watcher");
        prw_errors::Record::announce_recovered(state_dir);
        let again = report.again();
        let found = events::of(report);
        let teller = Teller::new(Settings::of(state_dir), clock.now(), notifier);
        teller.events(&found);
        teller.main(&report.main);
        LoginEndsNotice::tell(state_dir, clock.now(), &teller);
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
        Self {
            said,
            paused: None,
            ok,
            again,
        }
    }

    pub fn run(
        state_dir: &StateDir,
        checker: &dyn Check,
        clock: &dyn Clock,
        notifier: &dyn Notifier,
        account: Option<&dyn GitHost>,
        probe_github: bool,
        gauge: &Gauge,
    ) -> Self {
        Providers::look_again_at_misses();
        if let Some(place) = Place::waiting_for(state_dir, account, probe_github) {
            checker.offline();
            return Self::paused(place);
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
                Progress::Read { .. } => Some("cards"),
                Progress::Cards { .. } => Some("act"),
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
            Err(failure) if failure.network && Place::github_gone(state_dir, account) => {
                steps.paused(&Place::GitHub.text(), clock.now());
                checker.offline();
                Self::paused(Place::GitHub)
            }
            Err(failure) => {
                log::action(&format!("check: failed: {}", failure.line));
                Self::reported(state_dir, None, &failure.line);
                steps.failed(&failure.line, clock.now());
                Self::failed(failure.line)
            }
            Ok(report)
                if report.read.iter().any(|one| one.network)
                    && Place::github_gone(state_dir, account) =>
            {
                steps.paused(&Place::GitHub.text(), clock.now());
                checker.offline();
                Self::paused(Place::GitHub)
            }
            Ok(report) => Self::told(state_dir, clock, notifier, &steps, &report),
        };
        lap.end();
        span.record("ok", outcome.ok);
        outcome
    }
}

#[cfg(test)]
#[path = "tests/round.rs"]
mod tests;
