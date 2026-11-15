//! The My PRs band as `prw` draws it (`GET /my-prs`): how many PRs, how many in each state, whether anything goes
//! to GitHub by itself, and each card's row in the band's order. A fold you pressed is kept as open or closed and
//! holds until your next press.
use serde_json::{json, Value};

use crate::mineentry::{list, truthy};
use crate::minerow::Row;

/// The words under the title after "N need you", each with the kinds it counts; none of a kind leaves its word out.
const COUNTS: [(&[&str], &str); 6] = [
    (&["reviewing"], "reviewing"),
    (&["queued"], "queued"),
    (&["basemoved"], "base moved"),
    (&["unreviewed"], "not reviewed"),
    (&["waiting"], "waiting"),
    (&["clean", "checks"], "clean"),
];

/// The switches that send to GitHub by themselves: with one on, the note no longer says "nothing goes to GitHub".
const WRITERS: [&str; 2] = ["autoRebase", "autoMerge"];

/// The My PRs band.
pub struct MineBand;

impl MineBand {
    /// The band from the status `answer`. `kept` gives a card's kept fold (`true` or `false`) by its key ("orders#12"), none
    /// when you never pressed its row, and a part of its fold by "orders#12 ready".
    pub fn band(answer: &Value, kept: &dyn Fn(&str) -> Option<Value>, now: i64) -> Value {
        let mut rows: Vec<Row> = list(&answer["myPrs"]).iter().map(Row::of).collect();
        rows.sort_by(Row::order);
        let cards: Vec<Value> = rows
            .iter()
            .map(|row| row.json(answer, now, row.open(kept(&row.key()).as_ref()), kept))
            .collect();
        json!({
            "count": rows.len(), "counts": Self::counts(&rows),
            "writes": WRITERS.iter().any(|switch| truthy(&answer[*switch]["on"])),
            "cards": cards,
        })
    }

    /// Whether the status has a card of this key.
    pub fn has(answer: &Value, key: &str) -> bool {
        list(&answer["myPrs"])
            .iter()
            .map(Row::of)
            .any(|row| row.key() == key)
    }

    /// "2 need you", "1 reviewing", ...: the ones that need you first, and counted only there.
    fn counts(rows: &[Row]) -> Vec<Value> {
        let said = |count: usize, word: &str, strong: bool| json!({"count": count, "word": word, "strong": strong});
        let calm = |kinds: &[&str]| {
            let counted = |row: &&Row| !row.needs() && kinds.contains(&row.kind());
            rows.iter().filter(counted).count()
        };
        let needing = rows.iter().filter(|row| row.needs()).count();
        let rest = COUNTS
            .iter()
            .map(|(kinds, word)| said(calm(kinds), word, false));
        let all = std::iter::once(said(needing, "need you", true)).chain(rest);
        all.filter(|part| part["count"] != 0).collect()
    }
}
