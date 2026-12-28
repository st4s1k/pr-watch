use chrono::DateTime;
use prw_core::cli::provider::Provider;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::errorreport::{ErrorNote, ErrorReporter, ErrorSeverity};
use prw_core::plan::{self, Plan};
use prw_core::PlanError;
use prw_store::providerrefusal::ProviderRefusal;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::lane::{DirectDb, UsageLane};
use crate::share::{Passes, Span};
use crate::store::Note;
use crate::words::UsageWords;

const LAST: Note = Note {
    kind: "usage-plan",
    key: "last",
};
const FAILED: Note = Note {
    kind: "usage-plan",
    key: "failed",
};
const KEPT: i64 = 300;
pub const ESTIMATED_FOR: i64 = 3600;
const WAITING_FOR: i64 = plan::LONGEST_WAIT;
const MESSAGE: &str = "Can't read your Claude plan's usage";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wait {
    pub until: i64,
    pub asked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub week: f64,
    pub week_reset: i64,
    pub window: Option<f64>,
    pub window_reset: Option<i64>,
    pub kind: Option<String>,
    pub at: i64,
    pub estimated: bool,
    pub waiting: Option<Wait>,
}

fn moment(text: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|at| at.timestamp())
}

impl Reading {
    pub fn on(state_dir: &StateDir) -> bool {
        Settings::of(state_dir).setting("usage")["read"] == json!(true)
            && Providers::new(state_dir).used_clis().contains(&Cli::Claude)
    }

    pub fn used(&self, span: Span) -> Option<f64> {
        match span {
            Span::Week => Some(self.week),
            Span::Window => self.window,
        }
    }

    pub fn reset(&self, span: Span) -> Option<i64> {
        match span {
            Span::Week => Some(self.week_reset),
            Span::Window => self.window_reset,
        }
    }

    fn of_plan(plan: &Plan, at: i64) -> Option<Reading> {
        Some(Reading {
            week: plan.week,
            week_reset: moment(&plan.week_reset)?,
            window: plan.window,
            window_reset: match &plan.window_reset {
                Some(text) => Some(moment(text)?),
                None => None,
            },
            kind: plan.kind.clone(),
            at,
            estimated: false,
            waiting: None,
        })
    }

    fn kept(conn: &Db) -> Result<Option<Reading>, Failure> {
        let found = LAST.get(conn)?;
        Ok((|| {
            Some(Reading {
                week: found["week"].as_f64()?,
                week_reset: found["week_reset"].as_i64()?,
                window: found["window"].as_f64(),
                window_reset: found["window_reset"].as_i64(),
                kind: found["kind"].as_str().map(String::from),
                at: found["at"].as_i64()?,
                estimated: false,
                waiting: None,
            })
        })())
    }

    fn keep(&self, conn: &mut Db) -> Result<(), Failure> {
        LAST.put(
            conn,
            &json!({"week": self.week, "week_reset": self.week_reset, "window": self.window,
                "window_reset": self.window_reset, "kind": self.kind, "at": self.at}),
        )
    }

    pub fn last(conn: &Db, state_dir: &StateDir) -> Result<Option<Reading>, Failure> {
        if Reading::on(state_dir) {
            Reading::kept(conn)
        } else {
            Ok(None)
        }
    }

    #[must_use]
    pub fn estimate(
        &self,
        now: i64,
        per_point: [Option<f64>; 2],
        units_since: impl Fn(i64) -> f64,
    ) -> Reading {
        let mut found = Reading {
            estimated: true,
            ..self.clone()
        };
        for (span, per_point) in Span::ALL.into_iter().zip(per_point) {
            let Some(used) = self.used(span) else {
                continue;
            };
            let reset = self.reset(span);
            let gone = reset.filter(|reset| *reset <= now);
            let (base, since) = gone.map_or((used, self.at), |reset| (0.0, reset));
            if let Some(reset) = gone {
                match span {
                    Span::Week => found.week_reset = reset + span.length(),
                    Span::Window => found.window_reset = None,
                }
            }
            let grown = per_point.map_or(base, |per_point| {
                (base + units_since(since) / per_point).min(100.0)
            });
            match span {
                Span::Week => found.week = grown,
                Span::Window => found.window = Some(grown),
            }
        }
        found
    }
}

#[derive(Debug, PartialEq)]
pub enum Current {
    Off,
    Read(Reading),
    Failed { since: i64, why: String },
}

impl Current {
    pub fn now(
        conn: &mut Db,
        state_dir: &StateDir,
        link: &dyn Provider,
        now: i64,
        passes: &Passes,
        errors: &dyn ErrorReporter,
    ) -> Result<Current, Failure> {
        Self::now_in(&DirectDb::on(conn), state_dir, link, now, passes, errors)
    }

