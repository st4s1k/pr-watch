//! `prw jira transition <KEY> [<id>]`: lists the status and the moves, or applies one.

use prw_core::jira::{Fail, Jira};
use prw_core::statedir::StateDir;
use prw_core::wire::Reply;
use serde_json::json;

use crate::{failure, open};

/// Applies the move `id`. A 400 is Jira asking for fields the move needs: the failure says which.
pub fn send(jira: &Jira, key: &str, id: &str) -> Result<(), Fail> {
    let path = format!("/rest/api/3/issue/{key}/transitions");
    match jira.post(&path, &json!({"transition": {"id": id}})) {
        Ok(_) => Ok(()),
        Err(fail) => Err(with_needs(jira, &path, id, fail)),
    }
}

/// `fail`, and for a 400 the names of the fields the move `id` requires (Jira's `expand=transitions.fields`).
fn with_needs(jira: &Jira, path: &str, id: &str, fail: Fail) -> Fail {
    let Fail::Failed {
        status: Some(400),
        line,
    } = &fail
    else {
        return fail;
    };
    let said = jira.get(&format!(
        "{path}?transitionId={id}&expand=transitions.fields"
    ));
    let names: Vec<&str> = said
        .iter()
        .flat_map(|said| said["transitions"].as_array().into_iter().flatten())
        .filter(|one| one["id"] == id)
        .filter_map(|one| one["fields"].as_object())
        .flat_map(|fields| fields.values())
        .filter(|field| field["required"] == true)
        .filter_map(|field| field["name"].as_str())
        .collect();
    if names.is_empty() {
        return fail;
    }
    Fail::Failed {
        status: Some(400),
        line: format!("{line}; the move needs: {}", names.join(", ")),
    }
}

pub fn run(state_dir: &StateDir, key: &str, id: Option<&str>) -> Reply {
    let jira = open(state_dir)?;
    let mut out = String::new();
    if let Some(id) = id {
        send(&jira, key, id).map_err(failure)?;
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
