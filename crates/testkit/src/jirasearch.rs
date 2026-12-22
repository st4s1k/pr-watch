use std::collections::HashSet;

use serde_json::Value;

use crate::jira::Seen;
use crate::jirapage::JiraPage;

#[derive(Clone)]
pub struct JiraSearch {
    route: String,
    issues: Vec<Value>,
    me: String,
    heavy_page: usize,
}

impl JiraSearch {
    pub fn of(route: &str, issues: Vec<Value>, me: &str, heavy_page: usize) -> Self {
        Self {
            route: route.to_string(),
            issues,
            me: me.to_string(),
            heavy_page,
        }
    }

    pub fn understands(jql: &str) -> bool {
        jql.starts_with("key in (")
            || jql.starts_with("parent in (")
            || jql.starts_with("assignee = currentUser()")
    }

    pub(crate) fn answers(&self, request: &Seen) -> bool {
        let bare = request.path.split('?').next().unwrap_or_default();
        if format!("{} {bare}", request.method) != self.route {
            return false;
        }
        let asked: Value = serde_json::from_str(&request.body).unwrap_or_default();
        asked["jql"].as_str().is_some_and(Self::understands)
    }

    pub fn answer(&self, body: &str) -> String {
        let asked: Value = serde_json::from_str(body).unwrap_or_default();
        let jql = asked["jql"].as_str().unwrap_or_default();
        let found = self.matching(jql);
        let heavy = asked["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|field| *field == "description" || *field == "comment");
        let wanted = asked["maxResults"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(50);
        let size = if heavy {
            wanted.min(self.heavy_page)
        } else {
            wanted
        }
        .max(1);
        let from = asked["nextPageToken"]
            .as_str()
            .and_then(|token| token.parse::<usize>().ok())
            .unwrap_or(0);
        let named: Option<Vec<String>> = asked["fields"].as_array().map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        });
        let only = named
            .as_deref()
            .filter(|list| !list.iter().any(|one| one == "*all"));
        JiraPage::of(&found, from, size, only).text()
    }

    pub fn matching(&self, jql: &str) -> Vec<&Value> {
        if let Some(keys) = Self::listed(jql, "key in (") {
            return self
                .issues
                .iter()
                .filter(|one| one["key"].as_str().is_some_and(|key| keys.contains(key)))
                .collect();
        }
        if let Some(parents) = Self::listed(jql, "parent in (") {
            return self
                .issues
                .iter()
                .filter(|one| {
                    one["fields"]["parent"]["key"]
                        .as_str()
                        .is_some_and(|key| parents.contains(key))
                })
                .collect();
        }
        if jql.starts_with("assignee = currentUser()") {
            return self
                .issues
                .iter()
                .filter(|one| one["fields"]["assignee"]["accountId"] == self.me.as_str())
                .collect();
        }
        Vec::new()
    }

    fn listed<'a>(jql: &'a str, head: &str) -> Option<HashSet<&'a str>> {
        let rest = jql.strip_prefix(head)?;
        let inside = rest.split(')').next()?;
        Some(
            inside
                .split(',')
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .collect(),
        )
    }
}
