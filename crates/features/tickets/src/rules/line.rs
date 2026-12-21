use prw_core::jira::adf;
use prw_types::settings::Repo;
use serde_json::Value;

use super::pullref::PullRef;
use super::storyfacts::StoryFacts;

pub struct Line {
    text: String,
    tokens: Vec<String>,
    links: Vec<(String, u64)>,
}

fn digits(text: &str) -> Option<u64> {
    (!text.is_empty() && text.chars().all(|c| c.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn keyed(token: &str) -> bool {
    let Some((project, number)) = token.rsplit_once('-') else {
        return false;
    };
    let mut chars = project.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && digits(number).is_some()
}

fn pulled(token: &str) -> Option<(String, u64)> {
    let (name, number) = token.rsplit_once('#')?;
    Some((name.to_lowercase(), digits(number)?))
}

impl Line {
    pub fn of(node: &Value) -> Line {
        let text = adf::plain(node).trim().to_string();
        let links = adf::links(node)
            .into_iter()
            .filter_map(Repo::pull_of)
            .map(|(repo, number)| (repo.repo.name().to_lowercase(), number.get()))
            .collect();
        Line {
            tokens: Self::tokens(&text),
            text,
            links,
        }
    }

    fn tokens(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for chunk in text
            .split_whitespace()
            .filter(|chunk| !chunk.contains("://"))
        {
            let mut current = String::new();
            for c in chunk.chars().chain(std::iter::once(' ')) {
                if c.is_alphanumeric() || "-#'_".contains(c) {
                    current.push(c);
                    continue;
                }
                let trimmed = current.trim_matches(['-', '\'']);
                if !trimmed.is_empty() {
                    found.push(trimmed.to_string());
                }
                current.clear();
            }
        }
        found
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn nothing(&self) -> bool {
        self.text
            .trim_end_matches('.')
            .eq_ignore_ascii_case("nothing")
    }

    pub fn keys(&self) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        for token in self
            .tokens
            .iter()
            .map(String::as_str)
            .filter(|one| keyed(one))
        {
            if !found.contains(&token) {
                found.push(token);
            }
        }
        found
    }

    pub fn lead_key(&self) -> Option<&str> {
        self.tokens
            .first()
            .map(String::as_str)
            .filter(|token| keyed(token))
    }

    fn written(&self) -> Vec<(String, u64)> {
        let mut found: Vec<(String, u64)> = Vec::new();
        let mut at = 0;
        while at < self.tokens.len() {
            let token = &self.tokens[at];
            let next = self.tokens.get(at + 1).and_then(|next| digits(next));
            if token.eq_ignore_ascii_case("pr") && next.is_some() {
                found.push((String::new(), next.unwrap_or_default()));
                at += 2;
                continue;
            }
            if let Some(one) = pulled(token) {
                found.push(one);
            }
            at += 1;
        }
        found
    }

    pub fn refs(&self, facts: &StoryFacts) -> Vec<PullRef> {
        let mut found: Vec<PullRef> = Vec::new();
        for (name, number) in self.written().into_iter().chain(self.links.clone()) {
            let at = if name.is_empty() {
                let same: Vec<usize> = facts
                    .pulls
                    .iter()
                    .enumerate()
                    .filter(|(_, pull)| pull.number.get() == number)
                    .map(|(at, _)| at)
                    .collect();
                match same.as_slice() {
                    [one] => Some(*one),
                    _ => None,
                }
            } else {
                facts.pull_called(&name, number)
            };
            let one = at.map_or_else(|| PullRef::Other(format!("{name}#{number}")), PullRef::Pull);
            if !found.contains(&one) {
                found.push(one);
            }
        }
        found
    }

    pub fn words_left(&self) -> Vec<String> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < self.tokens.len() {
            let token = &self.tokens[at];
            let next = self.tokens.get(at + 1).and_then(|next| digits(next));
            if token.eq_ignore_ascii_case("pr") && next.is_some() {
                at += 2;
                continue;
            }
            at += 1;
            if keyed(token) || pulled(token).is_some() || digits(token).is_some() {
                continue;
            }
            found.push(token.to_lowercase());
        }
        found
    }
}

#[cfg(test)]
#[path = "tests/line.rs"]
mod tests;
