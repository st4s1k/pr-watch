//! The permission rules PR Watch added to `permissions.allow` of `~/.claude/settings.json`, taken out again.

use prw_core::claude::{self, ClaudeSettings};
use prw_core::statedir::StateDir;
use prw_settings::permissions;

use crate::Error;

/// How many rules were taken out (`dry`: how many would be); Err says why the file was left alone.
pub fn remove(state_dir: &StateDir, dry: bool) -> Result<usize, Error> {
    let path = claude::settings_path().ok_or(Error::NoHome)?;
    let mut settings = claude::read_settings(&path).map_err(Error::Claude)?;
    let ours: Vec<String> = permissions::rules()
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
        ClaudeSettings::new(state_dir)
            .write(&path, &settings)
            .map_err(Error::Claude)?;
    }
    Ok(taken)
}

/// True for a rule the old app asked you to add: its control script, its install script or its LaunchAgent's file.
fn old(rule: &str) -> bool {
    let rule = rule.to_lowercase();
    rule.contains("pr-watch-ctl.sh")
        || rule.contains("local.pr-watch.plist")
        || (rule.contains("install.sh") && (rule.contains("pr-watch") || rule.contains("pr watch")))
}

/// The old app's rules taken out and prw's put in their place, when you had any (consent was given once: no rule
/// of yours is added). How many old rules went; Err says why the file was left alone.
pub fn switch(state_dir: &StateDir, dry: bool) -> Result<usize, Error> {
    let path = claude::settings_path().ok_or(Error::NoHome)?;
    let mut settings = claude::read_settings(&path).map_err(Error::Claude)?;
    let Some(allow) = settings["permissions"]["allow"].as_array_mut() else {
        return Ok(0);
    };
    let before = allow.len();
    allow.retain(|rule| !rule.as_str().is_some_and(old));
    let taken = before - allow.len();
    if taken == 0 || dry {
        return Ok(taken);
    }
    for rule in permissions::rules() {
        let rule = serde_json::Value::from(rule.trim_matches('"'));
        if !allow.contains(&rule) {
            allow.push(rule);
        }
    }
    ClaudeSettings::new(state_dir)
        .write(&path, &settings)
        .map_err(Error::Claude)?;
    Ok(taken)
}
