//! Team presets on screen 2: the built-in file's and your own, as Settings lists them.
use prw_core::statedir::StateDir;
use std::path::Path;

use prw_settings::presets::Presets;
use serde_json::Value;

fn all(state_dir: &StateDir, builtin: &Path) -> Vec<Value> {
    Presets::of(state_dir, builtin).answer()["presets"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The titles to pick from; none when there is no preset file, or it does not read.
pub fn titles(state_dir: &StateDir, builtin: &Path) -> Vec<String> {
    all(state_dir, builtin)
        .iter()
        .filter_map(|preset| preset["title"].as_str().map(String::from))
        .collect()
}

/// The preset called `title`, whole.
pub fn find(state_dir: &StateDir, builtin: &Path, title: &str) -> Option<Value> {
    all(state_dir, builtin)
        .into_iter()
        .find(|preset| preset["title"].as_str() == Some(title))
}

/// The repos of a preset.
pub fn repos(preset: &Value) -> Vec<String> {
    preset["repos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|repo| repo["repo"].as_str().map(String::from))
        .collect()
}
