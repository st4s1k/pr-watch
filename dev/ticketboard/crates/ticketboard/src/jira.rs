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

fn ms(text: &str) -> Option<i64> {
    clock::jira_time(text).map(|secs| secs * 1000)
}

const AT_ONCE: usize = 6;
const MOST_LINKED: usize = 12;
const MOST_NEWS: usize = 30;
const CHAIN_MS: i64 = 10 * 60 * 1000;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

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

pub fn wording(e: &JiraEvent) -> String {
    if e.kind == "comment" {
        return format!("comment: {}", e.what);
    }
    if e.whole() {
        return format!("{} changed", e.field);
    }
    if e.field == "assignee" {
        return if e.to.is_empty() {
            "unassigned".into()
        } else {
            format!("assigned to {}", e.to)
        };
    }
    let mut path = vec![e.from.as_str()];
    if e.from == e.to {
        path.extend(e.via.iter().map(String::as_str));
    }
    path.push(&e.to);
    let stops: Vec<&str> = path
        .iter()
        .map(|x| if x.is_empty() { "-" } else { x })
        .collect();
    format!("{}: {}", e.field, stops.join(" → "))
}

fn walk(node: &Value, parts: &mut String) {
    if let Some(list) = node.as_array() {
        for n in list {
            walk(n, parts);
        }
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

#[derive(Clone, Debug, PartialEq)]
pub struct News {
    pub key: String,
    pub at: String,
    pub who: String,
    pub kind: String,
    pub what: String,
    pub url: String,
}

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

fn news_of(
    facts: &dyn Facts,
    t: &JiraIssue,
    linked: bool,
    base: Option<i64>,
    now_ms: i64,
) -> Result<Vec<(i64, News)>, Error> {
    if let (Some(base), Some(updated)) = (base, ms(&t.updated)) {
        if updated <= base {
            return Ok(Vec::new());
        }
    }
    let events = facts.jira_events(&t.key)?;
    let after = |e: &&JiraEvent| ms(&e.at).is_some_and(|at| base.is_none_or(|b| at > b));
    let mut found: Vec<JiraEvent> = events.iter().filter(after).cloned().collect();
    if linked {
        found.retain(|e| e.kind == "comment" || e.field == "status" || e.field == "assignee");
    }
    Ok(chains(&found)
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
        .collect())
}

impl Card {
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
        let others = if linked.is_empty() {
            Vec::new()
        } else {
            facts.jira_issues(&linked)?
        };
        let rel = |i: &JiraIssue| rel_of(&i.key, story, subs);
        let order = |i: &JiraIssue| {
            ["story", "subtask", "linked"]
                .iter()
                .position(|r| *r == rel(i))
        };
        let mut issues: Vec<JiraIssue> = own.iter().chain(others.iter()).cloned().collect();
        issues.sort_by(|a, b| (order(a), &a.key).cmp(&(order(b), &b.key)));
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
        )?;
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

fn read_news(
    facts: &dyn Facts,
    issues: &[JiraIssue],
    linked: impl Fn(&JiraIssue) -> bool,
    seen: &BTreeMap<String, String>,
    synced: &str,
    now_ms: i64,
) -> Result<Vec<News>, Error> {
    let mut all: Vec<(i64, News)> = Vec::new();
    for chunk in issues.chunks(AT_ONCE) {
        let read: Vec<Result<Vec<(i64, News)>, Error>> = thread::scope(|scope| {
            let reading: Vec<_> = chunk
                .iter()
                .map(|t| {
                    let base = seen.get(&t.key).and_then(|s| ms(s));
                    let base = base.or_else(|| ms(synced));
                    let linked = linked(t);
                    scope.spawn(move || news_of(facts, t, linked, base, now_ms))
                })
                .collect();
            reading
                .into_iter()
                .map(|r| r.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        for news in read {
            all.extend(news?);
        }
    }
    all.sort_by_key(|(at, _)| *at);
    Ok(all.into_iter().map(|(_, news)| news).collect())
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

pub fn stamps_differ(known: &BTreeMap<String, String>, probed: &BTreeMap<String, String>) -> bool {
    known.len() != probed.len() || known.iter().any(|(k, v)| probed.get(k) != Some(v))
}

pub(crate) fn asked(ask: &str) -> Result<Value, Error> {
    serde_json::from_str(ask).map_err(|_| Error::WrongCall)
}

pub(crate) fn card(facts: &dyn Facts, folder: &str, tickets: &Path, ask: &Value) -> Value {
    let seen: BTreeMap<String, String> = jirasync::times(&ask["seen"]).unwrap_or_default();
    match Story::locate(facts, Path::new(folder), &text(ask, "key"), tickets) {
        Ok(story) => {
            let card = Card::read(facts, &story, &seen);
            let mut said = card.to_json();
            said["comments"] = news::items(&news::jira_comments(&card));
            said
        }
        Err(not) => Card::failed(&not.why).to_json(),
    }
}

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
