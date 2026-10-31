//! The permission rules PR Watch added to `permissions.allow` of `~/.claude/settings.json`, taken out again.
use std::path::Path;

use prw_core::claude;
use prw_settings::permissions;

/// How many rules were taken out (`dry`: how many would be); Err says why the file was left alone.
pub fn remove(state_dir: &Path, dry: bool) -> Result<usize, String> {
    let path = claude::settings_path().ok_or("your home folder is not known")?;
    let mut settings = claude::read_settings(&path)?;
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
        claude::write_settings(state_dir, &path, &settings)?;
    }
    Ok(taken)
}
