use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Error;

#[derive(Clone, Debug)]
pub struct Config {
    pub tickets_dir: PathBuf,
    pub jira_site: String,
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
}

impl Config {
    pub fn read(home: &Path) -> Result<Config, Error> {
        let file = home.join(".config/ticketboard/config.json");
        let said = match fs::read_to_string(&file) {
            Ok(text) if text.trim().is_empty() => Value::Null,
            Ok(text) => {
                let parsed: Value = serde_json::from_str(&text).map_err(|why| Error::Config {
                    file: file.display().to_string(),
                    why: why.to_string(),
                })?;
                if !parsed.is_object() {
                    return Err(Error::Config {
                        file: file.display().to_string(),
                        why: "expected a JSON object".to_string(),
                    });
                }
                parsed
            }
            Err(why) if why.kind() == io::ErrorKind::NotFound => Value::Null,
            Err(why) => {
                return Err(Error::Config {
                    file: file.display().to_string(),
                    why: why.to_string(),
                });
            }
        };
        let dir = said["tickets_dir"].as_str().filter(|dir| !dir.is_empty());
        let tickets_dir = match dir {
            Some(dir) => dir
                .strip_prefix("~/")
                .map_or_else(|| PathBuf::from(dir), |below| home.join(below)),
            None => home.join("tickets"),
        };
        let site = said["jira_site"].as_str().unwrap_or_default();
        Ok(Config {
            tickets_dir,
            jira_site: site.trim().trim_end_matches('/').to_string(),
        })
    }

    pub fn load() -> Result<Config, Error> {
        Config::read(&home())
    }
}

#[cfg(test)]
#[path = "tests/config.rs"]
mod tests;
