use std::fmt::Write as _;
use std::ops::Deref;

use prw_types::clock;
use serde_json::Value;

use crate::items::ListedFinding;
use crate::owncard::OwnCard;
use crate::ready::{plural, tally, ReadyKind, ReadyOwner};
use crate::team::ReviewerThread;

pub(crate) struct Entry<'a>(pub(crate) &'a OwnCard);

impl Deref for Entry<'_> {
    type Target = OwnCard;

    fn deref(&self) -> &OwnCard {
        self.0
    }
}

impl<'a> Entry<'a> {
    pub(crate) fn current(&self) -> bool {
        self.review.is_some() && self.current
    }

    pub(crate) fn found_findings(&self) -> Vec<&'a ListedFinding> {
        let Some(review) = self.0.review.as_ref().filter(|_| self.0.current) else {
            return Vec::new();
        };
        review
            .findings
            .iter()
            .filter(|finding| unmarked(finding))
            .collect()
    }

    pub(crate) fn open_findings(&self) -> Vec<&'a ListedFinding> {
        self.found_findings()
            .into_iter()
            .filter(|finding| !already_there(finding))
            .collect()
    }

    pub(crate) fn open_comments(&self) -> Vec<&'a ReviewerThread> {
        self.0
            .from_reviewers
            .threads
            .iter()
            .filter(|thread| !comment_settled(thread))
            .collect()
    }

    pub(crate) fn yours(&self, kinds: &[ReadyKind]) -> bool {
        let Some(ready) = &self.ready else {
            return false;
        };
        ready.missing.iter().any(|point| {
            point.owner == ReadyOwner::You && (kinds.is_empty() || kinds.contains(&point.kind))
        })
    }

    pub(crate) fn fixed_locally(&self) -> bool {
        self.current()
            && self.review.as_ref().is_some_and(|review| {
                review
                    .findings
                    .iter()
                    .any(|finding| finding.mark == "fixed locally")
            })
    }

    pub(crate) fn left_word(&self) -> &str {
        self.stopped
            .as_ref()
            .map(|stopped| stopped.left_word.as_str())
            .filter(|word| !word.is_empty())
            .unwrap_or("Fixing")
    }

    pub(crate) fn top(&self, left: &[&ListedFinding]) -> String {
        if !self.settle.top.is_empty() {
            self.settle.top.clone()
        } else if left.is_empty() && !self.own_flags.staged {
            "Not ready · 1 left".to_string()
        } else if left.is_empty() {
            "all agreed · ready to push".to_string()
        } else {
            findings_word(left)
        }
    }

    pub(crate) fn conflict_waits(&self) -> bool {
        self.behind_main.as_ref().is_some_and(|b| b.conflicts) && !self.own_flags.staged
    }

    pub(crate) fn moved(&self) -> bool {
        let Some(behind) = &self.behind_main else {
            return false;
        };
        let skipped = self
            .rebase
            .as_ref()
            .is_some_and(|rebase| rebase.state == "skipped");
        behind.pr.is_some() && !behind.conflicts && !skipped
    }

    pub(crate) fn urgent(&self) -> bool {
        self.behind_main.is_some() && !self.moved()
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

pub(crate) fn said_str(stamp: Option<&str>, now: i64) -> String {
    let at = stamp.and_then(clock::parse);
    at.map_or_else(String::new, |at| clock::when(at, now))
}

pub(crate) fn seconds_since_str(since: Option<&str>, now: i64) -> Option<i64> {
    let at = since.and_then(clock::parse)?;
    Some((now - at).max(0))
}

pub(crate) fn comment_settled(thread: &ReviewerThread) -> bool {
    !thread.mark.is_empty()
        || thread.lifecycle.resolved
        || thread.lifecycle.noted
        || thread.answered
}

pub(crate) fn unmarked(finding: &ListedFinding) -> bool {
    finding.mark.is_empty()
}

pub(crate) fn already_there(finding: &ListedFinding) -> bool {
    finding.existing == Some(true)
}

pub(crate) fn findings_word_counts(total: usize, critical: usize, there: usize) -> String {
    let mut word = plural(tally(total), "finding");
    for (count, said) in [(critical, "critical"), (there, "already there")] {
        if count > 0 {
            let _ = write!(word, " · {count} {said}");
        }
    }
    word
}

pub(crate) fn findings_word(found: &[&ListedFinding]) -> String {
    let critical = found
        .iter()
        .filter(|finding| finding.severity.as_deref() == Some("critical"))
        .count();
    let there = found
        .iter()
        .filter(|finding| already_there(finding))
        .count();
    findings_word_counts(found.len(), critical, there)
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
