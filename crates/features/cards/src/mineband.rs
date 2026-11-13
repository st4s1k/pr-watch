//! The My PRs band as `prw` draws it (`GET /my-prs`): how many PRs, how many in each state, whether anything goes
//! to GitHub by itself, and each card's row in the band's order. A fold you pressed is kept as `{open, kind}` and
//! holds until the card's word changes: from then on it is `stale`, and whoever keeps the folds forgets it.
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

/// The band from the status `answer`. `kept` gives a card's kept fold by its key ("orders#12"), none when you never
/// pressed its row, and a part of its fold by "orders#12 ready". `stale` names the cards whose kept fold was for another word: the rule opens or folds them again.
pub fn band(answer: &Value, kept: &dyn Fn(&str) -> Option<Value>, now: i64) -> Value {
    let mut rows: Vec<Row> = list(&answer["myPrs"]).iter().map(Row::of).collect();
    rows.sort_by(Row::order);
    let (mut cards, mut stale) = (Vec::new(), Vec::new());
    for row in &rows {
        let fold = kept(&row.key());
        if fold.as_ref().is_some_and(|fold| !row.holds(fold)) {
            stale.push(row.key());
        }
        cards.push(row.json(answer, now, row.open(fold.as_ref()), kept));
    }
    json!({
        "count": rows.len(), "counts": counts(&rows),
        "writes": WRITERS.iter().any(|switch| truthy(&answer[*switch]["on"])),
        "cards": cards, "stale": stale,
    })
}

/// What to keep for a press on the row of the card `key`: `{open, kind}`. None when the status has no such card.
pub fn fold(answer: &Value, key: &str, open: bool) -> Option<Value> {
    let mut rows = list(&answer["myPrs"]).iter().map(Row::of);
    let row = rows.find(|row| row.key() == key)?;
    Some(json!({"open": open, "kind": row.fold_kind()}))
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
