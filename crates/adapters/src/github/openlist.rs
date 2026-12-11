use prw_core::githost::OpenPr;
use prw_types::PrNumber;
use serde_json::Value;

use super::fields::Fields;

pub(super) struct OpenList;

impl OpenList {
    pub(super) fn read(list: &[Value]) -> Vec<OpenPr> {
        list.iter()
            .filter_map(|one| Self::pr(&Fields(one)))
            .collect()
    }

    fn pr(one: &Fields<'_>) -> Option<OpenPr> {
        Some(OpenPr {
            number: PrNumber::new(one.0["number"].as_u64()?),
            title: one.text("title"),
            by: one.login(),
            head: one.text("headRefName"),
            base: one.text("baseRefName"),
            state: one.text("state"),
        })
    }
}

#[cfg(test)]
#[path = "tests/openlist.rs"]
mod tests;
