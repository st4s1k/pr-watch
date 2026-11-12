//! The support bundle: a zip of the logs, the error records and config.json with its secrets blanked out, in
//! `<state>/support/`. Attach it to a bug report.
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

use prw_core::clock;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_errors::text::redact;
use serde_json::json;
use zip::write::SimpleFileOptions;

fn failed(why: impl std::fmt::Display) -> String {
    format!("the support bundle was not made: {why}")
}

pub fn make(state_dir: &StateDir, conn: &Connection, now: i64) -> Result<PathBuf, String> {
    let folder = state_dir.join("support");
    fs::create_dir_all(&folder).map_err(failed)?;
    let name = clock::stamp(now).replace(':', "-");
    let file = folder.join(format!("pr-watch-support-{name}.zip"));
    let mut zip = zip::ZipWriter::new(File::create(&file).map_err(failed)?);
    let mut add = |name: &str, text: &str| -> Result<(), String> {
        zip.start_file(name, SimpleFileOptions::default())
            .map_err(failed)?;
        zip.write_all(redact(text).as_bytes()).map_err(failed)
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
    let records: Vec<_> = prw_errors::list(conn, true)?
        .iter()
        .map(prw_errors::json::record)
        .collect();
    add("errors.json", &json!({"errors": records}).to_string())?;
    add("about.txt", &format!("prw {}\n", env!("CARGO_PKG_VERSION")))?;
    zip.finish().map_err(failed)?;
    Ok(file)
}
