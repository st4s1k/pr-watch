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
    if let Some(ref dir) = parent {
        if has_tools(dir) {
            return Ok(dir.clone());
        }
    }
    if let Ok(here) = Here::find() {
        let bin = here.dir.join("bin");
        if here.app.is_some() || has_tools(&bin) {
            return Ok(bin);
        }
    }
    if let Some(up) = parent
        .as_deref()
        .filter(|dir| dir.file_name() == Some(std::ffi::OsStr::new("deps")))
        .and_then(|dir| dir.parent())
        .filter(|up| has_tools(up))
    {
        return Ok(up.to_path_buf());
    }
    if let Some(dir) = parent {
        return Ok(dir);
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
