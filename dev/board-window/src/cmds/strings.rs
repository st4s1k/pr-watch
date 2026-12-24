use crate::cmds::realtickets::RealTickets;
use crate::quotes::Quotes;
use crate::Error;
use prw_types::statedir::StateDir;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

pub const ARGS: &str = "[--staged]";
pub const HELP: &str = "no personal or company strings in the repo's tracked files: the regexes in ~/.pr-watch-dev/strings.txt (one per line) searched with git grep, case-insensitive; a hit is printed as file:line:text and exits 1. It also finds four words in a row of a real ticket title and a real ticket number behind any prefix, read on this Mac from PR Watch's tickets_dir and db; a phone number (a plus sign and 10 to 13 digits, or 9 digits after a leading zero, that zero included); and quotes of the maintainer in tracked markdown files outside test folders. These hits name the file and line, never the text. A config or database of PR Watch that is there and cannot be read fails the check and names the file. --staged: the files as staged (the pre-commit hook), these only in the files that change. No words file: it says where to make it and fails. On another Mac the file is copied by hand.";

const EXEMPT: [&str; 4] = [
    ":!*.png",
    ":!*.ttf",
    ":!*Cargo.lock",
    ":!docs/screenshots.json",
];

pub struct Strings {
    file: PathBuf,
    app: Option<PathBuf>,
    tickets: OnceLock<Result<RealTickets, Error>>,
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
            app: StateDir::find(None).ok().map(|dir| dir.to_path_buf()),
            tickets: OnceLock::new(),
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn at(file: &Path) -> Strings {
        Strings {
            file: file.to_path_buf(),
            app: None,
            tickets: OnceLock::new(),
        }
    }

    #[must_use]
    pub fn with_tickets(self, app: &Path) -> Strings {
        Strings {
            app: Some(app.to_path_buf()),
            ..self
        }
    }

    fn tickets(&self) -> Result<&RealTickets, Error> {
        self.tickets
            .get_or_init(|| {
                self.app
                    .as_deref()
                    .map_or_else(|| Ok(RealTickets::default()), RealTickets::read)
            })
            .as_ref()
            .map_err(Error::again)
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
        if let Some((line, what)) = self.untold(text)?.first() {
            return Err(Error::Refused(format!(
                "{what} in commit message, line {line} (prw-dev run strings)."
            )));
        }
        Ok(())
    }

    pub fn check(&self, repo: &Path, staged: bool) -> (bool, String) {
        let words = match self.words() {
            Ok(words) => words,
            Err(why) => return (false, format!("{why}\n")),
        };
        let mut said = String::new();
        let mut errors = Vec::new();
        let results = [
            Self::find_words(repo, staged, &words),
            self.find_untold(repo, staged),
            if staged {
                Ok(String::new())
            } else {
                Self::find_quotes(repo)
            },
        ];
        for result in results {
            match result {
                Ok(hits) => said.push_str(&hits),
                Err(why) => errors.push(why),
            }
        }
        for why in &errors {
            let _ = writeln!(said, "{why}");
        }
        (said.is_empty() && errors.is_empty(), said)
    }

    fn find_quotes(repo: &Path) -> Result<String, Error> {
        let mut ls = Command::new("git");
        ls.arg("-C")
            .arg(repo)
            .args(["ls-files", "-z", "--", "*.md"]);
        let listed = Self::said_by(&mut ls)?;
        let mut said = String::new();
        for path in listed.split_terminator('\0') {
            if !Quotes::is_markdown(path) || Quotes::is_exempt(path) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(repo.join(path)) else {
                continue;
            };
            for line in Quotes::hits(&text) {
                let _ = writeln!(said, "{path}:{line}: quote of the maintainer");
            }
        }
        Ok(said)
    }

    fn find_words(repo: &Path, staged: bool, words: &[String]) -> Result<String, Error> {
        let mut grep = Self::grep(repo, staged);
        grep.args(["-i", "-P"]);
        for w in words {
            grep.args(["-e", w]);
        }
        grep.args(["--", "."]).args(EXEMPT);
        Self::said_by(&mut grep)
    }

    fn untold(&self, text: &str) -> Result<Vec<(usize, &'static str)>, Error> {
        let mut hits = self.tickets()?.hits(text);
        hits.extend(
            text.lines()
                .enumerate()
                .filter(|(_, line)| {
                    lazy_regex::regex_is_match!(
                        r"(?:^|[^\w+.])(?:\+\d{10,13}|0[1-9]\d{7})(?:\W|$)",
                        line
                    )
                })
                .map(|(n, _)| (n + 1, "a phone number")),
        );
        Ok(hits)
    }

    fn find_untold(&self, repo: &Path, staged: bool) -> Result<String, Error> {
        let mut said = String::new();
        let files = if staged {
            Self::staged_files(repo)?
        } else {
            vec![".".into()]
        };
        for some in files.chunks(1000) {
            let mut grep = Self::grep(repo, staged);
            grep.args(["-I", "-z", "-e", "", "--"])
                .args(some)
                .args(EXEMPT);
            let all = Self::said_by(&mut grep)?;
            let mut lines = all
                .split_inclusive('\n')
                .filter_map(|line| line.split_once('\0'))
                .filter_map(|(file, rest)| Some((file, rest.split_once('\0')?.1)))
                .peekable();
            while let Some((file, first)) = lines.next() {
                let mut text = first.to_string();
                while let Some((_, more)) = lines.next_if(|(next, _)| *next == file) {
                    text.push_str(more);
                }
                for (line, what) in self.untold(&text)? {
                    let _ = writeln!(said, "{file}:{line}: {what}");
                }
            }
        }
        Ok(said)
    }

    fn staged_files(repo: &Path) -> Result<Vec<String>, Error> {
        let mut diff = Command::new("git");
        diff.arg("-C").arg(repo).args([
            "diff",
            "--cached",
            "--name-only",
            "--no-renames",
            "--diff-filter=d",
            "-z",
        ]);
        Ok(Self::said_by(&mut diff)?
            .split_terminator('\0')
            .map(|file| format!(":(literal){file}"))
            .collect())
    }

    fn grep(repo: &Path, staged: bool) -> Command {
        let mut grep = Command::new("git");
        grep.arg("-C").arg(repo).args(["grep", "-n"]);
        if staged {
            grep.arg("--cached");
        }
        grep
    }

    fn said_by(git: &mut Command) -> Result<String, Error> {
        match git.output() {
            Ok(Output { status, stdout, .. }) if status.success() || status.code() == Some(1) => {
                Ok(String::from_utf8_lossy(&stdout).into_owned())
            }
            Ok(out) => Err(Error::Failed(format!(
                "strings: git failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))),
            Err(e) => Err(Error::Failed(format!("strings: git did not start: {e}"))),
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
