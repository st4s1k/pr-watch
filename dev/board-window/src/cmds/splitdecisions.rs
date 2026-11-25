// `prw-dev run split-decisions`: DECISIONS.md split once into decisions/<name>.md, one file per decision, and DECISIONS.md
// rewritten as the index of that folder (DECISIONS "DECISIONS.md and CHANGELOG.md are entry points ..."). The program reads the
// file, so no session has to. `problems` is the index check the tools check runs (tests/splitdecisions.rs): every index line
// links to a file, every file has its line, and the two titles are the same.
use crate::error::Error;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::LazyLock;

pub const ARGS: &str = "";
pub const HELP: &str = "DECISIONS.md split once into decisions/<name>.md, one file per decision, and DECISIONS.md made the index of that folder.\nRefuses when decisions/ already holds files.";

const TOP: &str = "# Decisions

Settled choices and why. Do not reopen one without the maintainer. What is being built is in the queues (`~/.pr-watch-dev/queue/`) and
`~/.pr-watch-dev/topics/`; what shipped is in `CHANGELOG.md`.

Each decision is a file in `decisions/`: `decisions/<name>.md`, with the rule's title, the date, its section and its state
in a small header, then its body: the rule, its Why, every Then and every `Was: …`. This file lists them, one line each,
as MEMORY.md lists its notes. Read the list (`grep -n '^- \\*\\*' DECISIONS.md`), then open the files your work touches.

The bar for a new entry is that the choice is hard to undo, surprising without its reason, and a real trade-off. A yes
that changes an entry here always goes in, as a Then. A smaller yes stays in its queue item's Confirmed line.

To add a decision, in one commit: write `decisions/<name>.md` (`<name>` is the title's first words in kebab case, at most
50 characters; a header of `name`, `date`, `section: product|how-we-build` and `state: in force`, then `# <title>` and the
body), and add its line under `## Product` or `## How we build`: `- **[<title>](decisions/<name>.md)** — <date>`. A Then
goes into the decision's file. When a Then changes the rule, its title is rewritten to the rule in force in the file and in
this list, in the same commit, and the old wording stays in the body as `Was: …`. A rule gone entirely moves its line to
`## Retired`, keeps its title as **(Retired <date>) …**, sets `state: retired` and says what replaced it. The name stays.
A check (`prw-dev run check`) fails on a line with no file, a file with no line, or two titles that differ.";

static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4}-\d\d-\d\d").expect("a regex"));
static TITLE_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((\d{4}-\d\d-\d\d)\)").expect("a regex"));
static NAME_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((?:Retired )?\d{4}-\d\d-\d\d\)").expect("a regex"));
static LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^- \*\*\[(.+)\]\(decisions/([^/)]+)\.md\)\*\*").expect("a regex")
});

/// One decision: its title, its body lines and where it stood
pub struct Entry {
    pub title: String,
    pub body: String,
    pub section: &'static str,
    pub retired: bool,
    pub slug: String,
    pub date: String, // empty until `dated` finds it
    key: String,      // the first 44 characters of its line, for git to find when it was added
    raw: String,      // its lines as the old file had them, kept when it cannot be split
}

impl Entry {
    /// The file: a small header, the title, the body as it was
    pub fn file(&self) -> String {
        let state = if self.retired { "retired" } else { "in force" };
        format!(
            "---\nname: {}\ndate: {}\nsection: {}\nstate: {state}\n---\n\n# {}\n\n{}\n",
            self.slug, self.date, self.section, self.title, self.body
        )
    }

    /// Its line in the index
    pub fn line(&self) -> String {
        format!(
            "- **[{}](decisions/{}.md)** — {}",
            self.title, self.slug, self.date
        )
    }

    /// The name: the title's first words in kebab case, at most 50 characters, without a "(Retired <date>)" or a "(<date>)"
    fn slug_of(title: &str) -> String {
        let plain = title.replace(['\'', '’'], "");
        let plain = NAME_DATE.replace_all(&plain, "").to_lowercase();
        let words: Vec<String> = plain
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(String::from)
            .collect();
        let mut slug = String::new();
        for w in words {
            let joined = if slug.is_empty() {
                w.clone()
            } else {
                format!("{slug}-{w}")
            };
            if joined.len() > 50 && !slug.is_empty() {
                break;
            }
            slug = joined.chars().take(50).collect();
        }
        slug
    }

