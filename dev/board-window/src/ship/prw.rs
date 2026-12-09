use super::process::Process;
use crate::cmds::devsetup::Setup;
use crate::Error;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const VERSION: i64 = 1;

pub struct Prw;

impl Prw {
    pub(crate) fn path(tools: &Path) -> PathBuf {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        Self::path_in(&home, tools)
    }

    pub fn path_in(home: &Path, tools: &Path) -> PathBuf {
        let link = home.join(".local/bin/prw");
        if link.exists() {
            return link;
        }
        Self::built(tools).unwrap_or_else(|| PathBuf::from("prw"))
    }

    fn built(tools: &Path) -> Option<PathBuf> {
        tools.parent().filter(|top| top.join(".git").exists())?;
        let common = Setup::git(
            tools,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )?;
        Some(Path::new(&common).parent()?.join("bin/prw")).filter(|prw| prw.is_file())
    }

    pub(crate) fn ask(prw: &Path, words: &[&str], limit: Duration) -> Result<Value, Error> {
        Self::ask_ok(prw, words, limit, &[0])
    }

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

    pub fn read_of(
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
