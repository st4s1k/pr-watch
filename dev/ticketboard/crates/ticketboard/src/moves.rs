use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::facts::text;
use crate::jira::asked;
use crate::Error;

const MERGED: [&str; 4] = ["merged", "deploying", "deployed", "deploy failed"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    pub story: String,
    pub status: BTreeMap<String, String>,
    pub prs: BTreeMap<String, BTreeMap<String, String>>,
}

fn strings(v: &Value) -> BTreeMap<String, String> {
    let pairs = v.as_object().into_iter().flatten();
    pairs.map(|(k, v)| (k.clone(), text_of(v))).collect()
}

fn text_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

impl Known {
    pub fn of(v: &Value) -> Known {
        let prs = v["prs"].as_object().into_iter().flatten();
        Known {
            story: text(v, "story"),
            status: strings(&v["status"]),
            prs: prs.map(|(k, v)| (k.clone(), strings(v))).collect(),
        }
    }

    pub fn to_json(&self) -> Value {
        let prs: Map<String, Value> = self
            .prs
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        json!({"story": self.story, "status": self.status, "prs": prs})
    }
}

pub fn pr_news(was: Option<&str>, pr: &Value) -> String {
    let (state, base) = (text(pr, "state"), text(pr, "base"));
    if was == Some(state.as_str()) {
        return String::new();
    }
    let in_merge = |state: &str| MERGED.contains(&state);
    let merged = in_merge(&state) && !in_merge(was.unwrap_or(""));
    let deploy = match state.as_str() {
        "deployed" => format!("its deploy run on {base} ended green"),
        "deploy failed" => format!("its deploy run on {base} failed: {}", text(pr, "run")),
        _ => String::new(),
    };
    let told: Vec<String> = [
        merged.then(|| format!("is merged into {base}")),
        Some(deploy),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect();
    if !told.is_empty() {
        return told.join(", and ");
    }
    match state.as_str() {
        "open" if was.is_some_and(|was| !was.is_empty()) => "is open again",
        "open" => "is a new PR, open",
        "closed" => "is closed without merging",
        _ => "",
    }
    .to_string()
}

fn mover(card: &Value, key: &str, status: &str) -> Option<String> {
    let mut events = card["events"].as_array().into_iter().flatten();
    let moved = |e: &&Value| {
        let what = text(e, "what");
        text(e, "key") == key
            && what.starts_with("status: ")
            && what.ends_with(&format!("→ {status}"))
    };
    events.rfind(moved).map(|e| text(e, "who"))
}

fn moved_line(card: &Value, t: &Value, was: &str, link: &str) -> String {
    let (key, status, summary) = (text(t, "key"), text(t, "status"), text(t, "summary"));
    let summary = if summary.is_empty() {
        String::new()
    } else {
        format!(" ({summary})")
    };
    let by = mover(card, &key, &status).map_or(String::new(), |who| format!(", by {who}"));
    format!("{key}{summary} moved from {was} to {status}{by}.{link}")
}

pub fn moves(known: &Known, card: &Value) -> (Known, Vec<String>) {
    let story = text(card, "story");
    if card["ok"] != true || story.is_empty() {
        return (known.clone(), Vec::new());
    }
    let same = story == known.story;
    let (mut status, mut prs, mut said) = (BTreeMap::new(), BTreeMap::new(), Vec::new());
    for t in card["tickets"].as_array().into_iter().flatten() {
        if text(t, "rel") != "linked" {
            continue;
        }
        let key = text(t, "key");
        let via = Some(text(t, "via"))
            .filter(|v| !v.is_empty())
            .unwrap_or(story.clone());
        let how = Some(text(t, "how"))
            .filter(|h| !h.is_empty())
            .unwrap_or("linked".into());
        let link = format!(" {via} links {key} as \"{how}\".");
        let now = text(t, "status");
        status.insert(key.clone(), now.clone());
        let was = known.status.get(&key).filter(|_| same);
        if let Some(was) = was.filter(|was| **was != now) {
            said.push(moved_line(card, t, was, &link));
        }
        let before = known.prs.get(&key).filter(|_| same);
        let Some(list) = t["prs"].as_array() else {
            if let Some(before) = before {
                prs.insert(key, before.clone());
            }
            continue;
        };
        prs.insert(
            key.clone(),
            list.iter()
                .map(|p| (text(p, "url"), text(p, "state")))
                .collect(),
        );
        for p in list.iter().filter(|_| before.is_some()) {
            let news = pr_news(
                before
                    .and_then(|b| b.get(&text(p, "url")))
                    .map(String::as_str),
                p,
            );
            if !news.is_empty() {
                let number = p["number"].as_i64().unwrap_or_default();
                said.push(format!(
                    "{key}'s PR #{number} in {} ({}) {news}.{link}",
                    text(p, "repo"),
                    text(p, "title")
                ));
            }
        }
    }
    (Known { story, status, prs }, said)
}

pub(crate) fn word(ask: &str) -> Result<String, Error> {
    let ask = asked(ask)?;
    let (known, said) = moves(&Known::of(&ask["known"]), &ask["card"]);
    Ok(format!(
        "{}\n",
        json!({"known": known.to_json(), "said": said})
    ))
}

#[cfg(test)]
#[path = "tests/moves.rs"]
mod tests;
