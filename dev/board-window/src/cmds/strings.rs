// `prw-dev run strings [--staged]`: no personal or company strings in tracked files (it replaced tests/strings.sh). The words are
// not in the repo: ~/.pr-watch-dev/strings.txt holds them, one regex per line (PRW_STRINGS_FILE names another file; the tests
// use it). Run by the tools' check (prw-dev run check strings) and by the pre-commit hook (--staged: the files as staged). It prints
// file:line:text for each hit and exits 1; exit 0 when there are none. Without the words file it says where to make it and fails.
// Exempt on purpose, and only these: support.json (the maintainer's donation details, shown in the dashboard), the
// pictures, and Cargo.lock (hex checksums can spell the user id). The user id is a word only as a
// number of its own: minified code (dashboard/vendor/) has it inside longer ones (a line of the file says so with its digit edges).
use crate::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const ARGS: &str = "[--staged]";
pub const HELP: &str = "no personal or company strings in the repo's tracked files: the regexes in ~/.pr-watch-dev/strings.txt (one per line) searched with git grep, case-insensitive; a hit is printed as file:line:text and exits 1. --staged: the files as staged (the pre-commit hook). No words file: it says where to make it and fails. On another Mac the file is copied by hand.";

const EXEMPT: [&str; 3] = [":!*.png", ":!support.json", ":!*Cargo.lock"];

/// The words of the strings check, and the check itself
pub struct Strings {
    file: PathBuf,
}

impl Strings {
    /// The words file of this Mac: PRW_STRINGS_FILE, else ~/.pr-watch-dev/strings.txt
    pub fn here() -> Strings {
        Strings {
            file: std::env::var_os("PRW_STRINGS_FILE")
                .filter(|f| !f.is_empty())
                .map_or_else(
                    || crate::cmds::devhome::DevHome::mac().join("strings.txt"),
                    PathBuf::from,
                ),
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn at(file: &Path) -> Strings {
        Strings {
            file: file.to_path_buf(),
        }
    }

    /// The regexes of a words text: a line each, blank lines and lines starting with # left out
    pub fn lines(text: &str) -> Vec<&str> {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect()
    }

    /// One regex of all the words, for the queue-add scrub; none when the file is missing or holds none
    pub fn pattern(&self) -> Option<String> {
        let text = std::fs::read_to_string(&self.file).ok()?;
        let lines = Self::lines(&text);
        (!lines.is_empty()).then(|| {
            lines
                .iter()
                .map(|l| format!("(?:{l})"))
                .collect::<Vec<_>>()
                .join("|")
        })
    }

    /// The words, or why there are none: the file's path to make
    fn words(&self) -> Result<Vec<String>, Error> {
        let text = std::fs::read_to_string(&self.file).map_err(|_| Error::Failed(format!("strings: no words file; make {} (one regex per line, copied by hand from another Mac)", self.file.display())))?;
        let words: Vec<String> = Self::lines(&text).into_iter().map(String::from).collect();
        if words.is_empty() {
            return Err(Error::Failed(format!(
                "strings: {} holds no word (one regex per line)",
                self.file.display()
            )));
        }
        Ok(words)
    }

    /// The check in `repo`: (passed, what it said). `staged`: the files as staged
    pub fn check(&self, repo: &Path, staged: bool) -> (bool, String) {
        let words = match self.words() {
            Ok(words) => words,
            Err(why) => return (false, format!("{why}\n")),
        };
        let mut grep = Command::new("git");
        grep.arg("-C").arg(repo).args(["grep", "-n", "-i", "-E"]);
        if staged {
            grep.arg("--cached");
        }
        words.iter().for_each(|w| {
            grep.args(["-e", w]);
        });
        grep.args(["--", "."]).args(EXEMPT);
        match grep.output() {
            Ok(out) if out.status.code() == Some(1) => (true, String::new()),
            Ok(out) if out.status.success() => {
                (false, String::from_utf8_lossy(&out.stdout).into_owned())
            }
            Ok(out) => (
                false,
                format!(
                    "strings: git grep failed: {}\n",
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
            ),
            Err(e) => (false, format!("strings: git grep did not start: {e}\n")),
        }
    }

    /// `strings [--staged]`, in the repo of the tools folder: exit 0 none, 1 a hit or no words, 2 a wrong call
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let staged = args.iter().any(|a| a == "--staged");
        if args.iter().any(|a| a != "--staged") {
            eprintln!("usage: prw-dev run strings {ARGS}");
            return 2;
        }
        let (passed, said) = Strings::here().check(&tools.join(".."), staged);
        print!("{said}");
        i32::from(!passed)
    }
}
