use prw_core::config::Settings;
use prw_firstrun::repos::Seen;
use prw_settings::actions::Press;
use prw_settings::file::ConfigFile;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::parts::BackendParts;

pub struct RepoRoutes;

impl RepoRoutes {
    pub fn seen(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        let host = Settings::of(state_dir).github_host();
        let listed = parts
            .host_or()
            .map_err(str::to_string)
            .and_then(|host_api| Seen::kept(&host, host_api).map_err(|why| why.to_string()));
        match listed {
            Ok(list) => {
                let raw = ConfigFile::of(state_dir).read_or_empty();
                (200, json!({"ok": true, "repos": Seen::answer(&list, &raw)}))
            }
            Err(why) => (502, json!({"ok": false, "message": why})),
        }
    }

    pub fn add(state_dir: &StateDir, request: &Value) -> (u16, Value) {
        let press = Press {
            state_dir,
            by: "window: add repo".into(),
        };
        match press.add_repo(request["repo"].as_str().unwrap_or_default()) {
            Ok(message) => (200, json!({"ok": true, "message": message})),
            Err(why) => (400, json!({"ok": false, "message": why.to_string()})),
        }
    }
}
