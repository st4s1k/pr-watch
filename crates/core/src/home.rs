//! The state folder per system: `~/.pr-watch` on macOS and Linux, `%USERPROFILE%\.pr-watch` on Windows.
//! `--state-dir` first, then `PRW_STATE_DIR`, then the home folder's. The folder is not created here.
use std::path::PathBuf;

pub const FOLDER: &str = ".pr-watch";

/// The state folder: the flag's, else `PRW_STATE_DIR`, else the home folder's `.pr-watch`.
pub fn state_dir(flag: Option<&str>) -> Result<PathBuf, String> {
    if let Some(dir) = flag {
        return Ok(PathBuf::from(dir));
    }
    if let Some(dir) = std::env::var_os("PRW_STATE_DIR").filter(|dir| !dir.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    dirs::home_dir()
        .map(|home| home.join(FOLDER))
        .ok_or_else(|| "the home folder is not known: set PRW_STATE_DIR or pass --state-dir".into())
}

/// Your own home folder (not the state folder): `HOME`, else `USERPROFILE`, else the system's answer.
pub fn user_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
}
