//! The reference-repo files a private review read, and what changed in them since (`bin/myprs/refschange.py` is the
//! reference). The review's session notes each file it read with `prw read refs show` or `grep` and the commit
//! (`prw_settings::refs`); `self-end` keeps them on the PR. Each check fetches those repos and compares: a read file
//! that the repo's main changed since marks the review out of date ("architecture changed"), under the repo's own
//! name, and the next pass checks that change and moves the read files to the new commit.
use std::collections::{BTreeMap, BTreeSet};

use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::Failure;
use prw_pr::engine::{Ctx, PRIVATE};
use prw_settings::refs::{Kind, Reads, RefRepos};
use prw_settings::refsread::RefRead;
use serde_json::{json, Value};

/// The note of what a private review read of the reference repos: `{head, reads: {repo: {path: commit}}}`.
const READ: &str = "refs-read";
/// The note of what changed since (key: the PR): the card's words ("architecture changed").
pub const CHANGED: &str = "refs-changed";
/// The mark's repos `{name: tip}` (key: the PR).
const REPOS: &str = "refs-changed-repos";
/// What `self-start` recorded for `self-end` (key: the PR): `{only, to: {name: tip}}`.
const START: &str = "refs-start";

const LINE: &str = "pass: a short pass: only {say} since the last review, at this same head. Read only that change: {commands}. Ask one thing: does it contradict this PR? A finding for each contradiction, with a permalink at the new commit; else none. No \"earlier\", no \"fixed\", no \"acs\": the code's findings and the criteria stay as they are.";
const ALSO: &str = "reference repos: {say} since the last review: also read that change: {commands}. Ask one thing of it: does it contradict this PR? A finding for each contradiction, with a permalink at the new commit.";

/// A private review's read of the reference repos, and what changed in them.
pub struct RefsChange;

impl RefsChange {
    fn quote(path: &str) -> String {
        if path
            .chars()
            .any(|c| c.is_whitespace() || c == '\'' || c == '"')
        {
            format!("'{}'", path.replace('\'', "'\\''"))
        } else {
            path.to_string()
        }
    }

    fn kept_reads(conn: &Connection, key: &str) -> (String, Reads) {
        let Some(value) = keep::Keep::on(conn)
            .note_get(READ, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return (String::new(), Reads::new());
        };
        let head = value["head"].as_str().unwrap_or_default().to_string();
        let reads = serde_json::from_value(value["reads"].clone()).unwrap_or_default();
        (head, reads)
    }

