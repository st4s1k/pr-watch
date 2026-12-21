use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use prw_core::redact::Redact;
use prw_errors::Record;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};
use zip::write::SimpleFileOptions;

use crate::bundlemask::BundleMask;
use crate::Error;

pub struct Bundle<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a Db,
}

impl Bundle<'_> {
    const CONFIG_LEFT_OUT: &str =
        "config.json does not parse and no backup could be read: left out";

    fn object(text: &str) -> Option<Value> {
        serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object)
    }

    pub fn make(&self, now: i64) -> Result<PathBuf, Error> {
        self.make_for(now, prw_types::computer::Computer::user_dir().as_deref())
    }

    pub(crate) fn make_for(&self, now: i64, home: Option<&Path>) -> Result<PathBuf, Error> {
        let state_dir = self.state_dir;
        let folder = state_dir.join("support");
        fs::create_dir_all(&folder).map_err(Error::NotBundled)?;
        let name = clock::stamp(now).replace(':', "-");
        let file = folder.join(format!("pr-watch-support-{name}.zip"));
        let mut zip = zip::ZipWriter::new(File::create(&file).map_err(Error::NotBundled)?);
        let raw_config = fs::read_to_string(state_dir.config()).unwrap_or_default();
        let names = Self::object(&raw_config).or_else(|| {
            let backup = state_dir.config().with_extension("json.bak");
            Self::object(&fs::read_to_string(backup).unwrap_or_default())
        });
        let mut mask = BundleMask::from_config(names.as_ref().unwrap_or(&Value::Null), home);
        let config_text = if names.is_none() && !raw_config.trim().is_empty() {
            Self::CONFIG_LEFT_OUT.to_string()
        } else {
            mask.json_text(&raw_config, true)
        };
        let mut add = |name: &str, text: &str| -> Result<(), Error> {
            zip.start_file(name, SimpleFileOptions::default())?;
            zip.write_all(text.as_bytes()).map_err(Error::NotBundled)
        };
        add("config.json", &config_text)?;
        for entry in fs::read_dir(state_dir.logs())
            .into_iter()
            .flatten()
            .flatten()
        {
            let log = entry.file_name().to_string_lossy().into_owned();
            if entry.path().extension().is_some_and(|e| e == "log") {
                let raw = fs::read_to_string(entry.path()).unwrap_or_default();
                let masked = mask.text(&Redact(&raw).text());
                add(&format!("logs/{log}"), &masked)?;
            }
        }
        let records: Vec<_> = Record::list(self.conn, true)?
            .iter()
            .map(Record::json)
            .collect();
        let errors_json = json!({"errors": records}).to_string();
        add("errors.json", &mask.json_text(&errors_json, false))?;
        add("about.txt", &format!("prw {}\n", env!("CARGO_PKG_VERSION")))?;
        zip.finish()?;
        Ok(file)
    }
}

#[cfg(test)]
#[path = "tests/bundle.rs"]
mod tests;
