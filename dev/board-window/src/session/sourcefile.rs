use super::agy::Agy;
use super::Settings;
use crate::reader::agy::AgyCatalog;
use crate::reader::sources::Step;
use prw_core::cli::Cli;
use serde::Serialize;

#[derive(Serialize)]
pub struct SourceFile<'a> {
    source: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    step: &'a str,
    model: &'a str,
    effort: &'a str,
    out_till: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<Review<'a>>,
}

#[derive(Serialize)]
struct Review<'a> {
    model: &'a str,
    effort: &'a str,
}

impl SourceFile<'_> {
    pub fn cloud(link: &str) -> String {
        let source = SourceFile {
            source: "cloud",
            step: "",
            model: "",
            effort: "",
            out_till: 0,
            link: Some(link),
            review: None,
        };
        serde_json::to_string(&source).unwrap_or_default()
    }

    pub fn of(
        step: Step,
        s: &Settings,
        agy_model: &str,
        out_till: i64,
        review: Option<&Settings>,
        cat: &AgyCatalog,
    ) -> String {
        let review = review.map(|r| {
            let effort = if step.cli() == Cli::Agy {
                Agy::effort(&r.model, r, cat)
            } else {
                &r.effort
            };
            Review {
                model: &r.model,
                effort,
            }
        });
        let source = if step.cli() == Cli::Agy {
            SourceFile {
                source: "antigravity",
                step: step.word(),
                model: agy_model,
                effort: Agy::effort(agy_model, s, cat),
                out_till: 0,
                link: None,
                review,
            }
        } else {
            SourceFile {
                source: Cli::Claude.word(),
                step: if step == Step::Api {
                    "api"
                } else {
                    "subscription"
                },
                model: &s.model,
                effort: &s.effort,
                out_till,
                link: None,
                review,
            }
        };
        serde_json::to_string(&source).unwrap_or_default()
    }
}
