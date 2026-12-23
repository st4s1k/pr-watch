use prw_answers::foldopens::{CheckOpens, CheckRan, CheckRerun, CheckTold, FoldStep};
use prw_types::clock;

use crate::mineentry::{said_str, Entry};
use crate::mineownerline::OwnerLine;
use crate::minereplies::Replies;
use crate::owncard::OwnCard;
use crate::teammate::FailingCheck;

pub(crate) struct CheckBody<'a> {
    pr: Entry<'a>,
    key: String,
    now: i64,
}

impl<'a> CheckBody<'a> {
    pub(crate) fn of(pr: &'a OwnCard, key: &str, now: i64) -> CheckBody<'a> {
        CheckBody {
            pr: Entry(pr),
            key: key.to_string(),
            now,
        }
    }

    pub(crate) fn build(&self, id: &str) -> Option<CheckOpens> {
        let name = id.strip_prefix("check:").unwrap_or(id);
        let check = self.pr.ci.failing.iter().find(|check| check.name == name)?;
        Some(CheckOpens {
            name: name.to_string(),
            url: check.url.clone(),
            required: check.required,
            at: said_str(
                (!check.at.is_empty()).then_some(check.at.as_str()),
                self.now,
            ),
            key: self.key.clone(),
            rerun: self.rerun(check),
            ran: self.ran(check),
            told: self.told(check),
            owner: OwnerLine::of(self.pr.0, self.now).build(id),
            thread: Replies::of_finding(self.pr.0, &self.key, id, self.now).thread(0),
        })
    }

    fn ended_after(check: &FailingCheck) -> bool {
        let ended = clock::parse_rfc3339(&check.at);
        let asked = check
            .rerun
            .as_ref()
            .and_then(|rerun| clock::parse_rfc3339(&rerun.at));
        ended.zip(asked).is_some_and(|(ended, asked)| ended > asked)
    }

    fn rerunning(check: &FailingCheck) -> bool {
        check
            .rerun
            .as_ref()
            .is_some_and(|rerun| rerun.ok && !Self::ended_after(check))
    }

    fn rerun(&self, check: &FailingCheck) -> CheckRerun {
        if self.pr.ticket_claim.is_some() {
            return CheckRerun::default();
        }
        let running = Self::rerunning(check);
        if let Some(rerun) = check.rerun.as_ref().filter(|r| running && r.by == "you") {
            return CheckRerun {
                state: FoldStep::Running,
                started: said_str(Some(rerun.at.as_str()), self.now),
            };
        }
        let state = if check.can_rerun && !running {
            FoldStep::Button
        } else {
            FoldStep::Nothing
        };
        CheckRerun {
            state,
            started: String::new(),
        }
    }

    fn ran(&self, check: &FailingCheck) -> Option<CheckRan> {
        let rerun = check.rerun.as_ref()?;
        if rerun.by == "you" {
            return None;
        }
        if !rerun.ok {
            let why = if rerun.why.is_empty() {
                "GitHub refused"
            } else {
                rerun.why.as_str()
            };
            return Some(CheckRan {
                tone: "amber".to_string(),
                text: format!("PR Watch could not run it again: {why}"),
            });
        }
        let again = Self::ended_after(check);
        let state = if again { "failed again" } else { "running" };
        Some(CheckRan {
            tone: if again { "red" } else { "" }.to_string(),
            text: format!(
                "PR Watch ran it again at {} · {state}",
                said_str(Some(rerun.at.as_str()), self.now)
            ),
        })
    }

    fn told(&self, check: &FailingCheck) -> Option<CheckTold> {
        let session = check.session.as_ref()?;
        Some(CheckTold {
            name: session.name.clone(),
            at: said_str(Some(session.at.as_str()), self.now),
        })
    }
}
