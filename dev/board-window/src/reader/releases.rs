// The Released card's rows (the read in Rust, part 11): PR Watch's releases, the "released vX" lines of queue.log with what
// each shipped, and the Ticket board's and the Devboard's own (boards.rs). What a release shipped is the commit subjects of main from the tag before it, read from git once per
// tag's commit and kept in state/.progress-releases-2.json (a released tag never changes; 2026-10-06: two git calls per release
// on every read were 40 of a read's 58 commands). Main's own line only (--first-parent), and none that touch only dev/ or
// plugins/: the move of the tools and the ticket board into pr-watch merged their whole history in, and v1.170.6's
// notification named all 562 of their old commits (the maintainer, 2026-10-13: "wtf is that last notification"). A git
// call that fails is a line in `bad`, red under the rows and counted in the header.
use super::boards::Boards;
use super::donegit::git;
use super::kept::save;
use super::lanes::stamp_at;
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::Error;
use jiff::Zoned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

/// How many rows the card keeps, newest first (every release of today when they are more)
const SHOWN: usize = 10;
/// The subjects a release does not name (a Release commit, the skills' edits, a merge)
const SKIP: [&str; 3] = ["Release ", "Skills: edits", "Merge "];

/// Whose release it is: PR Watch's own, or a board's
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Made {
    PrWatch,
    Devboard,
    Ticketboard,
}

/// One release: its tag ("v1.272.0", "Devboard"), when (seconds since 1970, and in pr-watch's words), what it
/// shipped, and the commit of a board's own ("" for PR Watch's)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Release {
    pub made: Made,
    pub tag: String,
    pub at: i64,
    pub when: String,
    pub titles: Vec<String>,
    pub sha: String,
}

/// The newest rows, how many of all it read were released today, and what it could not read (one line each)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Released {
    pub rows: Vec<Release>,
    pub today: usize,
    #[serde(default)]
    pub bad: Vec<String>,
}

/// Whether a time (seconds since 1970) is today
fn came_today(at: i64, now: &Zoned) -> bool {
    jiff::Timestamp::from_second(at)
        .is_ok_and(|t| t.to_zoned(now.time_zone().clone()).date() == now.date())
}

/// A commit's subject as a release names it: up to its first ". ", closing full stops off
fn title(subject: &str) -> String {
    super::items::dots_off(subject.split(". ").next().unwrap_or(subject))
}

/// The tags and their objects, and the subjects kept by the object (state/.progress-releases-2.json, node's file)
struct Subjects<'a> {
    repo: &'a Path,
    file: std::path::PathBuf,
    kept: Map<String, Value>,
    tags: Option<Result<BTreeMap<String, String>, Error>>,
    changed: bool,
}

impl Subjects<'_> {
    /// Every tag's object, asked of git once a read
    fn tags(&mut self) -> &Result<BTreeMap<String, String>, Error> {
        let repo = self.repo;
        self.tags.get_or_insert_with(|| {
            let refs = git(
                repo,
                &[
                    "for-each-ref",
                    "refs/tags",
                    "--format=%(refname:short) %(objectname)",
                ],
                "git for-each-ref",
            )?;
            Ok(refs
                .lines()
                .filter_map(|l| l.split_once(' '))
                .map(|(tag, sha)| (tag.to_string(), sha.to_string()))
                .collect())
        })
    }

    /// The subjects a tag shipped: the kept ones, else read from git once and kept; none for a tag git does not have
    fn of(&mut self, tag: &str) -> Result<Vec<String>, Error> {
        let Some(sha) = self
            .tags()
            .as_ref()
            .map_err(Error::again)?
            .get(tag)
            .cloned()
        else {
            return Ok(vec![]);
        };
        if let Some(Value::Array(kept)) = self.kept.get(&sha) {
            return Ok(kept
                .iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect());
        }
        let before = git(
            self.repo,
            &["describe", "--tags", "--abbrev=0", &format!("{tag}^")],
            "git describe",
        )?;
        let range = format!("{}..{tag}", before.trim());
        let log = git(
            self.repo,
            &[
                "log",
                "--first-parent",
                "--format=%s",
                &range,
                "--",
                ".",
                ":(exclude)dev",
                ":(exclude)plugins",
            ],
            "git log of the release",
        )?;
        let subjects: Vec<String> = log
            .lines()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        self.kept.insert(sha, Value::from(subjects.clone()));
        self.changed = true;
        Ok(subjects)
    }

    /// Writes the kept subjects back, when a tag was added
    fn save(&self) {
        if self.changed {
            save(&self.file, &Value::Object(self.kept.clone()).to_string());
        }
    }
}

