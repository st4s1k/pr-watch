use prw_core::session::Kind;
use prw_pr::engine::CONFLICT_UNMERGED;
use prw_pr::readat::ReadAt;
use prw_store::check::LOOKS_AGAIN;
use prw_store::decision::{Change, Decision};
use prw_types::failure::{refused, Failure};
use prw_types::outside::Outside;
use prw_types::prkey::PrKey;
use serde_json::json;

use crate::rebase::{Ran, Rebase, BASE_MOVED};
use crate::rules::rebase::{RebaseRule, START_KEPT};

pub struct ConflictRule;

impl ConflictRule {
    pub fn check_job(
        key: &str,
        is_solving: bool,
        job: String,
        state_word: &str,
    ) -> Result<String, Failure> {
        if is_solving {
            Ok(job)
        } else {
            Err(refused(format!(
                "no conflict job runs on {key}: it is {state_word}"
            )))
        }
    }

    pub fn brief(key: &PrKey, base: &str, files: &[String]) -> String {
        let (repo, number) = (key.repo(), key.number());
        let base = Outside::wrap("PR base", None, base);
        let files = Outside::wrap("PR files", None, &files.join(", "));
        format!(
            "PR Watch rebased {key} on {base} and it stopped. These files conflict: {files}. Solve each, keeping what both sides \
             meant, run the tests, `git add` them, then run `ticket-workflow conflicts-solved {repo} {number}`. If the code does not \
             say which side wins, run `ticket-workflow conflicts-call {repo} {number} \"<why>\"`."
        )
    }

    pub fn unmerged_decision(read: &ReadAt<&[String]>, key: &str) -> Decision<()> {
        let value = json!({"head": read.head_str(), "files": read.value});
        Decision {
            changes: vec![Change::Note {
                kind: CONFLICT_UNMERGED,
                key: key.into(),
                value,
            }],
            actions: Vec::new(),
        }
    }

    pub fn solved_message(ran: &Ran, head: &str) -> String {
        let why = match ran {
            Ran::Done(_, "solved") => {
                return format!("pushed {}: your job is done\n", Rebase::short(head))
            }
            Ran::Waits(why) | Ran::Skipped(why) => return format!("not pushed: {why}\n"),
            Ran::Done(_, "base moved") => BASE_MOVED,
            Ran::Done(_, "no start head") => {
                "this rebase began before PR Watch kept its start head"
            }
            Ran::Done(..) => "someone pushed to the branch meanwhile",
        };
        format!("not pushed: {why}; {LOOKS_AGAIN}\n")
    }

    pub fn replayed_message(said: &str) -> String {
        match said {
            "solved" => "solved as before and pushed".into(),
            _ => Self::nothing_pushed(said),
        }
    }

    pub fn still_to_push_message(said: &str) -> String {
        match said {
            "solved" => "the solved conflict was still to push: solved".into(),
            _ => Self::nothing_pushed(said),
        }
    }

    fn nothing_pushed(said: &str) -> String {
        let again = "Press Solve again once its card shows the conflict";
        RebaseRule::nothing_pushed(said, "meanwhile", again)
    }

    pub fn decide_call(key: &str) -> Decision<()> {
        Decision {
            changes: vec![Change::Clear {
                kind: START_KEPT,
                key: key.into(),
            }],
            actions: Vec::new(),
        }
    }

    pub fn can_make_way(
        session_kind: Option<Kind>,
        owner_kind: Option<Kind>,
        holds_no_work: bool,
    ) -> bool {
        let Some(kind) = session_kind else {
            return false;
        };
        matches!(kind, Kind::Fix | Kind::Conflict | Kind::Check)
            && Some(kind) != owner_kind
            && holds_no_work
    }
}

#[cfg(test)]
#[path = "tests/conflict.rs"]
mod tests;
