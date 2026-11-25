#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepoNames {
    pub key: String,
    pub switch: String,
}

impl RepoNames {
    pub fn of(repo: &str) -> Self {
        RepoNames {
            key: format!("repo {repo}"),
            switch: format!("Auto review {repo}"),
        }
    }
}
