use crate::answer::Pull;
use crate::picture::Picture;
use crate::Error;
use prw_core::log;
use prw_types::prkey::PrKey;
use serde::Deserialize;

use super::ask::Ask;

const NOT_CI: &str = "stale main";

pub(super) struct Behind {
    pictures: Vec<Picture>,
}

impl Behind {
    pub fn of(pictures: Vec<Picture>) -> Behind {
        Behind { pictures }
    }

    pub fn ran(pull: &Pull) -> Vec<String> {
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

    fn sibling_tip(&self, base: &str) -> Option<(prw_types::CommitSha, prw_types::PrNumber)> {
        self.pictures
            .iter()
            .find(|pic| open(pic) && pic.branch == base)
            .and_then(|pic| pic.head.clone().map(|head| (head, number_of(&pic.key))))
    }

    pub fn fill_tips(&mut self, ask: &mut impl FnMut(String, Ask) -> Result<String, Error>) {
        for at in 0..self.pictures.len() {
            let sibling = self.sibling_tip(&self.pictures[at].base);
            self.pictures[at].base_pr = sibling
                .as_ref()
                .map_or(prw_types::PrNumber::default(), |(_, number)| *number);
            if !wanted(&self.pictures[at]) {
                continue;
            }
            let theirs = sibling.map(|(sha, _)| sha);
            let Some(tip) = Self::base_tip(&self.pictures[at], theirs, ask) else {
                continue;
            };
            let compared = Self::compare(&self.pictures[at], &tip, ask);
            let pic = &mut self.pictures[at];
            pic.tip = Some(tip.short());
            if let Some(counts) = compared {
                pic.behind_by = counts.0;
                pic.forked = Some(counts.1);
            }
        }
    }

    fn base_tip(
        pic: &Picture,
        sibling: Option<prw_types::CommitSha>,
        ask: &mut impl FnMut(String, Ask) -> Result<String, Error>,
    ) -> Option<prw_types::CommitSha> {
        if sibling.is_some() {
            return sibling;
        }
        let out = ask(format!("{} base", pic.base), Ask::Tip(pic.base.clone())).ok()?;
        whole(&pic.key, "tip", tip_of(&out))
    }

    fn compare(
        pic: &Picture,
        tip: &prw_types::CommitSha,
        ask: &mut impl FnMut(String, Ask) -> Result<String, Error>,
    ) -> Option<(u32, prw_types::CommitSha)> {
        let args = Ask::Compare {
            tip: tip.to_string(),
            head: pic.head_str().to_string(),
        };
        let out = ask(format!("{} compare", pic.key), args).ok()?;
        whole(&pic.key, "compare", compared(&out))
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

fn number_of(key: &str) -> prw_types::PrNumber {
    key.parse::<PrKey>()
        .map_or(prw_types::PrNumber::default(), |pr| pr.number())
}

fn whole<T>(key: &str, what: &str, read: Result<T, serde_json::Error>) -> Option<T> {
    read.inspect_err(|why| log::action(&format!("{key}: GitHub's {what} is cut ({why})")))
        .ok()
}

fn some_sha(sha: &str) -> Result<prw_types::CommitSha, serde_json::Error> {
    sha.parse().map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
struct Tip {
    sha: String,
}

fn tip_of(out: &str) -> Result<prw_types::CommitSha, serde_json::Error> {
    some_sha(&serde_json::from_str::<Tip>(out)?.sha)
}

#[derive(Deserialize)]
struct Compared {
    behind: u32,
    base: String,
}

fn compared(out: &str) -> Result<(u32, prw_types::CommitSha), serde_json::Error> {
    let read: Compared = serde_json::from_str(out)?;
    Ok((read.behind, some_sha(&read.base)?.short()))
}

#[cfg(test)]
#[path = "tests/behind.rs"]
mod tests;
