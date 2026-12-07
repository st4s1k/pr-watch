use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::Value;
use std::fmt::Write as _;

pub struct CardWaits<'a>(pub &'a Result<Value, Failure>);

impl CardWaits<'_> {
    fn lines(queue: &Value, key: &str) -> Vec<String> {
        let waiting = queue["queues"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|one| one["rows"].as_array().into_iter().flatten())
            .find(|row| row["key"] == key && row["mark"] != "running");
        let Some(row) = waiting else {
            return Vec::new();
        };
        let why = row["why"].as_str().unwrap_or("");
        let notes = queue["notes"].as_array().into_iter().flatten();
        let notes = notes
            .filter_map(Value::as_str)
            .map(|note| format!("  {note}"));
        std::iter::once(format!("review waits: {why}"))
            .chain(notes)
            .collect()
    }

    pub fn text(&self, pr: &PrKey) -> String {
        let lines = match self.0 {
            Ok(queue) => Self::lines(queue, &pr.to_string()),
            Err(why) => vec![format!("review waits: not read: {}", why.line)],
        };
        lines.iter().fold(String::new(), |mut out, line| {
            let _ = writeln!(out, "{line}");
            out
        })
    }
}
