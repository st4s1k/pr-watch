use std::collections::HashMap;

use prw_core::githost::{Compared, Keyed};
use prw_core::HostError;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::{PrKey, PrNumber};

use crate::compare::KeptCompare;
use crate::picture::Picture;
use crate::Error;

const NOT_CI: &str = "stale main";

pub struct ComparePlan {
    pub index: usize,
    pub key: String,
    pub base: CommitSha,
    pub head: String,
    pub before: Option<KeptCompare>,
}

impl ComparePlan {
    pub fn keep_before(&self, pic: &mut Picture) {
        if let Some(before) = &self.before {
            before.put_on(pic);
        }
    }
}

pub struct BehindRule;

impl BehindRule {
    pub fn open(pic: &Picture) -> bool {
        !pic.merged && !pic.closed
    }

    pub fn wanted(pic: &Picture) -> bool {
        pic.mine
            && Self::open(pic)
            && pic
                .stale_main
                .as_ref()
                .is_none_or(|stale| stale.state == "red")
    }

    pub fn number_of(key: &str) -> PrNumber {
        key.parse::<PrKey>()
            .map_or(PrNumber::default(), |pr| pr.number())
    }

    pub fn fill_missing(pictures: &mut [Picture], ran: &[Vec<String>]) {
        let found: Vec<Vec<String>> = pictures
            .iter()
            .enumerate()
            .map(|(at, pic)| {
                if !(pic.mine && Self::open(pic) && pic.merge_state == "BLOCKED") {
                    return Vec::new();
                }
                let mut names: Vec<String> = Vec::new();
                for (other, theirs) in pictures.iter().zip(ran) {
                    if other.key == pic.key || other.base != pic.base || !Self::open(other) {
                        continue;
                    }
                    for name in theirs {
                        let new = !ran[at].contains(name)
                            && !name.eq_ignore_ascii_case(NOT_CI)
                            && !names.contains(name);
                        if new {
                            names.push(name.clone());
                        }
                    }
                }
                names
            })
            .collect();
        for (pic, names) in pictures.iter_mut().zip(found) {
            pic.missing_checks = names;
        }
    }

    pub fn sibling_tip(pictures: &[Picture], above: &Picture) -> Option<(CommitSha, PrNumber)> {
        pictures
            .iter()
            .find(|pic| pic.is_below(above))
            .and_then(|pic| {
                pic.head
                    .clone()
                    .map(|head| (head, Self::number_of(&pic.key)))
            })
    }

    pub fn missing_base_names(
        pictures: &[Picture],
        siblings: &[Option<(CommitSha, PrNumber)>],
        main_tip: Option<(&str, &CommitSha)>,
    ) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for (pic, sibling) in pictures.iter().zip(siblings) {
            let covered_by_batch = main_tip.is_some_and(|(base, _)| pic.base == base);
            if Self::wanted(pic)
                && sibling.is_none()
                && !covered_by_batch
                && !names.contains(&pic.base)
            {
                names.push(pic.base.clone());
            }
        }
        names
    }

    pub fn tip_of(
        tips: &Result<Vec<Keyed<String, CommitSha>>, Error>,
        pic: &Picture,
        logs: &mut Vec<String>,
    ) -> Option<CommitSha> {
        let found = match tips {
            Ok(all) => all.iter().find(|one| one.key == pic.base)?,
            Err(error) => {
                if let Error::NoJson { why, .. } = error {
                    logs.push(Self::cut_line(&pic.key, "tip", why));
                }
                return None;
            }
        };
        match &found.result {
            Ok(sha) => sha.clone(),
            Err(error) => {
                if let HostError::Garbled { why, .. } = error {
                    logs.push(Self::cut_line(&pic.key, "tip", why));
                }
                None
            }
        }
    }

    pub fn plan_compares(
        pictures: &mut [Picture],
        siblings: Vec<Option<(CommitSha, PrNumber)>>,
        main_tip: Option<(&str, &CommitSha)>,
        tips: &Result<Vec<Keyed<String, CommitSha>>, Error>,
        kept: Option<&HashMap<String, KeptCompare>>,
    ) -> (Vec<ComparePlan>, Vec<String>) {
        let mut plans = Vec::new();
        let mut logs = Vec::new();
        for (at, sibling) in siblings.into_iter().enumerate() {
            if !Self::wanted(&pictures[at]) {
                continue;
            }
            let tip = match sibling {
                Some((sha, _)) => Some(sha),
                None => main_tip
                    .filter(|(base, _)| pictures[at].base == *base)
                    .map(|(_, sha)| sha.clone())
                    .or_else(|| Self::tip_of(tips, &pictures[at], &mut logs)),
            };
            let Some(tip) = tip else {
                continue;
            };
            let pic = &mut pictures[at];
            pic.tip = Some(tip.short());
            let before = kept.and_then(|all| all.get(&pic.key));
            if let Some(hit) = before.filter(|kept| kept.answers(&tip, pic.head.as_ref())) {
                hit.put_on(pic);
                continue;
            }
            plans.push(ComparePlan {
                index: at,
                key: format!("{} compare", pic.key),
                base: tip,
                head: pic.head_str().to_string(),
                before: before
                    .filter(|kept| kept.of_head(pic.head.as_ref()))
                    .cloned(),
            });
        }
        (plans, logs)
    }

    pub fn apply_compared(
        pictures: &mut [Picture],
        plans: &[ComparePlan],
        results: &[Result<Compared, Error>],
    ) -> Vec<String> {
        let mut logs = Vec::new();
        for (plan, result) in plans.iter().zip(results) {
            let pic = &mut pictures[plan.index];
            match result {
                Ok(found) => {
                    if let Some(head) = &pic.head {
                        pic.compared = Some(KeptCompare::read(&plan.base, head, found));
                    }
                    pic.behind_by = found.behind;
                    pic.forked = Some(found.base.short());
                }
                Err(Error::NoJson { why, .. }) => {
                    logs.push(Self::cut_line(&pic.key, "compare", why));
                }
                Err(Error::TimedOut { .. } | Error::Failed { .. } | Error::Panicked) => {
                    plan.keep_before(pic);
                }
            }
        }
        logs
    }

    fn cut_line(key: &str, what: &str, why: &serde_json::Error) -> String {
        format!("{key}: GitHub's {what} is cut ({why})")
    }
}

#[cfg(test)]
#[path = "tests/behind.rs"]
mod tests;
