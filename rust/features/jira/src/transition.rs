//! `prw jira transition <KEY> [<id>]`: lists the status and the moves, or applies one.
use std::path::Path;

use prw_core::wire::Reply;
use serde_json::json;

use crate::{failure, open};

pub fn run(state_dir: &Path, key: &str, id: Option<&str>) -> Reply {
    let jira = open(state_dir)?;
    let mut out = String::new();
    if let Some(id) = id {
        jira.post(
            &format!("/rest/api/3/issue/{key}/transitions"),
            &json!({"transition": {"id": id}}),
        )
        .map_err(failure)?;
        out.push_str("applied 204\n");
    }
    let issue = jira
        .get(&format!("/rest/api/3/issue/{key}?fields=status"))
        .map_err(failure)?;
    out.push_str(&format!(
        "{key} status: {}\n",
        issue["fields"]["status"]["name"].as_str().unwrap_or("")
    ));
    let moves = jira
        .get(&format!("/rest/api/3/issue/{key}/transitions"))
        .map_err(failure)?;
    for one in moves["transitions"].as_array().into_iter().flatten() {
        out.push_str(&format!(
            "  {}: {} -> {}\n",
            one["id"].as_str().unwrap_or(""),
            one["name"].as_str().unwrap_or(""),
            one["to"]["name"].as_str().unwrap_or("")
        ));
    }
    Ok(out)
}
