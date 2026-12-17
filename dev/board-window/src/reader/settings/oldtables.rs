use super::defaults::{is_gemini, Stage};
use super::json::{sizes_json, table_of, BySize, BySizes};
use crate::cmds::files::{object, pretty, put_beside, with_lock};
use crate::reader::record;
use crate::reader::sources::{through_equal, EqualPair, Step};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub struct OldTables;

impl OldTables {
    pub fn move_tables(state: &Path, equal: &[EqualPair]) {
        let file = state.join("sessions.json");
        let lock = state.join("sessions.json.lock");
        let _ = with_lock(&lock, || {
            let mut all = object(&file);
            let got = record(all.get("bySize"));
            if !all.contains_key("bySize")
                || Step::ALL.iter().any(|step| got.contains_key(step.word()))
            {
                return;
            }
            let old = table_of(&got, Step::Subscription.word());
            let through = |stage: &str| -> BTreeMap<String, Stage> {
                old.row(stage)
                    .iter()
                    .map(|(size, cell)| {
                        let mapped = match (cell.model.as_deref(), cell.effort.as_deref()) {
                            (Ok(model), Ok(effort)) => {
                                let (model, effort) = through_equal(equal, model, effort);
                                Stage {
                                    model: Ok(model),
                                    effort: Ok(effort),
                                }
                            }
                            _ => cell.clone(),
                        };
                        (size.clone(), mapped)
                    })
                    .collect()
            };
            let gemini = BySize {
                plan: through("plan"),
                build: through("build"),
                review: through("review"),
            };
            let tables = Step::ALL
                .iter()
                .map(|step| {
                    let table = if is_gemini(step.word()) {
                        gemini.clone()
                    } else {
                        old.clone()
                    };
                    (step.word().to_string(), table)
                })
                .collect();
            all.insert("bySize".into(), sizes_json(&BySizes { tables }));
            let _ = put_beside(&file, &(pretty(&Value::Object(all)) + "\n"));
        });
    }
}

pub fn move_tables(state: &Path, equal: &[EqualPair]) {
    OldTables::move_tables(state, equal);
}
