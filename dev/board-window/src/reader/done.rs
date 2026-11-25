// Every lane's Done, read from the queue branch (the item "The devboard reads every lane's Done itself in Rust", the
// read in Rust, part 1; the maintainer, 2026-10-30: "done is never cleared automatically"): each item and part
// finished since the lane's last Mark all seen, from the "done: <title> (<sha>)" and "part: <title> (<sha>)" commits,
// one path for all five lanes. An app lane's item shows once a release carried it live (found on main by its sha, else
// its title). One push of one item is one row, however many commits name it. Only Mark all seen empties it: the lane's
// file keeps the time. A read that fails is an Err with its reason, drawn in red (donegit.rs holds the git calls).
use super::donegit::{git, in_lane, live_on_main, queue_commits, sonar_words, Commit, Live};
use super::holds::{iso, PAUSE_ROWS, RUNNERS};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::builder::LaneBuilder;
use crate::room::plain;
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::Path;

/// One finished item or part: its time ("10-24 15:30", this Mac's), title, commit, Sonar word, text, size (S, M, L or XL) and
/// whether it was built first as a VIP ("" and false when none)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DoneRow {
    pub day: String,
    pub title: String,
    pub sha: String,
    #[serde(default)]
    pub sonar: String,
    #[serde(default)]
    pub md: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub vip: bool,
}

/// A lane's Done rows, newest first, or why they could not be read
pub type LaneDone = Result<Vec<DoneRow>, String>;

