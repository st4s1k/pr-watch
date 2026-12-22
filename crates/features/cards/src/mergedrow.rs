use prw_answers::handsteps::HandSteps;
use prw_answers::merged::{
    Can, Delete, DeployChip, MergedBranch, MergedPr, MergedRow as TypedMergedRow, Sure,
};
use prw_types::commitsha::CommitSha;
use prw_types::{clock, PrNumber};
use serde_json::Value;

pub struct MergedRow<'a>(pub &'a Value);

impl MergedRow<'_> {
    fn text(&self, name: &str) -> &str {
        self.0[name].as_str().unwrap_or_default()
    }

    pub fn repo(&self) -> &str {
        self.text("repo")
    }

    pub fn number(&self) -> u64 {
        self.0["number"].as_u64().unwrap_or(0)
    }

    pub fn branch(&self) -> &str {
        self.text("branch")
    }

    fn branch_tip(&self) -> Option<CommitSha> {
        self.text("branchTip").parse().ok()
    }

    pub fn merged_branch(&self) -> MergedBranch {
        MergedBranch {
            pr: MergedPr {
                repo: self.repo().into(),
                pr: PrNumber::new(self.number()),
            },
            tip: self.branch_tip(),
        }
    }

    pub fn state(&self) -> &str {
        self.text("branchState")
    }

    pub fn merged_at(&self) -> i64 {
        clock::parse(self.text("mergedAt")).unwrap_or(0)
    }

    pub fn branch_key(&self) -> String {
        if self.0["fork"] == true {
            format!("{}#{}", self.repo(), self.number())
        } else {
            format!("{}:{}", self.repo(), self.branch())
        }
    }

    pub fn commits_word(&self) -> Option<String> {
        let count = self.0["newCommits"].as_array().map_or(0, Vec::len);
        let more = self.0["moreCommits"] == true;
        (count > 0).then(|| {
            let plus = if more { "+" } else { "" };
            let plural = if count == 1 && !more { "" } else { "s" };
            format!("{count}{plus} new commit{plural}")
        })
    }

    fn author_label(&self) -> Option<String> {
        if self.0["authorYou"] == true {
            return Some("by you".into());
        }
        [self.text("authorName"), self.text("author")]
            .into_iter()
            .find(|name| !name.is_empty())
            .map(|name| format!("by {name}"))
    }

    fn merger_label(&self) -> Option<String> {
        let author_you = self.0["authorYou"] == true;
        let by_you = self.0["byYou"] == true;
        if author_you && by_you {
            return None;
        }
        let author = self.text("author");
        let merged_by = self.text("mergedBy");
        if !author.is_empty() && !merged_by.is_empty() && author.eq_ignore_ascii_case(merged_by) {
            return None;
        }
        if by_you {
            Some("merged by you".into())
        } else if !merged_by.is_empty() {
            Some(format!("merged by {merged_by}"))
        } else {
            None
        }
    }

    fn meta(&self, now: i64) -> String {
        let at = self.merged_at();
        let time = (at > 0).then(|| clock::when(at, now));
        let parts = [
            Some(format!("#{}", self.number())),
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

    fn used_tip(&self) -> String {
        let used: Vec<String> = self.0["usedBy"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .map(|number| format!("#{number}"))
            .collect();
        let one = used.len() == 1;
        format!(
            "{} {} open on {}: deleting it would close {} on GitHub.",
            used.join(", "),
            if one { "is" } else { "are" },
            self.branch(),
            if one { "that PR" } else { "those PRs" }
        )
    }

    fn delete_typed(&self) -> Option<Delete> {
        match self.state() {
            "used" => Some(Delete {
                can: Can::Used,
                label: "Delete branch".into(),
                tip: self.used_tip(),
                ask: None,
            }),
            "there" => {
                let more = self.commits_word();
                let label = match &more {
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
            _ => None,
        }
    }

    fn question(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "Deletes the remote branch of {} #{} only: your local branch and the PR stay.",
            self.repo(),
            self.number()
        )];
        let commits = self.0["newCommits"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        if !commits.is_empty() {
            let newest = if self.0["moreCommits"] == true {
                " (the newest)"
            } else {
                ""
            };
            lines.push(format!(
                "Pushed to it after the merge, deleted with it{newest}:"
            ));
            lines.extend(commits.iter().map(|commit| {
                let text = |name: &str| commit[name].as_str().unwrap_or_default().to_string();
                format!("{} {}", text("sha"), text("title"))
            }));
        }
        lines
    }

    pub fn row_typed(&self, now: i64) -> TypedMergedRow {
        let by = self.text("mergedBy");
        let refused = self.text("refused");
        let hand = (!self.0["hand"].is_null())
            .then(|| serde_json::from_value::<HandSteps>(self.0["hand"].clone()).ok())
            .flatten();
        let deploys: Vec<DeployChip> =
            serde_json::from_value(self.0["deploys"].clone()).unwrap_or_default();
        TypedMergedRow {
            key: format!("{}#{}", self.repo(), self.number()),
            repo: self.repo().into(),
            number: PrNumber::new(self.number()),
            title: self.text("title").into(),
            url: self.text("url").into(),
            branch: self.branch().into(),
            branch_tip: self.branch_tip(),
            meta: self.meta(now),
            by: (!by.is_empty()).then(|| format!("merged by {by}")),
            deploys,
            gone: self.state() == "deleted",
            refused: (!refused.is_empty())
                .then(|| format!("{} not deleted: {refused}", self.branch())),
            delete: self.delete_typed(),
            hand,
        }
    }
}
