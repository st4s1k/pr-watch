use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use prw_core::git::Git;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::{Ctx, PrivateHead};
use prw_settings::refcommits::{RefCommits, RefDiff};
use prw_settings::refs::{Kind, RefRepos};
use prw_store::keep;
use prw_store::sessionreads::{Reads, SessionReads};
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::readscope::{ChangedSince, ReadScope};

const READ: &str = "refs-read";
pub const CHANGED: &str = "refs-changed";
const REPOS: &str = "refs-changed-repos";
const START: &str = "refs-start";
const CHECKED: &str = "refs-checked";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct DiffKey {
    repo: String,
    since: String,
    tip: String,
}

const LINE: &str = "pass: a short pass: only {say} since the last review, at this same head. Read only that change: {commands}. Ask one thing: does it contradict this PR? A finding for each contradiction, with a permalink at the new commit; else none. No \"earlier\", no \"fixed\", no \"acs\": the code's findings and the criteria stay as they are.";
const ALSO: &str = "reference repos: {say} since the last review: also read that change: {commands}. Ask one thing of it: does it contradict this PR? A finding for each contradiction, with a permalink at the new commit.";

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

    pub(crate) fn reads(conn: &Db, key: &str, session: &str) -> Result<Reads, Failure> {
        let (_, mut read) = Self::kept_reads(conn, key)?;
        for (name, paths) in SessionReads::reads_of(conn, session) {
            read.entry(name).or_default().extend(paths);
        }
        Ok(read)
    }

    fn kept_reads(conn: &Db, key: &str) -> Result<(String, Reads), Failure> {
        let Some(value) = keep::Keep::on(conn)
            .note_get(READ, key)?
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return Ok((String::new(), Reads::default()));
        };
        let head = value["head"].as_str().unwrap_or_default().to_string();
        let reads = serde_json::from_value(value["reads"].clone()).unwrap_or_default();
        Ok((head, reads))
    }

    fn marked_repos(conn: &Db, key: &str) -> Result<BTreeMap<String, String>, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(REPOS, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    fn checked_repos(conn: &Db, key: &str) -> BTreeMap<String, String> {
        keep::Keep::on(conn)
            .note_get(CHECKED, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn marked(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(CHANGED, key)
    }

    pub fn mark(conn: &Db, key: &str) -> Result<Option<ChangedSince>, Failure> {
        if Self::marked(conn, key)?.is_none() || Self::marked_repos(conn, key)?.is_empty() {
            return Ok(None);
        }
        let (head, _) = Self::kept_reads(conn, key)?;
        Ok(Some(ChangedSince {
            head_read: (!head.is_empty()).then_some(head),
        }))
    }

    fn commands(
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        read: &Reads,
        names: &BTreeMap<String, String>,
    ) -> String {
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
                let files: Vec<String> = RefCommits::of(state_dir, git)
                    .changed(name, commit, &read_at)
                    .iter()
                    .map(|path| Self::quote(path))
                    .collect();
                if !files.is_empty() {
                    found.push(format!(
                        "pr-watch read refs diff {} {commit} -- {}",
                        Self::quote(name),
                        files.join(" ")
                    ));
                }
            }
        }
        found.join("; ")
    }

    pub fn begin(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        key: &str,
        session: &str,
        scope: &ReadScope,
    ) -> Result<Option<String>, Failure> {
        SessionReads::forget_reads(ctx.conn, session);
        keep::Keep::on(ctx.conn).note_del(START, key)?;
        let Some(say) = Self::marked(ctx.conn, key)? else {
            return Ok(None);
        };
        let repos = Self::marked_repos(ctx.conn, key)?;
        if repos.is_empty() {
            return Ok(None);
        }
        let (_, read) = Self::kept_reads(ctx.conn, key)?;
        let only = *scope == ReadScope::ReferencesOnly;
        keep::Keep::on(ctx.conn).note_put(
            START,
            key,
            &json!({"only": only, "to": repos}).to_string(),
        )?;
        let diffs = Self::commands(state_dir, git, &read, &repos);
        let template = if only { LINE } else { ALSO };
        let line = template
            .replace("{say}", &say)
            .replace("{commands}", &diffs);
        Ok(Some(line))
    }

    fn started(conn: &Db, key: &str) -> Result<Value, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(START, key)?
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or_default())
    }

    pub fn only(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(Self::started(ctx.conn, key)?["only"]
            .as_bool()
            .unwrap_or(false))
    }

    pub fn finish(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        session: &str,
        head: &str,
    ) -> Result<(), Failure> {
        let start = Self::started(ctx.conn, key)?;
        let checked: BTreeMap<String, String> =
            serde_json::from_value(start["to"].clone()).unwrap_or_default();
        let mut read = Self::reads(ctx.conn, key, session)?;
        SessionReads::forget_reads(ctx.conn, session);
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
        keep::Keep::on(ctx.conn).note_del(CHECKED, key)?;
        keep::Keep::on(ctx.conn).note_del(START, key)
    }

    #[cfg(test)]
    fn changes(
        state_dir: &StateDir,
        git: Option<&dyn Git>,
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
                    && !RefCommits::of(state_dir, git)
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

    fn compute_diffs(
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        keys: &BTreeSet<DiffKey>,
    ) -> BTreeMap<DiffKey, RefDiff> {
        if keys.is_empty() {
            return BTreeMap::new();
        }
        let commits = RefCommits::of(state_dir, git);
        let lookup = commits.lookup();
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        std::thread::scope(|scope| {
            let handles: Vec<_> = keys
                .iter()
                .map(|diff_key| {
                    let commits = &commits;
                    let lookup = &lookup;
                    let dispatch = dispatch.clone();
                    scope.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            (
                                diff_key.clone(),
                                commits.diff_in(lookup, &diff_key.repo, &diff_key.since),
                            )
                        })
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().ok())
                .collect()
        })
    }

    #[cfg(test)]
    pub fn watch(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        board: Result<&dyn TicketBoard, SignedOut>,
    ) -> Result<(), Failure> {
        Self::watch_with(ctx, state_dir, git, board, &HashMap::new(), &HashSet::new())
    }

    fn due_reads(ctx: &Ctx) -> Result<Vec<(String, String, Reads)>, Failure> {
        let mut due = Vec::new();
        for (key, _) in keep::Keep::on(ctx.conn).notes(READ)? {
            let (head, read) = Self::kept_reads(ctx.conn, &key)?;
            if head.is_empty() || read.is_empty() {
                continue;
            }
            let reviewed = PrivateHead::get(ctx.conn, &key)?;
            let same_head = ctx.picture(&key).is_ok_and(|p| p.head_str() == head);
            if same_head
                && (reviewed.as_deref() == Some(head.as_str())
                    || Self::marked(ctx.conn, &key)?.is_some())
            {
                due.push((key, head, read));
            }
        }
        Ok(due)
    }

    fn apply_diffs(
        read: &Reads,
        tips: &BTreeMap<String, String>,
        diffs: &BTreeMap<DiffKey, RefDiff>,
        checked: &mut BTreeMap<String, String>,
    ) -> BTreeMap<String, String> {
        let mut repos = BTreeMap::new();
        for (name, paths) in read {
            let Some(tip) = tips.get(name) else {
                continue;
            };
            if checked.get(name) == Some(tip) {
                continue;
            }
            let commits: BTreeSet<&String> = paths.values().collect();
            let mut had_dirty = false;
            let mut hit = false;
            for commit in commits {
                if commit == tip {
                    continue;
                }
                had_dirty = true;
                let at_commit: Vec<String> = paths
                    .iter()
                    .filter(|(_, at)| *at == commit)
                    .map(|(path, _)| path.clone())
                    .collect();
                let diff_key = DiffKey {
                    repo: name.clone(),
                    since: commit.clone(),
                    tip: tip.clone(),
                };
                if diffs
                    .get(&diff_key)
                    .is_some_and(|diff| diff.any_matching(&at_commit))
                {
                    hit = true;
                    break;
                }
            }
            if hit {
                repos.insert(name.clone(), tip.clone());
                checked.remove(name);
            } else if had_dirty {
                checked.insert(name.clone(), tip.clone());
            }
        }
        repos
    }

    fn synced_tips(records: Vec<Value>) -> BTreeMap<String, String> {
        records
            .into_iter()
            .filter_map(|r| {
                Some((
                    r["name"].as_str()?.to_string(),
                    r["sha"].as_str().filter(|s| !s.is_empty())?.to_string(),
                ))
            })
            .collect()
    }

    pub fn watch_with(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        board: Result<&dyn TicketBoard, SignedOut>,
        known_tips: &HashMap<String, String>,
        unread_urls: &HashSet<String>,
    ) -> Result<(), Failure> {
        let _part =
            tracing::info_span!(target: "spans", "check.part", step = "act", part = "refs_watch")
                .entered();
        if RefRepos::of(state_dir).folders().is_empty() {
            return Ok(());
        }
        let due = Self::due_reads(ctx)?;
        if due.is_empty() {
            return Ok(());
        }
        let Ok(records) = RefCommits::of(state_dir, git)
            .with_board(board)
            .with_known_tips(known_tips)
            .with_unread_urls(unread_urls)
            .sync()
        else {
            return Ok(());
        };
        let tips = Self::synced_tips(records);
        let mut checked_by_pr: HashMap<String, BTreeMap<String, String>> = HashMap::new();
        let mut diff_keys: BTreeSet<DiffKey> = BTreeSet::new();
        for (key, _, read) in &due {
            let checked = Self::checked_repos(ctx.conn, key);
            for (name, paths) in read {
                let Some(tip) = tips.get(name) else {
                    continue;
                };
                if checked.get(name) == Some(tip) {
                    continue;
                }
                for commit in paths.values() {
                    if commit != tip {
                        diff_keys.insert(DiffKey {
                            repo: name.clone(),
                            since: commit.clone(),
                            tip: tip.clone(),
                        });
                    }
                }
            }
            checked_by_pr.insert(key.clone(), checked);
        }
        let diffs = Self::compute_diffs(state_dir, git, &diff_keys);
        for (key, head, read) in due {
            let orig_checked = checked_by_pr.remove(&key).unwrap_or_default();
            let mut checked = orig_checked.clone();
            let repos = Self::apply_diffs(&read, &tips, &diffs, &mut checked);
            if checked != orig_checked {
                keep::Keep::on(ctx.conn).note_put(
                    CHECKED,
                    &key,
                    &serde_json::to_string(&checked).unwrap_or_default(),
                )?;
            }
            if repos.is_empty() {
                if Self::marked(ctx.conn, &key)?.is_some() {
                    keep::Keep::on(ctx.conn).note_del(CHANGED, &key)?;
                    keep::Keep::on(ctx.conn).note_del(REPOS, &key)?;
                    if !crate::ticketmark::TicketMark::stands(ctx.conn, &key)? {
                        PrivateHead::set(ctx.conn, &key, &head)?;
                    }
                }
                continue;
            }
            if repos == Self::marked_repos(ctx.conn, &key)? {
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
            PrivateHead::clear(ctx.conn, &key)?;
            prw_core::log::action(&format!(
            "{key}: {say} since its private review: a short pass goes in line at the next check"
        ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/refschange.rs"]
mod tests;
