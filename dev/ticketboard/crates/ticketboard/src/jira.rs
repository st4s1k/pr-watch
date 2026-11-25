//! The Jira card's facts: the story, its subtasks and the tickets they link to, each with status, assignee ("you"),
//! where it hangs in the tree and Jira's words for the link, a linked one's PRs in any repo (linked.rs); and what
//! others changed since the board's "seen" for that ticket (the person presses "mark read"), else since the story's last
//! Jira sync. Read only.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::thread;

use serde_json::{json, Value};

use crate::clock;
use crate::config::Config;
use crate::counts;
use crate::facts::{text, Facts, JiraEvent, JiraIssue};
use crate::jirasync;
use crate::linked::{linked_prs, LinkedPr};
use crate::locate::Story;
use crate::model::Tone;
use crate::news;
use crate::real::Real;
use crate::words::CLOSED;
use crate::Error;

/// A Jira time as milliseconds since 1970; none for any other text.
fn ms(text: &str) -> Option<i64> {
    clock::jira_time(text).map(|secs| secs * 1000)
}

/// How many tickets' news are read at once.
const AT_ONCE: usize = 6;
/// The most linked tickets on the card.
const MOST_LINKED: usize = 12;
/// The most news lines shown; `new` counts all.
const MOST_NEWS: usize = 30;
/// Changes of one field by one person this close are one change.
const CHAIN_MS: i64 = 10 * 60 * 1000;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// One ticket's changes, oldest first, with each run of one field changed by one person within 10 minutes as one change
/// from the first value to the last (Closed → Reopened → In Progress → Pending is Closed → Pending).
pub fn chains(events: &[JiraEvent]) -> Vec<JiraEvent> {
    let mut out: Vec<JiraEvent> = Vec::new();
    for e in events {
        if let Some(last) = out.last_mut() {
            let (a, b) = (ms(&e.at), ms(&last.at));
            let close = matches!((a, b), (Some(a), Some(b)) if a - b <= CHAIN_MS);
            if close
                && e.kind == "change"
                && last.kind == "change"
                && e.who == last.who
                && e.field == last.field
            {
                last.to.clone_from(&e.to);
                last.at.clone_from(&e.at);
                last.via.push(e.from.clone());
                continue;
            }
        }
        out.push(JiraEvent {
            via: Vec::new(),
            ..e.clone()
        });
    }
    out
}

/// A change in a few plain words: "assigned to you", "status: Closed → Pending", "description changed".
pub fn wording(e: &JiraEvent) -> String {
    if e.kind == "comment" {
        return format!("comment: {}", e.what);
    }
    if e.whole() {
        return format!("{} changed", e.field);
    }
    if e.field == "assignee" {
        return match e.to.is_empty() {
            true => "unassigned".into(),
            false => format!("assigned to {}", e.to),
        };
    }
    let mut path = vec![e.from.as_str()];
    if e.from == e.to {
        path.extend(e.via.iter().map(String::as_str)); // there and back: every stop
    }
    path.push(&e.to);
    let stops: Vec<&str> = path
        .iter()
        .map(|x| if x.is_empty() { "-" } else { x })
        .collect();
    format!("{}: {}", e.field, stops.join(" → "))
}

/// The text of a node of Atlassian's document format, a paragraph or a hard break ending a line.
fn walk(node: &Value, parts: &mut String) {
    if let Some(list) = node.as_array() {
        list.iter().for_each(|n| walk(n, parts));
        return;
    }
    if !node.is_object() {
        return;
    }
    let kind = node["type"].as_str().unwrap_or_default();
    if kind == "text" {
        parts.push_str(node["text"].as_str().unwrap_or_default());
    } else if (kind == "hardBreak" || kind == "paragraph")
        && !parts.is_empty()
        && !parts.ends_with('\n')
    {
        parts.push('\n');
    }
    walk(&node["content"], parts);
}

/// A Jira comment body (Atlassian document format, or plain text) as its first line of text.
pub fn adf_first_line(node: &Value) -> String {
    let mut parts = String::new();
    if let Some(text) = node.as_str() {
        parts.push_str(text);
    } else {
        walk(node, &mut parts);
    }
    let line = parts.lines().map(str::trim).find(|l| !l.is_empty());
    line.unwrap_or_default().chars().take(160).collect()
}

