use std::fmt::Write as _;
use std::ops::Deref;

use num_traits::ToPrimitive;
use prw_types::clock;
use prw_types::whole::Whole;
use serde_json::Value;

use crate::ready::{plural, tally};

pub(crate) struct Entry<'a>(pub(crate) &'a Value);

impl Deref for Entry<'_> {
    type Target = Value;

    fn deref(&self) -> &Value {
        self.0
    }
}

impl<'a> Entry<'a> {
    pub(crate) fn current(&self) -> bool {
        truthy(&self["review"]) && truthy(&self["current"])
    }

    pub(crate) fn found_findings(&self) -> Vec<&'a Value> {
        let found = self.current().then(|| list(&self.0["review"]["findings"]));
        found
            .into_iter()
            .flatten()
            .filter(|finding| unmarked(finding))
            .collect()
    }

    pub(crate) fn open_findings(&self) -> Vec<&'a Value> {
        let found = self.found_findings().into_iter();
        found.filter(|finding| !already_there(finding)).collect()
    }

    pub(crate) fn open_comments(&self) -> Vec<&'a Value> {
        let settled = |thread: &&Value| {
            truthy(&thread["mark"])
                || truthy(&thread["resolved"])
                || truthy(&thread["noted"])
                || truthy(&thread["answered"])
        };
        let threads = list(&self.0["fromReviewers"]["threads"]);
        threads.iter().filter(|thread| !settled(thread)).collect()
    }

    pub(crate) fn yours(&self, kinds: &[&str]) -> bool {
        let mine = |point: &Value| {
            point["owner"] == "you"
                && (kinds.is_empty() || kinds.iter().any(|kind| point["kind"] == *kind))
        };
        list(&self["ready"]["missing"]).iter().any(mine)
    }

    pub(crate) fn fixed_locally(&self) -> bool {
        let fixed = |finding: &Value| finding["mark"] == "fixed locally";
        self.current() && list(&self["review"]["findings"]).iter().any(fixed)
    }

    pub(crate) fn top(&self, left: &[&Value]) -> String {
        match text(&self["settle"]["top"]) {
            "" if left.is_empty() && !truthy(&self["staged"]) => "Not ready · 1 left".to_string(),
            "" if left.is_empty() => "all agreed · ready to push".to_string(),
            "" => findings_word(left),
            debate => debate.to_string(),
        }
    }

    pub(crate) fn conflict_waits(&self) -> bool {
        truthy(&self["behindMain"]["conflicts"]) && !truthy(&self["staged"])
    }

    pub(crate) fn moved(&self) -> bool {
        let behind = &self["behindMain"];
        let skipped = self["rebase"]["state"] == "skipped";
        truthy(&behind["pr"]) && !truthy(&behind["conflicts"]) && !skipped
    }

    pub(crate) fn urgent(&self) -> bool {
        truthy(&self["behindMain"]) && !self.moved()
    }
}

pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(yes) => *yes,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub(crate) fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

pub(crate) fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

pub(crate) fn said(stamp: &Value, now: i64) -> String {
    let at = stamp.as_str().and_then(clock::parse);
    at.map_or_else(String::new, |at| clock::when(at, now))
}

pub(crate) fn minutes_since(since: &Value, now: i64) -> Option<i64> {
    let at = since.as_str().and_then(clock::parse)?;
    let seconds = (now - at).max(0).to_f64().unwrap_or_default();
    Some(Whole::of((seconds / 60.0).round()))
}

pub(crate) fn unmarked(finding: &Value) -> bool {
    !truthy(&finding["mark"])
}

pub(crate) fn already_there(finding: &Value) -> bool {
    finding["existing"] == true
}

pub(crate) fn findings_word(found: &[&Value]) -> String {
    let critical = found
        .iter()
        .filter(|finding| finding["severity"] == "critical");
    let there = found.iter().filter(|finding| already_there(finding));
    let mut word = plural(tally(found.len()), "finding");
    for (count, said) in [
        (critical.count(), "critical"),
        (there.count(), "already there"),
    ] {
        if count > 0 {
            let _ = write!(word, " · {count} {said}");
        }
    }
    word
}

pub(crate) fn span(stamp: &str, now: i64) -> String {
    let at = clock::parse(stamp);
    clock::span(at.map_or(0, |at| (now - at).max(0)))
}

pub(crate) fn short(name: &str, repo: &str) -> String {
    let tail = format!("-{repo}");
    match name.strip_suffix(tail.as_str()) {
        Some(short) if !repo.is_empty() && !short.is_empty() => short.to_string(),
        _ if name.is_empty() => "your session".to_string(),
        _ => name.to_string(),
    }
}
