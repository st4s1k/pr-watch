// One move of `prw state moves --since <day> --json`, for the flow watch (signal.rs).
use crate::reader::holds::iso;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;

const DAY: f64 = 24.0 * 60.0; // minutes: refusals are looked at for a day

/// One move of `prw state moves --json`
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
    /// The moves in what `prw state moves --json` printed, oldest first as prw gives them; none when it has no list of moves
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

    /// Past the day signals look back
    pub fn old(&self, now: Timestamp) -> bool {
        (now.as_millisecond() - self.at.as_millisecond()) as f64 / 60000.0 > DAY
    }

    /// Its time as the runner writes one: this Mac's, to the second
    pub fn stamp(&self) -> String {
        self.at
            .to_zoned(TimeZone::system())
            .strftime("%Y-%m-%dT%H:%M:%S")
            .to_string()
    }
}
