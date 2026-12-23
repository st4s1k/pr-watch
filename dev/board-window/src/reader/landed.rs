use super::donegit::{kept_git, MAIN};
use super::errors::{key, Status};
use super::items::{self, dots_off};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = ".progress-landed.json";

pub struct Open {
    pub taken: i64,
    pub ids: Vec<String>,
    pub queued: bool,
}

pub struct Landed {
    pub ended: BTreeMap<String, Status>,
    pub bad: Vec<String>,
}

fn id_regex(id: &str) -> Option<Regex> {
    Regex::new(&format!("(^|[^0-9a-f]){}([^0-9a-f]|$)", regex::escape(id))).ok()
}

fn first_tag(kept: &mut Kept, repo: &Path, sha: &str) -> Result<Option<String>, Error> {
    if let Some(tag) = kept.tags.get(sha) {
        return Ok(Some(tag.clone()));
    }
    let tags = kept_git(
        kept,
        repo,
        MAIN,
        &["tag", "--contains", sha, "--sort=creatordate"],
        "git tag",
    )?;
    let first = tags
        .lines()
        .find(|t| {
            t.strip_prefix('v')
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        })
        .map(String::from);
    if let Some(tag) = &first {
        kept.tags.insert(sha.to_string(), tag.clone());
    }
    Ok(first)
}

fn on_main(
    kept: &mut Kept,
    tools: &Path,
    titles: &BTreeMap<String, Open>,
) -> Result<BTreeMap<String, Status>, Error> {
    let mut found = BTreeMap::new();
    let Some(first) = titles.values().map(|o| o.taken).min() else {
        return Ok(found);
    };
    let repo = tools.parent().unwrap_or(tools);
    let since = jiff::Timestamp::from_second(first)?;
    let log = kept_git(
        kept,
        repo,
        MAIN,
        &[
            "log",
            "origin/main",
            &format!("--since={since}"),
            "--format=%H%x1f%ct%x1f%s%x1f%b%x1e",
        ],
        "git log of main",
    )?;
    let named: Vec<Vec<Regex>> = titles
        .values()
        .map(|o| o.ids.iter().filter_map(|id| id_regex(id)).collect())
        .collect();
    for commit in log.split('\x1e') {
        let mut part = commit.trim().split('\x1f');
        let (sha, ct, subject, body) = (
            part.next().unwrap_or(""),
            part.next().unwrap_or(""),
            part.next().unwrap_or(""),
            part.next().unwrap_or(""),
        );
        if sha.is_empty() || subject.is_empty() {
            continue;
        }
        let at: i64 = ct.parse().unwrap_or(0);
        let message = format!("{subject}\n{body}");
        for ((title, open), ids) in titles.iter().zip(&named) {
            if found.contains_key(title) || at < open.taken {
                continue;
            }
            if key(subject) == *title || ids.iter().any(|re| re.is_match(&message)) {
                found.insert(
                    title.clone(),
                    first_tag(kept, repo, sha)?.map_or(Status::Unreleased, Status::Fixed),
                );
            }
        }
    }
    Ok(found)
}

pub fn keep(kept: &mut Kept, tools: &Path) {
    let titles = super::errors::open_in_store(kept, tools);
    if titles.is_empty() && !DevHome::of(tools).join("state").join(FILE).exists() {
        return;
    }
    let got = on_main(kept, tools, &titles).map_err(|why| why.to_string());
    if let Ok(json) = serde_json::to_string(&got) {
        crate::slow::keep(tools, FILE, &json);
    }
}

pub fn landed(
    kept: &mut Kept,
    tools: &Path,
    titles: &BTreeMap<String, Open>,
) -> Result<Landed, Error> {
    if titles.is_empty() {
        return Ok(Landed {
            ended: BTreeMap::new(),
            bad: vec![],
        });
    }
    let label = format!("state/{FILE}");
    let mut found = match kept.there(&DevHome::of(tools).join("state").join(FILE), &label)? {
        None => BTreeMap::new(),
        Some(text) => {
            let got: Result<BTreeMap<String, Status>, String> = serde_json::from_str(&text)
                .map_err(|e| Error::Unread(format!("{label} is not JSON: {e}")))?;
            got.map_err(Error::Failed)?
        }
    };
    found.retain(|title, _| titles.contains_key(title));
    let queued: Vec<(&String, &Open)> = titles
        .iter()
        .filter(|(t, o)| o.queued && !found.contains_key(*t))
        .collect();
    let mut bad = vec![];
    match gone(kept, tools, &queued) {
        Ok(titles) => titles.into_iter().for_each(|title| {
            found.insert(title, Status::Dropped);
        }),
        Err(why) => bad.push(why.to_string()),
    }
    Ok(Landed { ended: found, bad })
}

fn item_texts(kept: &mut Kept, tools: &Path) -> Result<String, Error> {
    let mut texts = vec![];
    let queue = DevHome::of(tools).join("queue");
    for (dir, _) in items::lanes() {
        for sub in [dir.to_string(), format!("parked/{dir}")] {
            let listed = items::folder(kept, &queue, &sub);
            if let Some(why) = listed.bad.first() {
                return Err(Error::Unread(format!(
                    "an item file cannot be read, so a dropped item cannot be told: {why}"
                )));
            }
            texts.extend(
                listed
                    .rows
                    .iter()
                    .map(|(item, md, _)| format!("{}\n{md}", item.title)),
            );
        }
    }
    Ok(texts.join("\n"))
}

fn title_pattern(title: &str) -> Option<Regex> {
    let words: Vec<String> = dots_off(title.trim())
        .split_whitespace()
        .map(regex::escape)
        .collect();
    Regex::new(&words.join(r"\s+")).ok()
}

fn gone(kept: &mut Kept, tools: &Path, queued: &[(&String, &Open)]) -> Result<Vec<String>, Error> {
    if queued.is_empty() {
        return Ok(vec![]);
    }
    let all = item_texts(kept, tools)?;
    let named = |open: &Open| {
        open.ids
            .iter()
            .filter_map(|id| id_regex(id))
            .any(|re| re.is_match(&all))
    };
    Ok(queued
        .iter()
        .filter(|(title, open)| {
            !title_pattern(title).is_some_and(|re| re.is_match(&all)) && !named(open)
        })
        .map(|(title, _)| (*title).clone())
        .collect())
}
