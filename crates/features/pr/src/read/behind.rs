use std::collections::HashMap;

use crate::compare::KeptCompare;
use crate::picture::Picture;
use crate::Error;
use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::Keyed;
use prw_core::log;
use prw_core::HostError;
use prw_types::commitsha::CommitSha;
use prw_types::prkey::{PrKey, PrNumber};

use super::ask::Ask;

const NOT_CI: &str = "stale main";

struct CompareTarget {
    base: CommitSha,
    head: String,
}

pub(super) struct Behind<'a> {
    pictures: Vec<Picture>,
    kept: Option<&'a HashMap<String, KeptCompare>>,
}

impl<'a> Behind<'a> {
    pub fn of(pictures: Vec<Picture>) -> Behind<'a> {
        Behind {
            pictures,
            kept: None,
        }
    }

    #[must_use]
    pub fn with_kept(mut self, kept: &'a HashMap<String, KeptCompare>) -> Self {
        self.kept = Some(kept);
        self
    }

    pub fn ran(pull: &RemotePr) -> Vec<String> {
        pull.contexts()
            .iter()
            .map(|context| context.name().trim())
            .filter(|name| !name.is_empty())
            .map(String::from)
            .collect()
    }

    pub fn fill_missing(&mut self, ran: &[Vec<String>]) {
        let pictures = &mut self.pictures;
        let found: Vec<Vec<String>> = pictures
            .iter()
            .enumerate()
            .map(|(at, pic)| {
                if !(pic.mine && open(pic) && pic.merge_state == "BLOCKED") {
                    return Vec::new();
                }
                let mut names: Vec<String> = Vec::new();
                for (other, theirs) in pictures.iter().zip(ran) {
                    if other.key == pic.key || other.base != pic.base || !open(other) {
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

    fn sibling_tip(&self, above: &Picture) -> Option<(CommitSha, PrNumber)> {
        self.pictures
            .iter()
            .find(|pic| pic.is_below(above))
            .and_then(|pic| pic.head.clone().map(|head| (head, number_of(&pic.key))))
    }

    pub fn fill_tips(&mut self, main_tip: Option<(&str, &CommitSha)>, ask: &mut Ask<'_>) {
        let _part = tracing::info_span!(
            target: "spans",
            "check.part",
            step = "github",
            part = "base_tips"
        )
        .entered();
        let siblings: Vec<Option<(CommitSha, PrNumber)>> = self
            .pictures
            .iter()
            .map(|pic| self.sibling_tip(pic))
            .collect();
        for (pic, sibling) in self.pictures.iter_mut().zip(&siblings) {
            pic.base_pr = sibling
                .as_ref()
                .map_or(PrNumber::default(), |(_, number)| *number);
        }
        let tips = self.base_tips(&siblings, main_tip, ask);
        let mut indices = Vec::new();
        let mut items = Vec::new();
        for (at, sibling) in siblings.into_iter().enumerate() {
            if !wanted(&self.pictures[at]) {
                continue;
            }
            let tip = match sibling {
                Some((sha, _)) => Some(sha),
                None => main_tip
                    .filter(|(base, _)| self.pictures[at].base == *base)
                    .map(|(_, sha)| sha.clone())
                    .or_else(|| tip_of(&tips, &self.pictures[at])),
            };
            let Some(tip) = tip else {
                continue;
            };
            let pic = &mut self.pictures[at];
            pic.tip = Some(tip.short());
            let kept = self
                .kept
                .and_then(|all| all.get(&pic.key))
                .filter(|kept| kept.answers(&tip, pic.head.as_ref()));
            if let Some(kept) = kept {
                kept.put_on(pic);
                continue;
            }
            indices.push(at);
            items.push((
                format!("{} compare", pic.key),
                CompareTarget {
                    base: tip,
                    head: pic.head_str().to_string(),
                },
            ));
        }
        let compared = ask.timed_many(&items, |host, repo, target, left| {
            host.behind(repo, target.base.as_str(), &target.head, left)
        });
        for ((at, (_, target)), result) in indices.into_iter().zip(&items).zip(compared) {
            let pic = &mut self.pictures[at];
            match result {
                Ok(found) => {
                    if let Some(head) = &pic.head {
                        pic.compared = Some(KeptCompare::read(&target.base, head, &found));
                    }
                    pic.behind_by = found.behind;
                    pic.forked = Some(found.base.short());
                }
                Err(Error::NoJson { why, .. }) => cut(&pic.key, "compare", &why),
                Err(_) => {}
            }
        }
    }

    fn base_tips(
        &self,
        siblings: &[Option<(CommitSha, PrNumber)>],
        main_tip: Option<(&str, &CommitSha)>,
        ask: &mut Ask<'_>,
    ) -> Result<Vec<Keyed<String, CommitSha>>, Error> {
        let mut names: Vec<String> = Vec::new();
        for (pic, sibling) in self.pictures.iter().zip(siblings) {
            let covered_by_batch = main_tip.is_some_and(|(base, _)| pic.base == base);
            if wanted(pic) && sibling.is_none() && !covered_by_batch && !names.contains(&pic.base) {
                names.push(pic.base.clone());
            }
        }
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let name = format!("{} base", names.join(", "));
        ask.timed(name, |host, repo, left| {
            host.branch_tips(repo, &names, left)
        })
    }

    pub fn into_pictures(self) -> Vec<Picture> {
        self.pictures
    }
}

fn open(pic: &Picture) -> bool {
    !pic.merged && !pic.closed
}

fn wanted(pic: &Picture) -> bool {
    pic.mine
        && open(pic)
        && pic
            .stale_main
            .as_ref()
            .is_none_or(|stale| stale.state == "red")
}

fn number_of(key: &str) -> PrNumber {
    key.parse::<PrKey>()
        .map_or(PrNumber::default(), |pr| pr.number())
}

fn tip_of(tips: &Result<Vec<Keyed<String, CommitSha>>, Error>, pic: &Picture) -> Option<CommitSha> {
    let found = match tips {
        Ok(all) => all.iter().find(|one| one.key == pic.base)?,
        Err(error) => {
            if let Error::NoJson { why, .. } = error {
                cut(&pic.key, "tip", why);
            }
            return None;
        }
    };
    match &found.result {
        Ok(sha) => sha.clone(),
        Err(error) => {
            if let HostError::Garbled { why, .. } = error {
                cut(&pic.key, "tip", why);
            }
            None
        }
    }
}

fn cut(key: &str, what: &str, why: &serde_json::Error) {
    log::action(&format!("{key}: GitHub's {what} is cut ({why})"));
}

#[cfg(test)]
#[path = "tests/behind.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/kept.rs"]
mod kept_tests;
