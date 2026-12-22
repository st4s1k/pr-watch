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
        self.replace(dry, |rule| ours.iter().any(|own| own == rule), &[])
    }

    pub fn switch(&self, dry: bool) -> Result<usize, HookError> {
        self.replace(dry, Rules::old, &Permissions::rules())
    }

    fn old(rule: &str) -> bool {
        let rule = rule.to_lowercase();
        rule.contains("pr-watch-ctl.sh")
            || rule.contains("local.pr-watch.plist")
            || (rule.contains("install.sh")
                && (rule.contains("pr-watch") || rule.contains("pr watch")))
    }

    fn replace(
        &self,
        dry: bool,
        goes: impl Fn(&str) -> bool,
        added: &[String],
    ) -> Result<usize, HookError> {
        let path = claude::settings_path().ok_or(HookError::NoHome)?;
        let mut settings = claude::read_settings(&path)?;
        let Some(allow) = settings["permissions"]["allow"].as_array_mut() else {
            return Ok(0);
        };
        let before = allow.len();
        allow.retain(|rule| !rule.as_str().is_some_and(&goes));
        let taken = before - allow.len();
        if taken == 0 || dry {
            return Ok(taken);
        }
        for rule in added {
            let rule = serde_json::Value::from(rule.as_str());
            if !allow.contains(&rule) {
                allow.push(rule);
            }
        }
        ClaudeSettings::new(self.state_dir).write(&path, &settings)?;
        Ok(taken)
    }
}