    pub fn now_in(
        lane: &impl UsageLane,
        state_dir: &StateDir,
        link: &dyn Provider,
        now: i64,
        passes: &Passes,
        errors: &dyn ErrorReporter,
    ) -> Result<Current, Failure> {
        if !Reading::on(state_dir) {
            return Ok(Current::Off);
        }
        let (last, failure) =
            lane.read(|conn| Ok::<_, Failure>((Reading::kept(conn)?, FAILED.get(conn)?)))??;
        if let Some(last) = last.as_ref().filter(|last| now - last.at < KEPT) {
            return Ok(Current::Read(last.clone()));
        }
        if Current::holds(&failure, now) {
            return Current::unread_in(lane, now, last, &failure, passes);
        }
        let read = link
            .plan()
            .and_then(|got| Reading::of_plan(&got, now).ok_or(PlanError::AnswerChanged));
        match read {
            Err(why) => {
                let subscription_ended = matches!(&why, PlanError::SubscriptionEnded(_));
                let (until, asked) = match &why {
                    PlanError::Limited { until } => (
                        Some(until.unwrap_or(now + plan::SHORTEST_WAIT)),
                        until.is_some(),
                    ),
                    PlanError::NoNetwork
                    | PlanError::Http(_)
                    | PlanError::AnswerChanged
                    | PlanError::NotLoggedIn
                    | PlanError::SubscriptionEnded(_) => (None, false),
                };
                let why = why.to_string();
                let since = failure["since"].as_i64().unwrap_or(now);
                let failure =
                    json!({"since": since, "at": now, "why": why, "until": until, "asked": asked});
                let failure_w = failure.clone();
                lane.write(move |conn| FAILED.put(conn, &failure_w))??;
                if subscription_ended {
                    Self::record_subscription_ended(lane, state_dir, errors, &why, now)?;
                }
                let found = Current::unread_in(lane, now, last, &failure, passes)?;
                if let Current::Failed { since, .. } = found {
                    Self::report_failed(state_dir, errors, until, &why, since, now);
                }
                Ok(found)
            }
            Ok(reading) => {
                let learned = Span::measure(&reading);
                let reading_w = reading.clone();
                let cleared_refusal = lane.write(move |conn| {
                    reading_w.keep(conn)?;
                    FAILED.del(conn)?;
                    Span::save_learned(conn, &learned)?;
                    ProviderRefusal::clear(conn, Cli::Claude.word())
                })??;
                if cleared_refusal {
                    errors.recovered(
                        state_dir,
                        &Cli::Claude
                            .provider()
                            .info()
                            .log_source("provider-subscription"),
                    );
                }
                errors.recovered(state_dir, "usage");
                Ok(Current::Read(reading))
            }
        }
    }

    fn record_subscription_ended(
        lane: &impl UsageLane,
        state_dir: &StateDir,
        errors: &dyn ErrorReporter,
        why: &str,
        now: i64,
    ) -> Result<(), Failure> {
        let refusal = why.to_string();
        let account = Providers::cached_account(Cli::Claude);
        lane.write(move |conn| {
            ProviderRefusal::record(conn, Cli::Claude.word(), &refusal, account.as_deref(), now)
        })??;
        errors.report(
            state_dir,
            ErrorNote {
                source: Cli::Claude
                    .provider()
                    .info()
                    .log_source("provider-subscription"),
                severity: ErrorSeverity::Error,
                message: format!("{} cannot run: subscription ended", Cli::Claude.name()),
                detail: Some(why.to_string()),
                use_caller: false,
                quiet: false,
                key: None,
                occurrence: None,
            },
        );
        Ok(())
    }

    fn report_failed(
        state_dir: &StateDir,
        errors: &dyn ErrorReporter,
        until: Option<i64>,
        why: &str,
        since: i64,
        now: i64,
    ) {
        if until.is_none() {
            errors.report(
                state_dir,
                ErrorNote {
                    source: "usage".into(),
                    severity: ErrorSeverity::Warning,
                    message: format!("{MESSAGE}: {why}"),
                    detail: None,
                    use_caller: false,
                    quiet: false,
                    key: None,
                    occurrence: None,
                },
            );
        } else if now - since >= WAITING_FOR {
            let told = format!(
                "{MESSAGE}: {why}, waiting since {}",
                UsageWords::at(since, now)
            );
            errors.report(
                state_dir,
                ErrorNote {
                    source: "usage".into(),
                    severity: ErrorSeverity::Warning,
                    message: told,
                    detail: None,
                    use_caller: false,
                    quiet: false,
                    key: None,
                    occurrence: None,
                },
            );
        }
    }

    fn unread_in(
        lane: &impl UsageLane,
        now: i64,
        last: Option<Reading>,
        failure: &Value,
        passes: &Passes,
    ) -> Result<Current, Failure> {
        let until = failure["until"].as_i64();
        let estimated_for = if until.is_some() {
            WAITING_FOR
        } else {
            ESTIMATED_FOR
        };
        if let Some(last) = last.as_ref().filter(|last| now - last.at < estimated_for) {
            let per_point = lane.read(|conn| {
                Ok::<_, Failure>([Span::Week.learned(conn)?, Span::Window.learned(conn)?])
            })??;
            let mut found = last.estimate(now, per_point, |since| passes.total(since));
            found.waiting = until.map(|until| Wait {
                until,
                asked: failure["asked"] == json!(true),
            });
            return Ok(Current::Read(found));
        }
        Ok(Current::Failed {
            since: last
                .map(|last| last.at)
                .or(failure["since"].as_i64())
                .unwrap_or(now),
            why: failure["why"].as_str().unwrap_or("").into(),
        })
    }

    fn holds(failure: &Value, now: i64) -> bool {
        let at = failure["at"].as_i64();
        let until = failure["until"].as_i64().or(at.map(|at| at + KEPT));
        until.is_some_and(|until| now < until)
    }
}

#[cfg(test)]
#[path = "tests/reading.rs"]
mod tests;
