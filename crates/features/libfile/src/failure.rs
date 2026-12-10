use std::fmt::Write as _;
use std::process::ExitCode;

use super::caches;

pub struct Failure {
    pub code: u8,
    pub message: String,
}

pub const USAGE: &str =
    "usage: {bin} libfile <path> [<entry>] | libfile [<cache|folder|jar>] --find <name> | \
libfile <cache|folder|jar> --grep <text> [--include <glob>]";

pub type Reply = Result<String, Failure>;

pub fn fail(code: u8, message: String) -> Failure {
    Failure { code, message }
}

pub fn text(bytes: Vec<u8>, name: &str) -> Reply {
    let size = bytes.len();
    String::from_utf8(bytes).map_err(|_| fail(1, format!("{name} is not text ({size} bytes)")))
}

pub fn lines(names: &[String]) -> String {
    names.iter().fold(String::new(), |mut out, name| {
        let _ = writeln!(out, "{name}");
        out
    })
}

pub fn run(args: &[String]) -> ExitCode {
    match caches::read(args) {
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
