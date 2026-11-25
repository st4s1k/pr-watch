// A table of `prw tables --json` for the flow watch (signal.rs reads its limits).
use serde_json::Value;
use std::collections::BTreeMap;

/// A table of `prw tables --json`, per state: its words, its owner and the minutes it may stay (left out: no limit)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Table {
    pub name: String,
    pub labels: BTreeMap<String, String>,
    pub owners: BTreeMap<String, String>,
    pub limits: BTreeMap<String, f64>,
}

impl Table {
    /// The tables in what `prw tables --json` printed; none when it has no list of tables. A field of the wrong kind is left out:
    /// prw's output never stops the watchdog
    pub fn all_of(json: &Value) -> Option<Vec<Table>> {
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let table = |t: &Value| {
            let mut table = Table {
                name: text(&t["name"]),
                ..Table::default()
            };
            for s in t["states"].as_array().into_iter().flatten() {
                let Some(id) = s["id"].as_str() else { continue };
                s["word"]
                    .as_str()
                    .map(|word| table.labels.insert(id.to_string(), word.to_string()));
                s["owner"]
                    .as_str()
                    .map(|owner| table.owners.insert(id.to_string(), owner.to_string()));
                s["limit"]
                    .as_f64()
                    .map(|limit| table.limits.insert(id.to_string(), limit));
            }
            table
        };
        Some(
            json["tables"]
                .as_array()?
                .iter()
                .filter(|t| t.is_object())
                .map(table)
                .collect(),
        )
    }
}
