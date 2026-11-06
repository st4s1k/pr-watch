//! What a form leaves out stays: a key the saved config has and the form does not name at all (not even empty) is
//! taken from the saved config, at the top (`groups`, `rules`, `reference_repos`) and in each repo the form names (its
//! switches, `auto_rebase`, `folder`, `host`, `me` and its short name). A key named empty is cleared.
use serde_json::{Map, Value};

/// The top-level keys only a form that names them changes.
const TOP: [&str; 3] = ["groups", "rules", "reference_repos"];

/// The keys of one repo's entry the form may leave out.
const REPO: [&str; 9] = [
    "name",
    "auto_review",
    "review_level",
    "auto_approve",
    "suggest_conflicts",
    "investigate_checks",
    "auto_rebase",
    "folder",
    "host",
];

fn fill(form: &mut Map<String, Value>, saved: &Value, keys: &[&str]) {
    for key in keys {
        if let (false, Some(value)) = (form.contains_key(*key), saved.get(*key)) {
            form.insert((*key).to_string(), value.clone());
        }
    }
}

/// `form` with what `saved` has and it leaves out.
pub fn omitted(saved: &Value, form: &Value) -> Value {
    let mut kept = form.clone();
    let Some(top) = kept.as_object_mut() else {
        return kept;
    };
    fill(top, saved, &TOP);
    let before = saved["repos"].as_array().cloned().unwrap_or_default();
    for entry in top
        .get_mut("repos")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        let Some(own) = entry.as_object_mut() else {
            continue;
        };
        let was = before.iter().find(|one| one["repo"] == own["repo"]);
        if let Some(was) = was {
            fill(own, was, &REPO);
            if !own.contains_key("me") && was.get("me").is_some() {
                own.insert("me".into(), was["me"].clone());
            }
        }
    }
    kept
}
