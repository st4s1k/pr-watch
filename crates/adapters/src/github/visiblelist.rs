use prw_core::githost::VisibleRepo;
use serde_json::Value;

pub(super) struct VisibleList;

impl VisibleList {
    pub(super) fn read(items: &[Value]) -> Vec<VisibleRepo> {
        items
            .iter()
            .filter(|one| one["archived"] != true)
            .filter_map(|one| {
                let repo = one["full_name"].as_str()?;
                Some(VisibleRepo {
                    repo: repo.into(),
                    private: one["private"] == true,
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/visiblelist.rs"]
mod tests;
