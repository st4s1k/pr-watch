use super::process::Process;
use crate::Error;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const VERSION: i64 = 1;
const APP_BIN: &str = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow";
const APP_BIN_ENV: &str = "PR_WATCH_APP_BIN";

pub struct Prw;

impl Prw {
    pub(crate) fn path(tools: &Path) -> PathBuf {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        Self::path_in(&home, tools)
    }

    pub fn path_in(home: &Path, tools: &Path) -> PathBuf {
        let link = home.join(".local/bin/prw");
        if let Some(built) = Self::built(tools) {
            return Self::prefer_built(built, &link);
        }
        if let Some(app) = Self::app_bin().filter(|p| p.exists()) {
            return app;
        }
        if link.exists() {
            return link;
        }
        if Command::new("ticket-workflow")
            .arg("--help")
            .output()
            .is_ok()
        {
            return PathBuf::from("ticket-workflow");
        }
        PathBuf::from("prw")
    }

    pub(crate) fn fallback_program() -> PathBuf {
        let link = std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/bin/prw"));
        if let Some(built) = std::env::current_exe().ok().and_then(|exe| {
            exe.ancestors().find_map(|dir| {
                ["bin/ticket-workflow", "bin/prw"]
                    .into_iter()
                    .map(|rel| dir.join(rel))
                    .find(|p| p.is_file())
            })
        }) {
            return match link {
                Some(ref link) => Self::prefer_built(built, link),
                None => built,
            };
        }
        if let Some(app) = Self::app_bin().filter(|p| p.is_file()) {
            return app;
        }
        if let Some(link) = link.filter(|p| p.is_file()) {
            return link;
        }
        PathBuf::from(
            ["ticket-workflow", "prw"]
                .into_iter()
                .find(|cmd| Command::new(cmd).arg("--help").output().is_ok())
                .unwrap_or("prw"),
        )
    }

    fn app_bin() -> Option<PathBuf> {
        match std::env::var_os(APP_BIN_ENV) {
            Some(value) if value.is_empty() => None,
            Some(value) => Some(PathBuf::from(value)),
            None if crate::cmds::devhome::DevHome::in_test() => None,
            None => Some(PathBuf::from(APP_BIN)),
        }
    }

    fn prefer_built(built: PathBuf, link: &Path) -> PathBuf {
        if link.is_file() && Self::is_older(&built, link) {
            return link.to_path_buf();
        }
        built
    }

    fn is_older(candidate: &Path, reference: &Path) -> bool {
        let mtime = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        matches!((mtime(candidate), mtime(reference)), (Some(c), Some(r)) if c < r)
    }

    fn built(tools: &Path) -> Option<PathBuf> {
        tools.parent().filter(|top| top.join(".git").exists())?;
        let dir = crate::program::Program::main_checkout(tools)?;
        ["bin/ticket-workflow", "bin/prw"]
            .into_iter()
            .map(|rel| dir.join(rel))
            .find(|prw| prw.is_file())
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
