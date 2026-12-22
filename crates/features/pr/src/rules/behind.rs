use std::collections::HashMap;

use prw_core::githost::{Compared, Keyed};
use prw_core::HostError;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::{PrKey, PrNumber};

use crate::compare::KeptCompare;
use crate::picture::{Picture, StaleMain};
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

pub enum BaseTip {
    At(CommitSha),
    NoBranch,
    Unread,
}

pub struct BehindRule;

impl BehindRule {
    pub fn open(pic: &Picture) -> bool {
        !pic.merged && !pic.closed
    }

    pub fn wanted(pic: &Picture) -> bool {
        pic.mine && Self::open(pic) && pic.stale_main.as_ref().is_none_or(StaleMain::red)
    }

    pub fn number_of(key: &str) -> PrNumber {
        key.parse::<PrKey>()
            .map_or(PrNumber::default(), |pr| pr.number())
    }

    pub fn fill_missing(pictures: &mut [Picture], ran: &[Option<Vec<String>>]) {
        let found: Vec<Option<Vec<String>>> = pictures
            .iter()
            .zip(ran)
            .map(|(pic, own)| {
                if !(pic.mine && Self::open(pic) && pic.merge_state == "BLOCKED") {
                    return Some(Vec::new());
                }
                let own = own.as_ref()?;
                let mut names: Vec<String> = Vec::new();
                for (other, theirs) in pictures.iter().zip(ran) {
                    if other.key == pic.key || other.base != pic.base || !Self::open(other) {
                        continue;
                    }
                    for name in theirs.iter().flatten() {
                        let new = !own.contains(name)
                            && !name.eq_ignore_ascii_case(NOT_CI)
                            && !names.contains(name);
                        if new {
                            names.push(name.clone());
                        }
                    }
                }
                Some(names)
            })
            .collect();
        for (pic, names) in pictures.iter_mut().zip(found) {
            if let Some(names) = names {
                pic.missing_checks = names;
            }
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
    ) -> BaseTip {
        let found = match tips {
            Ok(all) => match all.iter().find(|one| one.key == pic.base) {
                Some(found) => found,
                None => return BaseTip::Unread,
            },
            Err(error) => {
                if let Error::NoJson { why, .. } = error {
                    logs.push(Self::cut_line(&pic.key, "tip", why));
                }
                return BaseTip::Unread;
            }
        };
        match &found.result {
            Ok(Some(sha)) => BaseTip::At(sha.clone()),
            Ok(None) => BaseTip::NoBranch,
            Err(error) => {
                if let HostError::Garbled { why, .. } = error {
                    logs.push(Self::cut_line(&pic.key, "tip", why));
                }
                BaseTip::Unread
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
            let pic = &mut pictures[at];
            if !Self::wanted(pic) {
                continue;
            }
            let last = kept.and_then(|all| all.get(&pic.key));
            let before = last.filter(|last| last.is_about(pic));
            let known = sibling.map(|(sha, _)| sha).or_else(|| {
                main_tip
                    .filter(|(base, _)| pic.base == *base)
                    .map(|(_, sha)| sha.clone())
            });
            let tip = match known.map_or_else(|| Self::tip_of(tips, pic, &mut logs), BaseTip::At) {
                BaseTip::At(tip) => tip,
                BaseTip::NoBranch => continue,
                BaseTip::Unread => {
                    pic.tip = None;
                    if let Some(before) = before {
                        before.put_on(pic);
                    }
                    continue;
                }
            };
            pic.tip = Some(tip.short());
            if let Some(hit) = last.filter(|last| last.answers(&tip, pic.head.as_ref())) {
                hit.put_on(pic);
                continue;
            }
            plans.push(ComparePlan {
                index: at,
                key: format!("{} compare", pic.key),
                base: tip,
                head: pic.head_str().to_string(),
                before: before.cloned(),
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
                        pic.compared = Some(KeptCompare::read(&plan.base, head, &pic.base, found));
                    }
                    pic.behind_by = found.behind;
                    pic.forked = Some(found.base.short());
                }
                Err(error) => {
                    if let Error::NoJson { why, .. } = error {
                        logs.push(Self::cut_line(&pic.key, "compare", why));
                    }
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
