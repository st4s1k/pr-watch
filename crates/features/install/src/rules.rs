use prw_core::claude::{self, ClaudeSettings};
use prw_settings::permissions::Permissions;
use prw_types::statedir::StateDir;

use crate::HookError;

pub struct Rules<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Rules<'a> {
    pub fn new(state_dir: &'a StateDir) -> Rules<'a> {
        Rules { state_dir }
    }

    pub fn remove(&self, dry: bool) -> Result<usize, HookError> {
        let ours = Permissions::rules();
        let path = claude::settings_path().ok_or(HookError::NoHome)?;
        let mut settings = claude::read_settings(&path)?;
        let Some(allow) = settings["permissions"]["allow"].as_array_mut() else {
            return Ok(0);
        };
        let before = allow.len();
        allow.retain(|rule| {
            !rule.as_str().is_some_and(|text| {
                Permissions::is_legacy_wildcard(text) || ours.iter().any(|own| own == text)
            })
        });
        let taken = before - allow.len();
        if taken > 0 && !dry {
            ClaudeSettings::new(self.state_dir).write(&path, &settings)?;
        }
        Ok(taken)
    }
}
