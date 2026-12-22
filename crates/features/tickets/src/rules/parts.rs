use serde::{Deserialize, Serialize};

use crate::decision::Action;
use crate::parts::unit;
use crate::rules::auto::retry_waits;
use crate::rules::ended::source;
use crate::step::Step;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub built: bool,
    pub ended: String,
    pub run: Option<i64>,
    pub stuck: bool,
}

#[derive(Debug, PartialEq)]
pub struct GivenUp {
    pub kept: Kept,
    pub what: String,
    pub report: Action,
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Begin(Kept),
    GiveUp(GivenUp),
    Nothing,
}

pub struct NoSession<'a> {
    pub key: &'a str,
    pub repo: &'a str,
    pub kept: Option<&'a Kept>,
    pub run: i64,
    pub step: Step,
    pub failed_at: Option<i64>,
    pub now: i64,
}

impl NoSession<'_> {
    pub fn next(&self) -> Next {
        let due = self.due();
        if matches!(due, Next::Begin(_)) && retry_waits(self.failed_at, self.now) {
            Next::Nothing
        } else {
            due
        }
    }

    fn due(&self) -> Next {
        let Some(kept) = self.kept else {
            return Next::Begin(Kept::default());
        };
        if !kept.ended.is_empty() {
            return Next::Begin(Kept {
                run: kept.run,
                ..Kept::default()
            });
        }
        if kept.run != Some(self.run) {
            return Next::Begin(Kept {
                run: Some(self.run),
                ..Kept::default()
            });
        }
        if kept.stuck {
            return Next::Nothing;
        }
        Next::GiveUp(self.given_up(
            kept.clone(),
            "ended a second time",
            format!(
                "PR Watch started it again once. Its change in {} has no PR.",
                self.repo
            ),
            if self.step == Step::PlanReady {
                "Build it on the ticket starts it again."
            } else if self.step == Step::Pr {
                "PR Watch does not start it again: make that change yourself."
            } else {
                "Stop and Resume on the ticket start it again."
            },
        ))
    }

    pub fn not_started(&self, why: &str) -> Option<GivenUp> {
        let kept = self.kept.cloned().unwrap_or_else(|| Kept {
            ended: "it did not start".into(),
            ..Kept::default()
        });
        (self.step == Step::Pr && !kept.stuck).then(|| {
            self.given_up(
                kept,
                "did not start",
                format!("{why}. Its change in {} has no PR.", self.repo),
                "PR Watch tries again while the ticket's PR is open.",
            )
        })
    }

    fn given_up(&self, kept: Kept, happened: &str, detail: String, next: &str) -> GivenUp {
        let Self { key, repo, .. } = *self;
        let what = format!("{key}: its session in {repo} {happened}");
        GivenUp {
            kept: Kept {
                stuck: true,
                ..kept
            },
            report: Action::Report {
                source: source(&unit(key, repo)),
                what: what.clone(),
                detail,
                hint: Some(format!(
                    "{next} Not needed any more: take its `Also in:` line out of the plan."
                )),
            },
            what,
        }
    }
}

#[cfg(test)]
#[path = "tests/parts.rs"]
mod tests;
