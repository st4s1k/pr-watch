crate::textid::text_id!(RepoName, BadRepoName, "is not a repo name");

impl RepoName {
    pub(crate) fn from_known(text: String) -> RepoName {
        RepoName(text)
    }

    pub(crate) fn valid(text: &str) -> bool {
        !text.is_empty()
            && text != "."
            && !text.contains("..")
            && !text.chars().any(char::is_whitespace)
            && !text.contains(['/', '#', '@', '\\'])
    }
}

#[cfg(test)]
#[path = "tests/reponame.rs"]
mod tests;
