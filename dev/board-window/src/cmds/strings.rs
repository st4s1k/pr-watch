use crate::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const ARGS: &str = "[--staged]";
pub const HELP: &str = "no personal or company strings in the repo's tracked files: the regexes in ~/.pr-watch-dev/strings.txt (one per line) searched with git grep, case-insensitive; a hit is printed as file:line:text and exits 1. --staged: the files as staged (the pre-commit hook). No words file: it says where to make it and fails. On another Mac the file is copied by hand.";

const EXEMPT: [&str; 3] = [":!*.png", ":!support.json", ":!*Cargo.lock"];

pub struct Strings {
    file: PathBuf,
}

impl Strings {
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

    pub fn lines(text: &str) -> Vec<&str> {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect()
    }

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

    pub fn check_text(&self, text: &str) -> Result<(), Error> {
        let words = self.words()?;
        for w in &words {
            if w.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let matched = match regex::RegexBuilder::new(w).case_insensitive(true).build() {
                Ok(re) => re.is_match(text),
                Err(_) => text.to_lowercase().contains(&w.to_lowercase()),
            };
            if matched {
                return Err(Error::Refused(
                    "personal or company string in commit message (prw-dev run strings).".into(),
                ));
            }
        }
        Ok(())
    }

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
        for w in &words {
            grep.args(["-e", w]);
        }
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