/// The releases of the last lines of queue.log ("released vX"), each with what it shipped, newest first
fn app(
    kept: &mut Kept,
    tools: &Path,
    log: &[String],
    now: &Zoned,
    bad: &mut Vec<String>,
) -> Vec<Release> {
    let mut lines: Vec<(i64, String)> = log
        .iter()
        .filter_map(|l| {
            Some((
                stamp_at(l)?.as_second(),
                l.split_once(" released ")?
                    .1
                    .split_whitespace()
                    .next()?
                    .to_string(),
            ))
        })
        .filter(|(_, tag)| tag.starts_with('v'))
        .collect();
    let today = lines.iter().filter(|(at, _)| came_today(*at, now)).count();
    lines.drain(..lines.len().saturating_sub(SHOWN.max(today)));
    let file = DevHome::of(tools).join("state/.progress-releases-2.json");
    let held = kept
        .json(&file)
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let mut subjects = Subjects {
        repo: tools.parent().unwrap_or(tools),
        file,
        kept: held,
        tags: None,
        changed: false,
    };
    let mut out = vec![];
    for (at, tag) in lines.into_iter().rev() {
        let shipped = subjects.of(&tag).unwrap_or_else(|why| {
            bad.push(format!("Released: {tag}: {why}"));
            vec![]
        });
        let titles = shipped
            .iter()
            .filter(|s| !SKIP.iter().any(|p| s.starts_with(p)))
            .map(|s| title(s))
            .collect();
        let when = jiff::Timestamp::from_second(at).map_or(String::new(), |t| When::said(t, now));
        out.push(Release {
            made: Made::PrWatch,
            tag,
            at,
            when,
            titles,
            sha: String::new(),
        });
    }
    subjects.save();
    out
}

/// Every release of PR Watch's the log names from `from` on (a line at `from` itself counts when `inclusive`), oldest first; what
/// each shipped only for the last three, the others have no titles (the lines /progress prints name no more). What git could
/// not say is in the second part
pub fn since(
    tools: &Path,
    log: &[String],
    from: jiff::Timestamp,
    inclusive: bool,
    now: &Zoned,
) -> (Vec<Release>, Vec<String>) {
    let lines: Vec<(i64, String)> = log
        .iter()
        .filter_map(|l| {
            Some((
                stamp_at(l)?.as_second(),
                l.split_once(" released ")?
                    .1
                    .split_whitespace()
                    .next()?
                    .to_string(),
            ))
        })
        .filter(|(at, tag)| {
            tag.starts_with('v')
                && if inclusive {
                    *at >= from.as_second()
                } else {
                    *at > from.as_second()
                }
        })
        .collect();
    let file = DevHome::of(tools).join("state/.progress-releases-2.json");
    let held = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let mut subjects = Subjects {
        repo: tools.parent().unwrap_or(tools),
        file,
        kept: held,
        tags: None,
        changed: false,
    };
    let (titled, mut bad, mut out) = (lines.len().saturating_sub(3), vec![], vec![]);
    for (n, (at, tag)) in lines.into_iter().enumerate() {
        let shipped = if n < titled {
            vec![]
        } else {
            subjects.of(&tag).unwrap_or_else(|why| {
                bad.push(format!("{tag}: {why}"));
                vec![]
            })
        };
        let titles = shipped
            .iter()
            .filter(|s| !SKIP.iter().any(|p| s.starts_with(p)))
            .map(|s| title(s))
            .collect();
        let when = jiff::Timestamp::from_second(at).map_or(String::new(), |t| When::said(t, now));
        out.push(Release {
            made: Made::PrWatch,
            tag,
            at,
            when,
            titles,
            sha: String::new(),
        });
    }
    subjects.save();
    (out, bad)
}

/// The newest 10 releases, or all of today's when more (PR Watch's and the boards' own, newest first), and how many came today
pub fn read(kept: &mut Kept, tools: &Path, log: &[String], now: &Zoned) -> Released {
    let mut bad = vec![];
    let mut all = app(kept, tools, log, now, &mut bad);
    all.extend(Boards { tools, now }.read(kept, &mut bad));
    all.sort_by_key(|r| Reverse(r.at)); // stable: a tie keeps PR Watch's first
    let today = all.iter().filter(|r| came_today(r.at, now)).count();
    all.truncate(SHOWN.max(today));
    Released {
        rows: all,
        today,
        bad,
    }
}
