//! Jira's people search, for a mention in a comment and for a draft's assignee: the one active person whose Jira name
//! starts a text. Each caller words its own refusal.
use prw_core::jira::{Fail, Jira};
use serde_json::Value;

/// What the search found for a text.
pub enum Match {
    One(Value),
    /// No person has the name: the first word that was asked, and the names the search gave.
    Nobody {
        word: String,
        names: Vec<String>,
    },
    /// Several people have the name: it and their account ids.
    Several {
        name: String,
        ids: Vec<String>,
    },
}

impl Match {
    /// The active person whose Jira name starts `after`, the longest such name, asked by its first word.
    pub fn find(jira: &Jira, after: &str) -> Result<Match, Fail> {
        let word: String = after.chars().take_while(|c| c.is_alphanumeric()).collect();
        let found = jira.get(&format!("/rest/api/3/user/search?query={word}"))?;
        let people: Vec<&Value> = found
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| one["active"] != false)
            .collect();
        let longest = people
            .iter()
            .map(|one| Self::name_of(one))
            .filter(|name| Self::fits(after, name))
            .max_by_key(String::len);
        let Some(name) = longest else {
            let names = people.iter().map(|one| Self::name_of(one)).collect();
            return Ok(Match::Nobody { word, names });
        };
        let same: Vec<&Value> = people
            .into_iter()
            .filter(|one| Self::name_of(one) == name)
            .collect();
        match same.as_slice() {
            [one] => Ok(Match::One((*one).clone())),
            _ => Ok(Match::Several {
                ids: same
                    .iter()
                    .map(|one| one["accountId"].as_str().unwrap_or_default().to_string())
                    .collect(),
                name,
            }),
        }
    }

    /// Whether `name` is the whole name at the start of `after`: the next character ends it.
    fn fits(after: &str, name: &str) -> bool {
        !name.is_empty()
            && after
                .strip_prefix(name)
                .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    }

    fn name_of(one: &Value) -> String {
        one["displayName"].as_str().unwrap_or_default().to_string()
    }
}
