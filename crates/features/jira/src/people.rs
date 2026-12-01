use std::fmt;

use prw_core::jira::Fail;
use prw_core::jirarest::JiraRest;
use serde_json::Value;

use crate::{JiraTracker, Tracker};

pub enum Match {
    One(Value),
    Nobody { word: String, names: Vec<String> },
    Several { name: String, ids: Vec<String> },
}

pub enum Unnamed {
    Several { name: String, ids: Vec<String> },
    Nobody { name: String, nearest: Vec<String> },
    Unsearched(Fail),
}

impl fmt::Display for Unnamed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Unnamed::Several { name, ids } => write!(
                f,
                "Jira has {} people named '{name}': {}. Ask your user in the chat which one",
                ids.len(),
                ids.join(", ")
            ),
            Unnamed::Nobody { name, nearest } => {
                let nearest = if nearest.is_empty() {
                    String::new()
                } else {
                    format!(" Nearest: {}.", nearest.join(", "))
                };
                write!(
                    f,
                    "nobody in Jira is named exactly '{name}'.{nearest} Ask your user in the chat who it is"
                )
            }
            Unnamed::Unsearched(fail) => write!(f, "could not search Jira's people: {fail}"),
        }
    }
}

impl Match {
    pub fn account(jira: &dyn JiraRest, name: &str) -> Result<(String, String), Unnamed> {
        let nobody = |nearest| Unnamed::Nobody {
            name: name.to_string(),
            nearest,
        };
        match Self::find(jira, name).map_err(Unnamed::Unsearched)? {
            Match::One(one) if Self::name_of(&one) == name => Ok((
                one["accountId"].as_str().unwrap_or_default().to_string(),
                name.to_string(),
            )),
            Match::One(other) => Err(nobody(vec![Self::name_of(&other)])),
            Match::Nobody { names, .. } => Err(nobody(names)),
            Match::Several { name, ids } => Err(Unnamed::Several { name, ids }),
        }
    }

    pub fn find(jira: &dyn JiraRest, after: &str) -> Result<Match, Fail> {
        Self::on(&JiraTracker::of(jira), after)
    }

    pub(crate) fn on(tracker: &dyn Tracker, after: &str) -> Result<Match, Fail> {
        let word: String = after.chars().take_while(|c| c.is_alphanumeric()).collect();
        let found = tracker.people(&word)?;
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

    pub fn is_account_id(value: &str) -> bool {
        value.contains(':') || (value.len() >= 24 && value.chars().all(|c| c.is_ascii_hexdigit()))
    }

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
