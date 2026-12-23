use prw_answers::myprs::{ReviewCriteria, ReviewCriterion};
use serde_json::Value;

use crate::mineentry::{list, text, truthy};
use crate::mineitems::js_string;

const OUT_OF_SCOPE: &str = "out of scope";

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

    pub(crate) fn count(&self) -> String {
        let rows = self.rows();
        if rows.is_empty() {
            return String::new();
        }
        let count = |verdict: &str| rows.iter().filter(|row| row["verdict"] == verdict).count();
        let met = format!("{} of {} met", count("met"), rows.len());
        match count(OUT_OF_SCOPE) {
            0 => met,
            out => format!("{met} · {out} out of scope"),
        }
    }

    pub(crate) fn typed(&self) -> Option<ReviewCriteria> {
        let rows = self.rows();
        if rows.is_empty() && !truthy(&self.review["noCriteria"]) {
            return None;
        }
        let numbered = self.review["acs_numbered"] == true
            || !self
                .review
                .as_object()
                .is_some_and(|map| map.contains_key("acs_from"));
        let out = |row: &&Value| row["verdict"] == OUT_OF_SCOPE;
        let (last, first): (Vec<&Value>, Vec<&Value>) = rows.iter().partition(out);
        let rows: Vec<ReviewCriterion> = first
            .into_iter()
            .chain(last)
            .map(|row| criterion(row, numbered))
            .collect();
        Some(ReviewCriteria { rows })
    }
}

fn criterion(row: &Value, numbered: bool) -> ReviewCriterion {
    let n = if numbered {
        js_string(&row["ac"])
    } else {
        "•".to_string()
    };
    ReviewCriterion {
        n,
        says: text(&row["says"]).to_string(),
        verdict: js_string(&row["verdict"]),
    }
}