/// A news line: what one other person did to a ticket.
#[derive(Clone, Debug, PartialEq)]
pub struct News {
    pub key: String,
    pub at: String,
    pub who: String,
    pub kind: String,
    pub what: String,
    pub url: String,
}

/// A ticket on the card. `via` is the story's own ticket it hangs under, `how` Jira's words for that link; `prs` is a
/// linked ticket's PRs, none when GitHub did not answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub key: String,
    pub rel: String,
    pub summary: String,
    pub status: String,
    pub via: String,
    pub how: String,
    pub assignee: String,
    pub updated: String,
    pub closed: bool,
    pub url: String,
    pub prs: Option<Vec<LinkedPr>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub ok: bool,
    pub why: String,
    pub new: usize,
    pub events: Vec<News>,
    pub tickets: Vec<Ticket>,
    pub story: String,
}

/// A time on the card: `HH:MM` on `now`'s date, else `Oct 6`, in the local zone.
fn shown_at(ms: i64, now_ms: i64) -> String {
    let local = |ms: i64| {
        let secs = ms.div_euclid(1000);
        secs + clock::local_offset(secs)
    };
    let (at, today) = (local(ms), local(now_ms));
    if at.div_euclid(clock::DAY) == today.div_euclid(clock::DAY) {
        let minutes = at.rem_euclid(clock::DAY) / 60;
        return format!("{:02}:{:02}", minutes / 60, minutes % 60);
    }
    let clock::Civil { month, day, .. } = clock::Civil::of_days(at.div_euclid(clock::DAY));
    let month = usize::try_from(month - 1).unwrap_or(0);
    format!("{} {day}", MONTHS[month % 12])
}

fn rel_of(key: &str, story: &str, subs: &[String]) -> &'static str {
    match key {
        k if k == story => "story",
        k if subs.iter().any(|s| s == k) => "subtask",
        _ => "linked",
    }
}

/// What others changed on one ticket since `base` (ms; none: ever): a linked ticket's status, assignee and comments
/// only, not its field moves (a roadmap's Rank and Roadmap, labels; the maintainer, 2026-10-07, on XY-18's three
/// roadmap lines in BIL-018's card). With the time each ended, to sort by.
fn news_of(
    facts: &dyn Facts,
    t: &JiraIssue,
    linked: bool,
    base: Option<i64>,
    now_ms: i64,
) -> Vec<(i64, News)> {
    if let (Some(base), Some(updated)) = (base, ms(&t.updated)) {
        if updated <= base {
            return Vec::new();
        }
    }
    let Ok(events) = facts.jira_events(&t.key) else {
        return Vec::new();
    };
    let after = |e: &&JiraEvent| ms(&e.at).is_some_and(|at| base.is_none_or(|b| at > b));
    let mut found: Vec<JiraEvent> = events.iter().filter(after).cloned().collect();
    if linked {
        found.retain(|e| e.kind == "comment" || e.field == "status" || e.field == "assignee");
    }
    chains(&found)
        .into_iter()
        .filter(|e| e.who != "you")
        .filter_map(|e| {
            let at = ms(&e.at)?;
            let news = News {
                key: t.key.clone(),
                at: shown_at(at, now_ms),
                who: e.who.clone(),
                kind: e.kind.clone(),
                what: wording(&e),
                url: e.url.clone(),
            };
            Some((at, news))
        })
        .collect()
}

impl Card {
    /// The card of an `Err`: Jira could not be read, and why.
    pub fn failed(why: &str) -> Card {
        Card {
            ok: false,
            why: why.into(),
            new: 0,
            events: Vec::new(),
            tickets: Vec::new(),
            story: String::new(),
        }
    }

    /// The card of the story `at`. `seen` is each ticket's `updated` the person last marked read.
    pub fn read(facts: &dyn Facts, at: &Story, seen: &BTreeMap<String, String>) -> Card {
        Card::try_read(facts, at, seen).unwrap_or_else(|why| Card::failed(&why.to_string()))
    }

