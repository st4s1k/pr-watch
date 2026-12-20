use crate::snapshot::Snapshot;
use serde_json::Value;

pub use prw_ui::dayscale::DayScale;

pub struct DaySteps;

impl DaySteps {
    pub fn of(d: &Value) -> Vec<[f64; 2]> {
        Snapshot::list(&d["keep"])
            .iter()
            .flat_map(|s| {
                [
                    [Snapshot::num(s, "from"), Snapshot::num(s, "y")],
                    [Snapshot::num(s, "to"), Snapshot::num(s, "y")],
                ]
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/dayscale.rs"]
mod tests;
