use std::collections::BTreeMap;
use std::fmt::Write as _;

use prw_core::errorreport::DETAIL_MAX;
use prw_core::redact::Redact;
use serde::{Deserialize, Serialize};

use crate::error::Reason;

const STEP_MAX: usize = 200;
const ANSWER_MAX: usize = 600;
const EXAMPLES_KEPT: usize = 3;
const MISSING_MAX: usize = 1000;
const ROOM_AT_THE_END: usize = 100;

pub(crate) struct Refusal<'a> {
    pub(crate) kind: &'a str,
    pub(crate) step: &'a str,
    pub(crate) answer: &'a str,
    pub(crate) reason: Reason,
    pub(crate) missing: Option<&'a str>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Example {
    kind: String,
    step: String,
    answer: String,
    times: u64,
}

impl Example {
    pub(crate) fn of(refusal: &Refusal) -> Self {
        Self {
            kind: refusal.kind.to_string(),
            step: Self::line(refusal.step, STEP_MAX),
            answer: Self::line(refusal.answer, ANSWER_MAX),
            times: 1,
        }
    }

    fn line(said: &str, most: usize) -> String {
        let words: Vec<&str> = said.split_whitespace().collect();
        let line = Redact(&words.join(" ")).text();
        if line.chars().count() <= most {
            return line;
        }
        let start: String = line.chars().take(most - 1).collect();
        format!("{start}…")
    }

    fn is_same_step(&self, other: &Self) -> bool {
        self.kind == other.kind && self.step == other.step
    }

    pub(crate) fn text(&self) -> String {
        let times = if self.times == 1 {
            String::new()
        } else {
            format!(" {} times", self.times)
        };
        format!(
            "{} session: {}\n  heard{times}: {}",
            self.kind, self.step, self.answer
        )
    }
}

struct Group<'a> {
    name: String,
    count: u64,
    examples: &'a [Example],
}

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct WeekStats {
    total: u64,
    #[serde(default)]
    reasons: BTreeMap<String, u64>,
    #[serde(default)]
    missing: BTreeMap<String, u64>,
    #[serde(default)]
    reason_examples: BTreeMap<String, Vec<Example>>,
    #[serde(default)]
    missing_examples: BTreeMap<String, Vec<Example>>,
}

impl WeekStats {
    pub(crate) fn count(&mut self, refusal: &Refusal, mut example: Example) {
        let reason = refusal.reason.word().to_string();
        self.total += 1;
        *self.reasons.entry(reason.clone()).or_default() += 1;
        let examples = if let Some(missing) = refusal.missing {
            let missing = Redact(missing).text();
            *self.missing.entry(missing.clone()).or_default() += 1;
            self.missing_examples.entry(missing).or_default()
        } else {
            self.reason_examples.entry(reason).or_default()
        };
        if let Some(at) = examples.iter().position(|old| old.is_same_step(&example)) {
            example.times += examples.remove(at).times;
        }
        examples.push(example);
        if examples.len() > EXAMPLES_KEPT {
            examples.remove(0);
        }
    }

    pub(crate) fn detail(&self) -> String {
        let mut out = self.counts();
        let mut room = (DETAIL_MAX - ROOM_AT_THE_END).saturating_sub(out.chars().count());
        let mut shown = 0;
        'groups: for group in self.groups() {
            let mut heading = format!("\n\n{} {}:", group.name, group.count);
            for example in group.examples.iter().rev() {
                let entry = format!("{}\n- {}", std::mem::take(&mut heading), example.text());
                let Some(left) = room.checked_sub(entry.chars().count()) else {
                    break 'groups;
                };
                room = left;
                out.push_str(&entry);
                shown += example.times;
            }
        }
        let more = self.total.saturating_sub(shown);
        if more > 0 {
            let _ = write!(out, "\n\nand {more} more");
        }
        out
    }

    fn counts(&self) -> String {
        let mut out = format!("Total: {}.", self.total);
        if !self.reasons.is_empty() {
            let reasons: Vec<String> = self
                .reasons
                .iter()
                .map(|(name, count)| format!("{name} {count}"))
                .collect();
            let _ = write!(out, " Reasons: {}.", reasons.join(", "));
        }
        if !self.missing.is_empty() {
            let _ = write!(out, " Missing: {}.", self.missing_counts());
        }
        out
    }

    fn missing_counts(&self) -> String {
        let mut missing: Vec<(&String, &u64)> = self.missing.iter().collect();
        missing.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        let mut room = MISSING_MAX;
        let mut items: Vec<String> = missing
            .iter()
            .map(|(name, count)| format!("{name} {count}"))
            .take_while(|item| {
                let left = room.checked_sub(item.chars().count() + 2);
                room = left.unwrap_or_default();
                left.is_some()
            })
            .collect();
        let more = missing.len() - items.len();
        if more > 0 {
            items.push(format!("and {more} more"));
        }
        items.join(", ")
    }

    fn groups(&self) -> Vec<Group<'_>> {
        let reasons = self.reason_examples.iter().map(|(name, examples)| Group {
            name: name.clone(),
            count: self.reasons.get(name).copied().unwrap_or_default(),
            examples,
        });
        let missing = self.missing_examples.iter().map(|(name, examples)| Group {
            name: format!("missing {name}"),
            count: self.missing.get(name).copied().unwrap_or_default(),
            examples,
        });
        let mut groups: Vec<Group<'_>> = reasons.chain(missing).collect();
        groups.sort_by_key(|group| std::cmp::Reverse(group.count));
        groups
    }
}
