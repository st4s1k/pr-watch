use std::fs;
use std::io::ErrorKind;

use prw_core::config::Settings;
use prw_types::statedir::StateDir;
use serde_json::Value;

pub enum BundleConfig {
    Whole(String),
    Broken,
    Missing,
}

impl BundleConfig {
    pub fn read(state_dir: &StateDir) -> BundleConfig {
        match fs::read_to_string(state_dir.config()) {
            Ok(text) if Self::is_object(&text) => BundleConfig::Whole(text),
            Err(why) if why.kind() == ErrorKind::NotFound => BundleConfig::Missing,
            Ok(_) | Err(_) => BundleConfig::Broken,
        }
    }

    fn is_object(text: &str) -> bool {
        serde_json::from_str::<Value>(text).is_ok_and(|config| config.is_object())
    }

    pub fn names(&self, state_dir: &StateDir) -> Option<Settings> {
        match self {
            BundleConfig::Whole(_) | BundleConfig::Broken => {
                Some(Settings::of(state_dir)).filter(|settings| settings.raw().is_object())
            }
            BundleConfig::Missing => Settings::backup(state_dir)
                .ok()
                .map(|backup| backup.unwrap_or_else(|| Settings::from(Value::Null))),
        }
    }
}