    fn try_read(
        facts: &dyn Facts,
        at: &Story,
        seen: &BTreeMap<String, String>,
    ) -> Result<Card, Error> {
        let (story, subs) = (&at.story_key, &at.subs_keys);
        let wanted: Vec<String> = std::iter::once(story.clone())
            .chain(subs.iter().cloned())
            .collect();
        let own = facts.jira_issues(&wanted)?;
        let mine: BTreeSet<&str> = own.iter().map(|i| i.key.as_str()).collect();
        let linked: BTreeSet<String> = own
            .iter()
            .flat_map(|i| i.links.iter())
            .filter(|k| !mine.contains(k.as_str()))
            .cloned()
            .collect();
        let linked: Vec<String> = linked.into_iter().take(MOST_LINKED).collect();
        let others = match linked.is_empty() {
            true => Vec::new(),
            false => facts.jira_issues(&linked)?,
        };
        let rel = |i: &JiraIssue| rel_of(&i.key, story, subs);
        let order = |i: &JiraIssue| {
            ["story", "subtask", "linked"]
                .iter()
                .position(|r| *r == rel(i))
        };
        let mut issues: Vec<JiraIssue> = own.iter().chain(others.iter()).cloned().collect();
        issues.sort_by(|a, b| (order(a), &a.key).cmp(&(order(b), &b.key)));
        // Each linked ticket hangs under the first of the story's own tickets that links it, the story first, with the
        // link's words from that side ("implements XY-18", "blocked by ABC-3326")
        let mut via: BTreeMap<&str, (&str, String)> = BTreeMap::new();
        for i in issues.iter().filter(|i| rel(i) != "linked") {
            for k in &i.links {
                let how = i.how.get(k).filter(|w| !w.is_empty());
                let how = how.map_or("linked", String::as_str).to_string();
                via.entry(k).or_insert((i.key.as_str(), how));
            }
        }
        let now = facts.now_ms();
        let linked_keys: Vec<String> = issues
            .iter()
            .filter(|i| rel(i) == "linked")
            .map(|i| i.key.clone())
            .collect();
        let prs = linked_prs(facts, &at.root, &linked_keys, now);
        let events = read_news(
            facts,
            &issues,
            |i| rel(i) == "linked",
            seen,
            &at.sx.updated,
            now,
        );
        let site = facts.jira_site()?;
        let tickets = issues
            .iter()
            .map(|i| {
                let (rel, found) = (rel(i), via.get(i.key.as_str()));
                Ticket {
                    key: i.key.clone(),
                    rel: rel.into(),
                    summary: i.summary.clone(),
                    status: i.status.clone(),
                    via: match rel {
                        "linked" => found.map_or("", |f| f.0).into(),
                        "subtask" => story.clone(),
                        _ => String::new(),
                    },
                    how: found
                        .filter(|_| rel == "linked")
                        .map_or(String::new(), |f| f.1.clone()),
                    assignee: i.assignee.clone(),
                    updated: i.updated.clone(),
                    closed: CLOSED.contains(&i.status.to_lowercase().as_str()),
                    url: format!("{site}/browse/{}", i.key),
                    prs: prs.get(&i.key).cloned(),
                }
            })
            .collect();
        let shown = events.len().saturating_sub(MOST_NEWS);
        Ok(Card {
            ok: true,
            why: String::new(),
            new: events.len(),
            events: events[shown..].to_vec(),
            tickets,
            story: story.clone(),
        })
    }

    /// The card as the board's JSON (hooks/model.ts `Jira`): `story` when it has one, `prs` when found.
    pub fn to_json(&self) -> Value {
        let events: Vec<Value> = self
            .events
            .iter()
            .map(|e| {
                json!({"key": e.key, "at": e.at, "who": e.who, "kind": e.kind, "what": e.what, "url": e.url})
            })
            .collect();
        let tickets: Vec<Value> = self.tickets.iter().map(Ticket::to_json).collect();
        let (open, blocked) = counts::jira(&self.tickets);
        let mut said = json!({"ok": self.ok, "why": self.why, "new": self.new, "events": events, "tickets": tickets,
            "open": open, "blocked": blocked});
        if !self.story.is_empty() {
            said["story"] = json!(self.story);
        }
        said
    }
}