    fn marked_repos(conn: &Connection, key: &str) -> BTreeMap<String, String> {
        keep::Keep::on(conn)
            .note_get(REPOS, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// The words of the reference-repo change that marks the review of `key`, if any.
    pub fn marked(conn: &Connection, key: &str) -> Option<String> {
        keep::Keep::on(conn).note_get(CHANGED, key).ok().flatten()
    }

    fn commands(state_dir: &StateDir, read: &Reads, names: &BTreeMap<String, String>) -> String {
        let mut found = Vec::new();
        for name in names.keys() {
            let Some(paths) = read.get(name) else {
                continue;
            };
            let commits: BTreeSet<&String> = paths.values().collect();
            for commit in commits {
                let read_at: Vec<String> = paths
                    .iter()
                    .filter(|(_, at)| *at == commit)
                    .map(|(path, _)| path.clone())
                    .collect();
                let files: Vec<String> = RefRepos::of(state_dir)
                    .changed(name, commit, &read_at)
                    .iter()
                    .map(|path| Self::quote(path))
                    .collect();
                if !files.is_empty() {
                    found.push(format!(
                        "prw read refs diff {name} {commit} -- {}",
                        files.join(" ")
                    ));
                }
            }
        }
        found.join("; ")
    }

    /// At `self-start`: clears the session's earlier reads, and when a reference repo changed a file the review read,
    /// records what `self-end` will advance and returns `(only, line)` for `self-start`'s output.
    pub fn begin(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        session: &str,
        head: &str,
        ticket_changed: bool,
    ) -> Result<Option<(bool, String)>, Failure> {
        RefRead::forget_reads(ctx.conn, session);
        keep::Keep::on(ctx.conn).note_del(START, key)?;
        let Some(say) = Self::marked(ctx.conn, key) else {
            return Ok(None);
        };
        let repos = Self::marked_repos(ctx.conn, key);
        if repos.is_empty() {
            return Ok(None);
        }
        let (old_head, read) = Self::kept_reads(ctx.conn, key);
        let only = !ticket_changed && !old_head.is_empty() && old_head == head;
        keep::Keep::on(ctx.conn).note_put(
            START,
            key,
            &json!({"only": only, "to": repos}).to_string(),
        )?;
        let diffs = Self::commands(state_dir, &read, &repos);
        let template = if only { LINE } else { ALSO };
        let line = template
            .replace("{say}", &say)
            .replace("{commands}", &diffs);
        Ok(Some((only, line)))
    }

    /// At `self-end`: keeps the files this session read of the reference repos, moves the files of any checked repo to its
    /// new tip and clears the mark; returns whether this pass was a short pass on the reference-repo change alone.
    pub fn finish(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        session: &str,
        head: &str,
    ) -> Result<bool, Failure> {
        let start = keep::Keep::on(ctx.conn)
            .note_get(START, key)?
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or_default();
        keep::Keep::on(ctx.conn).note_del(START, key)?;
        let only = start["only"].as_bool().unwrap_or(false);
        let checked: BTreeMap<String, String> =
            serde_json::from_value(start["to"].clone()).unwrap_or_default();
        let session_reads = RefRead::reads_of(ctx.conn, session);
        RefRead::forget_reads(ctx.conn, session);
        let (_, mut read) = Self::kept_reads(ctx.conn, key);
        for (name, paths) in session_reads {
            read.entry(name).or_default().extend(paths);
        }
        if !checked.is_empty() {
            let records = RefRepos::of(state_dir).status();
            for (name, tip) in &checked {
                let record = records.iter().find(|record| record["name"] == json!(name));
                if let Some(paths) = read.get_mut(name) {
                    for (path, at) in paths.iter_mut() {
                        *at = record.map_or_else(
                            || tip.clone(),
                            |record| {
                                let folder = record["path"].as_str().unwrap_or_default();
                                Kind::of(record).read_at(folder, tip, path)
                            },
                        );
                    }
                }
            }
            keep::Keep::on(ctx.conn).note_del(CHANGED, key)?;
            keep::Keep::on(ctx.conn).note_del(REPOS, key)?;
        }
        if read.is_empty() {
            keep::Keep::on(ctx.conn).note_del(READ, key)?;
        } else {
            keep::Keep::on(ctx.conn).note_put(
                READ,
                key,
                &json!({"head": head, "reads": read}).to_string(),
            )?;
        }
        Ok(only)
    }

    fn changes(
        state_dir: &StateDir,
        read: &Reads,
        tips: &BTreeMap<String, String>,
    ) -> BTreeMap<String, String> {
        let mut found = BTreeMap::new();
        for (name, paths) in read {
            let Some(tip) = tips.get(name) else {
                continue;
            };
            let commits: BTreeSet<&String> = paths.values().collect();
            for commit in commits {
                let at_commit: Vec<String> = paths
                    .iter()
                    .filter(|(_, at)| *at == commit)
                    .map(|(path, _)| path.clone())
                    .collect();
                if commit != tip
                    && !RefRepos::of(state_dir)
                        .changed(name, commit, &at_commit)
                        .is_empty()
                {
                    found.insert(name.clone(), tip.clone());
                    break;
                }
            }
        }
        found
    }

    /// Each check: when reference repos are set and an open reviewed PR of yours holds reference-repo reads, fetches the
    /// repos and compares; a read file changed on main marks the review out of date ("architecture changed").
    pub fn watch(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        if RefRepos::of(state_dir).folders().is_empty() {
            return Ok(());
        }
        let mut due: Vec<(String, String, Reads)> = Vec::new();
        for (key, _) in keep::Keep::on(ctx.conn).notes(READ)? {
            let (head, read) = Self::kept_reads(ctx.conn, &key);
            if head.is_empty() || read.is_empty() {
                continue;
            }
            let reviewed = keep::Keep::on(ctx.conn).note_get(PRIVATE, &key)?;
            let same_head = ctx.picture(&key).is_ok_and(|p| p.head == head);
            if same_head
                && (reviewed.as_deref() == Some(head.as_str())
                    || Self::marked(ctx.conn, &key).is_some())
            {
                due.push((key, head, read));
            }
        }
        if due.is_empty() {
            return Ok(());
        }
        let tips: BTreeMap<String, String> = RefRepos::of(state_dir)
            .sync()
            .into_iter()
            .filter_map(|r| {
                Some((
                    r["name"].as_str()?.to_string(),
                    r["sha"].as_str().filter(|s| !s.is_empty())?.to_string(),
                ))
            })
            .collect();
        for (key, head, read) in due {
            let repos = Self::changes(state_dir, &read, &tips);
            if repos.is_empty() {
                if Self::marked(ctx.conn, &key).is_some() {
                    keep::Keep::on(ctx.conn).note_del(CHANGED, &key)?;
                    keep::Keep::on(ctx.conn).note_del(REPOS, &key)?;
                    if crate::ticketprint::TicketPrint::marked(ctx.conn, &key).is_none() {
                        keep::Keep::on(ctx.conn).note_put(PRIVATE, &key, &head)?;
                    }
                }
                continue;
            }
            if repos == Self::marked_repos(ctx.conn, &key) {
                continue;
            }
            let say = repos
                .keys()
                .map(|name| format!("{name} changed"))
                .collect::<Vec<_>>()
                .join(", ");
            keep::Keep::on(ctx.conn).note_put(CHANGED, &key, &say)?;
            keep::Keep::on(ctx.conn).note_put(
                REPOS,
                &key,
                &serde_json::to_string(&repos).unwrap_or_default(),
            )?;
            keep::Keep::on(ctx.conn).note_del(PRIVATE, &key)?;
            prw_core::log::action(&format!(
            "{key}: {say} since its private review: a short pass goes in line at the next check"
        ));
        }
        Ok(())
    }
}
