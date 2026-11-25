// `prw-dev run split-changelog`: CHANGELOG.md split once into changelog/<release>.md, one file per release, and CHANGELOG.md
// rewritten as the index of that folder (DECISIONS "DECISIONS.md and CHANGELOG.md are entry points to decisions/ and changelog/").
// The sections from before the first release, "## <date> · <title>", go into one file per date. What cannot be split stays in
// CHANGELOG.md under `## Unsplit`, for a look. `problems` is the index check the tools check runs (tests/splitchangelog.rs): every
// index line links to a file, every file has its line, and a file's first heading is its line's.
use crate::error::Error;
use regex::Regex;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

pub const ARGS: &str = "";
pub const HELP: &str = "CHANGELOG.md split once into changelog/<release>.md, one file per release (changelog/<date>.md for the days before the first release), and CHANGELOG.md made the index of that folder.\nRefuses when changelog/ already holds files.";

pub const TOP: &str = "# Changelog

Newest first. The changes since the last release sit on top under \"## Unreleased\": one \"### <title>\" each,
then one to four bullets that start with **Added**, **Changed** or **Fixed**. `bin/release.sh vX.Y.Z` writes that
section to `changelog/vX.Y.Z.md` under \"## vX.Y.Z · YYYY-MM-DD\", takes it off this file and adds the release's line
under its month: `- [vX.Y.Z](changelog/vX.Y.Z.md) · <date> · <its ### titles joined by \"; \">`. That file is the
release's notes on GitHub, and the dashboard shows it before an update and in \"What's new\". The sections from before
the first release (\"## <date> · <title>\") are in `changelog/<date>.md`, one file per day. Each entry follows the
writing-std skill (`skills-prw/writing-std/`). A check (`prw-dev run check`) fails on a line with no file, a file with
no line, or a file whose first heading differs from its line.";

static RELEASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^## (v\d+\.\d+\.\d+) · (\d{4}-\d\d-\d\d)$").expect("a regex"));
static DATED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^## (\d{4}-\d\d-\d\d) · (.*)$").expect("a regex"));
static SHA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9a-f]{7,40} · ").expect("a regex"));
static LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^- \[([^\]]+)\]\(changelog/([^)]+)\.md\) · (\d{4}-\d\d-\d\d)(?: · (.*))?$")
        .expect("a regex")
});

/// One file of changelog/: a release's section, or a day's sections from before the first release
pub struct Entry {
    /// The file's name without `.md`: `v1.380.0`, or `2026-09-26`
    pub name: String,
    pub date: String,
    /// The titles on its index line: the `###` titles of a release, the headings' titles of a day
    pub titles: Vec<String>,
    /// The file's text: its sections as they were, a blank line between two
    pub text: String,
}

impl Entry {
    /// The file: the sections as they were, ending in one newline
    pub fn file(&self) -> String {
        format!("{}\n", self.text.trim_end())
    }

    /// Its line in the index
    pub fn line(&self) -> String {
        let titles = if self.titles.is_empty() {
            String::new()
        } else {
            format!(" · {}", self.titles.join("; "))
        };
        format!(
            "- [{}](changelog/{}.md) · {}{titles}",
            self.name, self.name, self.date
        )
    }
}

/// CHANGELOG.md read as its Unreleased section, its files and what it could not split
pub struct Split {
    /// The `## Unreleased` section as it was (heading included); empty when there is none
    pub unreleased: String,
    pub entries: Vec<Entry>,
    /// Kept as it was, for a look: a section with another heading, or a release named twice
    pub unsplit: Vec<String>,
}

impl Split {
    pub fn of(text: &str) -> Split {
        let mut parts: Vec<Vec<&str>> = vec![];
        for l in text.lines() {
            match parts.last_mut() {
                Some(part) if !l.starts_with("## ") => part.push(l),
                _ if l.starts_with("## ") => parts.push(vec![l]),
                _ => {} // the top text, written again
            }
        }
        let (mut unreleased, mut entries, mut unsplit, mut taken) =
            (String::new(), Vec::<Entry>::new(), vec![], HashSet::new());
        for mut part in parts {
            while part.last().is_some_and(|l| l.trim().is_empty()) {
                part.pop();
            }
            let section = part.join("\n");
            if part[0].trim_end() == "## Unreleased" && unreleased.is_empty() {
                unreleased = section;
            } else if let Some(c) = RELEASE.captures(part[0]) {
                let titles = part
                    .iter()
                    .filter_map(|l| l.strip_prefix("### "))
                    .map(|t| t.trim().to_string())
                    .collect();
                if taken.insert(c[1].to_string()) {
                    entries.push(Entry {
                        name: c[1].to_string(),
                        date: c[2].to_string(),
                        titles,
                        text: section,
                    });
                } else {
                    unsplit.extend(part.iter().map(|l| l.to_string()));
                }
            } else if let Some(c) = DATED.captures(part[0]) {
                let title = SHA.replace(&c[2], "").to_string();
                match entries.last_mut().filter(|e| e.name == c[1]) {
                    Some(day) => {
                        day.titles.push(title);
                        day.text = format!("{}\n\n{section}", day.text);
                    }
                    None if taken.insert(c[1].to_string()) => entries.push(Entry {
                        name: c[1].to_string(),
                        date: c[1].to_string(),
                        titles: vec![title],
                        text: section,
                    }),
                    None => unsplit.extend(part.iter().map(|l| l.to_string())),
                }
            } else {
                unsplit.extend(part.iter().map(|l| l.to_string()));
            }
        }
        Split {
            unreleased,
            entries,
            unsplit,
        }
    }

