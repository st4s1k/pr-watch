//! One entry of `myPrs`, read as the page read it: a key it lacks is empty, and a value is there the way the page's
//! JavaScript took it (not null, false, 0 or "").
use std::ops::Deref;

use prw_core::clock;
use serde_json::Value;

use crate::ready::plural;

pub(crate) struct Entry<'a>(pub(crate) &'a Value);

impl Deref for Entry<'_> {
    type Target = Value;

    fn deref(&self) -> &Value {
        self.0
    }
}

impl<'a> Entry<'a> {
    /// The review is of the PR's head.
    pub(crate) fn current(&self) -> bool {
        truthy(&self["review"]) && truthy(&self["current"])
    }

    /// The findings of this head's review with no mark yet.
    pub(crate) fn open_findings(&self) -> Vec<&'a Value> {
        let found = self.current().then(|| list(&self.0["review"]["findings"]));
        let open = |finding: &&Value| !truthy(&finding["mark"]);
        found.into_iter().flatten().filter(open).collect()
    }

    /// The teammates' threads with no mark, not resolved, not noted and not answered.
    pub(crate) fn open_comments(&self) -> Vec<&'a Value> {
        let settled = |thread: &&Value| {
            ["mark", "resolved", "noted", "answered"]
                .iter()
                .any(|key| truthy(&thread[*key]))
        };
        let threads = list(&self.0["fromReviewers"]["threads"]);
        threads.iter().filter(|thread| !settled(thread)).collect()
    }

    /// A missing point of these kinds is yours; empty kinds: any point.
    pub(crate) fn yours(&self, kinds: &[&str]) -> bool {
        let mine = |point: &Value| {
            point["owner"] == "you"
                && (kinds.is_empty() || kinds.iter().any(|kind| point["kind"] == *kind))
        };
        list(&self["ready"]["missing"]).iter().any(mine)
    }

    /// A finding of this head's review is fixed in the worktree and not pushed.
    pub(crate) fn fixed_locally(&self) -> bool {
        let fixed = |finding: &Value| finding["mark"] == "fixed locally";
        self.current() && list(&self["review"]["findings"]).iter().any(fixed)
    }

    /// The findings' first line: where their debate stands, else how many are `left` open.
    pub(crate) fn top(&self, left: &[&Value]) -> String {
        match text(&self["settle"]["top"]) {
            "" if left.is_empty() && !truthy(&self["staged"]) => "Not ready · 1 left".to_string(),
            "" if left.is_empty() => "all agreed · ready to push".to_string(),
            "" => findings_word(left),
            debate => debate.to_string(),
        }
    }

    /// A conflict with its base is open and nothing is staged: the PR is not ready to push, whoever solves it.
    pub(crate) fn conflict_waits(&self) -> bool {
        truthy(&self["behindMain"]["conflicts"]) && !truthy(&self["staged"])
    }

    /// The open PR it is built on moved, with no conflict and no skipped rebase: nothing of yours.
    pub(crate) fn moved(&self) -> bool {
        let behind = &self["behindMain"];
        let skipped = self["rebase"]["state"] == "skipped";
        truthy(&behind["pr"]) && !truthy(&behind["conflicts"]) && !skipped
    }

    /// Behind its base in a way that needs you.
    pub(crate) fn urgent(&self) -> bool {
        truthy(&self["behindMain"]) && !self.moved()
    }
}

/// Whether the page took `value` as there.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(yes) => *yes,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// A list of the entry, empty when it has none.
pub(crate) fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

pub(crate) fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

/// A stamp of the entry as every page says a time, "" when it has none.
pub(crate) fn said(stamp: &Value, now: i64) -> String {
    let at = stamp.as_str().and_then(clock::parse);
    at.map_or_else(String::new, |at| clock::when(at, now))
}

/// The card's word for its open items: "2 findings · 1 critical".
pub(crate) fn findings_word(open: &[&Value]) -> String {
    let critical = |finding: &&&Value| finding["severity"] == "critical";
    let count = plural(open.len() as u32, "finding");
    match open.iter().filter(critical).count() {
        0 => count,
        critical => format!("{count} · {critical} critical"),
    }
}

/// The time since a stamp: "3 min".
pub(crate) fn span(stamp: &str, now: i64) -> String {
    let at = clock::parse(stamp);
    clock::span(at.map_or(0, |at| (now - at).max(0)))
}

/// A session's short name: "API-12-web" in web is "API-12", else its name, else "your session".
pub(crate) fn short(name: &str, repo: &str) -> String {
    let tail = format!("-{repo}");
    match name.strip_suffix(tail.as_str()) {
        Some(short) if !repo.is_empty() && !short.is_empty() => short.to_string(),
        _ if name.is_empty() => "your session".to_string(),
        _ => name.to_string(),
    }
}
