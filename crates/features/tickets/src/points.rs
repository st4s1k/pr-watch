//! Where a ticket's work stands, as Jira moves see it: the points reached now, `(key, point, words)`, from the kept
//! read and the PRs' kept pictures. start: a ticket in To Do whose PR Watch session started (it has a step that a
//! session works on), and its story while the story is in To Do too. pr: a ticket whose session reported its PR (the step "pr" or after) while a PR is open (or merged). merge: a subtask whose PRs
//! all merged. story: a ticket that is no subtask (a Task under an epic too) whose PRs all merged, and a story each
//! of whose subtasks is done or merged, one at least merged (`Story`: the one rule of "the story's last merge", also
//! the gate of `qa_waits` and the words of the merged message). hand: a ticket whose plan says `By hand:` takes this point in place of merge or story when its
//! PRs merged, and a ticket handed back with `prw yield` and no PR takes it too. Nothing under a story that is not yours.
use std::collections::{HashMap, HashSet};

use prw_core::claimed::story_in;
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use serde_json::Value;

use crate::claims::Claims;
use crate::order::ENDED;
use crate::plan::Plan;
use crate::prs::Pr;
use crate::read;
use crate::read::Read;
use crate::ticket::Ticket;

pub const POINTS: [&str; 5] = ["start", "pr", "merge", "story", "hand"];
pub const WORDS: [(&str, &str); 5] = [
    ("start", "Its session started"),
    ("pr", "Its PR opened"),
    ("merge", "Its PR merged"),
    ("story", "Its last subtask merged"),
    ("hand", "A part by hand is left"),
];
/// The steps a session of PR Watch started: the ticket was read, planned, built or stopped. Not "waits" (no session
/// yet), "not yours", "done" or "over".
const STARTED: [&str; 8] = [
    "read",
    "plan",
    "plan_ready",
    "build",
    "test",
    "pr",
    "finishing",
    "stopped",
];
const OWN: &str = "Its PR merged";

pub fn words(point: &str) -> &'static str {
    WORDS
        .iter()
        .find(|(name, _)| *name == point)
        .map_or("", |(_, said)| said)
}

/// The keys of the stories that are not yours: a story some ticket of yours is a subtask of, that is not itself yours
/// (someone else's, nobody's, or not read). PR Watch writes nothing to them or to their subtasks.
pub fn foreign(read: &Value) -> HashSet<String> {
    let all = read::all(read);
    let yours: HashSet<&str> = all
        .iter()
        .filter(|row| row["mine"] == true)
        .filter_map(|row| row["key"].as_str())
        .collect();
    all.iter()
        .filter(|row| row["mine"] == true)
        .filter_map(|row| story_in(row))
        .filter(|story| !yours.contains(story))
        .map(String::from)
        .collect()
}

/// A ticket's PRs are finished: all merged or closed, one at least merged.
pub(crate) fn finished(prs: &[Pr]) -> bool {
    prs.iter().all(|one| one.merged || one.closed) && prs.iter().any(|one| one.merged)
}

/// One story and its subtasks, by the kept read and the PRs. The story's last merge is when no subtask is open.
pub(crate) struct Story<'a> {
    key: &'a str,
    subtasks: Vec<&'a Value>,
    prs: &'a HashMap<String, Vec<Pr>>,
}

impl<'a> Story<'a> {
    pub(crate) fn of(rows: &[&'a Value], key: &'a str, prs: &'a HashMap<String, Vec<Pr>>) -> Self {
        let mut subtasks: Vec<&Value> = rows
            .iter()
            .copied()
            .filter(|row| story_in(row) == Some(key))
            .collect();
        subtasks.sort_by_key(|row| row["key"].as_str().unwrap_or_default());
        Self { key, subtasks, prs }
    }

    /// The story of the ticket `key`: its parent when it is a subtask, else itself. The one way to count the open
    /// subtasks: the merge word, the story point and the QA guard all use it.
    pub(crate) fn around(
        rows: &[&'a Value],
        key: &'a str,
        prs: &'a HashMap<String, Vec<Pr>>,
    ) -> Self {
        let story = rows
            .iter()
            .find(|row| row["key"] == key)
            .and_then(|row| story_in(row))
            .unwrap_or(key);
        Self::of(rows, story, prs)
    }

    pub(crate) fn key(&self) -> &'a str {
        self.key
    }

    /// The story has subtasks at all: a lone ticket has none, and its one merge is the last.
    pub(crate) fn has_subtasks(&self) -> bool {
        !self.subtasks.is_empty()
    }

    fn finished(&self, row: &Value) -> bool {
        row["key"]
            .as_str()
            .and_then(|key| self.prs.get(key))
            .is_some_and(|ours| finished(ours))
    }

    /// The first subtask of yours that is neither merged nor done: a subtask of someone else (a DevOps one made from
    /// a ticket-needed ask) has no PR of yours and never holds the story.
    pub(crate) fn open(&self) -> Option<&'a str> {
        self.unmerged(true).next()
    }

    /// The subtasks that are neither merged nor done, yours only or all of them (a line naming one stays).
    pub(crate) fn unmerged(&self, mine_only: bool) -> impl Iterator<Item = &'a str> + '_ {
        self.subtasks
            .iter()
            .filter(move |row| (!mine_only || row["mine"] == true) && !self.finished(row))
            .filter(|row| !read::done(row))
            .filter_map(|row| row["key"].as_str())
    }

