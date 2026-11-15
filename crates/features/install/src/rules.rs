//! The permission rules PR Watch added to `permissions.allow` of `~/.claude/settings.json`, taken out again.

use prw_core::claude::{self, ClaudeSettings};
use prw_core::statedir::StateDir;
use prw_settings::permissions::Permissions;

use crate::HookError;

/// The permission rules PR Watch added, in one state folder's Claude settings.
pub struct Rules<'a> {
    pub state_dir: &'a StateDir,
}

impl<'a> Rules<'a> {
    pub fn new(state_dir: &'a StateDir) -> Rules<'a> {
        Rules { state_dir }
    }

    /// How many rules were taken out (`dry`: how many would be); Err says why the file was left alone.
    pub fn remove(&self, dry: bool) -> Result<usize, HookError> {
        let path = claude::settings_path().ok_or(HookError::NoHome)?;
        let mut settings = claude::read_settings(&path)?;
        let ours: Vec<String> = Permissions::rules()
            .iter()
            .map(|rule| rule.trim_matches('"').to_string())
            .collect();
        let Some(allow) = settings["permissions"]["allow"].as_array_mut() else {
            return Ok(0);
        };
        let before = allow.len();
        allow.retain(|rule| {
            !rule
                .as_str()
                .is_some_and(|text| ours.iter().any(|own| own == text))
        });
        let taken = before - allow.len();
        if taken > 0 && !dry {
            ClaudeSettings::new(self.state_dir).write(&path, &settings)?;
        }
        Ok(taken)
    }

    /// True for a rule the old app asked you to add: its control script, its install script or its LaunchAgent's file.
    fn old(rule: &str) -> bool {
        let rule = rule.to_lowercase();
        rule.contains("pr-watch-ctl.sh")
            || rule.contains("local.pr-watch.plist")
            || (rule.contains("install.sh")
                && (rule.contains("pr-watch") || rule.contains("pr watch")))
    }

    /// The old app's rules taken out and prw's put in their place, when you had any (consent was given once: no rule
    /// of yours is added). How many old rules went; Err says why the file was left alone.
    pub fn switch(&self, dry: bool) -> Result<usize, HookError> {
        let path = claude::settings_path().ok_or(HookError::NoHome)?;
        let mut settings = claude::read_settings(&path)?;
        let Some(allow) = settings["permissions"]["allow"].as_array_mut() else {
            return Ok(0);
        };
        let before = allow.len();
        allow.retain(|rule| !rule.as_str().is_some_and(Rules::old));
        let taken = before - allow.len();
        if taken == 0 || dry {
            return Ok(taken);
        }
        for rule in Permissions::rules() {
            let rule = serde_json::Value::from(rule.trim_matches('"'));
            if !allow.contains(&rule) {
                allow.push(rule);
            }
        }
        ClaudeSettings::new(self.state_dir).write(&path, &settings)?;
        Ok(taken)
    }
}
