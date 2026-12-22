use super::donegit;
use super::flight::hm;
use super::kept::Mark;
use super::lanes::{is_start, stamp_at, text};
use super::parts::{self, head_of, parts_of, PartLine, PartMark, Parts};
use super::ship::ShipTimes;
use super::Kept;
use crate::queue::text::slug_of;
use crate::ship::lane::tree_of;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub struct Where<'a> {
    pub repo: &'a Path,
    pub plans: &'a Path,
    pub lane: &'a str,
    pub tip: &'a str,
    pub checks: bool,
}

pub struct PartsItem<'a> {
    pub id: &'a str,
    pub md: &'a str,
    pub title: &'a str,
}

pub fn tip_of(tools: &Path, key: &str) -> String {
    let tree = super::sessions::work_of(tools).join(tree_of(key));
    donegit::git(
        &tree,
        &["rev-parse", "HEAD"],
        "git rev-parse of the build branch",
    )
    .map(|sha| sha.trim().to_string())
    .unwrap_or_default()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct PartsRow {
    pub part: u32,
    pub total: Option<u32>,
    pub pushes: u32,
    pub last_push: Option<(String, String)>,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub since: String,
    #[serde(default)]
    pub list: Vec<PartLine>,
    #[serde(default)]
    pub unread: Option<String>,
    #[serde(default)]
    pub queued: bool,
    #[serde(default)]
    pub last: u32,
    #[serde(default)]
    pub ended: Vec<String>,
}

impl PartsRow {
    pub fn next_after(&self, building: bool) -> Option<u32> {
        if building {
            self.total
                .filter(|total| *total > self.part)
                .map(|_| self.part + 1)
        } else {
            Some(self.part).filter(|part| self.queued && *part > 1)
        }
    }

    pub fn words(&self, open: bool) -> (String, String, String) {
        if self.queued {
            if self.part <= 1 {
                return (
                    format!(
                        "{} parts",
                        self.total
                            .unwrap_or(u32::try_from(self.list.len()).unwrap_or(u32::MAX))
                    ),
                    String::new(),
                    " · none built yet".into(),
                );
            }
            let head = format!(
                "Part {}{} next",
                self.part,
                self.total.map_or(String::new(), |t| format!(" of {t}"))
            );
            let when = self
                .last_push
                .as_ref()
                .map_or(String::new(), |(at, _)| format!(" · last push {at}"));
            return (head, when, String::new());
        }
        let named = if self.last > self.part {
            format!("Parts {}-{}", self.part, self.last)
        } else {
            format!("Part {}", self.part)
        };
        let head = format!(
            "{named}{}",
            self.total.map_or(String::new(), |t| format!(" of {t}"))
        );
        let Some((at, _)) = self.last_push.as_ref().filter(|_| !open) else {
            return (head, String::new(), String::new());
        };
        let pushes = if self.pushes == 1 {
            "1 push".to_string()
        } else {
            format!("{} pushes", self.pushes)
        };
        (
            head,
            format!(" · last push {at}"),
            format!(" · {pushes} today"),
        )
    }

    pub fn line(&self) -> String {
        let (head, before, after) = self.words(false);
        let commit = self
            .last_push
            .as_ref()
            .map_or(String::new(), |(_, c)| format!(" {c}"));
        format!("{head}{before}{commit}{after}")
    }
}

#[derive(Clone)]
struct ItemParts {
    parts: Parts,
    list: Vec<PartLine>,
}

struct InUse<T> {
    value: T,
    this_read: bool,
}

impl<T> InUse<T> {
    fn now(value: T) -> InUse<T> {
        InUse {
            value,
            this_read: true,
        }
    }

    fn used(&mut self) -> &T {
        self.this_read = true;
        &self.value
    }

    fn drop_unused<K>(kept: &mut HashMap<K, InUse<T>>) {
        kept.retain(|_, entry| std::mem::take(&mut entry.this_read));
    }
}

#[derive(Default)]
pub struct PartsKept {
    md: HashMap<String, InUse<Option<ItemParts>>>,
    commits: HashMap<Vec<String>, InUse<(Vec<Mark>, Commits)>>,
}

impl PartsKept {
    pub fn texts(&self) -> usize {
        self.md.len()
    }

    pub(crate) fn end(&mut self) {
        InUse::drop_unused(&mut self.md);
        InUse::drop_unused(&mut self.commits);
    }
}

fn md_parts(kept: &mut Kept, md: &str) -> Option<ItemParts> {
    if let Some(hit) = kept.parts.md.get_mut(md) {
        return hit.used().clone();
    }
    kept.parsed += 1;
    let got = parts_of(md).map(|parts| ItemParts {
        parts,
        list: parts::lines_of(md),
    });
    kept.parts
        .md
        .insert(md.to_string(), InUse::now(got.clone()));
    got
}

fn part_commits(kept: &mut Kept, repo: &Path, title: &str, range: &str) -> Result<Commits, Error> {
    let key = vec![
        repo.to_string_lossy().into_owned(),
        range.to_string(),
        title.to_string(),
    ];
    let stamp = donegit::refs_stamp(repo, donegit::MAIN);
    if let (Some(stamp), Some(entry)) = (&stamp, kept.parts.commits.get_mut(&key)) {
        let (was, hit) = entry.used();
        if was == stamp {
            return Ok(hit.clone());
        }
    }
    let out = parse_commits(kept, repo, title, range)?;
    if let Some(stamp) = stamp {
        kept.parts
            .commits
            .insert(key, InUse::now((stamp, out.clone())));
    }
    Ok(out)
}

fn parse_commits(kept: &mut Kept, repo: &Path, title: &str, range: &str) -> Result<Commits, Error> {
    let log = donegit::kept_git(
        kept,
        repo,
        donegit::MAIN,
        &[
            "log",
            range,
            "-F",
            "--grep=, part ",
            "--format=%x00%H%x09%aI%x09%s%n%b",
        ],
        "git log of the item's parts",
    )?;
    kept.parsed += 1;
    let head = head_of(title);
    let mut out = Commits::new();
    let mut whole: HashSet<u32> = HashSet::new();
    for record in log.split('\0').skip(1) {
        let mut lines = record.lines();
        let mut first = lines.next().unwrap_or("").splitn(3, '\t');
        let (sha, time, subject) = (
            first.next().unwrap_or(""),
            first.next().unwrap_or(""),
            first.next().unwrap_or(""),
        );
        let body = lines.find(|l| !l.trim().is_empty());
        let Some((said, n, _)) = [Some(subject), body]
            .into_iter()
            .flatten()
            .find_map(parts::part_said)
        else {
            continue;
        };
        if !is_head(&said, &head) {
            continue;
        }
        let Ok(at) = time.parse::<Timestamp>() else {
            continue;
        };
        let when = at
            .to_zoned(TimeZone::system())
            .strftime("%m-%d %H:%M")
            .to_string();
        let is_whole = words(&said) == words(&head);
        if out.contains_key(&n) && (!is_whole || whole.contains(&n)) {
            continue;
        }
        if is_whole {
            whole.insert(n);
        }
        out.insert(
            n,
            PartCommit {
                sha: sha.chars().take(7).collect(),
                when,
                at,
            },
        );
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PartCommit {
    sha: String,
    when: String,
    at: Timestamp,
}

type Commits = HashMap<u32, PartCommit>;

fn both_commits(kept: &mut Kept, at: &Where, title: &str) -> Result<Commits, Error> {
    let mut commits = part_commits(kept, at.repo, title, "origin/main")?;
    if at.tip.is_empty() {
        return Ok(commits);
    }
    let range = format!("origin/main..{}", at.tip);
    for (n, found) in part_commits(kept, at.repo, title, &range)? {
        commits.entry(n).or_insert(found);
    }
    Ok(commits)
}

fn words(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_head(said: &str, head: &str) -> bool {
    let (said, head) = (words(said), words(head));
    head.strip_prefix(&said)
        .is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_alphanumeric()))
}

fn plan_parts(kept: &mut Kept, plans: &Path, lane: &str, title: &str) -> Vec<parts::PlanPart> {
    let file = plans.join(format!("{lane}-{}.md", slug_of(title)));
    kept.read(&file)
        .map_or_else(Vec::new, |text| parts::plan_parts(&text))
}

fn goal(
    kept: &mut Kept,
    plans: &Path,
    lane: &str,
    title: &str,
    after: Option<Timestamp>,
) -> Option<String> {
    let file = plans.join(format!("{lane}-{}.md", slug_of(title)));
    let text = kept.read(&file)?;
    let written = Timestamp::try_from(super::kept::mark(&file)?.0).ok()?;
    if after.is_some_and(|after| written < after) {
        return None;
    }
    text.lines().take(20).find_map(|line| {
        let clean = line
            .trim()
            .strip_prefix("- ")
            .unwrap_or(line.trim())
            .replace("**", "");
        let rest = clean.strip_prefix("Goal:")?.trim();
        (!rest.is_empty()).then(|| format!("Goal: {rest}"))
    })
}

impl Where<'_> {
    pub fn read(
        &self,
        kept: &mut Kept,
        item: &PartsItem,
        lines: &[String],
        since: &str,
        now: Timestamp,
    ) -> Option<PartsRow> {
        let &PartsItem { id, md, title } = item;
        let ItemParts { parts, mut list } = md_parts(kept, md)?;
        let planned = plan_parts(kept, self.plans, self.lane, title);
        for p in &planned {
            if !list.iter().any(|l| l.n == p.n) {
                list.push(PartLine {
                    n: p.n,
                    mark: PartMark::ToCome,
                    when: String::new(),
                    commit: String::new(),
                    words: p.words.clone(),
                    size: p.size.clone(),
                    at: 0,
                });
            }
        }
        list.sort_by_key(|l| l.n);
        let unbuilt = if since.is_empty() {
            PartMark::ToCome
        } else {
            PartMark::Hand
        };
        for line in list
            .iter_mut()
            .filter(|l| matches!(l.mark, PartMark::Hand | PartMark::ToCome))
        {
            line.mark = unbuilt;
        }
        let (mut pushes, mut last_push) = (0, None::<(Timestamp, String)>);
        let (unread, after) = match both_commits(kept, self, title) {
            Ok(commits) => {
                let mut newest: Option<Timestamp> = None;
                for line in &mut list {
                    if let Some(PartCommit {
                        sha,
                        when,
                        at: time,
                    }) = commits.get(&line.n)
                    {
                        line.mark =
                            if self.checks && !self.tip.is_empty() && self.tip.starts_with(sha) {
                                PartMark::Check
                            } else {
                                PartMark::Done
                            };
                        line.commit = sha.clone();
                        line.when = when.clone();
                        line.at = time.as_second();
                        newest = Some(newest.map_or(*time, |was| was.max(*time)));
                    }
                }
                let day = |at: Timestamp| at.to_zoned(TimeZone::system()).date();
                let ours: HashMap<&str, Timestamp> = commits
                    .values()
                    .map(|commit| (commit.sha.as_str(), commit.at))
                    .collect();
                let mut seen: HashSet<&str> = HashSet::new();
                for l in lines {
                    let Some(sha) =
                        ShipTimes::pushed_sha(l).map(|c| c.chars().take(7).collect::<String>())
                    else {
                        continue;
                    };
                    let (Some((&sha, &time)), Some(pushed)) =
                        (ours.get_key_value(sha.as_str()), stamp_at(l))
                    else {
                        continue;
                    };
                    if day(pushed) == day(now) && seen.insert(sha) {
                        pushes += 1;
                        if last_push.as_ref().is_none_or(|(was, _)| time >= *was) {
                            last_push = Some((time, sha.to_string()));
                        }
                    }
                }
                (None, newest)
            }
            Err(err) => (Some(err.to_string()), None),
        };
        let last_push = last_push.map(|(time, sha)| (hm(time), sha));
        let sizes: HashMap<u32, &str> = planned
            .iter()
            .filter(|p| !p.size.is_empty())
            .map(|p| (p.n, p.size.as_str()))
            .collect();
        for line in &mut list {
            line.size = sizes.get(&line.n).copied().unwrap_or_default().to_string();
        }
        let old = after.is_none() && list.iter().any(|l| l.mark == PartMark::Done);
        let goal = if since.is_empty() {
            None
        } else {
            goal(kept, self.plans, self.lane, title, after)
        };
        if let Some(words) = goal.filter(|_| !old) {
            let nameless = list
                .iter_mut()
                .find(|l| l.mark == PartMark::Hand)
                .filter(|l| l.words.is_empty());
            if let Some(hand) = nameless {
                hand.words = words;
            }
        }
        let checking = list.iter().any(|l| l.mark == PartMark::Check);
        let mut open = list
            .iter()
            .filter(|l| matches!(l.mark, PartMark::Hand | PartMark::Check))
            .map(|l| l.n);
        let first = open.next();
        let last = if checking {
            0
        } else {
            open.next_back().unwrap_or(0)
        };
        let part = first.unwrap_or_else(|| parts.hand_n());
        let plan_total = planned.iter().map(|p| p.n).max();
        let total = match (parts.total, plan_total) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        Some(PartsRow {
            part,
            last,
            total,
            pushes,
            last_push,
            id: id.to_string(),
            since: since.to_string(),
            list,
            unread,
            queued: false,
            ended: vec![],
        })
    }

    pub fn queued(&self, kept: &mut Kept, item: &PartsItem, now: Timestamp) -> Option<PartsRow> {
        let mut row = self.read(kept, item, &[], "", now)?;
        row.queued = true;
        row.last_push = row
            .list
            .iter()
            .rev()
            .find(|l| l.mark == PartMark::Done && !l.commit.is_empty())
            .map(|l| (l.when.clone(), l.commit.clone()));
        Some(row)
    }
}

pub fn last_pushed(row: &mut PartsRow, pushed: &str) {
    let rows = row.list.len();
    let Some((at_row, hand)) = row
        .list
        .iter_mut()
        .enumerate()
        .find(|(_, l)| matches!(l.mark, PartMark::Hand | PartMark::ToCome))
    else {
        return;
    };
    if at_row + 1 != rows {
        return;
    }
    let (Some(commit), Some(at)) = (ShipTimes::pushed_sha(pushed), stamp_at(pushed)) else {
        return;
    };
    hand.mark = PartMark::Done;
    hand.commit = commit.chars().take(7).collect();
    hand.when = at
        .to_zoned(TimeZone::system())
        .strftime("%m-%d %H:%M")
        .to_string();
}

const ENDS: [&str; 3] = ["  parked", "stopp", "no progress"];

fn ends_build(line: &str, next: u32) -> bool {
    ENDS.iter().any(|w| line.contains(w)) || line.contains(&format!("  part {next} plans again: "))
}

pub fn ended(row: &mut PartsRow, lines: &[String]) {
    let built = |l: &&PartLine| matches!(l.mark, PartMark::Done | PartMark::Check);
    let done: Vec<&PartLine> = row.list.iter().filter(built).collect();
    let (Some(last), Some(next)) = (done.last(), row.list.iter().find(|l| !built(l))) else {
        return;
    };
    let start = lines.iter().rposition(|l| is_start(l));
    let why = start.and_then(|i| {
        lines[i + 1..]
            .iter()
            .rev()
            .find(|l| ends_build(l, next.n))
            .map(|l| text(l).trim())
    });
    let mut said = vec![match why {
        Some(why) => format!("Build ended after part {}: {why}", last.n),
        None => format!("Build ended after part {}", last.n),
    }];
    let began = start
        .and_then(|i| stamp_at(&lines[i]))
        .map(jiff::Timestamp::as_second);
    let mine: Vec<u32> = done
        .iter()
        .filter(|l| began.is_some_and(|at| l.at >= at))
        .map(|l| l.n)
        .collect();
    if let (Some(a), Some(b)) = (mine.first(), mine.last()) {
        let all = row
            .total
            .unwrap_or(u32::try_from(row.list.len()).unwrap_or(u32::MAX));
        let range = if a == b {
            format!("part {a}")
        } else {
            format!("parts {a} to {b}")
        };
        said.push(format!("Built {range}, {} of {all}", mine.len()));
    }
    said.push(format!("Next build starts at part {}", next.n));
    row.ended = said;
}
