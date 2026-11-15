//! A skill's "How it works": its SKILL.md (the board's README for the ticket board) cut into numbered steps, each with
//! its one-line gist, and the other sections that apply throughout. It reads your installed copy, else the release's, and
//! writes nothing.
use prw_core::statedir::StateDir;
use std::fs;
use std::path::{Path, PathBuf};

use crate::release::Release;
use crate::SkillsError;

/// The ticket board has no installed copy of its text: its README in the release.
pub const BOARD: &str = "ticketboard";
const GIST: usize = 200;

/// One section: a step (`n` is its number) or a rule that applies throughout.
pub struct Part {
    pub n: Option<u32>,
    pub title: String,
    pub gist: String,
    pub text: String,
}

pub struct Sections {
    pub steps: Vec<Part>,
    pub throughout: Vec<Part>,
    /// "SKILL.md of your installed copy", "SKILL.md of the release" or "the README of the board".
    pub from: &'static str,
    /// The text is your installed copy's.
    pub installed: bool,
    /// Your copy differs from the release's file it came from.
    pub edited: bool,
}

impl Sections {
    /// The text without its front matter, its first HTML comment and its first H1.
    fn body_of(text: &str) -> String {
        let mut body = text;
        if let Some(rest) = body.strip_prefix("---\n") {
            if let Some((_, after)) = rest.split_once("\n---\n") {
                body = after;
            }
        }
        let mut body = body.to_string();
        if let (Some(from), Some(to)) = (body.find("<!--"), body.find("-->")) {
            if from < to {
                body.replace_range(from..to + 3, "");
            }
        }
        let body = body.trim_start_matches('\n');
        match body.strip_prefix("# ") {
            Some(rest) => rest
                .split_once('\n')
                .map_or("", |(_, after)| after)
                .to_string(),
            None => body.to_string(),
        }
    }

    /// The text's `## ` sections as (heading or none, its lines); a fenced line is no heading.
    fn parts(text: &str) -> Vec<(Option<String>, Vec<&str>)> {
        let mut found: Vec<(Option<String>, Vec<&str>)> = vec![(None, Vec::new())];
        let mut fenced = false;
        for line in text.lines() {
            fenced ^= line.starts_with("```");
            if let (false, Some(title)) = (fenced, line.strip_prefix("## ")) {
                found.push((Some(title.to_string()), Vec::new()));
            } else if let Some(last) = found.last_mut() {
                last.1.push(line);
            }
        }
        found
    }

    fn gist(lines: &[&str]) -> String {
        let first = lines
            .iter()
            .map(|line| line.trim())
            .find(|line| !line.is_empty());
        first
            .unwrap_or("")
            .trim_matches(['*', '_', ' '])
            .chars()
            .take(GIST)
            .collect()
    }

    /// "3. Title" is step 3.
    fn numbered(heading: &str) -> Option<(u32, String)> {
        let (number, title) = heading.split_once('.')?;
        let title = title.trim_start();
        (!number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && title.len() < heading.len())
        .then(|| number.parse().ok().map(|n| (n, title.to_string())))?
    }

    /// (steps, throughout): `## N. title` sections are steps; the others, and what comes before the first one, apply
    /// throughout.
    fn split(text: &str) -> (Vec<Part>, Vec<Part>) {
        let (mut steps, mut throughout) = (Vec::new(), Vec::new());
        for (heading, lines) in Sections::parts(text) {
            let body = lines.join("\n");
            let body = body.trim_matches('\n');
            match heading {
                Some(heading) => match Sections::numbered(&heading) {
                    Some((n, title)) => steps.push(Part {
                        n: Some(n),
                        title,
                        gist: Sections::gist(&lines),
                        text: body.to_string(),
                    }),
                    None => throughout.push(Part {
                        n: None,
                        title: heading,
                        gist: String::new(),
                        text: body.to_string(),
                    }),
                },
                None => {
                    let before = Sections::body_of(body);
                    if !before.trim().is_empty() {
                        throughout.push(Part {
                            n: None,
                            title: "Before the steps".into(),
                            gist: String::new(),
                            text: before.trim_matches('\n').to_string(),
                        });
                    }
                }
            }
        }
        (steps, throughout)
    }
}

/// A skill of one state folder, whose text is read.
pub struct HowTo<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
}

impl<'a> HowTo<'a> {
    pub fn new(state_dir: &'a StateDir, name: &'a str) -> HowTo<'a> {
        HowTo { state_dir, name }
    }

    /// Where the text is read from, and whether that is your installed copy.
    fn place(&self, release: &Path) -> (PathBuf, bool) {
        if self.name == BOARD {
            let board = release.join("plugins").join(BOARD).join(BOARD);
            return (board.join("README.md"), false);
        }
        let mine = self
            .state_dir
            .join("skills")
            .join(self.name)
            .join("SKILL.md");
        if mine.is_file() {
            return (mine, true);
        }
        (
            Release::skills_in(release).join(self.name).join("SKILL.md"),
            false,
        )
    }

    /// A skill's name: lower case letters, digits and dashes.
    fn plain(&self) -> bool {
        let name = self.name;
        name.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }

    /// The skill `name`'s steps and throughout sections; None when the name is not a skill's or there is no such text.
    pub fn sections(&self) -> Option<Sections> {
        let (state_dir, name) = (self.state_dir, self.name);
        if !self.plain() {
            return None;
        }
        let release = Release::folder().ok()?;
        let (path, installed) = self.place(&release);
        let text = fs::read_to_string(path).ok()?;
        let (steps, throughout) = Sections::split(&text);
        let base = state_dir.join("skills-base").join(name).join("SKILL.md");
        let edited = installed && fs::read_to_string(base).is_ok_and(|base| base != text);
        let from = match (name == BOARD, installed) {
            (true, _) => "the README of the board",
            (false, true) => "SKILL.md of your installed copy",
            (false, false) => "SKILL.md of the release",
        };
        Some(Sections {
            steps,
            throughout,
            from,
            installed,
            edited,
        })
    }

    /// The file "Open SKILL.md" shows: the text read for the panel.
    pub fn file_for(&self, file: &str) -> Result<PathBuf, SkillsError> {
        if !self.plain() {
            return Err(SkillsError::WhichSkill);
        }
        let release = Release::folder()?;
        let (path, _) = self.place(&release);
        match file {
            "SKILL.md" if path.is_file() => Ok(path),
            _ => Err(SkillsError::WhichFile),
        }
    }
}
