use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::here::Here;
use crate::session::kind::{Kind, Tool};

#[derive(Default)]
pub struct Job<'a> {
    pub job: &'a str,
    pub ticket: &'a str,
    pub pr: &'a str,
}

#[derive(Default)]
pub struct Setup {
    pub dir: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub unset: Vec<String>,
}

static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
static PROGRAM_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn use_program(path: PathBuf) {
    let _ = PROGRAM.set(path);
}

pub fn use_program_dir(path: PathBuf) {
    let _ = PROGRAM_DIR.set(path);
}

pub fn program() -> io::Result<PathBuf> {
    match PROGRAM.get() {
        Some(path) => Ok(path.clone()),
        None => std::env::current_exe(),
    }
}

fn exe_name(tool: Tool) -> String {
    format!("{}{}", tool.binary(), std::env::consts::EXE_SUFFIX)
}

pub fn host_exe_name() -> String {
    format!("pr-watch-session{}", std::env::consts::EXE_SUFFIX)
}

fn has_tools(dir: &Path) -> bool {
    [Tool::PrWatch, Tool::TicketWorkflow]
        .iter()
        .any(|tool| dir.join(exe_name(*tool)).is_file())
        || dir.join(host_exe_name()).is_file()
}

fn dev_bin_dir_from(dev_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    let base = dev_home
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .or_else(|| {
            home.filter(|dir| !dir.as_os_str().is_empty())
                .map(|dir| dir.join(".pr-watch-dev"))
        })?;
    Some(base.join("bin"))
}

fn dev_bin_dir() -> Option<PathBuf> {
    let dev_home = std::env::var_os("PR_WATCH_DEV_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    dev_bin_dir_from(dev_home.as_deref(), home.as_deref())
}

fn resolve_bin_dir(
    parent: Option<&Path>,
    here_bin: Option<(&Path, bool)>,
    dev_bin: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(dir) = parent.filter(|dir| has_tools(dir)) {
        return Some(dir.to_path_buf());
    }
    if let Some((bin, is_app)) = here_bin {
        if is_app || has_tools(bin) {
            return Some(bin.to_path_buf());
        }
    }
    if let Some(up) = parent
        .filter(|dir| dir.file_name() == Some(std::ffi::OsStr::new("deps")))
        .and_then(Path::parent)
        .filter(|up| has_tools(up))
    {
        return Some(up.to_path_buf());
    }
    if let Some(bin) = dev_bin.filter(|dir| has_tools(dir)) {
        return Some(bin.to_path_buf());
    }
    parent.map(Path::to_path_buf)
}

pub fn bin_dir() -> io::Result<PathBuf> {
    if let Some(dir) = PROGRAM_DIR.get() {
        return Ok(dir.clone());
    }
    if let Some(parent) = PROGRAM
        .get()
        .and_then(|path| path.parent())
        .filter(|dir| !dir.as_os_str().is_empty())
    {
        return Ok(parent.to_path_buf());
    }
    let exe = std::env::current_exe()?;
    let parent = exe
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(Path::to_path_buf);
    let here = Here::find().ok();
    let here_bin = here
        .as_ref()
        .map(|found| (found.dir.join("bin"), found.app.is_some()));
    let dev_bin = dev_bin_dir();
    if let Some(found) = resolve_bin_dir(
        parent.as_deref(),
        here_bin
            .as_ref()
            .map(|(bin, is_app)| (bin.as_path(), *is_app)),
        dev_bin.as_deref(),
    ) {
        return Ok(found);
    }
    Here::find()
        .map(|here| here.dir.join("bin"))
        .map_err(|why| io::Error::new(io::ErrorKind::NotFound, format!("{why}")))
}

pub fn tool(tool: Tool) -> io::Result<PathBuf> {
    Ok(bin_dir()?.join(exe_name(tool)))
}

pub fn program_for(kind: Kind) -> io::Result<PathBuf> {
    tool(kind.tool())
}

#[cfg(test)]
#[path = "tests/start.rs"]
mod tests;
