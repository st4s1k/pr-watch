//! What Save asks when the form turns on a switch that writes to GitHub by itself: Auto-rebase, Auto-merge. Settings
//! sends nothing before Save, so the question sits on the Save button. The dashboard's same switches ask with the same
//! words (`dashboard/ui/mineswitches/mineswitches.js`, `SURE`): a change of words here is a change there.
use serde_json::{json, Value};

use crate::form::Form;
use crate::table;
use crate::values::{shown, Doc};

const REBASE: &str = "auto_rebase.on";
const MERGE: &str = "auto_merge.on";

/// The question Save asks before a switch that writes to GitHub.
pub struct Sure;

impl Sure {
    /// Whether the form ticks the switch `key` while it is saved (or by default) off.
    fn turned_on(doc: &Doc, defaults: &Value, sent: &Form, key: &str) -> bool {
        let part = table::SETTINGS
            .iter()
            .flat_map(|s| s.parts)
            .find(|p| p.key == key);
        sent.one(key) == "1" && part.is_some_and(|part| shown(doc, defaults, part) == "0")
    }

    /// The question of Save, as `{"title", "sub"}`; Null when the form turns neither switch on.
    pub fn question(doc: &Doc, defaults: &Value, sent: &Form) -> Value {
        let on = |key| Self::turned_on(doc, defaults, sent, key);
        let (title, sub) = match (on(REBASE), on(MERGE)) {
        (false, false) => return Value::Null,
        (true, false) => (
            "Rebase your PRs by itself?",
            "Each later check rebases a PR of yours that is behind and force-pushes it. CI reruns and approvals may drop. Off stops more.",
        ),
        (false, true) => (
            "Merge your approved PRs by itself?",
            "Each later check merges a PR of yours that is approved and green. A merge cannot be undone. Off stops more.",
        ),
        (true, true) => (
            "Rebase and merge your PRs by itself?",
            "Each later check rebases a PR of yours that is behind and force-pushes it, and merges one that is approved and green. A merge cannot be undone. Off stops more.",
        ),
    };
        json!({"title": title, "sub": sub})
    }
}
