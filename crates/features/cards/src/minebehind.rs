use prw_answers::foldopens::{
    BehindNote, BehindNow, BehindOpens, BehindSolve, BehindStale, FoldOpens, FoldStep,
};
use prw_pr::pr::Pr;

use crate::mineentry::{said_str, Entry};
use crate::mineitems::MineItems;
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;
use crate::teammate::BehindMain;

const ONE_COMMIT: u32 = 1;

pub(crate) struct BehindBody<'a> {
    pr: Entry<'a>,
    header: &'a PageHeader,
    now: i64,
}

impl<'a> BehindBody<'a> {
    pub(crate) fn of(pr: &'a OwnCard, header: &'a PageHeader, now: i64) -> BehindBody<'a> {
        BehindBody {
            pr: Entry(pr),
            header,
            now,
        }
    }

    fn key(&self) -> String {
        self.pr.key()
    }

    fn can_rebase(&self) -> bool {
        self.pr.can.rebase
    }

    fn can_solve(&self) -> bool {
        self.pr.can.solve
    }

    fn running(&self) -> bool {
        let key = self.key();
        self.header
            .auto_rebase
            .running
            .iter()
            .any(|one| one == &key)
    }

    pub(crate) fn all_behind(cards: &[OwnCard], header: &PageHeader) -> Vec<String> {
        cards
            .iter()
            .filter(|card| card.ticket_claim.is_none())
            .map(|card| BehindBody::of(card, header, 0))
            .filter(|body| body.can_rebase() && !body.running())
            .map(|body| body.key())
            .collect()
    }

    pub(crate) fn build(&self, kind: &str) -> Option<FoldOpens> {
        let behind = self.pr.behind_main.as_ref()?;
        let branch = if behind.branch.is_empty() {
            "main"
        } else {
            behind.branch.as_str()
        };
        let conflicts = behind.conflicts;
        let quiet = self.pr.moved();
        let what = if conflicts {
            format!("Conflicts with {branch}")
        } else if quiet {
            "Base moved".to_string()
        } else {
            format!("Behind {branch}")
        };
        let commits = self.pr.commits.unwrap_or(0);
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
        let stale = self.pr.stale_main.as_ref()?;
        if stale.state != "red" {
            return None;
        }
        let title = if stale.text.is_empty() {
            "Stale main: update this branch"
        } else {
            stale.text.as_str()
        };
        Some(BehindStale {
            url: self.pr.url.clone(),
            title: title.to_string(),
        })
    }

    fn tail(&self, behind: &BehindMain, branch: &str, conflicts: bool) -> String {
        if conflicts {
            let files = MineItems::of(self.pr.0).conflict_files();
            return if files.is_empty() {
                ".".to_string()
            } else {
                format!(" in {}.", files.join(", "))
            };
        }
        let at = match behind.main.as_ref() {
            Some(main) if !main.as_str().is_empty() => format!(" ({main})"),
            _ => String::new(),
        };
        format!("{at}: {}.", lacking(behind, branch))
    }

    fn solve(&self) -> Option<BehindSolve> {
        if !self.can_solve() || self.pr.ticket_claim.is_some() {
            return None;
        }
        if let Some(solve) = &self.pr.sessions.solve {
            Some(BehindSolve {
                state: FoldStep::On,
                who: solve.who.clone(),
                at: said_str(solve.at.as_deref(), self.now),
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
        if self.pr.ticket_claim.is_some() {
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
        let busy = self.pr.reviewing();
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
        if let Some(rebase) = self.pr.rebase.as_ref().filter(|r| r.state == "skipped") {
            let words = rebase.text.as_str();
            return Some(BehindNote {
                kind: "skipped".to_string(),
                text: words.strip_prefix("not rebased: ").unwrap_or(words).into(),
                at: said_str(
                    (!rebase.at.is_empty()).then_some(rebase.at.as_str()),
                    self.now,
                ),
                detail: rebase.detail.clone(),
                part: format!("rebase {}", self.pr.head),
            });
        }
        self.auto_on().then(|| BehindNote {
            kind: "auto".to_string(),
            text: format!("Auto-rebase is on: rebased {}.", self.comes()),
            ..BehindNote::default()
        })
    }

    fn lifts(&self) -> bool {
        let fixing = self.pr.sessions.live.iter().any(|live| live.fix);
        self.pr.state == Pr::BehindMain || (self.pr.state == Pr::Fixing && !fixing)
    }

    fn auto_on(&self) -> bool {
        self.header.auto_rebase.on
            && self.pr.behind_main.is_some()
            && !self.pr.own_flags.fork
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

fn lacking(behind: &BehindMain, branch: &str) -> String {
    let of = match behind.pr {
        Some(pr) => format!("{branch} (#{pr})"),
        None => branch.to_string(),
    };
    match behind.behind {
        1 => format!("1 commit of {of} is not in this branch"),
        many if many > 1 => format!("{many} commits of {of} are not in this branch"),
        _ => format!("{of} has commits that are not in this branch"),
    }
}

#[cfg(test)]
#[path = "tests/minebehind.rs"]
mod tests;
