use jiff::Timestamp;
use serde_json::Value;
use std::path::Path;

pub struct KeptUsage {
    pub week: f64,
    pub week_reset: Timestamp,
    window: Option<f64>,
}

impl KeptUsage {
    pub fn read(home: &Path, now: Timestamp) -> Option<KeptUsage> {
        ["usage-live.json", "usage-anchor.json"]
            .iter()
            .find_map(|name| {
                let text = std::fs::read_to_string(home.join("usage").join(name)).ok()?;
                Self::of(&serde_json::from_str(&text).ok()?, now)
            })
    }

    fn of(kept: &Value, now: Timestamp) -> Option<KeptUsage> {
        let ahead = |key: &str| {
            let reset = kept[key].as_str()?.parse::<Timestamp>().ok()?;
            (reset > now).then_some(reset)
        };
        Some(KeptUsage {
            week: kept["week"].as_f64()?,
            week_reset: ahead("week_reset")?,
            window: ahead("window_reset").and_then(|_| kept["window"].as_f64()),
        })
    }

    pub fn has_room(&self) -> bool {
        self.week < 100.0 && self.window.is_none_or(|window| window < 100.0)
    }
}
