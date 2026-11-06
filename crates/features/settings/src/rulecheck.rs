//! POST /api/rules/check {"config": the Settings form as Save would send it}: what the check finds on each rule and
//! the effective settings grid, for the rules as edited, unsaved (`effective.rs`), and the first shape problem (the row
//! Save would refuse). Nothing is written.
use serde_json::{json, Value};

use crate::defaults::expanded;
use crate::effective::table;
use crate::rows::review_rules;

pub fn check(request: &Value) -> (u16, Value) {
    let Some(form) = request["config"].as_object() else {
        return (
            400,
            json!({"ok": false, "message": "send {\"config\": <the Settings form's config>}"}),
        );
    };
    let form = Value::Object(form.clone());
    let (_, _, problem) = review_rules(&form);
    let mut answer = table(&expanded(&form));
    answer["ok"] = json!(true);
    answer["problem"] = json!(problem.map(|(field, text)| json!({"field": field, "text": text})));
    answer["builtins"] = json!({"repos": {}, "everyone": {"note": ""}});
    (200, answer)
}
