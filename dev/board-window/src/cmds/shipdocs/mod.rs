// Applies a queue item's docs at push time, in a worktree (build sessions run it):
//     prw-dev run ship-docs <worktree> [--changelog FILE]
// --changelog  puts FILE's section under "## Unreleased" in CHANGELOG.md. It refuses, writing nothing, when the section or
//              CHANGELOG.md's release sections have a line that is not a tagged bullet, or the section has a sentence over 25
//              words (checks.rs). It refuses from the tests runner's or the tools runner's folder too: that work adds no
//              section and waits for the next app release.
// It writes nothing to BUILDING.md: the items live in dev/queue/ (the maintainer, 2026-10-27: "Rules only"). An option it does
// not know is ignored. Each run refuses, writing nothing, a build that adds `cursor: pointer` under dashboard/
// (dashboard/vendor/ aside), and a build whose tests/looks/ picture shows a real word (checks.rs says both). Pure: the build
// folder comes in as a World, the real one in world.rs. It was runner/ts/shipdocs.ts.
pub mod checks;
pub mod diff;
pub mod world;

use crate::pictures::realwords::Shown;
use crate::reader::log::PastLog;
use crate::Error;
use checks::Refusal;
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

pub const ARGS: &str = "<worktree> [--changelog FILE]";
pub const HELP: &str = "a queue item's changelog section applied at push time, in its build folder. Exit 0 when it went; 1 with what it refuses on stderr.";
const PAGES: &str = "dashboard/"; // the app's pages
const QUIET: [&str; 3] = ["testfix", "testfix-fix", "tools"]; // build folders of the tests runner and the tools runner
pub const FORMAT: &str = "ship-docs: under its \"### <title>\" a changelog section has only bullets that start with a tag, and their
wrapped lines indented (the rule of tests/test_update.py ReleaseNotes; What's new shows the tag, release.sh bumps a
minor on Added). For example:

### The review line, in one place
- **Added** A \"Review line\" panel above Repos: the review running now, then the PRs in the order they
  start, each with why it is there.
- **Fixed** A PR in line kept no way to move up.

Not allowed: a plain paragraph, a bullet without a tag, a \"#### \" heading. These lines break it:
  ";
static TAGGED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[-*] \*\*(Added|Changed|Fixed)\*\* ").expect("a fixed pattern"));
static RELEASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^## (Unreleased|v[0-9]+\.[0-9]+\.[0-9]+)(?-u:\b)").expect("a fixed pattern")
});
static UNRELEASED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^## Unreleased\s*\n+").expect("a fixed pattern"));
static TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^## (?:[0-9]{4}-[0-9]{2}-[0-9]{2} · )?").expect("a fixed pattern")
});

/// How the writing check ran: its exit status (a signal's: minus its number), what it printed, its errors
#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    pub status: i32,
    pub out: String,
    pub err: String,
}

/// The build folder ship-docs reads and writes
pub trait World {
    /// The tools root, named in the refusals
    fn tools(&self) -> String;
    /// The build folder, absolute: which runner ships
    fn folder(&self) -> String;
    /// A file's text; none: an error
    fn read(&mut self, path: &str) -> Result<String, Error>;
    fn write(&mut self, path: &str, text: &str) -> Result<(), Error>;
    /// The lines the build adds under these paths (diff.rs)
    fn added(&mut self, paths: &[&str]) -> Vec<diff::Added>;
    /// Its side-by-side pictures: the real PNGs in tests/looks/, which git ignores
    fn pictures(&mut self) -> Vec<String>;
    /// The real words a picture shows (`RealWords::check`); an error when it cannot be read
    fn shows(&mut self, picture: &str) -> Result<Vec<Shown>, Error>;
    /// `prw writing check` run on the section file; none: no prw
    fn writing(&mut self, section: &str) -> Option<Ran>;
}

/// A queue item's docs applied at push time, as one type
pub struct ShipDocs;

impl ShipDocs {
    /// The lines that break the rule: in a bare section (`everywhere`), or under "## Unreleased" and "## vX.Y.Z"
    pub fn untagged(text: &str, everywhere: bool) -> Vec<String> {
        let mut found = Vec::new();
        let mut release = everywhere;
        for line in PastLog::split_lines(text) {
            if line.starts_with("## ") {
                release = everywhere || RELEASE.is_match(&line);
            } else if release
                && !line.trim().is_empty()
                && !line.starts_with(char::is_whitespace)
                && !line.starts_with("### ")
                && !TAGGED.is_match(&line)
            {
                found.push(line);
            }
        }
        found
    }

    /// CHANGELOG.md with the section in, as "### <title>" under "## Unreleased" (made when there is none)
    pub fn with_section(text: &str, section: &str) -> Result<String, Error> {
        let Some(first) = text.find("\n## ") else {
            return Err(Error::Refused("CHANGELOG.md has no \"## \" section".into()));
        };
        let (intro, rest) = text.split_at(first + 1);
        let section = UNRELEASED.replace(section, "");
        let section = TITLE.replace(&section, "### ");
        let rest = rest.strip_prefix("## Unreleased\n").unwrap_or(rest);
        let rest = rest.strip_prefix('\n').unwrap_or(rest); // the blank line under the heading
        Ok(format!("{intro}## Unreleased\n\n{section}\n\n{rest}"))
    }

    /// What the format rule says of these lines; none when there are none
    fn format_refusal(bad: &[String]) -> Option<String> {
        (!bad.is_empty()).then(|| format!("{FORMAT}{}", bad.join("\n  ")))
    }

    /// The run: Ok when it went, else what it refuses (all at once, so one fix and one rerun). `args`: the options after the
    /// worktree, in pairs
    pub fn run(w: &mut dyn World, wt: &str, args: &[String]) -> Result<(), Error> {
        let opts: HashMap<&str, &str> = args
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| (pair[0].as_str(), pair[1].as_str()))
            .collect();
        let failed = |why: Error| Error::Failed(format!("ship-docs: {why}"));
        let (pictures, tools) = (w.pictures(), w.tools());
        let mut refused = vec![Refusal::hand(w.added(&[PAGES]))]; // the hand cursor, copied from a mockup
        refused.push(Refusal::name(&pictures, &mut |name| w.shows(name), &tools)); // real names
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
                .to_string(); // a file's first mark (BOM) is no text
            refused.push(Self::format_refusal(&Self::untagged(&section, true)));
            refused.push(Refusal::writing(w.writing(file).as_ref())); // a sentence over 25 words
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
                ))); // also lines written into it by hand
            }
            w.write(&path, &text).map_err(failed)?;
        }
        Ok(())
    }

    /// `ship-docs <worktree> [--changelog FILE]` in the tools folder `tools`: 0 when it went; 1 with what it refuses on stderr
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
