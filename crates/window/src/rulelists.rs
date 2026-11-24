use crate::repostool::ReposAnswer;
use std::borrow::Cow;

pub struct RuleLists<'a> {
    pub repos: Vec<&'a str>,
    pub authors: Vec<&'a str>,
}

impl<'a> RuleLists<'a> {
    pub fn of(view: &'a ReposAnswer) -> Self {
        RuleLists {
            repos: std::iter::once("any repo")
                .chain(view.rules.repos.iter().map(String::as_str))
                .collect(),
            authors: std::iter::once("anyone")
                .chain(view.rules.authors.iter().map(String::as_str))
                .collect(),
        }
    }

    pub fn has_authors(&self) -> bool {
        self.authors.len() > 1
    }

    pub fn repo_options<'b>(&'b self, repo: &'b str) -> Cow<'b, [&'b str]> {
        if repo.is_empty() || self.repos.iter().skip(1).any(|watched| *watched == repo) {
            Cow::Borrowed(&self.repos)
        } else {
            Cow::Owned([self.repos.as_slice(), &[repo]].concat())
        }
    }
}