    /// Every subtask of yours is merged or done, one at least merged: the story point's rule.
    pub(crate) fn ended(&self) -> bool {
        self.open().is_none() && self.subtasks.iter().any(|row| self.finished(row))
    }

    /// The merged subtasks: key, title and merged PRs as `repo#number`.
    pub(crate) fn merged(&self) -> Vec<(&'a str, &'a str, Vec<String>)> {
        self.subtasks
            .iter()
            .filter(|row| self.finished(row))
            .filter_map(|row| {
                let key = row["key"].as_str()?;
                let ours = self.prs[key].iter().filter(|pr| pr.merged);
                Some((
                    key,
                    row["title"].as_str().unwrap_or_default(),
                    ours.map(Pr::key).collect(),
                ))
            })
            .collect()
    }
}

/// Why `prw jira qa` on `key` waits: a subtask of its story is not merged or done yet, and the session of the story's
/// last merge writes the one note. None for a ticket with no subtasks (its one merge is the last), a ticket outside
/// the kept read, or when none is open.
pub fn qa_waits(key: &str, conn: &Connection) -> Option<String> {
    let read = Read::kept(conn);
    let all = read::all(&read);
    all.iter().find(|row| row["key"] == key)?;
    let prs = Pr::by_ticket(conn);
    let found = Story::around(&all, key, &prs);
    let (story, open) = (found.key(), found.open()?);
    Some(format!(
        "{open} of {story} is not merged yet: the session of the story's last merge writes its QA note, after that merge"
    ))
}

/// Where the tickets' work stands: the points each has reached.
pub(crate) struct Points;

impl Points {
    pub(crate) fn pictures(conn: &Connection) -> Vec<Picture> {
        keep::Keep::on(conn)
            .picture_keys(PR)
            .unwrap_or_default()
            .iter()
            .filter_map(|key| keep::Keep::on(conn).picture(PR, key).ok().flatten())
            .filter_map(|facts| serde_json::from_str(&facts).ok())
            .collect()
    }

    /// The ticket's session reported its PR (`step <KEY> pr`, or a step after it). A PR nobody's session opened is no
    /// point: the old app wrote nothing to Jira for it.
    fn reported(conn: &Connection, key: &str) -> bool {
        Ticket::of(conn, key)
            .step_word()
            .is_some_and(|step| ENDED.contains(&step.as_str()))
    }

    pub(crate) fn found(
        state_dir: &StateDir,
        conn: &Connection,
        read: &Value,
    ) -> Vec<(String, &'static str, String)> {
        let rows: HashMap<&str, &Value> = read::all(read)
            .into_iter()
            .filter_map(|row| Some((row["key"].as_str()?, row)))
            .collect();
        // the pictures only: a merge moves the points once the check has read it, as before
        let prs = Pr::by_ticket_as(conn, false);
        let mut keys: Vec<&String> = prs
            .keys()
            .filter(|key| rows.contains_key(key.as_str()))
            .collect();
        keys.sort();
        // The tickets in To Do whose session started, and their stories while in To Do, each once.
        let todo = |key: &str| {
            rows.get(key)
                .is_some_and(|row| row["category"] == read::TODO)
        };
        let mut started: Vec<String> = Vec::new();
        for (key, row) in &rows {
            let begun = Ticket::of(conn, key)
                .step_word()
                .is_some_and(|step| STARTED.iter().any(|word| *word == step));
            if !todo(key) || !begun {
                continue;
            }
            let story = story_in(row).filter(|story| todo(story));
            for one in std::iter::once(*key).chain(story) {
                if !started.iter().any(|seen| seen == one) {
                    started.push(one.to_string());
                }
            }
        }
        started.sort();
        let mut out: Vec<_> = started
            .into_iter()
            .map(|key| (key, "start", words("start").to_string()))
            .collect();
        let all: Vec<&Value> = rows.values().copied().collect();
        let mut merged: HashSet<&str> = HashSet::new();
        for key in &keys {
            let ours = &prs[*key];
            if Self::reported(conn, key) && ours.iter().any(|one| !one.closed || one.merged) {
                out.push(((*key).clone(), "pr", words("pr").to_string()));
            }
            if finished(ours) {
                merged.insert(key.as_str());
                out.push(if Plan::of(state_dir, key).hand.is_some() {
                    ((*key).clone(), "hand", words("hand").to_string())
                } else if story_in(rows[key.as_str()]).is_some() {
                    ((*key).clone(), "merge", words("merge").to_string())
                } else if Story::around(&all, key.as_str(), &prs).open().is_none() {
                    ((*key).clone(), "story", OWN.to_string())
                } else {
                    // a subtask of it is still open: the story point comes when none is
                    continue;
                });
            }
        }
        // a ticket handed back as your own task with no PR: nothing to code, so the hand move is all that is left
        let mut owned: Vec<&str> = rows
            .keys()
            .copied()
            .filter(|key| !prs.contains_key(*key) && Claims::own_task(conn, key).is_some())
            .collect();
        owned.sort_unstable();
        out.extend(
            owned
                .into_iter()
                .map(|key| (key.to_string(), "hand", words("hand").to_string())),
        );
        let mut named: Vec<&str> = all.iter().filter_map(|row| story_in(row)).collect();
        named.sort_unstable();
        named.dedup();
        for story in named {
            let yours = rows.get(story).is_some_and(|row| row["mine"] == true);
            if yours && Story::of(&all, story, &prs).ended() {
                out.push((story.to_string(), "story", words("story").to_string()));
            }
        }
        out
    }
}
