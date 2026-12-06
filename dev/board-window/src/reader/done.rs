use super::donegit::{in_lane, live_on_main, queue_commits, shown_at, sonar_words, Commit, Live};
use super::holds::{iso, PAUSE_ROWS, RUNNERS};
use super::items::Priority;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::worker::{tools_flight, LaneWorker};
use crate::room::plain;
use crate::runners::{APP_BUGS, APP_FEATURES};
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::Path;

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
    pub priority: Priority,
}

pub type LaneDone = Result<Vec<DoneRow>, String>;

pub struct Read {
    pub lanes: Vec<(&'static str, LaneDone)>,
    pub marks: Vec<(&'static str, Option<String>)>,
    pub sonar: Option<String>,
}

const TOOLS: &str = "tools";

pub(crate) fn name(key: &str) -> &'static str {
    if let Some(LaneWorker { row: lane, n }) = LaneWorker::of_key(key) {
        return LaneWorker::kept(format!("{} {n}", name(lane.1)));
    }
    match key {
        "queue" => APP_FEATURES,
        "bugs" => APP_BUGS,
        "testfix" => "Tests",
        "tools" => "Tools",
        _ => "Refactor",
    }
}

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
    let first = seen.split_whitespace().next().unwrap_or("");
    match first {
        "" => Ok(None),
        t => iso(t).map(Some).ok_or_else(|| bad(t)),
    }
}

fn item_of(
    kept: &mut Kept,
    repo: &Path,
    tools: &Path,
    id: &str,
    c: &Commit,
) -> (String, String, Priority) {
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
    let md = [
        json["id"].as_str().map(|id| format!("items/{id}.md")),
        json["content"][0].as_str().map(str::to_string),
    ]
    .into_iter()
    .flatten()
    .find_map(|p| {
        kept.read(&queue.join(&p))
            .or_else(|| shown_at(kept, repo, &c.queue, &p))
    });
    let size = json["size"].as_str().unwrap_or("").to_string();
    (
        md.unwrap_or_default().trim().to_string(),
        size,
        priority_of(&json),
    )
}

fn priority_of(json: &Value) -> Priority {
    json["priority"]
        .as_str()
        .and_then(Priority::of_word)
        .unwrap_or(if json["vip"] == true {
            Priority::High
        } else {
            Priority::Medium
        })
}

fn live_in_flight(kept: &mut Kept, state: &Path) -> Option<String> {
    let r = super::tools::record(kept, state, &tools_flight(1)).ok()??;
    (r.stage == super::stages::StageName::Live).then(|| plain(&r.item))
}

struct OnMain<'a> {
    live: &'a [Live],
    titled: HashMap<String, &'a Live>,
}

impl<'a> OnMain<'a> {
    fn of(live: &'a [Live]) -> Self {
        let mut titled = HashMap::new();
        for l in live {
            titled.entry(plain(&l.subject)).or_insert(l);
        }
        OnMain { live, titled }
    }

    fn find(&self, c: &Commit) -> Option<&'a Live> {
        let by_sha = self
            .live
            .iter()
            .find(|l| !c.sha.is_empty() && l.sha.starts_with(&c.sha));
        by_sha.or_else(|| self.titled.get(&plain(&c.title)).copied())
    }
}

fn shown(c: &Commit, main: Option<&OnMain>) -> Option<(jiff::Timestamp, String)> {
    let Some(main) = main else {
        return Some((c.at, c.sha.clone()));
    };
    let found = main.find(c)?;
    Some((found.at, found.sha.chars().take(7).collect()))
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
        priority: Priority::default(),
    }
}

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
    let on_main = live
        .as_ref()
        .map(|l| l.as_deref().map(OnMain::of).map_err(Error::again));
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
            let main = match (*key == TOOLS, &on_main) {
                (false, Some(m)) => Some(m.as_ref().map_err(Error::again)?),
                _ => None,
            };
            let mut rows = vec![];
            for c in commits.iter().filter(|c| in_lane(&c.file, id)) {
                let Some((at, sha)) = shown(c, main) else {
                    continue;
                };
                let in_flight =
                    *key == TOOLS && flight.as_deref() == Some(plain(&c.title).as_str());
                if !in_flight && seen.is_none_or(|s| at >= s) {
                    rows.push((at, sha, c));
                }
            }
            rows.sort_by_key(|r| Reverse(r.0));
            let mut pushed = HashSet::new();
            rows.retain(|(_, sha, c)| {
                sha.is_empty() || pushed.insert((plain(&c.title), sha.clone()))
            });
            Ok(rows
                .into_iter()
                .map(|(at, sha, c)| {
                    let (md, size, priority) = item_of(kept, &repo, tools, id, c);
                    DoneRow {
                        md,
                        size,
                        priority,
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
