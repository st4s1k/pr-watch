use super::Setup;
use crate::cmds::files::put_unique;
use serde_json::{json, Value};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

pub(super) struct SettingsFile;

impl SettingsFile {
    pub(super) fn read(file: &Path, make: bool) -> Result<Option<Value>, (&'static str, String)> {
        match fs::read_to_string(file) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(make.then(|| json!({}))),
            Err(e) => Err(("cannot be read", e.to_string())),
            Ok(text) if make && text.trim().is_empty() => Ok(Some(json!({}))),
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(json) if json.is_object() => Ok(Some(json)),
                Ok(_) => Err(("does not parse", "not a JSON object".to_string())),
                Err(e) => Err(("does not parse", e.to_string())),
            },
        }
    }

    pub(super) fn rewrite(
        s: &mut Setup,
        file: &Path,
        make: bool,
        there: &str,
        written: &str,
        change: impl FnOnce(&mut Value),
    ) {
        let f = file.display();
        let mut json = match Self::read(file, make) {
            Ok(Some(json)) => json,
            Ok(None) => return s.say(format!("{f}: not there, nothing to change")),
            Err((how, why)) => {
                return s.say_needed(format!("not written to {f}: it {how} ({why})"));
            }
        };
        let before = json.clone();
        change(&mut json);
        if json == before {
            return s.say(there);
        }
        let text = serde_json::to_string_pretty(&json).unwrap_or_default() + "\n";
        let _ = fs::create_dir_all(file.parent().unwrap_or(file));
        match put_unique(file, &text) {
            Ok(()) => s.say(written),
            Err(why) => s.say_needed(format!("not written to {f}: {why}")),
        }
    }
}
