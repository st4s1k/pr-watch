// The runner row's source file, <answer>.source: where a run goes and on which model.
use super::agy::Agy;
use super::Settings;
use crate::reader::agy::AgyCatalog;
use serde::Serialize;

#[derive(Serialize)]
pub struct SourceFile<'a> {
    source: &'a str,
    model: &'a str,
    effort: &'a str,
    out_till: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<Review<'a>>,
}

/// The review after a build: its model and effort
#[derive(Serialize)]
struct Review<'a> {
    model: &'a str,
    effort: &'a str,
}

impl SourceFile<'_> {
    /// Where a run goes and on which model, for the dev board's runner row (<answer>.source, JSON): Antigravity with its model
    /// and effort (`agy_model`: agy's id), or Claude with the lane's (empty for "default": the board reads what live saw), and when Antigravity is out
    /// till when a Claude run follows a refusal (seconds since 1970, 0 for none); `review`: the settings of the review after this
    /// build (an M, L or XL build), none for a session with no review after it
    pub fn of(
        on_agy: bool,
        s: &Settings,
        agy_model: &str,
        out_till: i64,
        review: Option<&Settings>,
        cat: &AgyCatalog,
    ) -> String {
        let review = review.map(|r| Review {
            model: &r.model,
            effort: &r.effort,
        });
        let source = if on_agy {
            SourceFile {
                source: "antigravity",
                model: agy_model,
                effort: Agy::effort(agy_model, s, cat),
                out_till: 0,
                review,
            }
        } else {
            SourceFile {
                source: "claude",
                model: &s.model,
                effort: &s.effort,
                out_till,
                review,
            }
        };
        serde_json::to_string(&source).unwrap_or_default()
    }
}
