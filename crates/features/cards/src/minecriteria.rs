use prw_answers::myprs::{ReviewCriteria, ReviewCriterion};

use crate::owncard::OwnReview;
use crate::review_notes::CriterionRow;

const OUT_OF_SCOPE: &str = "out of scope";

pub(crate) struct Criteria<'a> {
    review: Option<&'a OwnReview>,
}

impl<'a> Criteria<'a> {
    pub(crate) fn of(review: Option<&'a OwnReview>) -> Criteria<'a> {
        Criteria { review }
    }

    fn rows(&self) -> &'a [CriterionRow] {
        self.review.map_or(&[], |r| r.criteria.acs.as_slice())
    }

    pub(crate) fn count(&self) -> String {
        let rows = self.rows();
        if rows.is_empty() {
            return String::new();
        }
        let count = |verdict: &str| rows.iter().filter(|row| row.verdict == verdict).count();
        let met = format!("{} of {} met", count("met"), rows.len());
        match count(OUT_OF_SCOPE) {
            0 => met,
            out => format!("{met} · {out} out of scope"),
        }
    }

    pub(crate) fn typed(&self) -> Option<ReviewCriteria> {
        let review = self.review?;
        let rows = review.criteria.acs.as_slice();
        if rows.is_empty() && review.criteria.no_criteria != Some(true) {
            return None;
        }
        let numbered =
            review.criteria.acs_numbered == Some(true) || review.criteria.acs_from.is_none();
        let out = |row: &&CriterionRow| row.verdict == OUT_OF_SCOPE;
        let (last, first): (Vec<&CriterionRow>, Vec<&CriterionRow>) = rows.iter().partition(out);
        let rows: Vec<ReviewCriterion> = first
            .into_iter()
            .chain(last)
            .map(|row| criterion(row, numbered))
            .collect();
        Some(ReviewCriteria { rows })
    }
}

fn criterion(row: &CriterionRow, numbered: bool) -> ReviewCriterion {
    let n = if numbered {
        row.ac.clone()
    } else {
        "•".to_string()
    };
    ReviewCriterion {
        n,
        says: row.says.clone(),
        verdict: row.verdict.clone(),
    }
}
