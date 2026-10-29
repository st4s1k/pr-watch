//! `prw libfile <path> [<entry>]`: a file of a library the repo pins, read from a package cache. What the version a
//! repo pins really ships, which the reference repos (read at their latest main) cannot say. It only reads, and only
//! inside the caches in caches.rs: a review's allowed list stays tight, so no unzip is on it.
//!
//!     libfile <jar>              the jar's entries, one per line
//!     libfile <folder>           the folder's files, relative, sorted
//!     libfile <file>             that file's text
//!     libfile <jar|folder> <folder>/   what is under that folder
//!     libfile <jar|folder> <entry>     that entry's text
//!
//!     libfile <cache|folder|jar> --find <name>    the folders, files and jar entries whose name holds <name>
//!     libfile --find <name>      the same in every known cache (in caches.rs's order)
//!     libfile <cache|folder|jar> --grep <text> [--include <glob>]   the files (jar: entries) that hold <text>
//!
//! Exit 1: no such entry or folder, or the entry is not text; 2: no such path, a path not in a cache, or an
//! archive that cannot be read.
mod archive;
mod caches;
mod folder;
mod search;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use caches::Caches;

/// Why a call ends without text: the exit code and the line for stderr (without its "libfile: ").
pub struct Failure {
    pub code: u8,
    pub message: String,
}

pub const USAGE: &str =
    "usage: prw libfile <path> [<entry>] | libfile [<cache|folder|jar>] --find <name> | \
libfile <cache|folder|jar> --grep <text> [--include <glob>]";

pub type Reply = Result<String, Failure>;

pub fn fail(code: u8, message: String) -> Failure {
    Failure { code, message }
}

/// The bytes as text, or exit 1 saying `name` is not text.
pub fn text(bytes: Vec<u8>, name: &str) -> Reply {
    let size = bytes.len();
    String::from_utf8(bytes).map_err(|_| fail(1, format!("{name} is not text ({size} bytes)")))
}

/// The lines as the output: one per line, each ended.
pub fn lines(names: &[String]) -> String {
    names.iter().map(|name| format!("{name}\n")).collect()
}

pub fn run(args: &[String]) -> ExitCode {
    match read(args) {
        Ok(out) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("libfile: {}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}

fn read(args: &[String]) -> Reply {
    let (shown, entry) = match args {
        [flag] if flag == "--help" || flag == "-h" => return Ok(format!("{USAGE}\n")),
        [flag, ..] if flag == "--find" => {
            let query = search::parse(args)?;
            let (_, caches) = here()?;
            return search::run_default(&caches, &query);
        }
        [path] => (path, ""),
        [path, flag, ..] if flag.starts_with("--") => {
            let query = search::parse(&args[1..])?;
            let (home, caches) = here()?;
            let real = resolve(path, &home)?;
            return search::run(&caches, &real, path, &query);
        }
        [path, entry] => (path, entry.as_str()),
        _ => return Err(fail(2, USAGE.into())),
    };
    let (home, caches) = here()?;
    let real = resolve(shown, &home)?;
    caches.check(&real, shown)?;
    if real.is_dir() {
        folder::read(&caches, &real, shown, entry)
    } else if real.extension().is_some_and(|ext| ext == "jar") {
        archive::read(&real, shown, entry)
    } else if entry.is_empty() {
        text(
            fs::read(&real).map_err(|why| fail(2, format!("{shown} could not be read: {why}")))?,
            shown,
        )
    } else {
        Err(fail(
            2,
            format!("{shown} is not a jar or a folder: it has no entry {entry}"),
        ))
    }
}

fn here() -> Result<(String, Caches), Failure> {
    let home = env::var("HOME").map_err(|_| fail(2, "HOME is not set".into()))?;
    let caches = Caches::here(&home);
    Ok((home, caches))
}

fn resolve(shown: &str, home: &str) -> Result<PathBuf, Failure> {
    fs::canonicalize(expand(shown, home)).map_err(|_| fail(2, format!("no such file: {shown}")))
}

/// `path` with a leading `~/` as the home folder.
fn expand(path: &str, home: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => Path::new(home).join(rest),
        None if path == "~" => PathBuf::from(home),
        None => PathBuf::from(path),
    }
}
