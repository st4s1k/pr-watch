// The Parts row of an In flight card (and of a Queue row, `queued`), for an item built in parts: "Part 4 of 8 · last push 15:48 d4b4406 · 5 pushes
// today", and the list of the item's parts under it (partslist.rs). The part and the list's lines come from the item's own
// text (parts.rs), a done part's commit and time from main's git log, the part in hand's Goal line from its plan file, and the
// pushes from the lane's "pushed <commit> to main" lines of queue.log today, for the item's own part commits only. An item with no parts has no row. Rust only.
use super::donegit;
use super::flight::hm;
use super::lanes::stamp_at;
use super::parts::{self, head_of, parts_of, PartLine, PartMark};
use super::ship::ShipTimes;
use super::Kept;
use crate::queue::text::slug_of;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Where the item's git history and its plan file live, and which lane's plan file to read
pub struct Where<'a> {
    pub repo: &'a Path,
    pub plans: &'a Path,
    pub lane: &'a str,
}

/// The part in hand of its total (none: the item does not say), today's pushes of the item and the last of them: when ("HH:MM")
/// and its commit, the item's id, since when the part in hand builds, and the lines of the Parts list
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
    /// A Queue row's: no build in hand, so it says the part next and its last push (not today's pushes)
    #[serde(default)]
    pub queued: bool,
}

impl PartsRow {
    /// The row's words in three: "Part 4 of 8", then " · last push 15:48" up to the commit (a link), then
    /// " · 5 pushes today" after it. With no push today the row ends after the part, and `open` (its list shows under it,
    /// which says the rest) leaves only the part
    pub fn words(&self, open: bool) -> (String, String, String) {
        if self.queued {
            if self.part <= 1 {
                return (
                    format!("{} parts", self.total.unwrap_or(self.list.len() as u32)),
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
        let head = format!(
            "Part {}{}",
            self.part,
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

    /// The whole row as one line, its commit in place
    pub fn line(&self) -> String {
        let (head, before, after) = self.words(false);
        let commit = self
            .last_push
            .as_ref()
            .map_or(String::new(), |(_, c)| format!(" {c}"));
        format!("{head}{before}{commit}{after}")
    }
}

/// Each part commit of `title` on origin/main per part: its 7-letter sha, its "MM-DD HH:MM" time and its moment. One that says
/// the whole title wins over a shortened one (a shorter item's), then the newest
fn part_commits(
    kept: &mut Kept,
    repo: &Path,
    title: &str,
) -> Result<HashMap<u32, (String, String, Timestamp)>, Error> {
    let log = donegit::kept_git(
        kept,
        repo,
        donegit::MAIN,
        &[
            "log",
            "origin/main",
            "-F",
            "--grep=, part ",
            "--format=%x00%H%x09%cI%x09%s%n%b",
        ],
        "git log of the item's parts",
    )?;
    let head = head_of(title);
    let mut out: HashMap<u32, (String, String, Timestamp)> = HashMap::new();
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
        if out.contains_key(&n) && !(is_whole && !whole.contains(&n)) {
            continue; // the newest of its kind stays
        }
        if is_whole {
            whole.insert(n);
        }
        out.insert(n, (sha.chars().take(7).collect(), when, at));
    }
    Ok(out)
}

/// A title's words with one space between
fn words(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a commit's title head `said` is the item's `head`, or the start of it: a commit may shorten a long title (BUILDING.md)
fn is_head(said: &str, head: &str) -> bool {
    let (said, head) = (words(said), words(head));
    head.strip_prefix(&said)
        .is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_alphanumeric()))
}

/// The plan file's Goal line for `title`, when the file is not older than `after` (the newest done commit's time)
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

/// The row of the item `title`, from its text `md` and its lane's lines of queue.log (`lines`, the tag off); none for an item
/// with no parts
#[allow(clippy::too_many_arguments)]
pub fn read(
    kept: &mut Kept,
    at: &Where,
    id: &str,
    md: &str,
    title: &str,
    lines: &[String],
    since: &str,
    now: Timestamp,
) -> Option<PartsRow> {
    let parts = parts_of(md)?;
    let part = parts.next.as_ref().map_or(parts.built + 1, |p| p.n);
    let mut list = parts::lines_of(md);
    let (mut pushes, mut last_push) = (0, None::<(Timestamp, String)>);
    let (unread, after) = match part_commits(kept, at.repo, title) {
        Ok(commits) => {
            let mut newest: Option<Timestamp> = None;
            for line in list.iter_mut().filter(|l| l.mark == PartMark::Done) {
                if let Some((sha, when, time)) = commits.get(&line.n) {
                    line.commit = sha.clone();
                    line.when = when.clone();
                    newest = Some(newest.map_or(*time, |was| was.max(*time)));
                }
            }
            // a push counts only when it is one of this item's part commits (another item's push in the same stretch is not
            // this one's), each once, today; the last push is that commit's own time, as its row in the list shows it
            let day = |at: Timestamp| at.to_zoned(TimeZone::system()).date();
            let ours: HashMap<&str, Timestamp> = commits
                .values()
                .map(|(sha, _, time)| (sha.as_str(), *time))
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
    // a part done with no commit found: the plan file may be the last part's, not used
    let old = after.is_none() && list.iter().any(|l| l.mark == PartMark::Done);
    let goal = if since.is_empty() {
        None
    } else {
        goal(kept, at.plans, at.lane, title, after)
    }; // no build in hand: the line reads its title
    if let Some(words) = goal.filter(|_| !old) {
        if let Some(hand) = list.iter_mut().find(|l| l.mark == PartMark::Hand) {
            hand.words = words;
        }
    }
    Some(PartsRow {
        part,
        total: parts.total,
        pushes,
        last_push,
        id: id.to_string(),
        since: since.to_string(),
        list,
        unread,
        queued: false,
    })
}

/// The row of a queued item: its count, the part next and the push of its last built part (its time and commit), no pushes
/// of today and no plan file's Goal (no build is in hand)
pub fn queued(
    kept: &mut Kept,
    at: &Where,
    id: &str,
    md: &str,
    title: &str,
    now: Timestamp,
) -> Option<PartsRow> {
    let mut row = read(kept, at, id, md, title, &[], "", now)?;
    row.queued = true;
    row.last_push = row
        .list
        .iter()
        .rev()
        .find(|l| l.mark == PartMark::Done && !l.commit.is_empty())
        .map(|l| (l.when.clone(), l.commit.clone()));
    Some(row)
}

/// The last part pushed: the item's text never says "Part N built" for it (the item moves to done/ as it is), so its line turns
/// done here, with the push's commit and time (`pushed`: the "pushed <commit> to main" line of queue.log)
pub fn last_pushed(row: &mut PartsRow, pushed: &str) {
    let Some(last) = row.list.last_mut().filter(|l| l.mark == PartMark::Hand) else {
        return;
    };
    let (Some(commit), Some(at)) = (ShipTimes::pushed_sha(pushed), stamp_at(pushed)) else {
        return;
    };
    last.mark = PartMark::Done;
    last.commit = commit.chars().take(7).collect();
    last.when = at
        .to_zoned(TimeZone::system())
        .strftime("%m-%d %H:%M")
        .to_string();
}
