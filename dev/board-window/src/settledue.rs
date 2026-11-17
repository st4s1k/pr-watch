// The dev chat's Stop hook (`dev-settle-due`): a topic is due to settle as soon as its decision is in decisions/, before
// and without its queue item (the maintainer, 2026-11-13 03:30), and a topic set "settled" by hand is due while its file
// still sits in dev/topics/ (/settle's save moves a done topic to dev/topics/done/). The chat kept deciding topics and
// not running /settle: 15 topics on 2026-11-08, 7 and then 6 on 2026-11-13, and a memory note did not hold. Passes on a
// second stop in the same turn (stop_hook_active), so it never loops.
use crate::topics::{self, Topic};
use serde_json::Value;
use std::fs;
use std::path::Path;

/// The dev chat's Stop hook that sends a stop back when a decided topic is not settled
pub struct SettleDue;

impl SettleDue {
    /// The reason to send the stop back, or None to let it end. `tools` is the dev folder; decisions/ sits above it.
    pub fn block(hook: &Value, tools: &Path) -> Option<String> {
        if hook["stop_hook_active"].as_bool().unwrap_or(false) {
            return None;
        }
        let decisions = tools.parent().map(|root| SettleDue::decisions_text(&root.join("decisions"))).unwrap_or_default();
        let due: Vec<String> = topics::open(tools).into_iter().filter(|t| is_due(t, tools, &decisions)).map(|t| t.stem).collect();
        (!due.is_empty()).then(|| {
            format!("settle-due: {} are decided and not settled. Run the settle skill now; a new message rides along as carried. A DECISIONS line is enough: do not wait for the queue item.", due.join(", "))
        })
    }

    /// Every file of decisions/ as one text, in the order of their names
    fn decisions_text(folder: &Path) -> String {
        let mut files: Vec<_> = fs::read_dir(folder).into_iter().flatten().filter_map(|e| e.ok()).map(|e| e.path()).collect();
        files.sort();
        files.iter().filter_map(|p| fs::read_to_string(p).ok()).collect::<Vec<_>>().join("\n")
    }

    /// Whether a DECISIONS line holds "topic <name>", or "(<date time>, <name>)" stamped at or after the topic opened
    pub fn decided(decisions: &str, name: &str, opened: Option<&str>) -> bool {
        let word = |at: usize| !decisions[at..].starts_with(|c: char| c.is_alphanumeric() || c == '-');
        let plain = format!("topic {name}");
        if decisions.match_indices(&plain).any(|(at, _)| word(at + plain.len())) {
            return true;
        }
        let stamped = format!(", {name})");
        decisions.match_indices(&stamped).any(|(at, _)| {
            let before = &decisions[..at];
            let stamp = before.get(before.len().saturating_sub(16)..).unwrap_or("");
            !stamp.starts_with(|c: char| c.is_ascii_digit()) || opened.is_none_or(|o| stamp >= o)
        })
    }
}

/// A topic still in dev/topics/ is due when its state says settled, or when it is not closed and DECISIONS names it
fn is_due(topic: &Topic, tools: &Path, decisions: &str) -> bool {
    if topic.settled() {
        return true;
    }
    if topic.state.starts_with("closed") {
        return false;
    }
    let opened = fs::read_to_string(tools.join("topics").join(format!("{}.md", topic.stem))).ok().and_then(|t| opened(&t));
    SettleDue::decided(decisions, &topic.stem, opened.as_deref())
}

/// The "YYYY-MM-DD HH:MM" after "Opened" in a topic file
fn opened(text: &str) -> Option<String> {
    let rest = &text[text.find("Opened")? + 6..];
    let stamp: String = rest.trim_start_matches([':', ' ']).chars().take(16).collect();
    (stamp.len() == 16 && stamp.as_bytes()[4] == b'-').then_some(stamp)
}
