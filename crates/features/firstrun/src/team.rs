//! Team presets on screen 2: the built-in file's and your own, as Settings lists them.
use prw_core::statedir::StateDir;
use std::path::Path;

use prw_settings::presets::Presets;
use serde_json::Value;

/// The presets of one state folder, and the built-in file beside them.
pub struct Team<'a> {
    state_dir: &'a StateDir,
    builtin: &'a Path,
}

impl<'a> Team<'a> {
    pub fn new(state_dir: &'a StateDir, builtin: &'a Path) -> Team<'a> {
        Team { state_dir, builtin }
    }

    fn all(&self) -> Vec<Value> {
        Presets::of(self.state_dir, self.builtin).answer()["presets"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    /// The titles to pick from; none when there is no preset file, or it does not read.
    pub fn titles(&self) -> Vec<String> {
        self.all()
            .iter()
            .filter_map(|preset| preset["title"].as_str().map(String::from))
            .collect()
    }

    /// The preset called `title`, whole.
    pub fn find(&self, title: &str) -> Option<Value> {
        self.all()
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
}
