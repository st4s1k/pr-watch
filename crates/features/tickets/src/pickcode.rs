//! The last clue of the repo pick: the code names a ticket's title and text use (a snake_case name, a CamelCase class, a
//! `/path/{id}`) looked up in the code of each watched repo, one `gh search code` per name and repo. The repo that holds
//! the most of them is the pick; a tie, no repo or a search that fails everywhere is no pick. Only with two or more
//! repos watched: a lone repo is the pick anyway.
use std::collections::HashSet;
use std::time::Duration;

use prw_core::gh::Gh;
use prw_core::settings::Repo;
use serde_json::Value;

/// Names looked up at most: GitHub's search is rate limited.
const NAMES_MAX: usize = 12;
const LIMIT: Duration = Duration::from_secs(30);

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
pub fn names_in(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let paths = text
        .split_whitespace()
        .filter(|token| path(token))
        .map(|token| token.trim_end_matches(['.', ',', ';', ':', ')']));
    word_chars(text)
        .filter(|word| camel(word) || snake(word))
        .chain(paths)
        .filter(|name| seen.insert(*name))
        .take(NAMES_MAX)
        .map(String::from)
        .collect()
}

/// The repo with the most of `counts` ((repo, how many names its code holds)), none for no counts or a tie at the top.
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
fn holds(gh: &Gh, repo: &Repo, name: &str) -> Result<bool, String> {
    let args = [
        "search".to_string(),
        "code".into(),
        name.into(),
        "--repo".into(),
        repo.repo.clone(),
        "--json".into(),
        "path".into(),
        "--limit".into(),
        "1".into(),
    ];
    let reply = gh
        .call(&repo.host, &args, LIMIT)
        .map_err(|_| format!("gh search code failed in {}", repo.name))?;
    let found: Value = serde_json::from_str(&reply.out).unwrap_or(Value::Null);
    Ok(found.as_array().is_some_and(|list| !list.is_empty()))
}

/// The watched repo whose code holds the most names of `text`, or none.
#[allow(clippy::disallowed_methods)] // stray until github-owner
pub fn repo(watched: &[Repo], text: &str) -> Option<String> {
    let names = names_in(text);
    if watched.len() < 2 || names.is_empty() {
        return None;
    }
    let gh = Gh::find().ok()?;
    let mut counts = Vec::new();
    for repo in watched {
        let found: Vec<bool> = names
            .iter()
            .filter_map(|name| holds(&gh, repo, name).ok())
            .collect();
        // a repo whose every search failed is left out, as the old pick did
        if !found.is_empty() {
            counts.push((
                repo.name.clone(),
                found.iter().filter(|held| **held).count(),
            ));
        }
    }
    most(&counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_names_are_found_in_a_text() {
        let text =
            "Fix OrderService when void_flag is set, see /orders/{id}/void. Not API-12 or Fix.";
        assert_eq!(
            names_in(text),
            ["OrderService", "void_flag", "/orders/{id}/void"]
        );
    }

    #[test]
    fn the_repo_with_the_most_names_wins_and_a_tie_is_no_pick() {
        let counts = |a, b| vec![("orders".to_string(), a), ("ops".to_string(), b)];
        assert_eq!(most(&counts(2, 1)), Some("orders".into()));
        assert_eq!(most(&counts(1, 0)), Some("orders".into()));
        assert_eq!(most(&counts(1, 1)), None);
        assert_eq!(most(&counts(0, 0)), None);
    }
}
