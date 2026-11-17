//! The PRs of one subtask row: its branch in a repo, its own PR and the follow-ups, with their reviews and CI.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::Pr;
use crate::ci::{pr_status, severity, Ci, CiState};
use crate::facts::{Facts, GhPr, Review, Run};
use crate::linked::{followed, host_repo, pr_state};
use crate::model::{StepState, Tone};
use crate::words::Words;

/// An open follow-up PR with its CI and word.
pub(super) struct Follow {
    pub(super) pr: GhPr,
    pub(super) ci: Option<Ci>,
    pub(super) status: (String, Tone, String),
}

/// The subtask's own branch in a repo and every PR of its stems.
pub(super) struct Branches {
    pub(super) branch: String,
    pub(super) has_branch: bool,
    pub(super) found: Vec<GhPr>,
}

impl Branches {
    pub(super) fn read(facts: &dyn Facts, repo: Option<&Path>, key: &str) -> Branches {
        let at = repo.unwrap_or(Path::new(""));
        let names = repo.map_or_else(Vec::new, |r| facts.branches(r));
        // The subtask's branches here: feature/KEY and feature/KEY-<suffix>, or another stem carrying the key. Every PR
        // of each stem, open or merged; a closed one that never merged is left out.
        let ours: Vec<String> = names
            .iter()
            .filter(|n| !Words::key_of(n, &[key.to_string()]).is_empty())
            .cloned()
            .collect();
        let own_stem = format!("feature/{key}");
        let side_stems: BTreeSet<String> = ours
            .iter()
            .map(|n| Words::branch_stem(n, key))
            .filter(|s| *s != own_stem)
            .collect();
        let stems: Vec<String> = std::iter::once(own_stem.clone())
            .chain(side_stems)
            .collect();
        let mut by_number: BTreeMap<u64, GhPr> = BTreeMap::new();
        if repo.is_some() {
            for stem in &stems {
                for p in facts.prs_for(at, stem) {
                    by_number.insert(p.number, p);
                }
            }
        }
        let found: Vec<GhPr> = by_number
            .into_values()
            .filter(|p| p.state == "OPEN" || p.state == "MERGED")
            .collect();
        // Its own branch: a stem that exists or had a PR (feature/KEY first), else the first PR's, else the oldest branch
        let heads: BTreeSet<&str> = ours
            .iter()
            .map(String::as_str)
            .chain(found.iter().map(|p| p.head.as_str()))
            .collect();
        let branch = stems
            .iter()
            .find(|b| heads.contains(b.as_str()))
            .cloned()
            .or_else(|| found.first().map(|p| p.head.clone()))
            .or_else(|| ours.last().cloned())
            .unwrap_or(own_stem);
        let has_branch = names.contains(&branch);
        Branches {
            branch,
            has_branch,
            found,
        }
    }
}

/// The PRs of a row: its own PR, the follow-ups, their reviews and CI.
pub(super) struct Prs<'a> {
    pub(super) own: Option<&'a GhPr>,
    pub(super) others: Vec<&'a GhPr>,
    pub(super) info: BTreeMap<u64, Review>,
    pub(super) follows: Vec<Follow>,
    pub(super) main_ci: Option<Ci>,
    pub(super) main_status: Option<(String, Tone, String)>,
}

