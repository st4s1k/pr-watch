// The groom's code checks (the queue-groom topic, 2026-11-06): what code can find without a model. Each check gives a
// flag with fixed words; nothing is dropped. The words are the board's: "Waiting on the side" shows them as they are.
use super::world::{Entry, Fate, Place, World};
use crate::cmds::devhome::DevHome;
use crate::cmds::overlap::files;
use crate::reader::items::dots_off;
use crate::reader::parts;
use regex::Regex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

/// One thing the check found about an item
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Flag {
    pub state: String, // the item's lane as the groom names it (queue, bugs, refactor ...)
    pub title: String,
    pub why: String,
}

static QUOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"DECISIONS(?:\.md)? "([^"\n]+)""#).expect("a regex"));

fn flag(e: &Entry, why: String) -> Flag {
    Flag {
        state: e.state.to_string(),
        title: dots_off(&e.item.title),
        why,
    }
}

fn same(a: &str) -> String {
    dots_off(a)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// A word of a text: letters, digits, `_ . / -`, no closing `.` or `-`
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')))
        .map(|w| w.trim_end_matches(['.', '-']))
        .filter(|w| !w.is_empty())
}

fn fate<'a>(w: &'a World, id: &str) -> Option<&'a Fate> {
    w.fates.get(id).map(|(_, f)| f)
}

/// An item's file is not there, or a need names no item or a cut one, or every need is done
fn needs(w: &World, e: &Entry, queue: &Path, out: &mut Vec<Flag>) {
    for c in &e.item.content {
        if !queue.join(c).exists() {
            out.push(flag(e, format!("its file {c} is missing")));
        }
    }
    for n in &e.item.needs {
        match fate(w, parts::need_of(n).0) {
            None => out.push(flag(e, format!("needs {n}: no such item"))),
            Some(Fate::Cut) => out.push(flag(e, format!("needs {n}, which was cut"))),
            _ => {}
        }
    }
    let met = !e.item.needs.is_empty() && w.unmet(&e.item.needs).is_empty();
    if met && e.place != Place::Queued {
        out.push(flag(
            e,
            format!(
                "{}, and its needs are all done: is it still waiting?",
                e.place.word()
            ),
        ));
    }
}

/// A parked item whose reason names an item that is done
fn waits(w: &World, e: &Entry, out: &mut Vec<Flag>) {
    let Some(p) = e.item.parked.as_ref().filter(|_| e.place == Place::Parked) else {
        return;
    };
    let text = format!("{} {}", p.why, e.item.waits.join(" "));
    let done: BTreeSet<&str> = words(&text)
        .filter(|t| t.len() >= 6 && t.contains('-') && fate(w, t) == Some(&Fate::Done))
        .filter(|t| !e.item.needs.iter().any(|n| parts::need_of(n).0 == *t))
        .collect();
    for id in done {
        out.push(flag(e, format!("its reason names {id}, which is done")));
    }
}

/// Files the text names that git shows deleted (a folder: none of it is tracked, some of it was deleted)
fn deleted(w: &World, e: &Entry, out: &mut Vec<Flag>) {
    let mut named = BTreeSet::new();
    for word in words(&e.text) {
        let bare = word.strip_prefix("./").unwrap_or(word);
        if !(bare.contains('/') || bare.contains('.'))
            || bare.starts_with('/')
            || bare.contains("..")
        {
            continue;
        }
        let dir = bare.ends_with('/') || !bare.contains('.');
        let tries = [bare.to_string(), format!("dev/{bare}")];
        let live = |t: &String| {
            if dir {
                w.tracked.iter().any(|f| f.starts_with(t.as_str()))
            } else {
                w.tracked.contains(t)
            }
        };
        let was = |t: &String| {
            if dir {
                w.gone.iter().any(|f| f.starts_with(t.as_str()))
            } else {
                w.gone.contains(t)
            }
        };
        if !tries.iter().any(live) {
            if let Some(t) = tries.iter().find(|t| was(t)) {
                named.insert(t.clone());
            }
        }
    }
    for f in named {
        out.push(flag(e, format!("names a file git deleted: {f}")));
    }
}

/// A `DECISIONS "<title>"` in the text that is no decision's title (a shortened one that is part of a title is fine)
fn quotes(w: &World, e: &Entry, out: &mut Vec<Flag>) {
    if w.decisions.is_empty() {
        return;
    }
    let norm = |s: &str| {
        s.replace(['\u{2019}', '\u{2018}'], "'")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let titles: Vec<String> = w.decisions.iter().map(|t| norm(t)).collect();
    let mut seen = HashSet::new();
    for c in QUOTE.captures_iter(&e.text) {
        let q = norm(c[1].trim_end_matches(['.', '\u{2026}']));
        if seen.insert(q.clone()) && !titles.iter().any(|t| t.contains(&q)) {
            out.push(flag(
                e,
                format!("a DECISIONS quote that is no heading: {}", &c[1]),
            ));
        }
    }
}

/// Two items with the same title or the same files; the newer one is flagged. A live item with a done item's title
fn twins(w: &World, out: &mut Vec<Flag>) {
    let named: Vec<(&Entry, BTreeSet<String>)> = w
        .live
        .iter()
        .map(|e| (e, files(&e.text, e.folder, &w.tracked)))
        .collect();
    let mut order: Vec<usize> = (0..named.len()).collect();
    order.sort_by_key(|&i| {
        (
            named[i].0.item.queued.clone().unwrap_or_default(),
            named[i].0.item.id.clone(),
        )
    });
    for (k, &j) in order.iter().enumerate() {
        let (b, fb) = &named[j];
        for &i in &order[..k] {
            let (a, fa) = &named[i];
            if same(&a.item.title) == same(&b.item.title) {
                out.push(flag(
                    b,
                    format!("same title as {}", dots_off(&a.item.title)),
                ));
            } else if fa.len() >= 2 && fa == fb {
                out.push(flag(
                    b,
                    format!(
                        "same files as {}: {}",
                        dots_off(&a.item.title),
                        fb.iter().cloned().collect::<Vec<_>>().join(", ")
                    ),
                ));
            }
        }
    }
    let done: HashMap<String, &String> = w
        .fates
        .iter()
        .filter(|(_, (_, f))| *f == Fate::Done)
        .map(|(id, (t, _))| (same(t), id))
        .collect();
    for e in &w.live {
        if let Some(id) = done.get(&same(&e.item.title)) {
            out.push(flag(e, format!("same title as the done item {id}")));
        }
    }
}

/// Every flag of the live items, sorted and each once
pub fn all(w: &World, tools: &Path, now: i64) -> Vec<Flag> {
    let queue = DevHome::of(&tools).join("queue");
    let mut out = vec![];
    for e in &w.live {
        needs(w, e, &queue, &mut out);
        waits(w, e, &mut out);
        deleted(w, e, &mut out);
        quotes(w, e, &mut out);
        if e.place == Place::Later && e.item.valuable.is_none() {
            out.push(flag(e, "in later without a Valuable line".into()));
        }
    }
    twins(w, &mut out);
    out.extend(super::stuck::flags(&super::stuck::looks(w, now)));
    out.sort();
    out.dedup();
    out
}