    /// The date in the title's parentheses, else the oldest date the entry names
    fn date_of(title: &str, text: &str) -> Option<String> {
        if let Some(c) = TITLE_DATE.captures(title) {
            return Some(c[1].to_string());
        }
        DATE.find_iter(text).map(|m| m.as_str().to_string()).min()
    }
}

/// DECISIONS.md read as its top text and its entries
pub struct Split {
    pub entries: Vec<Entry>,
    /// What could not be split, kept as it was for a look: a line that is no entry, an entry with no closing `**`, one with no
    /// date. The new DECISIONS.md holds them under `## Unsplit`; nothing split stays in it.
    pub unsplit: Vec<String>,
}

impl Split {
    /// Every `- **` entry under `## Product` and `## How we build`, in order; a name used twice gets `-2`, `-3`
    pub fn of(text: &str) -> Split {
        let mut raw: Vec<(&'static str, Vec<&str>)> = vec![];
        let (mut section, mut unsplit, mut started, mut top) = ("", vec![], false, true);
        for l in text.lines() {
            match l {
                "## Product" => (section, top, started) = ("product", false, false),
                "## How we build" => (section, top, started) = ("how-we-build", false, false),
                _ if l.starts_with("## ") => {
                    (section, top, started) = ("", false, false); // a heading of the old file's own: it and its lines stay
                    unsplit.extend([String::new(), l.to_string()]);
                }
                _ if top => {}
                _ if section.is_empty() => unsplit.push(l.to_string()),
                _ if l.starts_with("- **") => {
                    started = true;
                    raw.push((section, vec![l]));
                }
                _ if started => raw.last_mut().map_or((), |(_, lines)| lines.push(l)),
                _ if !l.trim().is_empty() => unsplit.push(l.to_string()), // text before the section's first entry
                _ => {}
            }
        }
        let (mut entries, mut taken) = (vec![], HashSet::new());
        for (section, mut lines) in raw {
            while lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.pop();
            }
            let joined = lines.join("\n");
            let Some(end) = joined[4..].find("**").map(|i| i + 4) else {
                unsplit.extend(lines.iter().map(|l| l.to_string()));
                continue;
            };
            let title = joined[4..end]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let mut rest = joined[end + 2..]
                .split('\n')
                .map(|l| l.strip_prefix("  ").unwrap_or(l))
                .collect::<Vec<_>>();
            rest[0] = rest[0].trim_start();
            if rest[0].is_empty() {
                rest.remove(0);
            }
            let date = Entry::date_of(&title, &joined).unwrap_or_default(); // none: `dated` asks git
            let key = lines[0].chars().take(44).collect::<String>();
            let mut slug = Entry::slug_of(&title);
            let base = slug.clone();
            let mut n = 2;
            while !taken.insert(slug.clone()) {
                slug = format!("{base}-{n}");
                n += 1;
            }
            let retired = title.starts_with("(Retired ");
            entries.push(Entry {
                title,
                body: rest.join("\n"),
                section,
                retired,
                slug,
                date,
                key,
                raw: joined,
            });
        }
        Split { entries, unsplit }
    }

