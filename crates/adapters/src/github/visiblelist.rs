use prw_core::githost::VisibleRepo;

pub(super) struct VisibleList;

impl VisibleList {
    pub(super) fn read(text: &str) -> Vec<VisibleRepo> {
        text.lines()
            .filter_map(|line| {
                let (repo, private) = line.split_once('\t')?;
                Some(VisibleRepo {
                    repo: repo.into(),
                    private: private == "true",
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/visiblelist.rs"]
mod tests;