impl<'a> Prs<'a> {
    pub(super) fn read(facts: &dyn Facts, at: &Path, found: &'a [GhPr], branch: &str) -> Prs<'a> {
        let own: Option<&GhPr> = found
            .iter()
            .filter(|p| p.head == branch)
            .max_by_key(|p| (p.state == "OPEN", p.number));
        let others: Vec<&GhPr> = found
            .iter()
            .filter(|p| own.is_none_or(|main| main.number != p.number))
            .collect();
        let info: BTreeMap<u64, Review> = found
            .iter()
            .filter(|p| p.state == "OPEN")
            .map(|p| (p.number, facts.pr_info(at, p)))
            .collect();
        let follows: Vec<Follow> = others
            .iter()
            .filter(|p| p.state == "OPEN")
            .map(|p| {
                let review = &info[&p.number];
                let ci = Ci::summary(&review.checks, &facts.runs(at, &p.head), Some(*p));
                let status = pr_status("OPEN", ci.as_ref(), review);
                Follow {
                    pr: (*p).clone(),
                    ci,
                    status,
                }
            })
            .collect();
        // The steps and the row's CI are the subtask's own PR's; a follow-up's CI shows only on its own PR line
        let open = own.filter(|p| p.state == "OPEN");
        let main_ci = open
            .and_then(|p| Ci::summary(&info[&p.number].checks, &facts.runs(at, branch), Some(p)));
        let main_status = open.map(|p| pr_status("OPEN", main_ci.as_ref(), &info[&p.number]));
        Prs {
            own,
            others,
            info,
            follows,
            main_ci,
            main_status,
        }
    }

    pub(super) fn merged(&self) -> bool {
        self.own.is_some_and(|p| p.state == "MERGED")
    }

    pub(super) fn main_open(&self) -> bool {
        self.own.is_some_and(|p| p.state == "OPEN")
    }

    /// The follow-up in the worst state.
    pub(super) fn worst(&self) -> Option<&Follow> {
        self.follows
            .iter()
            .fold(None::<&Follow>, |worst, f| match worst {
                Some(w) if severity(&f.status.0) >= severity(&w.status.0) => Some(w),
                _ => Some(f),
            })
    }

    /// The PR the row shows: its own while open, else the follow-up on `head`, else the worst.
    pub(super) fn live(&self, head: &str) -> Option<&GhPr> {
        if self.main_open() {
            return self.own;
        }
        let follow = self.follows.iter().find(|f| f.pr.head == head);
        follow.or(self.worst()).map(|f| &f.pr)
    }

    pub(super) fn nums(&self) -> String {
        self.follows
            .iter()
            .map(|f| format!("#{}", f.pr.number))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// ", follow-up #5 open" for one follow-up, ", follow-ups #5, #6 open" for more, "" for none.
    pub(super) fn follow_note(&self) -> String {
        match self.follows.len() {
            0 => String::new(),
            1 => format!(", follow-up {} open", self.nums()),
            _ => format!(", follow-ups {} open", self.nums()),
        }
    }

    pub(super) fn hand_over(&self) -> StepState {
        match (self.own, self.main_ci.as_ref().map(|c| c.state)) {
            (None, _) => StepState::Todo,
            (_, Some(CiState::Failed)) => StepState::Failed,
            (_, Some(CiState::Running)) => StepState::Now,
            _ => StepState::Done,
        }
    }

    /// Every PR of the row, its own first, with its CI, review and deploy.
    pub(super) fn list(&self, facts: &dyn Facts) -> Vec<Pr> {
        let mut cis: BTreeMap<u64, Option<Ci>> = self
            .follows
            .iter()
            .map(|f| (f.pr.number, f.ci.clone()))
            .collect();
        if let Some(p) = self.own.filter(|_| self.main_open()) {
            cis.insert(p.number, self.main_ci.clone());
        }
        let now = facts.now_ms();
        let prs: Vec<&GhPr> = self
            .own
            .into_iter()
            .chain(self.others.iter().copied())
            .collect();
        let pushes = deploy_runs(facts, &prs, now);
        prs.into_iter()
            .map(|p| {
                let rv = self.info.get(&p.number).cloned().unwrap_or_default();
                let ci = cis.get(&p.number).cloned().flatten();
                let runs = if followed(&p.state, &p.merged_at, now) {
                    pushes
                        .get(&format!("{} {}", host_repo(&p.url), p.base))
                        .and_then(Option::as_ref)
                } else {
                    None
                };
                let deploy = runs
                    .map(|runs| pr_state(&p.state, &p.merged_at, runs))
                    .filter(|d| d.state != "merged");
                let follow = self.own.is_none_or(|main| main.number != p.number);
                Pr::of(p, rv, ci, deploy, follow)
            })
            .collect()
    }
}

/// A merged PR's deploy run (checknews tells it): its repo's push runs on its base, asked once for each, while it
/// is followed
fn deploy_runs(facts: &dyn Facts, prs: &[&GhPr], now: i64) -> BTreeMap<String, Option<Vec<Run>>> {
    let mut pushes = BTreeMap::new();
    for p in prs
        .iter()
        .filter(|p| followed(&p.state, &p.merged_at, now) && !host_repo(&p.url).is_empty())
    {
        let place = format!("{} {}", host_repo(&p.url), p.base);
        pushes
            .entry(place)
            .or_insert_with(|| facts.push_runs(&host_repo(&p.url), &p.base));
    }
    pushes
}
