pub mod checks;
pub mod diff;
pub mod world;

use crate::pictures::realwords::Shown;
use crate::reader::log::PastLog;
use crate::Error;
use checks::Refusal;
use lazy_regex::regex;
use std::collections::HashMap;
use std::path::Path;

pub const ARGS: &str = "<worktree> [--changelog FILE]";
pub const HELP: &str = "a queue item's changelog section applied at push time, in its build folder. Exit 0 when it went; 1 with what it refuses on stderr.";
const PAGES: &str = "dashboard/";
const QUIET: [&str; 3] = ["testfix", "testfix-fix", "tools"];
pub const FORMAT: &str = "ship-docs: under its \"### <title>\" a changelog section has only bullets that start with a tag, and their
wrapped lines indented (the rule of tests/test_update.py ReleaseNotes; What's new shows the tag, release.sh bumps a
minor on Added). For example:

### The review line, in one place
- **Added** A \"Review line\" panel above Repos: the review running now, then the PRs in the order they
  start, each with why it is there.
- **Fixed** A PR in line kept no way to move up.

Not allowed: a plain paragraph, a bullet without a tag, a \"#### \" heading. These lines break it:
  ";

#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    pub status: i32,
    pub out: String,
    pub err: String,
}

pub trait World {
    fn tools(&self) -> String;
    fn folder(&self) -> String;
    fn read(&mut self, path: &str) -> Result<String, Error>;
    fn write(&mut self, path: &str, text: &str) -> Result<(), Error>;
    fn added(&mut self, paths: &[&str]) -> Result<Vec<diff::Added>, Error>;
    fn pictures(&mut self) -> Result<Vec<String>, Error>;
    fn shows(&mut self, picture: &str) -> Result<Vec<Shown>, Error>;
    fn writing(&mut self, section: &str) -> Option<Ran>;
}

pub struct ShipDocs;

impl ShipDocs {
    pub fn untagged(text: &str, everywhere: bool) -> Vec<String> {
        let mut found = Vec::new();
        let mut release = everywhere;
        for line in PastLog::split_lines(text) {
            if line.starts_with("## ") {
                release = everywhere
                    || regex!(r"^## (Unreleased|v[0-9]+\.[0-9]+\.[0-9]+)(?-u:\b)").is_match(&line);
            } else if release
                && !line.trim().is_empty()
                && !line.starts_with(char::is_whitespace)
                && !line.starts_with("### ")
                && !regex!(r"^[-*] \*\*(Added|Changed|Fixed)\*\* ").is_match(&line)
            {
                found.push(line);
            }
        }
        found
    }

    pub fn with_section(text: &str, section: &str) -> Result<String, Error> {
        let Some(first) = text.find("\n## ") else {
            return Err(Error::Refused("CHANGELOG.md has no \"## \" section".into()));
        };
        let (intro, rest) = text.split_at(first + 1);
        let section = regex!(r"^## Unreleased\s*\n+").replace(section, "");
        let section = regex!(r"^## (?:[0-9]{4}-[0-9]{2}-[0-9]{2} · )?").replace(&section, "### ");
        let rest = rest.strip_prefix("## Unreleased\n").unwrap_or(rest);
        let rest = rest.strip_prefix('\n').unwrap_or(rest);
        Ok(format!("{intro}## Unreleased\n\n{section}\n\n{rest}"))
    }

    fn format_refusal(bad: &[String]) -> Option<String> {
        (!bad.is_empty()).then(|| format!("{FORMAT}{}", bad.join("\n  ")))
    }

    pub fn run(w: &mut dyn World, wt: &str, args: &[String]) -> Result<(), Error> {
        let opts: HashMap<&str, &str> = args
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| (pair[0].as_str(), pair[1].as_str()))
            .collect();
        let failed = |why: Error| Error::Failed(format!("ship-docs: {why}"));
        let tools = w.tools();
        let (pictures, added) = (w.pictures(), w.added(&[PAGES]));
        let mut refused = Vec::new();
        match (pictures, added) {
            (Ok(pictures), Ok(added)) => {
                refused.push(Refusal::hand(added));
                refused.push(Refusal::name(&pictures, &mut |name| w.shows(name), &tools));
            }
            (Err(why), _) | (_, Err(why)) => {
                refused.push(Some(format!(
                    "ship-docs: the build's new pictures and pages could not be listed, so real names cannot be ruled out: {why}"
                )));
            }
        }
        let file = opts.get("--changelog").copied();
        let mut section = String::new();
        let folder = w.folder();
        let quiet = Path::new(&folder)
            .file_name()
            .is_some_and(|name| QUIET.iter().any(|q| name == *q));
        if file.is_some() && quiet {
            refused.push(Some("ship-docs: a tests or tools build adds no CHANGELOG section: it waits for the next app release (nothing was written)".into()));
        } else if let Some(file) = file {
            section = w
                .read(file)
                .map_err(failed)?
                .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
                .to_string();
            refused.push(Self::format_refusal(&Self::untagged(&section, true)));
            refused.push(Refusal::writing(w.writing(file).as_ref()));
        }
        let told: Vec<String> = refused.into_iter().flatten().collect();
        if !told.is_empty() {
            return Err(Error::Refused(told.join("\n\n")));
        }
        if file.is_some() {
            let path = format!("{wt}/CHANGELOG.md");
            let text =
                Self::with_section(&w.read(&path).map_err(failed)?, &section).map_err(failed)?;
            if let Some(bad) = Self::format_refusal(&Self::untagged(&text, false)) {
                return Err(Error::Refused(format!(
                    "{bad}\n(already in CHANGELOG.md: fix them there; nothing was written)"
                )));
            }
            w.write(&path, &text).map_err(failed)?;
        }
        Ok(())
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let Some((wt, rest)) = args.split_first() else {
            eprintln!("usage: prw-dev run ship-docs {ARGS}");
            return 1;
        };
        match Self::run(&mut world::Real::at(tools, wt), wt, rest) {
            Ok(()) => 0,
            Err(why) => {
                eprintln!("{why}");
                1
            }
        }
    }
}
