//! The support bundle: a zip of the logs, the error records and config.json with its secrets blanked out, in
//! `<state>/support/`. Attach it to a bug report.
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

use prw_core::clock;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_errors::{Message, Record};
use serde_json::json;
use zip::write::SimpleFileOptions;

use crate::Error;

/// The support bundle of one state folder and its store.
pub struct Bundle<'a> {
    pub state_dir: &'a StateDir,
    pub conn: &'a Connection,
}

impl Bundle<'_> {
    /// Writes the zip for the moment `now` and names its file.
    pub fn make(&self, now: i64) -> Result<PathBuf, Error> {
        let state_dir = self.state_dir;
        let folder = state_dir.join("support");
        fs::create_dir_all(&folder).map_err(Error::NotBundled)?;
        let name = clock::stamp(now).replace(':', "-");
        let file = folder.join(format!("pr-watch-support-{name}.zip"));
        let mut zip = zip::ZipWriter::new(File::create(&file).map_err(Error::NotBundled)?);
        let mut add = |name: &str, text: &str| -> Result<(), Error> {
            zip.start_file(name, SimpleFileOptions::default())?;
            zip.write_all(Message(text).redacted().as_bytes())
                .map_err(Error::NotBundled)
        };
        add(
            "config.json",
            &fs::read_to_string(state_dir.config()).unwrap_or_default(),
        )?;
        for entry in fs::read_dir(state_dir.logs())
            .into_iter()
            .flatten()
            .flatten()
        {
            let log = entry.file_name().to_string_lossy().into_owned();
            if log.ends_with(".log") {
                add(
                    &format!("logs/{log}"),
                    &fs::read_to_string(entry.path()).unwrap_or_default(),
                )?;
            }
        }
        let records: Vec<_> = Record::list(self.conn, true)?
            .iter()
            .map(Record::json)
            .collect();
        add("errors.json", &json!({"errors": records}).to_string())?;
        add("about.txt", &format!("prw {}\n", env!("CARGO_PKG_VERSION")))?;
        zip.finish()?;
        Ok(file)
    }
}
