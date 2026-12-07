use prw_types::statedir::StateDir;

use prw_settings::presets::Presets;
use serde_json::Value;

pub struct Team<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Team<'a> {
    pub fn new(state_dir: &'a StateDir) -> Team<'a> {
        Team { state_dir }
    }

    fn all(&self) -> Vec<Value> {
        Presets::of(self.state_dir).answer()["presets"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    pub fn titles(&self) -> Vec<String> {
        self.all()
            .iter()
            .filter_map(|preset| preset["title"].as_str().map(String::from))
            .collect()
    }

    pub fn find(&self, title: &str) -> Option<Value> {
        self.all()
            .into_iter()
            .find(|preset| preset["title"].as_str() == Some(title))
    }

    pub fn repos(preset: &Value) -> Vec<String> {
        preset["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|repo| repo["repo"].as_str().map(String::from))
            .collect()
    }
}