/// What the read made: each lane's Done (keyed as the read keys its lanes) and why the Sonar words are missing, if so
pub struct Read {
    pub lanes: Vec<(&'static str, LaneDone)>,
    /// Each lane's Mark all seen as "2026-11-19 14:05" (this Mac's time): None when never marked or not readable
    pub marks: Vec<(&'static str, Option<String>)>,
    pub sonar: Option<String>,
}

const TOOLS: &str = "tools";

/// A lane's name in the words of a red line
pub(crate) fn name(key: &str) -> &'static str {
    if let Some(LaneBuilder { row: lane, n }) = LaneBuilder::of_key(key) {
        return LaneBuilder::kept(format!("{} {n}", name(lane.1))); // "Refactor 2"
    }
    match key {
        "queue" => "Features",
        "bugs" => "Bugs",
        "testfix" => "Tests",
        "tools" => "Tools",
        _ => "Refactor",
    }
}

/// The lines for the header's "N not read": each failed lane's, then the Sonar words'
pub fn unread(read: &Read) -> Vec<String> {
    let lanes = read
        .lanes
        .iter()
        .filter_map(|(key, d)| Some(format!("{}'s Done: {}", name(key), d.as_ref().err()?)));
    lanes
        .chain(
            read.sonar
                .iter()
                .map(|why| format!("Done's Sonar words: {why}")),
        )
        .collect()
}

/// When the lane's Mark all seen was last pressed: None when never; the reason when its file does not say a time
fn mark(
    kept: &mut Kept,
    state: &Path,
    moved: bool,
    id: &str,
    key: &str,
) -> Result<Option<jiff::Timestamp>, Error> {
    let file = format!("lane-{}.json", if moved { id } else { key });
    let Some(text) = kept.read(&state.join(file)) else {
        return Ok(None);
    };
    let bad = |t: &str| {
        Error::Unread(format!(
            "Mark all seen's time does not read: \"{}\"",
            t.trim()
        ))
    };
    let json = serde_json::from_str::<Value>(&text).map_err(|_| bad(&text))?;
    let Some(seen) = json.get("doneSeen").and_then(Value::as_str) else {
        return Ok(None);
    };
    let first = seen.split_whitespace().next().unwrap_or(""); // an old mark has a release's sha after the time
    match first {
        "" => Ok(None),
        t => iso(t).map(Some).ok_or_else(|| bad(t)),
    }
}

/// A file of the queue commit `at`, as git has it: kept, as a commit never changes (a shipped item's files are gone from the disk)
fn shown_at(kept: &mut Kept, repo: &Path, at: &str, path: &str) -> Option<String> {
    let key = format!("{at}:{path}");
    if !kept.shown.contains_key(&key) {
        let text = git(repo, &["show", &key], "git show").ok();
        kept.shown.insert(key.clone(), text);
    }
    kept.shown[&key].clone()
}

/// The item a commit's .json file names, as (the text of its first content file, its size, whether it was a VIP), each ""
/// or false when none is found: from queue/ on the disk, else from the commit itself
fn item_of(
    kept: &mut Kept,
    repo: &Path,
    tools: &Path,
    id: &str,
    c: &Commit,
) -> (String, String, bool) {
    let queue = DevHome::of(tools).join("queue");
    let base = c.file.rsplit('/').next().unwrap_or(&c.file);
    let done = format!("done/{id}/{base}");
    let json = kept
        .json(&queue.join(&c.file))
        .or_else(|| kept.json(&queue.join(&done)))
        .or_else(|| {
            [&c.file, &done]
                .into_iter()
                .find_map(|p| serde_json::from_str(&shown_at(kept, repo, &c.queue, p)?).ok())
        });
    let Some(json) = json else {
        return Default::default();
    };
    let md = json["content"][0].as_str().and_then(|p| {
        kept.read(&queue.join(p))
            .or_else(|| shown_at(kept, repo, &c.queue, p))
    });
    let size = json["size"].as_str().unwrap_or("").to_string();
    (
        md.unwrap_or_default().trim().to_string(),
        size,
        json["vip"] == true,
    )
}

/// The item the tools runner has live and waits to restart for: In flight shows it, so Done leaves it out
fn live_in_flight(kept: &mut Kept, state: &Path) -> Option<String> {
    let r = super::tools::record(kept, state).ok()??;
    (r.stage == super::stages::StageName::Live).then(|| plain(&r.item))
}

/// The time a commit counts from, and the commit to show: an app item's, once a release carried it live (None while it
/// waits), with main's commit: by the sha it names, else by its title (a push that rebased the commit gave it a new
/// sha); the tools runner's own when it was done
fn shown(c: &Commit, live: Option<&[Live]>) -> Option<(jiff::Timestamp, String)> {
    let Some(live) = live else {
        return Some((c.at, c.sha.clone()));
    };
    let by_sha = live
        .iter()
        .find(|l| !c.sha.is_empty() && l.sha.starts_with(&c.sha));
    let found = by_sha.or_else(|| live.iter().find(|l| plain(&l.subject) == plain(&c.title)))?;
    Some((c.at.max(found.at), found.sha.chars().take(7).collect()))
}

fn row(at: jiff::Timestamp, sha: String, c: &Commit) -> DoneRow {
    let day = at
        .to_zoned(jiff::tz::TimeZone::system())
        .strftime("%m-%d %H:%M")
        .to_string();
    DoneRow {
        day,
        title: plain(&c.title),
        sha,
        sonar: String::new(),
        md: String::new(),
        size: String::new(),
        vip: false,
    }
}

/// Each lane's Done: the five lanes, keyed queue, bugs, testfix, tools, refactor
pub fn read(kept: &mut Kept, tools: &Path) -> Read {
    let (state, repo) = (DevHome::of(tools).join("state"), tools.join(".."));
    let moved = kept.read(&state.join(".lane-ids")).is_some();
    let all = queue_commits(kept, &repo);
    let oldest_app = all.as_ref().ok().and_then(|cs| {
        cs.iter()
            .filter(|c| !in_lane(&c.file, TOOLS))
            .map(|c| c.at)
            .min()
    });
    let live =
        oldest_app.map(|at| live_on_main(kept, &repo, at - jiff::SignedDuration::from_hours(24)));
    let flight = live_in_flight(kept, &state);
    let mut out = vec![];
    let mut marks = vec![];
    for (id, key) in &PAUSE_ROWS[..RUNNERS] {
        let at = mark(kept, &state, moved, id, key).ok().flatten();
        marks.push((
            *key,
            at.map(|t| {
                t.to_zoned(jiff::tz::TimeZone::system())
                    .strftime("%Y-%m-%d %H:%M")
                    .to_string()
            }),
        ));
        let done = all.as_ref().map_err(Error::again).and_then(|commits| {
            let seen = mark(kept, &state, moved, id, key)?;
            let live = match (*key == TOOLS, &live) {
                (false, Some(l)) => Some(l.as_deref().map_err(Error::again)?),
                _ => None,
            };
            let mut rows = vec![];
            for c in commits.iter().filter(|c| in_lane(&c.file, id)) {
                let Some((at, sha)) = shown(c, live) else {
                    continue;
                };
                let in_flight =
                    *key == TOOLS && flight.as_deref() == Some(plain(&c.title).as_str());
                if !in_flight && seen.is_none_or(|s| at >= s) {
                    rows.push((at, sha, c));
                }
            }
            rows.sort_by_key(|r| Reverse(r.0)); // newest first, equal times as git gave them
                                                // one push of one item is one row: the newest commit that names it (its done mark). A part that names no
                                                // commit finds main's commit by the item's title, the same one the done mark names by its sha
            let mut pushed = HashSet::new();
            rows.retain(|(_, sha, c)| {
                sha.is_empty() || pushed.insert((plain(&c.title), sha.clone()))
            });
            Ok(rows
                .into_iter()
                .map(|(at, sha, c)| {
                    let (md, size, vip) = item_of(kept, &repo, tools, id, c);
                    DoneRow {
                        md,
                        size,
                        vip,
                        ..row(at, sha, c)
                    }
                })
                .collect())
        });
        out.push((*key, done.map_err(|why| why.to_string())));
    }
    let sonar = with_sonar(kept, &repo, &mut out);
    Read {
        lanes: out,
        marks,
        sonar,
    }
}

/// Puts each row's Sonar word on it, one git call for all; why it failed when it did
fn with_sonar(
    kept: &mut Kept,
    repo: &Path,
    lanes: &mut [(&'static str, LaneDone)],
) -> Option<String> {
    let mut shas: Vec<String> = lanes
        .iter()
        .filter_map(|(_, d)| d.as_ref().ok())
        .flatten()
        .map(|r| r.sha.clone())
        .collect();
    shas.retain(|s| !s.is_empty());
    shas.sort_unstable();
    shas.dedup();
    if shas.is_empty() {
        return None;
    }
    let words = match sonar_words(
        kept,
        repo,
        &shas.iter().map(String::as_str).collect::<Vec<_>>(),
    ) {
        Ok(w) => w,
        Err(why) => return Some(why.to_string()),
    };
    for row in lanes
        .iter_mut()
        .filter_map(|(_, d)| d.as_mut().ok())
        .flatten()
    {
        if let Some((_, word)) = words.iter().find(|(sha, _)| *sha == row.sha) {
            row.sonar = word.clone();
        }
    }
    None
}
