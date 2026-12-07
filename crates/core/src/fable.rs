use crate::keep;
use crate::store::Connection;
use prw_types::failure::Failure;

const NOTE: &str = "fable-until";
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub struct Fable;

impl Fable {
    pub fn limited_until(conn: &Connection, now: i64) -> Option<i64> {
        keep::Keep::on(conn)
            .note_get(NOTE, "all")
            .ok()
            .flatten()
            .and_then(|text| text.parse::<i64>().ok())
            .filter(|until| *until > now)
    }

    pub fn mark(conn: &mut Connection, until: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(NOTE, "all", &until.to_string())
    }

    pub fn fall_back(conn: &Connection, now: i64, model: &str, effort: &str) -> Option<String> {
        if !is_fable(model) || Self::limited_until(conn, now).is_none() {
            return None;
        }
        let up = EFFORTS.iter().position(|known| *known == effort);
        Some(up.map_or(effort.to_string(), |at| {
            EFFORTS[(at + 1).min(EFFORTS.len() - 1)].to_string()
        }))
    }
}

pub fn is_fable(model: &str) -> bool {
    model.to_lowercase().contains("fable")
}

#[cfg(test)]
#[path = "tests/fable.rs"]
mod tests;
