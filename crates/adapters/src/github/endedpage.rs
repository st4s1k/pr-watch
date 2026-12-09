use prw_core::githost::EndedPr;
use prw_types::PrNumber;

use super::fields::Fields;

pub(super) struct EndedPage {
    pub(super) prs: Vec<EndedPr>,
    pub(super) next: Option<String>,
}

impl EndedPage {
    pub(super) fn read(text: &str) -> Result<EndedPage, serde_json::Error> {
        let page: serde_json::Value = serde_json::from_str(text)?;
        let search = Fields(&page["data"]["search"]);
        let info = search.get("pageInfo");
        Ok(EndedPage {
            prs: search
                .each("nodes", Self::pr)
                .into_iter()
                .flatten()
                .collect(),
            next: (info.0["hasNextPage"] == true)
                .then(|| info.some_text("endCursor"))
                .flatten(),
        })
    }

    fn pr(one: &Fields<'_>) -> Option<EndedPr> {
        Some(EndedPr {
            repo: one.get("repository").some_text("nameWithOwner")?,
            number: PrNumber::new(one.0["number"].as_u64()?),
            title: one.text("title"),
            url: one.text("url"),
            head: one.text("headRefName"),
            body: one.text("body"),
            closed: one.text("closedAt"),
            merged: one.some_text("mergedAt"),
        })
    }
}

#[cfg(test)]
#[path = "tests/endedpage.rs"]
mod tests;
