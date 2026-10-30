//! The settings prw reads from `config.json` (the same file and keys the page saves). It never writes them.
use std::fs;
use std::path::Path;

use crate::paths;

const KEEP_LOGS_DAYS: u32 = 7;

/// "Keep logs for N days": `keep_logs_days` (1 to 90), 7 when the file or the key is not there or not in range.
pub fn keep_logs_days(state_dir: &Path) -> u32 {
    fs::read_to_string(paths::config(state_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| config.get("keep_logs_days")?.as_u64())
        .and_then(|days| u32::try_from(days).ok())
        .filter(|days| (1..=90).contains(days))
        .unwrap_or(KEEP_LOGS_DAYS)
}
