use serde_json::{json, Value};

use crate::jira::Seen;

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

    pub(crate) fn answers(&self, request: &Seen) -> bool {
        let bare = request.path.split('?').next().unwrap_or_default();
        format!("{} {bare}", request.method) == self.route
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
        let upto = (from + size).min(found.len());
        let page = found.get(from..upto).unwrap_or_default();
        let mut said = json!({"issues": page, "isLast": upto >= found.len()});
        if upto < found.len() {
            said["nextPageToken"] = json!(upto.to_string());
        }
        said.to_string()
    }

    fn matching(&self, jql: &str) -> Vec<Value> {
        if let Some(keys) = Self::listed(jql, "key in (") {
            return self
                .issues
                .iter()
                .filter(|one| keys.iter().any(|key| one["key"] == key.as_str()))
                .cloned()
                .collect();
        }
        if let Some(parents) = Self::listed(jql, "parent in (") {
            return self
                .issues
                .iter()
                .filter(|one| {
                    parents
                        .iter()
                        .any(|key| one["fields"]["parent"]["key"] == key.as_str())
                })
                .cloned()
                .collect();
        }
        self.issues
            .iter()
            .filter(|one| one["fields"]["assignee"]["accountId"] == self.me.as_str())
            .cloned()
            .collect()
    }

    fn listed(jql: &str, head: &str) -> Option<Vec<String>> {
        let rest = jql.strip_prefix(head)?;
        let inside = rest.split(')').next()?;
        Some(
            inside
                .split(',')
                .map(|key| key.trim().to_string())
                .filter(|key| !key.is_empty())
                .collect(),
        )
    }
}
