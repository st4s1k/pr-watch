pub mod account;
mod commitauthor;
mod edit;
mod mergemethod;
mod page;
pub mod reviews;
mod state;
pub mod threads;
pub mod wrote;

pub use account::Unread;
pub use commitauthor::CommitAuthor;
pub use edit::Edit;
pub use mergemethod::MergeMethod;
pub use page::Page;
pub use reviews::{Facts, Inline, MergedReview, ReviewEvent, Standing};
pub use state::PrState;
pub use threads::Thread;
pub use wrote::{Why, Wrote};

use serde_json::Value;

const KINDS: [&str; 3] = ["rebase", "progress", "lock"];

pub struct Outdated;

impl Outdated {
    pub fn ids(comments: &[Value], me: &str, merged: bool) -> Vec<String> {
        let notes: Vec<(&Value, &str)> = comments
            .iter()
            .filter(|one| {
                one["author"]["login"]
                    .as_str()
                    .is_some_and(|login| login.eq_ignore_ascii_case(me))
            })
            .filter_map(|one| Some((one, Self::kind(one["body"].as_str()?)?)))
            .collect();
        let newest = |of: &str| {
            notes
                .iter()
                .rev()
                .find(|(_, kind)| *kind == of)
                .map(|n| n.0)
        };
        notes
            .iter()
            .filter(|(one, of)| merged || !newest(of).is_some_and(|last| std::ptr::eq(last, *one)))
            .filter(|(one, _)| one["isMinimized"] != true)
            .filter_map(|(one, _)| one["id"].as_str().map(String::from))
            .collect()
    }

    fn kind(body: &str) -> Option<&'static str> {
        if let Some(found) = KINDS.iter().find(|kind| {
            let marker = format!("<!-- pr-watch:{kind} -->");
            body.lines().any(|line| line.trim() == marker)
        }) {
            return Some(found);
        }
        let merged = body
            .strip_prefix('#')
            .map(|rest| rest.trim_start_matches(|c: char| c.is_ascii_digit()))
            .is_some_and(|rest| rest.starts_with(" merged; rebased on "));
        (body.starts_with("Rebased on ") || body.starts_with("Rebased onto ") || merged)
            .then_some("rebase")
    }
}
