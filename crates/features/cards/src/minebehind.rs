use prw_answers::foldopens::{
    BehindNote, BehindNow, BehindOpens, BehindSolve, BehindStale, FoldOpens, FoldStep,
};
use serde_json::Value;

use crate::mineentry::{list, said, text, truthy, Entry};
use crate::mineitems::{js_string, MineItems};
use crate::pageheader::PageHeader;

const ONE_COMMIT: i64 = 1;

pub(crate) struct BehindBody<'a> {
    pr: Entry<'a>,
    header: &'a PageHeader,
    now: i64,
}

impl<'a> BehindBody<'a> {
    pub(crate) fn of(pr: &'a Value, header: &'a PageHeader, now: i64) -> BehindBody<'a> {
        BehindBody {
            pr: Entry(pr),
            header,
            now,
        }
    }

    fn key(&self) -> String {
        format!(
            "{}#{}",
            text(&self.pr["repo"]),
            js_string(&self.pr["number"])
        )
    }

    fn can_rebase(&self) -> bool {
        truthy(&self.pr["can"]["rebase"])
    }

    fn can_solve(&self) -> bool {
        truthy(&self.pr["can"]["solve"])
    }

    fn running(&self) -> bool {
        let key = self.key();
        self.header
            .auto_rebase
            .running
            .iter()
            .any(|one| one == &key)
    }

    pub(crate) fn all_behind(cards: &[&Value], header: &PageHeader) -> Vec<String> {
        cards
            .iter()
            .filter(|card| !truthy(&card["ticketClaim"]))
            .map(|card| BehindBody::of(card, header, 0))
            .filter(|body| body.can_rebase() && !body.running())
            .map(|body| body.key())
            .collect()
    }

    pub(crate) fn build(&self, kind: &str) -> Option<FoldOpens> {
        let behind = &self.pr["behindMain"];
        if !truthy(behind) {
            return None;
        }
        let branch = match text(&behind["branch"]) {
            "" => "main",
            named => named,
        };
        let conflicts = truthy(&behind["conflicts"]);
        let quiet = self.pr.moved();
        let what = if conflicts {
            format!("Conflicts with {branch}")
        } else if quiet {
            "Base moved".to_string()
        } else {
            format!("Behind {branch}")
        };
        let commits = self.pr["commits"].as_i64().unwrap_or(0);
        let more = kind == "behind" && commits > ONE_COMMIT;
        let body = Box::new(BehindOpens {
            key: self.key(),
            quiet,
            what,
            stale: self.stale(),
            tail: self.tail(behind, branch, conflicts),
            solve: self.solve(),
            now: self.now_button(),
            note: self.note(),
            commits: more.then(|| format!("{commits} commits: fold them into one")),
        });
        match kind {
            "conflict" => Some(FoldOpens::Conflict(body)),
            "behind" => Some(FoldOpens::Behind(body)),
            _ => None,
        }
    }

    fn stale(&self) -> Option<BehindStale> {
        let stale = &self.pr["staleMain"];
        if stale["state"] != "red" {
            return None;
        }
        let title = if truthy(&stale["text"]) {
            text(&stale["text"])
        } else {
            "Stale main: update this branch"
        };
        Some(BehindStale {
            url: text(&self.pr["url"]).to_string(),
            title: title.to_string(),
        })
    }

    fn tail(&self, behind: &Value, branch: &str, conflicts: bool) -> String {
        if conflicts {
            let files: Vec<&str> = MineItems::of(self.pr.0)
                .conflict_files()
                .iter()
                .map(text)
                .collect();
            return if files.is_empty() {
                ".".to_string()
            } else {
                format!(" in {}.", files.join(", "))
            };
        }
        let at = if truthy(&behind["main"]) {
            format!(" ({})", text(&behind["main"]))
        } else {
            String::new()
        };
        format!("{at}: {}.", lacking(behind, branch))
    }

    fn solve(&self) -> Option<BehindSolve> {
        if !self.can_solve() || truthy(&self.pr["ticketClaim"]) {
            return None;
        }
        let solve = &self.pr["solve"];
        if truthy(solve) {
            Some(BehindSolve {
                state: FoldStep::On,
                who: text(&solve["who"]).to_string(),
                at: said(&solve["at"], self.now),
            })
        } else {
            Some(BehindSolve {
                state: FoldStep::Button,
                who: String::new(),
                at: String::new(),
            })
        }
    }

    fn now_button(&self) -> Option<BehindNow> {
        if truthy(&self.pr["ticketClaim"]) {
            return None;
        }
        if self.running() {
            return Some(BehindNow {
                state: FoldStep::Running,
                disabled: false,
                title: String::new(),
            });
        }
        if !self.can_rebase() {
            return None;
        }
        let busy = self.pr["background"]["phase"] == "reviewing";
        let title = if busy {
            "Its private review runs now: rebase it once that is done"
        } else {
            "Rebase the branch on main and push it, now (asks first): CI reruns, approvals may drop"
        };
        Some(BehindNow {
            state: FoldStep::Button,
            disabled: busy,
            title: title.to_string(),
        })
    }

    fn note(&self) -> Option<BehindNote> {
        let rebase = &self.pr["rebase"];
        if rebase["state"] == "skipped" {
            let words = text(&rebase["text"]);
            return Some(BehindNote {
                kind: "skipped".to_string(),
                text: words.strip_prefix("not rebased: ").unwrap_or(words).into(),
                at: said(&rebase["at"], self.now),
                detail: text(&rebase["detail"]).to_string(),
                part: format!("rebase {}", text(&self.pr["head"])),
            });
        }
        self.auto_on().then(|| BehindNote {
            kind: "auto".to_string(),
            text: format!("Auto-rebase is on: rebased {}.", self.comes()),
            ..BehindNote::default()
        })
    }

    fn lifts(&self) -> bool {
        let state = text(&self.pr["state"]);
        let fixing = list(&self.pr["live"])
            .iter()
            .any(|live| truthy(&live["fix"]));
        state == "behind_main" || (state == "fixing" && !fixing)
    }

    fn auto_on(&self) -> bool {
        self.header.auto_rebase.on
            && truthy(&self.pr["behindMain"])
            && !truthy(&self.pr["fork"])
            && !self.running()
            && self.lifts()
    }

    fn comes(&self) -> String {
        let watcher = &self.header.watcher;
        let hours = &self.header.auto_review.hours;
        if watcher.off_since.is_some() {
            "once you power on".to_string()
        } else if !hours.active {
            if hours.from.is_empty() {
                "when the working hours start".to_string()
            } else {
                format!("when the working hours start ({})", hours.from)
            }
        } else if watcher.manual {
            "at the next Check now".to_string()
        } else {
            "at the next check".to_string()
        }
    }
}

fn lacking(behind: &Value, branch: &str) -> String {
    let of = if truthy(&behind["pr"]) {
        format!("{branch} (#{})", js_string(&behind["pr"]))
    } else {
        branch.to_string()
    };
    match behind["behind"].as_i64().filter(|count| *count > 0) {
        Some(1) => format!("1 commit of {of} is not in this branch"),
        Some(many) => format!("{many} commits of {of} are not in this branch"),
        None => format!("{of} has commits that are not in this branch"),
    }
}

#[cfg(test)]
#[path = "tests/minebehind.rs"]
mod tests;
