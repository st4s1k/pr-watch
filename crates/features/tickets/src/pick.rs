//! The repo a ticket is built in. A "Repo / Module:" line of the ticket, else of its story, decides first. Then the
//! ticket's own words win: a watched repo's name in its title, its components or
//! its "Deployable:" line. Only when they name none, the story's open PRs and the PRs of its sibling subtasks (merged ones only when they changed code) do (one repo, not
//! several), then the same words of its story, then the code names its text uses (`by_code`). Two repos named at
//! one step is no pick. Nothing else is guessed: no pick means the plan session names the repo (`prw repo`).
//!
//! The last clue is the code names a ticket's title and text use (a snake_case name, a CamelCase class, a
//! `/path/{id}`) looked up in the code of each watched repo, one `gh search code` per name and repo. The repo that
//! holds the most of them is the pick; a tie, no repo or a search that fails everywhere is no pick. Only with two or
//! more repos watched: a lone repo is the pick anyway.
use crate::Error;
use std::collections::HashSet;

use prw_core::github::Github;
use prw_core::settings::Repo;

/// Names looked up at most: GitHub's search is rate limited.
const NAMES_MAX: usize = 12;

/// The pick among the watched repos `names`.
pub(crate) struct RepoPick<'a> {
    pub names: &'a [&'a str],
}

impl<'a> RepoPick<'a> {
    /// The watched repos `text` names, each once, as whole words (`orders` is not in `preorders`).
    fn named(&self, text: &str) -> Vec<&'a str> {
        let text = text.to_lowercase();
        let word = |c: char| c.is_alphanumeric() || c == '_';
        self.names
            .iter()
            .copied()
            .filter(|name| {
                let name = name.to_lowercase();
                text.match_indices(&name).any(|(at, found)| {
                    let before = text[..at].chars().next_back();
                    let after = text[at + found.len()..].chars().next();
                    !before.is_some_and(word) && !after.is_some_and(word)
                })
            })
            .collect()
    }

    /// What follows `label` on the first line of `description` that starts with it ("" for none).
    fn after_label(description: &str, labels: &[&str]) -> String {
        description
            .lines()
            .find_map(|line| {
                let line = line.trim().to_lowercase();
                labels
                    .iter()
                    .find_map(|label| line.strip_prefix(label).map(str::to_string))
            })
            .unwrap_or_default()
    }

    /// The ticket's own text for the pick: title, components and the "Deployable:" line of its description.
    pub fn own_text(title: &str, components: &[&str], description: &str) -> String {
        let deployable = Self::after_label(description, &["deployable:"]);
        format!("{title} {} {deployable}", components.join(" "))
    }

    /// The "Repo / Module:" line of a description: the author saying where the work goes ("" for none).
    pub fn module_line(description: &str) -> String {
        Self::after_label(description, &["repo / module:", "repo/module:"])
    }

    /// The repo a "Repo / Module:" line names: the ticket's line first, else its story's; a line that names no
    /// watched repo is no clue, and one that names two is no pick.
    pub fn by_line(&self, own: &str, story: &str) -> Option<&'a str> {
        let found = [self.named(own), self.named(story)];
        match found.iter().find(|found| !found.is_empty()) {
            Some(found) if found.len() == 1 => Some(found[0]),
            _ => None,
        }
    }

    /// The repo of the ticket, or none. `parent` holds the repos of the parent's merged PRs that changed code, `story`
    /// the story's own text (its title, components and "Deployable:" line).
    pub fn repo(&self, own: &str, story: &str, parent: &[&str]) -> Option<&'a str> {
        let from_parent: Vec<&'a str> = self
            .names
            .iter()
            .copied()
            .filter(|name| parent.contains(name))
            .collect();
        let clues = [self.named(own), from_parent, self.named(story)];
        // the first clue that names a repo decides, and it must name one only
        match clues.iter().find(|found| !found.is_empty()) {
            Some(found) if found.len() == 1 => Some(found[0]),
            _ => None,
        }
    }

    fn word_chars(text: &str) -> impl Iterator<Item = &str> {
        text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|word| !word.is_empty())
    }

    /// `OrderService`, `VoidFlagTest2`: an upper case start, then a lower case letter, then an upper case one.
    fn camel(word: &str) -> bool {
        let mut chars = word.chars();
        chars.next().is_some_and(|first| first.is_ascii_uppercase()) && {
            let rest: String = chars.collect();
            rest.find(|c: char| c.is_ascii_lowercase())
                .is_some_and(|low| rest[low..].contains(|c: char| c.is_ascii_uppercase()))
        }
    }

    /// `void_flag`: lower case start, parts joined by `_`.
    fn snake(word: &str) -> bool {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && !word.contains(|c: char| c.is_ascii_uppercase())
            && word.split('_').count() > 1
            && word.split('_').all(|part| !part.is_empty())
    }

    /// `/orders/{id}`: two or more segments.
    fn path(token: &str) -> bool {
        let token = token.trim_end_matches(['.', ',', ';', ':', ')']);
        token.starts_with('/')
            && token[1..].split('/').count() > 1
            && token[1..].split('/').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_alphanumeric() || "_{}-".contains(c))
            })
    }

    /// The code names `text` uses, each once, in order, at most `NAMES_MAX`.
    fn names_in(text: &str) -> Vec<String> {
        let mut seen = HashSet::new();
        let paths = text
            .split_whitespace()
            .filter(|token| Self::path(token))
            .map(|token| token.trim_end_matches(['.', ',', ';', ':', ')']));
        Self::word_chars(text)
            .filter(|word| Self::camel(word) || Self::snake(word))
            .chain(paths)
            .filter(|name| seen.insert(*name))
            .take(NAMES_MAX)
            .map(String::from)
            .collect()
    }

    /// The repo with the most of `counts` ((repo, how many names its code holds)), none for no counts or a tie at the
    /// top.
    fn most(counts: &[(String, usize)]) -> Option<String> {
        let mut ranked: Vec<&(String, usize)> = counts.iter().filter(|(_, n)| *n > 0).collect();
        ranked.sort_by_key(|one| std::cmp::Reverse(one.1));
        match ranked[..] {
            [(repo, _)] => Some(repo.clone()),
            [(repo, top), (_, next), ..] if top > next => Some(repo.clone()),
            _ => None,
        }
    }

    /// True when the code of `repo` holds `name`; an error when the search failed.
    fn holds(github: &Github, repo: &Repo, name: &str) -> Result<bool, Error> {
        github
            .code_holds(repo, name)
            .map_err(|_| Error::Refused(format!("gh search code failed in {}", repo.name)))
    }

    /// The watched repo whose code holds the most names of `text`, or none.
    pub fn by_code(watched: &[Repo], text: &str) -> Option<String> {
        let names = Self::names_in(text);
        if watched.len() < 2 || names.is_empty() {
            return None;
        }
        let github = Github::find().ok()?;
        let mut counts = Vec::new();
        for repo in watched {
            let found: Vec<bool> = names
                .iter()
                .filter_map(|name| Self::holds(&github, repo, name).ok())
                .collect();
            // a repo whose every search failed is left out, as the old pick did
            if !found.is_empty() {
                counts.push((
                    repo.name.clone(),
                    found.iter().filter(|held| **held).count(),
                ));
            }
        }
        Self::most(&counts)
    }
}

#[cfg(test)]
#[path = "tests/pick.rs"]
mod tests;
