use crate::fact::Fact;
use crate::picture::{Picture, Review};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    Main,
    Base(String),
    Held(String),
    NotReadWhole(String),
    Draft,
    PrivateReview,
    Push,
    Findings(u32),
    Comments(u32),
    Reader(String),
    ChangeAsked,
    ChangesRequested,
    TeammateReviewing(String),
    TeammateStopped(String),
    Approval,
    NewApproval,
    Conflicts,
    Behind,
    CheckFailed,
    Checks,
    FirstCheck(i64),
    Compare,
    Mergeable,
    Blocked(Vec<String>),
}

impl Missing {
    pub fn of(pic: &Picture) -> Vec<Missing> {
        let (diff, checks) = (&pic.main_diff, &pic.checks);
        let findings = pic.findings.saturating_add(pic.debating);
        let stale_main = pic.stale_main.as_ref().map(|stale| stale.state.as_str());
        let compared = !pic.merge_facts.not_compared || stale_main == Some("green");
        let known_behind = pic.behind_by > 0 || stale_main == Some("red");
        let before = [
            pic.main.is_empty().then_some(Missing::Main),
            (!pic.main.is_empty() && !pic.into_main()).then(|| Missing::Base(pic.base.clone())),
            pic.held.clone().map(Missing::Held),
            pic.cut_hold
                .of_merge()
                .map(|why| Missing::NotReadWhole(why.into())),
            pic.flags.draft.then_some(Missing::Draft),
            (pic.pass.active || (pic.pass.coming && !pic.reviewed()))
                .then_some(Missing::PrivateReview),
            pic.staged.fixes.then_some(Missing::Push),
            (findings > 0).then_some(Missing::Findings(findings)),
            (pic.teammate_comments > 0).then_some(Missing::Comments(pic.teammate_comments)),
        ];
        let after = [
            (pic.talk.change_asked || pic.handed > 0).then_some(Missing::ChangeAsked),
            pic.waits
                .iter()
                .any(|wait| wait == "changes requested")
                .then_some(Missing::ChangesRequested),
        ];
        let locks = pic.teammate_locks().into_iter().map(|lock| {
            if lock.stopped {
                Missing::TeammateStopped(lock.by)
            } else {
                Missing::TeammateReviewing(lock.by)
            }
        });
        let tail = [
            Self::approval(pic),
            diff.conflicts.then_some(Missing::Conflicts),
            (diff.behind_main || (!compared && known_behind)).then_some(Missing::Behind),
            (checks.failing > 0).then_some(Missing::CheckFailed),
            (checks.pending > 0).then_some(Missing::Checks),
            pic.first_check_until.map(Missing::FirstCheck),
            (!compared).then_some(Missing::Compare),
            pic.flags.unsure.then_some(Missing::Mergeable),
            (pic.merge_state == "BLOCKED").then(|| Missing::Blocked(pic.missing_checks.clone())),
        ];
        let readers = pic
            .readers()
            .into_iter()
            .map(|login| Missing::Reader(login.to_string()));
        before
            .into_iter()
            .flatten()
            .chain(readers)
            .chain(after.into_iter().flatten())
            .chain(locks)
            .chain(tail.into_iter().flatten())
            .collect()
    }

    pub fn approval(pic: &Picture) -> Option<Missing> {
        let approvals = Self::approvals(pic);
        if pic.merge_facts.review_decision != "APPROVED" || approvals.is_empty() {
            return Some(Missing::Approval);
        }
        let stands = approvals
            .iter()
            .filter_map(|review| review.head.as_ref())
            .any(|head| pic.stands(head.as_str()));
        (!stands).then_some(Missing::NewApproval)
    }

    pub fn approvals(pic: &Picture) -> Vec<&Review> {
        let mut last: Vec<&Review> = Vec::new();
        for review in pic.reviews.iter().filter(|review| review.is_verdict()) {
            last.retain(|one| !one.by.eq_ignore_ascii_case(&review.by));
            last.push(review);
        }
        last.retain(|review| review.state == "APPROVED" && review.by_a_person);
        last
    }

    pub fn fact(&self) -> Fact {
        match self {
            Missing::Behind | Missing::Checks | Missing::FirstCheck(_) | Missing::Compare => {
                Fact::ChecksRunning
            }
            Missing::Main
            | Missing::Base(_)
            | Missing::Held(_)
            | Missing::NotReadWhole(_)
            | Missing::Draft
            | Missing::PrivateReview
            | Missing::Push
            | Missing::Findings(_)
            | Missing::Comments(_)
            | Missing::Reader(_)
            | Missing::ChangeAsked
            | Missing::ChangesRequested
            | Missing::TeammateReviewing(_)
            | Missing::TeammateStopped(_)
            | Missing::Approval
            | Missing::NewApproval
            | Missing::Conflicts
            | Missing::CheckFailed
            | Missing::Mergeable
            | Missing::Blocked(_) => Fact::WaitsForApproval,
        }
    }
}

#[cfg(test)]
#[path = "tests/missing.rs"]
mod tests;
