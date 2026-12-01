use crate::reader::holds::iso;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use serde_json::Value;

const DAY: f64 = 24.0 * 60.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub at: Timestamp,
    pub table: String,
    pub key: String,
    pub from: String,
    pub to: String,
    pub by: String,
    pub refused: bool,
    pub why: String,
}

impl Move {
    pub fn all_of(json: &Value) -> Option<Vec<Move>> {
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        let one = |m: &Value| {
            let at = iso(m["at"].as_str()?)?;
            Some(Move {
                at,
                table: text(&m["tbl"]),
                key: text(&m["key"]),
                from: text(&m["from"]),
                to: text(&m["to"]),
                by: text(&m["by"]),
                refused: m["refused"] == true,
                why: text(&m["why"]),
            })
        };
        Some(json["moves"].as_array()?.iter().filter_map(one).collect())
    }

    pub fn old(&self, now: Timestamp) -> bool {
        let ago = now.as_millisecond() - self.at.as_millisecond();
        ago.to_f64().unwrap_or_default() / 60000.0 > DAY
    }

    pub fn stamp(&self) -> String {
        self.at
            .to_zoned(TimeZone::system())
            .strftime("%Y-%m-%dT%H:%M:%S")
            .to_string()
    }
}
