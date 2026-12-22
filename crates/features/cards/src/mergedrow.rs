use prw_answers::merged::{
    BranchState, Can, Delete, MergedBranch, MergedFacts, MergedPr, MergedRow as TypedMergedRow,
    Sure,
};
use prw_types::clock;

pub struct MergedRow<'a>(pub &'a MergedFacts);

impl MergedRow<'_> {
    pub fn repo(&self) -> &str {
        &self.0.repo
    }

    pub fn branch(&self) -> &str {
        &self.0.branch
    }

    pub fn merged_branch(&self) -> MergedBranch {
        MergedBranch {
            pr: MergedPr {
                repo: self.0.repo.clone(),
                pr: self.0.number,
            },
            tip: self.0.branch_tip.clone(),
        }
    }

    pub fn state(&self) -> &BranchState {
        &self.0.state
    }

    pub fn merged_at(&self) -> i64 {
        self.0.merged_at
    }

    pub fn branch_key(&self) -> String {
        match self.state() {
            BranchState::Fork => format!("{}#{}", self.0.repo, self.0.number),
            BranchState::There | BranchState::Deleted | BranchState::Used(_) => {
                format!("{}:{}", self.0.repo, self.0.branch)
            }
        }
    }

    pub fn kept_because(&self) -> Option<&'static str> {
        match self.state() {
            BranchState::Used(_) => Some("an open PR is on it"),
            BranchState::Fork => Some("it lives in a fork"),
            BranchState::There | BranchState::Deleted => None,
        }
    }

    pub fn commits_word(&self) -> Option<String> {
        let later = &self.0.later;
        let count = later.commits.len();
        (count > 0).then(|| {
            let plus = if later.more { "+" } else { "" };
            let plural = if count == 1 && !later.more { "" } else { "s" };
            format!("{count}{plus} new commit{plural}")
        })
    }

    fn author_label(&self) -> Option<String> {
        let author = &self.0.author;
        if author.you {
            return Some("by you".into());
        }
        [&author.name, &author.login]
            .into_iter()
            .find(|name| !name.is_empty())
            .map(|name| format!("by {name}"))
    }

    fn merger_label(&self) -> Option<String> {
        let (author, merger) = (&self.0.author, self.0.merged_by.as_ref()?);
        let same = !author.login.is_empty() && author.login.eq_ignore_ascii_case(&merger.login);
        if (author.you && merger.you) || same {
            return None;
        }
        Some(if merger.you {
            "merged by you".into()
        } else {
            format!("merged by {}", merger.login)
        })
    }

    fn meta(&self, now: i64) -> String {
        let at = self.merged_at();
        let time = (at > 0).then(|| clock::when(at, now));
        let parts = [
            Some(format!("#{}", self.0.number)),
            self.author_label(),
            self.merger_label(),
            time,
        ];
        parts
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    fn used_tip(&self, used: &[prw_types::PrNumber]) -> String {
        let numbers: Vec<String> = used.iter().map(|number| format!("#{number}")).collect();
        let one = numbers.len() == 1;
        format!(
            "{} {} open on {}: deleting it would close {} on GitHub.",
            numbers.join(", "),
            if one { "is" } else { "are" },
            self.branch(),
            if one { "that PR" } else { "those PRs" }
        )
    }

    fn delete_typed(&self) -> Option<Delete> {
        match self.state() {
            BranchState::Used(used) => Some(Delete {
                can: Can::Used,
                label: "Delete branch".into(),
                tip: self.used_tip(used),
                ask: None,
            }),
            BranchState::There => {
                let label = match self.commits_word() {
                    Some(more) => format!("Delete branch \u{b7} {more}"),
                    None => "Delete branch".to_string(),
                };
                Some(Delete {
                    can: Can::Offer,
                    label,
                    tip: format!(
                        "Deletes {} on GitHub, after it asks; your local branch and the PR stay",
                        self.branch()
                    ),
                    ask: Some(Sure {
                        title: format!("Delete {} on GitHub?", self.branch()),
                        lines: self.question(),
                        yes: "Delete branch".into(),
                    }),
                })
            }
            BranchState::Deleted | BranchState::Fork => None,
        }
    }

    fn question(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "Deletes the remote branch of {} #{} only: your local branch and the PR stay.",
            self.0.repo, self.0.number
        )];
        let later = &self.0.later;
        if !later.commits.is_empty() {
            let newest = if later.more { " (the newest)" } else { "" };
            lines.push(format!(
                "Pushed to it after the merge, deleted with it{newest}:"
            ));
            lines.extend(
                later
                    .commits
                    .iter()
                    .map(|commit| format!("{} {}", commit.sha, commit.title)),
            );
        }
        lines
    }

    pub fn row_typed(&self, now: i64) -> TypedMergedRow {
        let facts = self.0;
        TypedMergedRow {
            key: format!("{}#{}", facts.repo, facts.number),
            repo: facts.repo.clone(),
            number: facts.number,
            title: facts.title.clone(),
            url: facts.url.clone(),
            branch: facts.branch.clone(),
            branch_tip: facts.branch_tip.clone(),
            meta: self.meta(now),
            by: facts
                .merged_by
                .as_ref()
                .map(|merger| format!("merged by {}", merger.login)),
            deploys: facts.deploys.clone(),
            gone: *self.state() == BranchState::Deleted,
            refused: facts
                .refused
                .as_ref()
                .map(|why| format!("{} not deleted: {why}", facts.branch)),
            delete: self.delete_typed(),
            hand: facts.hand.clone(),
        }
    }
}
