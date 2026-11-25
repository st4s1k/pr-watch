// PR Watch's own word for what the dev tools read (`prw mac-waits --json`, `prw health --json`; never its files or code).
use super::process::Process;
use crate::Error;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const VERSION: i64 = 1; // the JSON version the dev tools read

/// PR Watch's public command
pub struct Prw;

impl Prw {
    /// PR Watch's public command: ~/.local/bin/prw when it is there (the runner's tmux may lack that folder on its PATH)
    pub(crate) fn path() -> PathBuf {
        let home =
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin/prw");
        if home.exists() {
            home
        } else {
            PathBuf::from("prw")
        }
    }

    /// `prw <words>` read as JSON, with `limit` to answer: its JSON, or why it gave none (twin of `prwJson` and prw.ts's `readOf`)
    pub(crate) fn ask(prw: &Path, words: &[&str], limit: Duration) -> Result<Value, Error> {
        Self::ask_ok(prw, words, limit, &[0])
    }

    /// The same, with `ok`: the exit codes that are a read (`prw health --json` exits 1 when it is not green)
    pub(crate) fn ask_ok(
        prw: &Path,
        words: &[&str],
        limit: Duration,
        ok: &[i32],
    ) -> Result<Value, Error> {
        let asked = format!("prw {}", words.join(" "));
        let did_not =
            |why: &dyn std::fmt::Display| Error::Failed(format!("{asked} did not run ({why})"));
        match Process::output_within(Command::new(prw).args(words), limit) {
            Ok(Some(out)) => Self::read_of(
                &asked,
                out.status.code(),
                ok,
                &String::from_utf8_lossy(&out.stdout),
                &String::from_utf8_lossy(&out.stderr),
            ),
            Ok(None) => Err(did_not(&format!("no answer in {} s", limit.as_secs()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(Error::Failed("prw is not found".to_string()))
            }
            Err(e) => Err(did_not(&e)),
        }
    }

    /// What `asked` ("prw mac-waits --json") gave: its JSON, or why it gave none. `status`: none when a signal ended it
    fn read_of(
        asked: &str,
        status: Option<i32>,
        ok: &[i32],
        stdout: &str,
        stderr: &str,
    ) -> Result<Value, Error> {
        if !status.is_some_and(|s| ok.contains(&s)) {
            let why = stderr
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(|l| format!(": {l}"))
                .unwrap_or_default();
            return Err(Error::Failed(format!(
                "{asked} failed (exit {}){why}",
                status.map_or("null".to_string(), |s| s.to_string())
            )));
        }
        let json: Value = serde_json::from_str(stdout)
            .map_err(|_| Error::Unread(format!("{asked} printed no JSON")))?;
        if json["version"].as_i64() != Some(VERSION) {
            let version = json
                .get("version")
                .map_or("undefined".to_string(), Value::to_string);
            return Err(Error::Failed(format!(
                "{asked} is version {version}, the dev tools read {VERSION}"
            )));
        }
        Ok(json)
    }
}
