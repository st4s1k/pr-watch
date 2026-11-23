//! One merged line for the native window, worded: its title and address, "#75 · sam · 14:41", what its branch allows
//! and the question Delete branch asks. The page's `ui/merged/` and `ui/mergedlist/` do the same words in the browser.
use prw_core::clock;
use serde_json::{json, Value};

/// A line of the status answer's `merged` lists.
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

    pub fn state(&self) -> &str {
        self.text("branchState")
    }

    /// When it merged, seconds since 1970; 0 when the stamp does not read.
    pub fn merged_at(&self) -> i64 {
        clock::parse(self.text("mergedAt")).unwrap_or(0)
    }

    /// The branch's name for a bulk delete: the PR's own for a fork's, else the repo and the branch. One for each.
    pub fn branch_key(&self) -> String {
        if self.0["fork"] == true {
            format!("{}#{}", self.repo(), self.number())
        } else {
            format!("{}:{}", self.repo(), self.branch())
        }
    }

    /// "2 new commits" (with a "+" when GitHub shows only the newest), none without any.
    pub fn commits_word(&self) -> Option<String> {
        let count = self.0["newCommits"].as_array().map_or(0, Vec::len);
        let more = self.0["moreCommits"] == true;
        (count > 0).then(|| {
            let plus = if more { "+" } else { "" };
            let plural = if count == 1 && !more { "" } else { "s" };
            format!("{count}{plus} new commit{plural}")
        })
    }

    /// "who merged it": "you" for a PR you merged.
    fn who(&self) -> &str {
        if self.0["byYou"] == true {
            "you"
        } else {
            self.text("mergedBy")
        }
    }

    /// "#75 · sam · 14:41".
    fn meta(&self, now: i64) -> String {
        let at = self.merged_at();
        let time = (at > 0).then(|| clock::when(at, now));
        let parts = [
            Some(format!("#{}", self.number())),
            Some(self.who().to_string()),
            time,
        ];
        parts
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    /// The open PRs on the branch, "#231, #233 are open on feature/x: deleting it would close those PRs on GitHub."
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

    /// The Delete branch the line offers: none for a fork's branch or one that is gone; one that cannot work, and why,
    /// for a branch an open PR is on; else the button and its question.
    fn delete(&self) -> Value {
        match self.state() {
            "used" => {
                json!({"state": "used", "label": "Delete branch", "tip": self.used_tip(), "ask": null})
            }
            "there" => {
                let more = self.commits_word();
                let label = match &more {
                    Some(more) => format!("Delete branch \u{b7} {more}"),
                    None => "Delete branch".to_string(),
                };
                json!({
                    "state": "offer", "label": label,
                    "tip": format!("Deletes {} on GitHub, after it asks; your local branch and the PR stay", self.branch()),
                    "ask": {"title": format!("Delete {} on GitHub?", self.branch()), "lines": self.question(), "yes": "Delete branch"},
                })
            }
            _ => Value::Null,
        }
    }

    /// What the question says: what goes, then the commits pushed after the merge when there are any.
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

    /// The line as the window draws it.
    pub fn json(&self, now: i64) -> Value {
        let by = self.text("mergedBy");
        let refused = self.text("refused");
        json!({
            "key": format!("{}#{}", self.repo(), self.number()), "repo": self.repo(), "number": self.number(),
            "title": self.text("title"), "url": self.text("url"), "branch": self.branch(),
            "meta": self.meta(now), "by": (!by.is_empty()).then(|| format!("merged by {by}")),
            "gone": self.state() == "deleted",
            "refused": (!refused.is_empty()).then(|| format!("{} not deleted: {refused}", self.branch())),
            "delete": self.delete(),
        })
    }
}
