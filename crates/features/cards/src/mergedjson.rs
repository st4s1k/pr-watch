use prw_answers::merged::{BranchState, MergedFacts, MergedSource};
use prw_types::clock;
use serde_json::{json, Value};

pub(crate) struct MergedJson<'a>(pub &'a MergedSource);

impl MergedJson<'_> {
    pub fn json(&self) -> Value {
        let rows = |list: &[MergedFacts]| list.iter().map(Self::row).collect::<Vec<_>>();
        json!({"prs": rows(&self.0.prs), "mine": rows(&self.0.mine)})
    }

    fn row(facts: &MergedFacts) -> Value {
        let (word, used) = match &facts.state {
            BranchState::There => ("there", &[][..]),
            BranchState::Deleted => ("deleted", &[][..]),
            BranchState::Fork => ("fork", &[][..]),
            BranchState::Used(used) => ("used", used.as_slice()),
        };
        let commits: Vec<Value> = facts
            .later
            .commits
            .iter()
            .map(|commit| json!({"sha": commit.sha, "title": commit.title}))
            .collect();
        json!({
            "repo": facts.repo, "number": facts.number, "title": facts.title, "url": facts.url,
            "branch": facts.branch, "branchTip": facts.branch_tip,
            "author": facts.author.login, "authorName": facts.author.name,
            "mergedAt": clock::stamp(facts.merged_at), "authorYou": facts.author.you,
            "mergedBy": facts.merged_by.as_ref().map(|merger| &merger.login),
            "byYou": facts.merged_by.as_ref().is_some_and(|merger| merger.you),
            "fork": facts.state == BranchState::Fork,
            "newCommits": commits, "moreCommits": facts.later.more,
            "branchState": word, "usedBy": used,
            "hand": facts.hand, "deploys": facts.deploys, "refused": facts.refused,
        })
    }
}
