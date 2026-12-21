use crate::reponame::RepoName;

crate::textid::text_id!(RepoSlug, BadRepoSlug, "is not a repo (owner/name)");

impl RepoSlug {
    pub fn owner(&self) -> &str {
        self.0.split_once('/').map_or("", |(owner, _)| owner)
    }

    pub fn name(&self) -> &str {
        self.0.split_once('/').map_or("", |(_, name)| name)
    }

    pub fn short_name(&self) -> RepoName {
        RepoName::from_known(self.name().to_string())
    }

    fn valid(text: &str) -> bool {
        let Some((owner, name)) = text.split_once('/') else {
            return false;
        };
        RepoName::valid(owner) && RepoName::valid(name)
    }
}

#[cfg(test)]
#[path = "tests/reposlug.rs"]
mod tests;
