use super::boards::Boards;
use super::donegit::{git, kept_git, MAIN};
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

const SHOWN: usize = 10;
const SKIP: [&str; 3] = ["Release ", "Skills: edits", "Merge "];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum Made {
    PrWatch,
    Devboard,
    Ticketboard,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Release {
    pub made: Made,
    pub tag: String,
    pub at: i64,
    pub when: String,
    pub titles: Vec<String>,
    pub sha: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Released {
    pub rows: Vec<Release>,
    pub today: usize,
    #[serde(default)]
    pub bad: Vec<String>,
}

fn came_today(at: i64, now: &Zoned) -> bool {
    jiff::Timestamp::from_second(at)
        .is_ok_and(|t| t.to_zoned(now.time_zone().clone()).date() == now.date())
}

fn title(subject: &str) -> String {
    super::items::dots_off(subject.split(". ").next().unwrap_or(subject))
}

struct Subjects<'a> {
    git: &'a mut Kept,
    repo: &'a Path,
    file: std::path::PathBuf,
    kept: Map<String, Value>,
    tags: Option<Result<BTreeMap<String, String>, Error>>,
    changed: bool,
}

impl Subjects<'_> {
    fn tags(&mut self) -> &Result<BTreeMap<String, String>, Error> {
        let (repo, kept) = (self.repo, &mut *self.git);
        self.tags.get_or_insert_with(|| {
            let refs = kept_git(
                kept,
                repo,
                MAIN,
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

    fn save(&self) {
        if self.changed {
            save(&self.file, &Value::Object(self.kept.clone()).to_string());
        }
    }
}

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
        git: kept,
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
    let mut own = Kept::default();
    let mut subjects = Subjects {
        git: &mut own,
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

pub fn read(kept: &mut Kept, tools: &Path, log: &[String], now: &Zoned) -> Released {
    let mut bad = vec![];
    let mut all = app(kept, tools, log, now, &mut bad);
    all.extend(Boards { tools, now }.read(kept, &mut bad));
    all.sort_by_key(|r| Reverse(r.at));
    let today = all.iter().filter(|r| came_today(r.at, now)).count();
    all.truncate(SHOWN.max(today));
    Released {
        rows: all,
        today,
        bad,
    }
}
