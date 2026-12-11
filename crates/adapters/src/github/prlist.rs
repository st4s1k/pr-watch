use serde_json::{Map, Value};

pub(super) const MINE: &str = "query($q: String!) { search(query: $q, type: ISSUE, first: 30) { nodes { ... on PullRequest { number headRefOid isCrossRepository } } } }";
pub(super) const SEARCH: &str = "query($q: String!) { search(query: $q, type: ISSUE, first: 50) { nodes { ... on PullRequest { number title state headRefName baseRefName author { login } } } } }";

pub(super) struct PrList<'a> {
    pub(super) states: &'static str,
    pub(super) head: Option<&'a str>,
    pub(super) first: u32,
}

impl PrList<'_> {
    pub(super) fn query(&self) -> String {
        format!(
            "query($owner: String!, $name: String!, $head: String) {{ repository(owner: $owner, name: $name) \
             {{ pullRequests(states: [{}], headRefName: $head, first: {}, orderBy: {{field: CREATED_AT, direction: DESC}}) \
             {{ nodes {{ number title url state headRefName headRefOid baseRefName isCrossRepository author {{ login }} }} }} }} }}",
            self.states, self.first
        )
    }

    pub(super) fn variables(&self) -> Map<String, Value> {
        let mut variables = Map::new();
        variables.insert("head".into(), self.head.map_or(Value::Null, Value::from));
        variables
    }

    pub(super) fn nodes(text: &str) -> Result<Vec<Value>, serde_json::Error> {
        let answer: Value = serde_json::from_str(text)?;
        Ok(Self::list(
            &answer["data"]["repository"]["pullRequests"]["nodes"],
        ))
    }

    pub(super) fn found(text: &str) -> Result<Vec<Value>, serde_json::Error> {
        let answer: Value = serde_json::from_str(text)?;
        Ok(Self::list(&answer["data"]["search"]["nodes"]))
    }

    fn list(nodes: &Value) -> Vec<Value> {
        nodes.as_array().cloned().unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/prlist.rs"]
mod tests;
