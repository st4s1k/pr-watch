use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Serialize, Deserialize)]
pub(crate) struct LiveWait {
    why: String,
    behind: u64,
    since: String,
    #[serde(default)]
    told: String,
}

impl LiveWait {
    pub const FILE: &'static str = "live-wait.json";

    fn read(file: &Path) -> Option<LiveWait> {
        serde_json::from_str(&fs::read_to_string(file).ok()?).ok()
    }

    fn write(&self, file: &Path) {
        let _ = fs::write(file, serde_json::to_string(self).unwrap_or_default() + "\n");
    }

    pub fn waits(file: &Path, why: &str, behind: u64) -> (String, bool) {
        let (was, now) = (Self::read(file), jiff::Timestamp::now());
        let since = was.as_ref().map_or_else(
            || now.strftime("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
            |row| row.since.clone(),
        );
        let heard = was
            .filter(|row| row.why == why)
            .map(|row| row.told)
            .unwrap_or_default();
        LiveWait {
            why: why.to_string(),
            behind,
            since: since.clone(),
            told: heard.clone(),
        }
        .write(file);
        let at = since
            .parse::<jiff::Timestamp>()
            .unwrap_or(now)
            .to_zoned(jiff::tz::TimeZone::system());
        (at.strftime("%H:%M").to_string(), heard == why)
    }

    pub fn told(file: &Path) {
        if let Some(row) = Self::read(file) {
            LiveWait {
                told: row.why.clone(),
                ..row
            }
            .write(file);
        }
    }

    pub fn free(file: &Path) {
        let _ = fs::remove_file(file);
    }
}
