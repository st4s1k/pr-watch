//! The ticket's criteria in an opened My PRs card's Review row, as `prw` works them out from the review's `acs`: the
//! count on the row's button ("AC 8 of 10 met · 1 out of scope"), each criterion in scope first and out of scope last
//! with where it is met and its test, and where the criteria came from, or that the ticket has none. Named as the
//! ticket names them, numbered only when it numbers them (~/.pr-watch-dev/mockups/specs/acs-kinds-accepted.png). The template
//! (`mine_review.html`) writes them out, as the page's `criteriaUi` did.
use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy};
use crate::mineitems::js_string;

const OUT_OF_SCOPE: &str = "out of scope";

/// The criteria of one review (`pr.review`).
pub(crate) struct Criteria<'a> {
    review: &'a Value,
}

impl<'a> Criteria<'a> {
    pub(crate) fn of(review: &'a Value) -> Criteria<'a> {
        Criteria { review }
    }

    fn rows(&self) -> &'a [Value] {
        list(&self.review["acs"])
    }

    /// The summary the Review row's button says, "" with no criteria.
    pub(crate) fn count(&self) -> String {
        let rows = self.rows();
        if rows.is_empty() {
            return String::new();
        }
        let count = |verdict: &str| rows.iter().filter(|row| row["verdict"] == verdict).count();
        let met = format!("{} of {} met", count("met"), rows.len());
        let from = text(&self.review["acs_from"]);
        let first = if from.is_empty() || names_ac(from) {
            format!("AC {met}")
        } else {
            format!("{from}: {met}")
        };
        match count(OUT_OF_SCOPE) {
            0 => first,
            out => format!("{first} · {out} out of scope"),
        }
    }

    /// The criteria as the template writes them; null with none and no word that the ticket has none.
    pub(crate) fn json(&self, key: &str) -> Value {
        let rows = self.rows();
        let ticket = match text(&self.review["acs_key"]) {
            "" => text(&self.review["ticket"]),
            keyed => keyed,
        };
        if rows.is_empty() {
            let none = truthy(&self.review["noCriteria"]);
            return match none {
                true => json!({"rows": [], "source": null, "none": {"ticket": ticket}}),
                false => Value::Null,
            };
        }
        let numbered = self.review["acs_numbered"] == true
            || !self
                .review
                .as_object()
                .is_some_and(|map| map.contains_key("acs_from"));
        let out = |row: &&Value| row["verdict"] == OUT_OF_SCOPE;
        let (last, first): (Vec<&Value>, Vec<&Value>) = rows.iter().partition(out);
        let each: Vec<Value> = first
            .into_iter()
            .chain(last)
            .map(|row| row_json(row, numbered, key))
            .collect();
        let from = text(&self.review["acs_from"]);
        let source = (!from.is_empty()).then(|| json!({"ticket": ticket, "from": from}));
        json!({"rows": each, "source": source, "none": null})
    }
}

/// One criterion: its number or bullet, the ticket's words, where it is met and its test, its verdict and its Ask ›.
fn row_json(row: &Value, numbered: bool, key: &str) -> Value {
    let (ac, verdict) = (js_string(&row["ac"]), js_string(&row["verdict"]));
    let file = text(&row["file"]);
    let name = file.rsplit('/').next().unwrap_or(file);
    let line = if truthy(&row["line"]) {
        js_string(&row["line"])
    } else {
        String::new()
    };
    let at = if line.is_empty() {
        String::new()
    } else {
        format!(":{line}")
    };
    let label = if numbered {
        format!("AC {ac}")
    } else {
        ac.clone()
    };
    let head = match file.is_empty() {
        true => label,
        false => format!("{label} · {name}{at}"),
    };
    let test = match truthy(&row["test"]) {
        true => json!({"kind": "test", "text": text(&row["test"])}),
        false => json!({"kind": "none", "text": "no test"}),
    };
    let under = if file.is_empty() {
        match (verdict.as_str(), truthy(&row["test"])) {
            ("missed", _) => vec![json!({"kind": "none", "text": "Not in the change"})],
            (OUT_OF_SCOPE, false) => Vec::new(),
            _ => vec![test],
        }
    } else {
        let link = truthy(&row["link"]);
        let title = match link {
            true => format!("{file}: where the code meets it, on GitHub"),
            false => file.to_string(),
        };
        let place = json!({"kind": "file", "name": name, "line": line, "title": title,
            "url": link.then(|| text(&row["link"]))});
        vec![place, test]
    };
    let says = text(&row["says"]);
    json!({
        "class": format!("ac-{}", verdict.replace(' ', "-")), "n": if numbered { ac.as_str() } else { "•" },
        "says": says, "under": under, "verdict": verdict,
        "ask": {"id": format!("{key} ac-{ac}"), "head": head, "words": says},
    })
}

/// Whether the ticket's own name for its criteria is "Acceptance criteria" or "ACs": the count then says "AC".
fn names_ac(from: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let lower = from
        .trim_start_matches(|c: char| !word(c))
        .to_ascii_lowercase();
    if let Some(after) = lower.strip_prefix("acceptance") {
        if after.trim_start().starts_with("criteri") {
            return true;
        }
    }
    let Some(after) = lower.strip_prefix('a') else {
        return false;
    };
    let after = after.strip_prefix('.').unwrap_or(after);
    let Some(after) = after.strip_prefix('c') else {
        return false;
    };
    let bare = |rest: &str| !rest.starts_with(|c: char| c.is_ascii_lowercase());
    let dotted = after.strip_prefix('.');
    let fits = |rest: &str| bare(rest) || rest.strip_prefix('s').is_some_and(bare);
    fits(after) || dotted.is_some_and(fits)
}
