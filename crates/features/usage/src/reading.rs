//! Your plan's numbers for the Usage tab: read through the plan adapter, never while Settings' "Read my plan's usage" is
//! off, kept 5 minutes (the numbers and when they were read, nothing else). A failed read is not tried again for the
//! same 5 minutes and counts the last reading plus PR Watch's units since for up to an hour; after that the tab says
//! why, and one record goes to Errors until a read works again.

use chrono::DateTime;
use prw_core::config::Settings;
use prw_core::plan::{self, Plan};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_errors::Report;
use serde_json::{json, Value};

use crate::share::{Passes, Span};
use crate::store::Note;

const LAST: Note = Note {
    kind: "usage-plan",
    key: "last",
};
const FAILED: Note = Note {
    kind: "usage-plan",
    key: "failed",
};
/// Seconds a reading is used again.
const KEPT: i64 = 300;
/// Seconds a failed read is covered by an estimate.
pub const ESTIMATED_FOR: i64 = 3600;
const MESSAGE: &str = "Can't read your Claude plan's usage";

/// The plan's numbers, `at` when they were read (`estimated`: grown since by PR Watch's use).
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub week: f64,
    pub week_reset: i64,
    /// None on a plan with no 5-hour limit.
    pub window: Option<f64>,
    pub window_reset: Option<i64>,
    /// The plan type Claude Code's login names ("max"), when it names one.
    pub kind: Option<String>,
    pub at: i64,
    pub estimated: bool,
}

/// The ISO time of the plan's answer as seconds.
fn moment(text: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|at| at.timestamp())
}

impl Reading {
    /// True once the person turned the read on.
    pub fn on(state_dir: &StateDir) -> bool {
        Settings::of(state_dir).setting("usage")["read"] == json!(true)
    }

    /// % used of a period; None for a period the plan does not have.
    pub fn used(&self, span: Span) -> Option<f64> {
        match span {
            Span::Week => Some(self.week),
            Span::Window => self.window,
        }
    }

    /// When the period resets; None for an idle window, or no window.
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
        })
    }

    fn kept(conn: &Connection) -> Result<Option<Reading>, Failure> {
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
            })
        })())
    }

    fn keep(&self, conn: &mut Connection) -> Result<(), Failure> {
        LAST.put(
            conn,
            &json!({"week": self.week, "week_reset": self.week_reset, "window": self.window,
                "window_reset": self.window_reset, "kind": self.kind, "at": self.at}),
        )
    }

    /// The last good reading, as kept, when the read is on.
    pub fn last(conn: &Connection, state_dir: &StateDir) -> Result<Option<Reading>, Failure> {
        if Reading::on(state_dir) {
            Reading::kept(conn)
        } else {
            Ok(None)
        }
    }

    /// `self` with each period's % grown by PR Watch's units since (over the units a % costs: `per_point`, week then
    /// window). A period that reset since starts again from nothing: the week's next reset is a week on, the window has
    /// none until a pass opens one.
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

/// What the plan says now.
#[derive(Debug, PartialEq)]
pub enum Current {
    /// The read is off: the plan is not touched.
    Off,
    Read(Reading),
    /// Failed for over an hour (since, why).
    Failed {
        since: i64,
        why: String,
    },
}

impl Current {
    /// The plan's reading now. `passes` is PR Watch's use, for the estimate of a failed read.
    pub fn now(
        conn: &mut Connection,
        state_dir: &StateDir,
        now: i64,
        passes: &Passes,
    ) -> Result<Current, Failure> {
        if !Reading::on(state_dir) {
            return Ok(Current::Off);
        }
        let (last, failure) = (Reading::kept(conn)?, FAILED.get(conn)?);
        if let Some(last) = last.as_ref().filter(|last| now - last.at < KEPT) {
            return Ok(Current::Read(last.clone()));
        }
        if failure["at"].as_i64().is_some_and(|at| now - at < KEPT) {
            return Current::unread(conn, now, last, &failure, passes);
        }
        match plan::read() {
            Err(why) => {
                let why = why.to_string();
                let since = failure["since"].as_i64().unwrap_or(now);
                let failure = json!({"since": since, "at": now, "why": why});
                FAILED.put(conn, &failure)?;
                let found = Current::unread(conn, now, last, &failure, passes)?;
                if matches!(found, Current::Failed { .. }) {
                    let mut report = Report::new("usage", "warning", MESSAGE);
                    report.detail = Some(why);
                    prw_errors::report(state_dir, &report);
                }
                Ok(found)
            }
            Ok(got) => {
                let Some(reading) = Reading::of_plan(&got, now) else {
                    return Ok(Current::Failed {
                        since: now,
                        why: "the answer changed".into(),
                    });
                };
                reading.keep(conn)?;
                FAILED.del(conn)?;
                Span::learn(conn, &reading)?;
                prw_errors::recovered(state_dir, "usage");
                Ok(Current::Read(reading))
            }
        }
    }

    /// What a failed read gives: the last reading estimated for an hour, then the failure (since the last reading, or
    /// since the first failed read when there was none).
    fn unread(
        conn: &Connection,
        now: i64,
        last: Option<Reading>,
        failure: &Value,
        passes: &Passes,
    ) -> Result<Current, Failure> {
        if let Some(last) = last.as_ref().filter(|last| now - last.at < ESTIMATED_FOR) {
            let per_point = [Span::Week.learned(conn)?, Span::Window.learned(conn)?];
            return Ok(Current::Read(
                last.estimate(now, per_point, |since| passes.total(since)),
            ));
        }
        Ok(Current::Failed {
            since: last
                .map(|last| last.at)
                .or(failure["since"].as_i64())
                .unwrap_or(now),
            why: failure["why"].as_str().unwrap_or("").into(),
        })
    }
}

#[cfg(test)]
#[path = "tests/reading.rs"]
mod tests;
