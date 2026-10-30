//! POST /api/rules/check {"config": the Settings form as Save would send it}: what the check finds on the rules as
//! edited, unsaved. Nothing is written. This part answers each rule's rank and the first shape problem (the row Save
//! would refuse); the findings between rules and the effective grid wait for their own part.
use serde_json::{json, Value};

use crate::rows::{rank, review_rules};

pub fn check(request: &Value) -> (u16, Value) {
    let Some(form) = request["config"].as_object() else {
        return (
            400,
            json!({"ok": false, "message": "send {\"config\": <the Settings form's config>}"}),
        );
    };
    let form = Value::Object(form.clone());
    let ranks: Vec<Value> = form["rules"].as_array().into_iter().flatten()
        .map(|rule| json!({"rank": if rule.is_object() { rank(rule) } else { 0 }, "findings": [], "defaults": {}})).collect();
    let (_, _, problem) = review_rules(&form);
    let repos: Vec<Value> = form["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|repo| {
            repo["name"]
                .as_str()
                .or_else(|| repo["repo"].as_str()?.rsplit('/').next())
        })
        .map(|name| json!(name))
        .collect();
    (
        200,
        json!({"ok": true, "rules": ranks, "problem": problem.map(|(field, text)| json!({"field": field, "text": text})),
        "builtins": {"repos": {}, "everyone": {"note": ""}}, "grid": {"repos": repos, "columns": [], "cells": [], "approve": null}}),
    )
}
