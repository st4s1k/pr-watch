use prw_core::jira::Fail;
use prw_core::jirarest::JiraRest;
use serde_json::Value;

use crate::{JiraTracker, Tracker};

pub enum Match {
    One(Value),
    Nobody { word: String, names: Vec<String> },
    Several { name: String, ids: Vec<String> },
}

impl Match {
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
