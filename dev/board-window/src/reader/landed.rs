// Items that ended outside the bug runner (the maintainer, 2026-10-17, on four Errors lines still saying "queued": "bug
// queued where?"): a fix landed by hand or from the cloud is a commit on origin/main whose subject is the item's title,
// or, under another title, whose message names the item's error record ("Error 1247a2c96ec2": the maintainer,
// 2026-10-19, "are these always here?"): fixed in the first release tag that holds it, or fixed and not released yet.
// An item still queued but gone from every item folder, by title and by record, was dropped. The git calls run on the
// slow thread beside `git fetch` (slow.rs), kept until a ref moves (donegit.rs), and write state/.progress-landed.json;
// the reader takes that file and the item files. It was devboard/hooks/reader/landed.ts (the follow rule is in errors.rs).
use super::donegit::{kept_git, MAIN};
use super::errors::{key, Status};
use super::items::{self, dots_off};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;

/// The file in state/ where the slow thread keeps what landed on main
pub const FILE: &str = ".progress-landed.json";

/// A followed title: when it was taken (seconds, to the minute), the error records it came from, and whether it is still
/// only queued
pub struct Open {
    pub taken: i64,
    pub ids: Vec<String>,
    pub queued: bool,
}

/// What the commits and the item files say: for each followed title its end (fixed in a tag, fixed and not released yet, or
/// dropped; the ones still going are not in the map), and why a dropped item could not be told, when it could not
pub struct Landed {
    pub ended: BTreeMap<String, Status>,
    pub bad: Vec<String>,
}

/// What names the record `id` as a whole hex word ("Error 1247a2c96ec2", not a longer id); built once for all the text it meets
fn id_regex(id: &str) -> Option<Regex> {
    Regex::new(&format!("(^|[^0-9a-f]){}([^0-9a-f]|$)", regex::escape(id))).ok()
}

/// The first release tag (v<digit>…) that holds the commit, by the tags' dates. A tag found never changes (a later tag is a later
/// one), so it is kept by the commit; a commit no tag holds yet is asked again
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

/// Which of `titles` landed on origin/main, and in which release tag when one holds the commit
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

/// Runs the git calls of `landed` (on the slow thread beside `git fetch`) and keeps the answer in state/.progress-landed.json
pub fn keep(kept: &mut Kept, tools: &Path) {
    let titles = super::errors::open_in_store(kept, tools);
    if titles.is_empty() && !DevHome::of(&tools).join("state").join(FILE).exists() {
        return;
    }
    let got = on_main(kept, tools, &titles).map_err(|why| why.to_string());
    if let Ok(json) = serde_json::to_string(&got) {
        crate::slow::keep(tools, FILE, &json);
    }
}

/// The ends of the followed titles, from state/.progress-landed.json (written by slow.rs) and the item files. A git call that
/// failed on the slow thread is the reason: with no word of main, an item gone from the folders may be a fix as well as a drop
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
    let mut found = match kept.read(&DevHome::of(&tools).join("state").join(FILE)) {
        None => BTreeMap::new(),
        Some(text) => {
            let got: Result<BTreeMap<String, Status>, String> = serde_json::from_str(&text)
                .map_err(|e| Error::Unread(format!("state/{FILE} is not JSON: {e}")))?;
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

/// The text of every item file there is: each lane's queued and parked items (title and text)
fn item_texts(kept: &mut Kept, tools: &Path) -> Result<String, Error> {
    let mut texts = vec![];
    let queue = DevHome::of(&tools).join("queue");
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

/// A title as a pattern: its words with any spaces between them, its closing full stops off
fn title_pattern(title: &str) -> Option<Regex> {
    let words: Vec<String> = dots_off(title.trim())
        .split_whitespace()
        .map(regex::escape)
        .collect();
    Regex::new(&words.join(r"\s+")).ok()
}

/// The queued titles no item file holds, by title or by error record. Item files that cannot be read could hold one: then
/// none is told dropped, and why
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