    /// The date of each entry that names none: the day of the oldest commit that added a line starting as its line does (one pass of git log)
    pub fn dated(&mut self, repo: &Path) -> Result<(), Error> {
        let mut want: HashMap<String, String> = self
            .entries
            .iter()
            .filter(|e| e.date.is_empty())
            .map(|e| (e.key.clone(), String::new()))
            .collect();
        if want.is_empty() {
            return Ok(());
        }
        let mut log = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args([
                "log",
                "--reverse",
                "-U0",
                "--format=DAY %as",
                "-p",
                "--",
                "DECISIONS.md",
            ])
            .stdout(Stdio::piped())
            .spawn()?;
        let (mut day, out) = (
            String::new(),
            BufReader::new(log.stdout.take().expect("a piped stdout")),
        );
        for l in out.split(b'\n') {
            let l = String::from_utf8_lossy(&l?).into_owned();
            if let Some(d) = l.strip_prefix("DAY ") {
                day = d.to_string();
            } else if let Some(added) = l.strip_prefix("+") {
                if let Some(slot) = want
                    .get_mut(&added.chars().take(44).collect::<String>())
                    .filter(|d| d.is_empty())
                {
                    *slot = day.clone();
                }
            }
        }
        log.wait()?;
        for e in self.entries.iter_mut().filter(|e| e.date.is_empty()) {
            e.date = want[&e.key].clone();
        }
        let (dated, undated): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|e| !e.date.is_empty());
        self.entries = dated;
        self.unsplit.extend(
            undated
                .into_iter()
                .flat_map(|e| e.raw.lines().map(String::from).collect::<Vec<_>>()),
        );
        Ok(())
    }

    /// The new DECISIONS.md: its top text, then each section's lines, the retired ones last
    pub fn index(&self) -> String {
        let part = |name: &str, show: &dyn Fn(&Entry) -> bool| {
            let lines: Vec<String> = self
                .entries
                .iter()
                .filter(|e| show(e))
                .map(Entry::line)
                .collect();
            format!("## {name}\n\n{}\n", lines.join("\n"))
        };
        let parts = [
            part("Product", &|e| !e.retired && e.section == "product"),
            part("How we build", &|e| {
                !e.retired && e.section == "how-we-build"
            }),
            part("Retired", &|e| e.retired),
        ];
        let left = if self.unsplit.is_empty() {
            String::new()
        } else {
            format!("\n## Unsplit\n\n{}\n", self.unsplit.join("\n"))
        };
        format!("{TOP}\n\n{}{left}", parts.join("\n"))
    }

    /// The split of the repo's DECISIONS.md, done once: the files written, then the index
    pub fn run(tools: &Path, _args: &[String]) -> Result<String, Error> {
        let repo = crate::cmds::groomcheck::world::repo_of(tools)
            .ok_or_else(|| Error::Failed("no repo around the tools folder".into()))?;
        let folder = repo.join("decisions");
        if fs::read_dir(&folder).is_ok_and(|mut d| d.next().is_some()) {
            return Err(Error::Refused(
                "decisions/ already holds files: the split is done".into(),
            ));
        }
        let mut split = Split::of(&fs::read_to_string(repo.join("DECISIONS.md"))?);
        split.dated(&repo)?;
        fs::create_dir_all(&folder)?;
        for e in &split.entries {
            fs::write(folder.join(format!("{}.md", e.slug)), e.file())?;
        }
        fs::write(repo.join("DECISIONS.md"), split.index())?;
        let left = if split.unsplit.is_empty() {
            String::new()
        } else {
            format!(
                "; {} lines could not be split and stay in DECISIONS.md under ## Unsplit",
                split.unsplit.len()
            )
        };
        Ok(format!(
            "{} decisions written to decisions/{left}",
            split.entries.len()
        ))
    }

    /// The index check: what is wrong between DECISIONS.md's lines and the files of decisions/, one line each
    pub fn problems(repo: &Path) -> Vec<String> {
        let index = fs::read_to_string(repo.join("DECISIONS.md")).unwrap_or_default();
        let (mut out, mut listed) = (vec![], HashSet::new());
        for l in index.lines().filter(|l| l.starts_with("- **")) {
            let Some(c) = LINE.captures(l) else {
                out.push(format!(
                    "DECISIONS.md: a line that links to no decisions/ file: {}",
                    l.chars().take(80).collect::<String>()
                ));
                continue;
            };
            let (title, name) = (c[1].to_string(), c[2].to_string());
            listed.insert(name.clone());
            match fs::read_to_string(repo.join("decisions").join(format!("{name}.md"))) {
                Err(_) => out.push(format!("DECISIONS.md: {name}: no file decisions/{name}.md")),
                Ok(file) => {
                    let heading = file
                        .lines()
                        .find_map(|l| l.strip_prefix("# "))
                        .unwrap_or_default();
                    if heading.split_whitespace().collect::<Vec<_>>()
                        != title.split_whitespace().collect::<Vec<_>>()
                    {
                        out.push(format!(
                            "decisions/{name}.md: its title differs from the line in DECISIONS.md"
                        ));
                    }
                }
            }
        }
        let mut files: Vec<String> = fs::read_dir(repo.join("decisions"))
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
                .map(|n| format!("decisions/{n}.md: no line in DECISIONS.md")),
        );
        out
    }
}
