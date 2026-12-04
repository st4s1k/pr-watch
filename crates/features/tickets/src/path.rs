use std::collections::HashMap;
use std::fmt::Write as _;

use prw_core::jira::Fail;
use prw_core::jirarest::JiraRest;
use serde_json::{json, Value};

const AVOID: [&str; 4] = ["won't do", "blocked", "closed", "reopened"];
const DEPTH: usize = 4;

pub fn plain(name: &str) -> String {
    name.replace('’', "'").trim().to_lowercase()
}

fn allowed(to: &Value, target: &str) -> bool {
    let name = plain(to["name"].as_str().unwrap_or(""));
    name == plain(target)
        || (to["statusCategory"]["key"] != "done" && !AVOID.contains(&name.as_str()))
}

pub struct Transitions<'a> {
    pub jira: &'a dyn JiraRest,
    pub project: &'a str,
    pub kind: &'a str,
}

impl Transitions<'_> {
    pub fn shortest(
        &self,
        start: &str,
        offered: &[Value],
        target: &str,
    ) -> Result<Option<Vec<String>>, Fail> {
        let mut parent: HashMap<String, Option<String>> = HashMap::from([(plain(start), None)]);
        let mut names: HashMap<String, String> = HashMap::from([(plain(start), start.to_string())]);
        let mut edges: HashMap<String, Vec<Value>> =
            HashMap::from([(plain(start), offered.to_vec())]);
        let mut level = vec![plain(start)];
        for depth in 0..DEPTH {
            let mut next = Vec::new();
            for status in &level {
                for one in edges.get(status).cloned().unwrap_or_default() {
                    let to = &one["to"];
                    let name = to["name"].as_str().unwrap_or("");
                    if parent.contains_key(&plain(name)) || !allowed(to, target) {
                        continue;
                    }
                    parent.insert(plain(name), Some(status.clone()));
                    names.insert(plain(name), name.to_string());
                    if plain(name) == plain(target) {
                        return Ok(Some(route(&parent, &names, &plain(name))));
                    }
                    next.push(plain(name));
                }
            }
            if depth == DEPTH - 1 || next.is_empty() {
                return Ok(None);
            }
            let wanted: Vec<&str> = next.iter().map(|one| names[one].as_str()).collect();
            edges.extend(self.offered_by(&wanted)?);
            level = next;
        }
        Ok(None)
    }

    fn offered_by(&self, statuses: &[&str]) -> Result<HashMap<String, Vec<Value>>, Fail> {
        let Self {
            jira,
            project,
            kind,
        } = *self;
        let quoted: Vec<String> = statuses
            .iter()
            .map(|name| format!("\"{}\"", name.replace('"', "\\\"")))
            .collect();
        let mut jql = format!(
            "project = \"{project}\" AND status in ({})",
            quoted.join(", ")
        );
        if !kind.is_empty() {
            let _ = write!(jql, " AND issuetype = \"{kind}\"");
        }
        let page = jira.search(&json!({"jql": jql, "fields": ["status"], "maxResults": 100}))?;
        let wanted: Vec<String> = statuses.iter().map(|name| plain(name)).collect();
        let mut samples: HashMap<String, String> = HashMap::new();
        for found in page["issues"].as_array().into_iter().flatten() {
            let status = plain(found["fields"]["status"]["name"].as_str().unwrap_or(""));
            if wanted.contains(&status) {
                samples
                    .entry(status)
                    .or_insert_with(|| found["key"].as_str().unwrap_or("").to_string());
            }
        }
        let mut out = HashMap::new();
        for (status, sample) in samples {
            let moves = jira.get(&format!("/rest/api/3/issue/{sample}/transitions"))?;
            out.insert(
                status,
                moves["transitions"].as_array().cloned().unwrap_or_default(),
            );
        }
        Ok(out)
    }
}

fn route(
    parent: &HashMap<String, Option<String>>,
    names: &HashMap<String, String>,
    last: &str,
) -> Vec<String> {
    let (mut way, mut at) = (Vec::new(), last.to_string());
    while let Some(Some(before)) = parent.get(&at) {
        way.push(names[&at].clone());
        at = before.clone();
    }
    way.reverse();
    way
}