/// Every ticket's news, `AT_ONCE` tickets at a time, oldest first.
fn read_news(
    facts: &dyn Facts,
    issues: &[JiraIssue],
    linked: impl Fn(&JiraIssue) -> bool,
    seen: &BTreeMap<String, String>,
    synced: &str,
    now_ms: i64,
) -> Vec<News> {
    let mut all: Vec<(i64, News)> = Vec::new();
    for chunk in issues.chunks(AT_ONCE) {
        thread::scope(|scope| {
            let reading: Vec<_> = chunk
                .iter()
                .map(|t| {
                    let base = seen.get(&t.key).and_then(|s| ms(s));
                    let base = base.or_else(|| ms(synced));
                    let linked = linked(t);
                    scope.spawn(move || news_of(facts, t, linked, base, now_ms))
                })
                .collect();
            for r in reading {
                all.extend(r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
            }
        });
    }
    all.sort_by_key(|(at, _)| *at);
    all.into_iter().map(|(_, news)| news).collect()
}

impl Ticket {
    pub fn tone(&self) -> Option<Tone> {
        let status = self.status.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| status.contains(w));
        if self.closed {
            Some(Tone::Dim)
        } else if has(&["block"]) {
            Some(Tone::Red)
        } else if has(&["progress", "review", "test", "qa", "develop"]) {
            Some(Tone::Blue)
        } else if has(&["pending", "hold", "wait"]) {
            Some(Tone::Amber)
        } else {
            None
        }
    }

    fn to_json(&self) -> Value {
        let mut said = json!({"key": self.key, "rel": self.rel, "summary": self.summary, "status": self.status,
            "via": self.via, "how": self.how, "assignee": self.assignee, "updated": self.updated,
            "closed": self.closed, "url": self.url, "tone": self.tone().map(Tone::word)});
        if let Some(prs) = &self.prs {
            let list: Vec<Value> = prs
                .iter()
                .map(|p| {
                    json!({"number": p.number, "url": p.url, "repo": p.repo, "title": p.title,
                        "base": p.base, "state": p.state, "run": p.run})
                })
                .collect();
            said["prs"] = json!(list);
        }
        said
    }
}

/// Whether the probe's answer differs from the known: a key more or fewer, or an `updated` that moved.
pub fn stamps_differ(known: &BTreeMap<String, String>, probed: &BTreeMap<String, String>) -> bool {
    known.len() != probed.len() || known.iter().any(|(k, v)| probed.get(k) != Some(v))
}

/// An ask is one JSON argument, so the plugin writes no file.
pub(crate) fn asked(ask: &str) -> Result<Value, Error> {
    serde_json::from_str(ask).map_err(|_| Error::WrongCall)
}

/// The Jira card of the story of `folder`, as the board's JSON, with the `comments` to tell (news.rs); the card of a story
/// that is not found says why.
pub(crate) fn card(facts: &dyn Facts, folder: &str, tickets: &Path, ask: &Value) -> Value {
    let seen: BTreeMap<String, String> = jirasync::times(&ask["seen"]).unwrap_or_default();
    match Story::locate(facts, Path::new(folder), &text(ask, "key"), tickets) {
        Ok(story) => {
            let card = Card::read(facts, &story, &seen);
            let mut said = card.to_json();
            said["comments"] = news::items(&news::jira_comments(&card)); // the comments to tell
            said
        }
        Err(not) => Card::failed(&not.why).to_json(),
    }
}

/// `ticketboard jira <folder> <ask>`, ask `{"key": "", "seen": {..}, "fresh": false}`: the card, one JSON line. A
/// `"wait_ms"` in the ask is the hooks' wait for GitHub: an answer is kept just under it (30 s when left out).
pub(crate) fn word(config: &Config, folder: &str, ask: &str) -> Result<String, Error> {
    let ask = asked(ask)?;
    let real = Real::open(config)?.asked(&ask);
    Ok(format!(
        "{}\n",
        card(&real, folder, &config.tickets_dir, &ask)
    ))
}

#[cfg(test)]
#[path = "tests/jira.rs"]
mod tests;