    /// The new CHANGELOG.md: its top text, the Unreleased section, then a heading for each month and a line for each file
    pub fn index(&self) -> String {
        let mut out = format!("{TOP}\n");
        if !self.unreleased.is_empty() {
            out.push_str(&format!("\n{}\n", self.unreleased));
        }
        let mut month = "";
        for e in &self.entries {
            if &e.date[..7] != month {
                month = &e.date[..7];
                out.push_str(&format!("\n## {month}\n\n"));
            }
            out.push_str(&format!("{}\n", e.line()));
        }
        if !self.unsplit.is_empty() {
            out.push_str(&format!("\n## Unsplit\n\n{}\n", self.unsplit.join("\n")));
        }
        out
    }

    /// The split of the repo's CHANGELOG.md, done once: the files written, then the index
    pub fn run(tools: &Path, _args: &[String]) -> Result<String, Error> {
        let repo = crate::cmds::groomcheck::world::repo_of(tools)
            .ok_or_else(|| Error::Failed("no repo around the tools folder".into()))?;
        let folder = repo.join("changelog");
        if fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_some()) {
            return Err(Error::Refused(
                "changelog/ already holds files: the split is done".into(),
            ));
        }
        let split = Split::of(&fs::read_to_string(repo.join("CHANGELOG.md"))?);
        fs::create_dir_all(&folder)?;
        for e in &split.entries {
            fs::write(folder.join(format!("{}.md", e.name)), e.file())?;
        }
        fs::write(repo.join("CHANGELOG.md"), split.index())?;
        let left = if split.unsplit.is_empty() {
            String::new()
        } else {
            format!(
                "; {} lines could not be split and stay in CHANGELOG.md under ## Unsplit",
                split.unsplit.len()
            )
        };
        Ok(format!(
            "{} files written to changelog/{left}",
            split.entries.len()
        ))
    }

    /// The index check: what is wrong between CHANGELOG.md's lines and the files of changelog/, one line each
    pub fn problems(repo: &Path) -> Vec<String> {
        let index = fs::read_to_string(repo.join("CHANGELOG.md")).unwrap_or_default();
        let (mut out, mut listed) = (vec![], HashSet::new());
        for l in index.lines().filter(|l| l.starts_with("- [")) {
            let Some(c) = LINE.captures(l) else {
                out.push(format!(
                    "CHANGELOG.md: a line that links to no changelog/ file: {}",
                    l.chars().take(80).collect::<String>()
                ));
                continue;
            };
            let (name, date) = (c[2].to_string(), c[3].to_string());
            listed.insert(name.clone());
            match fs::read_to_string(repo.join("changelog").join(format!("{name}.md"))) {
                Err(_) => out.push(format!("CHANGELOG.md: {name}: no file changelog/{name}.md")),
                Ok(file) => {
                    let heading = file.lines().next().unwrap_or_default();
                    let said = RELEASE
                        .captures(heading)
                        .map(|h| (h[1].to_string(), h[2].to_string()))
                        .or_else(|| {
                            DATED
                                .captures(heading)
                                .map(|h| (h[1].to_string(), h[1].to_string()))
                        });
                    if said != Some((name.clone(), date)) {
                        out.push(format!("changelog/{name}.md: its first heading differs from its line in CHANGELOG.md"));
                    }
                }
            }
        }
        let mut files: Vec<String> = fs::read_dir(repo.join("changelog"))
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter_map(|n| n.strip_suffix(".md").map(String::from))
            .collect();
        files.sort();
        out.extend(
            files
                .into_iter()
                .filter(|n| !listed.contains(n))
                .map(|n| format!("changelog/{n}.md: no line in CHANGELOG.md")),
        );
        out
    }
}
