use std::fmt;
use std::str::FromStr;

use crate::reponame::RepoName;
use crate::reposlug::RepoSlug;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RepoRef {
    Name(RepoName),
    Slug(RepoSlug),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadRepoRef(String);

impl RepoRef {
    pub fn as_str(&self) -> &str {
        match self {
            RepoRef::Name(name) => name.as_str(),
            RepoRef::Slug(slug) => slug.as_str(),
        }
    }

    pub fn short_name(&self) -> RepoName {
        match self {
            RepoRef::Name(name) => name.clone(),
            RepoRef::Slug(slug) => slug.short_name(),
        }
    }
}

impl From<RepoName> for RepoRef {
    fn from(name: RepoName) -> RepoRef {
        RepoRef::Name(name)
    }
}

impl From<RepoSlug> for RepoRef {
    fn from(slug: RepoSlug) -> RepoRef {
        RepoRef::Slug(slug)
    }
}

impl fmt::Display for RepoRef {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.as_str())
    }
}

impl FromStr for RepoRef {
    type Err = BadRepoRef;

    fn from_str(text: &str) -> Result<RepoRef, BadRepoRef> {
        if text.contains('/') {
            text.parse::<RepoSlug>()
                .map(RepoRef::Slug)
                .map_err(|_| BadRepoRef(text.to_string()))
        } else {
            text.parse::<RepoName>()
                .map(RepoRef::Name)
                .map_err(|_| BadRepoRef(text.to_string()))
        }
    }
}

impl fmt::Display for BadRepoRef {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} is not a repo", self.0)
    }
}

impl std::error::Error for BadRepoRef {}

#[cfg(test)]
#[path = "tests/reporef.rs"]
mod tests;
