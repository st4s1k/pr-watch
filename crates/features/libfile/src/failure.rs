//! A call that ends without text: its exit code and line, the helpers that build a reply, and the one place that prints
//! a reply and turns a failure into its exit code.
use std::process::ExitCode;

use super::caches;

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
