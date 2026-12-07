use crate::Error;
use std::collections::HashSet;

use prw_core::branches::Branches;
use prw_types::settings::Repo;

const NAMES_MAX: usize = 12;

pub(crate) struct RepoPick<'a> {
    pub names: &'a [&'a str],
}

impl<'a> RepoPick<'a> {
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

    pub fn own_text(title: &str, components: &[&str], description: &str) -> String {
        let deployable = Self::after_label(description, &["deployable:"]);
        format!("{title} {} {deployable}", components.join(" "))
    }

    pub fn module_line(description: &str) -> String {
        Self::after_label(
            description,
            &[
                "repo / module:",
                "repo/module:",
                "repo / service:",
                "repo/service:",
            ],
        )
    }

    pub fn by_line(&self, own: &str, story: &str) -> Option<&'a str> {
        let found = [self.named(own), self.named(story)];
        match found.iter().find(|found| !found.is_empty()) {
            Some(found) if found.len() == 1 => Some(found[0]),
            _ => None,
        }
    }

    pub fn repo(&self, own: &str, story: &str, parent: &[&str]) -> Option<&'a str> {
        let from_parent: Vec<&'a str> = self
            .names
            .iter()
            .copied()
            .filter(|name| parent.contains(name))
            .collect();
        let clues = [from_parent, self.named(own), self.named(story)];
        match clues.iter().find(|found| !found.is_empty()) {
            Some(found) if found.len() == 1 => Some(found[0]),
            _ => None,
        }
    }

    fn word_chars(text: &str) -> impl Iterator<Item = &str> {
        text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|word| !word.is_empty())
    }

    fn camel(word: &str) -> bool {
        let mut chars = word.chars();
        chars.next().is_some_and(|first| first.is_ascii_uppercase()) && {
            let rest: String = chars.collect();
            rest.find(|c: char| c.is_ascii_lowercase())
                .is_some_and(|low| rest[low..].contains(|c: char| c.is_ascii_uppercase()))
        }
    }

    fn snake(word: &str) -> bool {
        word.starts_with(|c: char| c.is_ascii_lowercase())
            && !word.contains(|c: char| c.is_ascii_uppercase())
            && word.split('_').count() > 1
            && word.split('_').all(|part| !part.is_empty())
    }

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

    fn most(counts: &[(String, usize)]) -> Option<String> {
        let mut ranked: Vec<&(String, usize)> = counts.iter().filter(|(_, n)| *n > 0).collect();
        ranked.sort_by_key(|one| std::cmp::Reverse(one.1));
        match ranked[..] {
            [(repo, _)] => Some(repo.clone()),
            [(repo, top), (_, next), ..] if top > next => Some(repo.clone()),
            _ => None,
        }
    }

    fn holds(branches: &dyn Branches, repo: &Repo, name: &str) -> Result<bool, Error> {
        branches
            .code_holds(repo, name)
            .map_err(|_| Error::Refused(format!("gh search code failed in {}", repo.name)))
    }

    pub fn by_code(
        branches: Option<&dyn Branches>,
        watched: &[Repo],
        text: &str,
    ) -> Option<String> {
        let names = Self::names_in(text);
        if watched.len() < 2 || names.is_empty() {
            return None;
        }
        let branches = branches?;
        let mut counts = Vec::new();
        for repo in watched {
            let found: Vec<bool> = names
                .iter()
                .filter_map(|name| Self::holds(branches, repo, name).ok())
                .collect();
            if !found.is_empty() {
                counts.push((
                    repo.name.to_string(),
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
