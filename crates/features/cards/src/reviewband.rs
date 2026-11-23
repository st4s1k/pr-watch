//! The PR reviews bands for the native window: the open PRs of others by whose turn it is, each band newest first (the
//! Queued one in the order the reviews start), each PR as a row. The page works the same out in `renderPrs` of
//! `dashboard/index.html` and `bandfold.js`; the window only draws what is here. A band's fold is kept by its name.
use prw_core::clock;
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};
use crate::queueorder::QueueOrder;
use crate::reviewrow::ReviewRow;

/// What a folded band says when nothing in it needs you.
const CALM: &str = "nothing needs you";

/// One band of the table: its name (a PR's `turn`), its heading, the words after a folded heading, the words of an empty
/// band that always shows, whether it starts folded, and whether its cards stay closed until you open one (only Your turn
/// and Ready show theirs, as the page's `bandfold.js` has it).
struct Band {
    name: &'static str,
    title: &'static str,
    said: &'static str,
    empty: &'static str,
    folded: bool,
    closed: bool,
}

/// The bands, in the order they stand.
const BANDS: [Band; 7] = [
    Band {
        name: "me",
        title: "Your turn",
        said: "",
        empty: "Nothing needs you right now",
        folded: false,
        closed: false,
    },
    Band {
        name: "ready",
        title: "Ready for your approval",
        said: "",
        empty: "",
        folded: false,
        closed: false,
    },
    Band {
        name: "reviewing",
        title: "Reviewing now",
        said: "",
        empty: "",
        folded: false,
        closed: true,
    },
    Band {
        name: "queued",
        title: "Queued",
        said: CALM,
        empty: "",
        folded: false,
        closed: true,
    },
    Band {
        name: "author",
        title: "Author's turn",
        said: CALM,
        empty: "",
        folded: false,
        closed: true,
    },
    Band {
        name: "done",
        title: "Quiet",
        said: CALM,
        empty: "",
        folded: true,
        closed: true,
    },
    Band {
        name: "skipped",
        title: "Not reviewed",
        said: "a rule in Settings leaves them out",
        empty: "",
        folded: true,
        closed: true,
    },
];

/// The PR reviews bands.
pub struct ReviewBand;

impl ReviewBand {
    /// The bands from the status `answer`: `{bands, loading, none}`. A band is `{name, title, count, said, empty, folded,
    /// closed, rows}`; one with no PR is left out, Your turn aside, which says its `empty` words. `kept` gives a band's kept fold
    /// (`true` for open) by its name, none when you never pressed it. `loading` is the words before the first check has
    /// read the cards, `none` the words while no repo is watched; both null otherwise.
    pub fn window(answer: &Value, kept: &dyn Fn(&str) -> Option<bool>, now: i64) -> Value {
        let prs: Vec<&Value> = list(&answer["repos"])
            .iter()
            .flat_map(|repo| list(&repo["prs"]))
            .collect();
        let bands: Vec<Value> = BANDS
            .iter()
            .filter_map(|band| {
                let own: Vec<&Value> = prs
                    .iter()
                    .copied()
                    .filter(|pr| pr["turn"] == band.name)
                    .collect();
                if own.is_empty() && band.name != "me" {
                    return None;
                }
                let own = Self::in_order(band, own);
                Some(Self::json(band, &own, kept(band.name), answer, now))
            })
            .collect();
        let watched = !list(&answer["repos"]).is_empty();
        json!({
            "bands": bands, "loading": Self::loading(answer),
            "none": (!watched).then_some("No repos watched yet. Add one with + on the Repos line."),
        })
    }

    /// Whether the table has a band of this name: only those keep a fold.
    pub fn has(name: &str) -> bool {
        BANDS.iter().any(|band| band.name == name)
    }

    /// A band's PRs in its order: the review queue's for Queued, else the ones that moved last first, the repos mixed and
    /// the ones with no known time last. A tie keeps the order the status gave.
    fn in_order<'a>(band: &Band, own: Vec<&'a Value>) -> Vec<&'a Value> {
        if band.name == "queued" {
            return QueueOrder::theirs(&own);
        }
        let mut sorted = own;
        sorted
            .sort_by_key(|pr| std::cmp::Reverse(clock::parse(text(&pr["activeAt"])).unwrap_or(0)));
        sorted
    }

    fn json(band: &Band, own: &[&Value], kept: Option<bool>, answer: &Value, now: i64) -> Value {
        let rows: Vec<Value> = own
            .iter()
            .map(|pr| ReviewRow::of(pr, band.name, answer, now))
            .collect();
        json!({
            "name": band.name, "title": band.title, "count": rows.len(),
            "said": if rows.is_empty() { CALM } else { band.said }, "empty": band.empty,
            "folded": kept.map_or(band.folded, |open| !open), "closed": band.closed, "rows": rows,
        })
    }

    /// Why there is no PR yet: the first check has not read the cards. Null once it has.
    fn loading(answer: &Value) -> Value {
        if !truthy(&answer["loading"]) {
            return Value::Null;
        }
        let watcher = &answer["watcher"];
        let words = if truthy(&watcher["checking"]) {
            "Checking GitHub for the first time…"
        } else if watcher["interval"].as_i64() == Some(0) {
            "No cards yet · press Check now"
        } else {
            "No cards yet · they come with the first check"
        };
        json!(words)
    }
}

#[cfg(test)]
#[path = "tests/reviewband.rs"]
mod tests;
