use std::collections::{BTreeMap, BTreeSet};

use prw_core::git::Git;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::{Ctx, PrivateHead};
use prw_settings::refcommits::RefCommits;
use prw_settings::refs::{Kind, RefRepos};
use prw_store::keep;
use prw_store::sessionreads::{Reads, SessionReads};
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

const READ: &str = "refs-read";
pub const CHANGED: &str = "refs-changed";
const REPOS: &str = "refs-changed-repos";
const START: &str = "refs-start";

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

    pub(crate) fn reads(conn: &Db, key: &str, session: &str) -> Reads {
        let (_, mut read) = Self::kept_reads(conn, key);
        for (name, paths) in SessionReads::reads_of(conn, session) {
            read.entry(name).or_default().extend(paths);
        }
        read
    }

    fn kept_reads(conn: &Db, key: &str) -> (String, Reads) {
        let Some(value) = keep::Keep::on(conn)
            .note_get(READ, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return (String::new(), Reads::default());
        };
        let head = value["head"].as_str().unwrap_or_default().to_string();
        let reads = serde_json::from_value(value["reads"].clone()).unwrap_or_default();
        (head, reads)
    }

    fn marked_repos(conn: &Db, key: &str) -> BTreeMap<String, String> {
        keep::Keep::on(conn)
            .note_get(REPOS, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn marked(conn: &Db, key: &str) -> Option<String> {
        keep::Keep::on(conn).note_get(CHANGED, key).ok().flatten()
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
        head: &str,
        ticket_changed: bool,
    ) -> Result<Option<(bool, String)>, Failure> {
        SessionReads::forget_reads(ctx.conn, session);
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
        let diffs = Self::commands(state_dir, git, &read, &repos);
        let template = if only { LINE } else { ALSO };
        let line = template
            .replace("{say}", &say)
            .replace("{commands}", &diffs);
        Ok(Some((only, line)))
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
        let mut read = Self::reads(ctx.conn, key, session);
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
        keep::Keep::on(ctx.conn).note_del(START, key)
    }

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

    #[cfg(test)]
    pub fn watch(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        board: Option<&dyn TicketBoard>,
    ) -> Result<(), Failure> {
        Self::watch_with(
            ctx,
            state_dir,
            git,
            board,
            &std::collections::HashMap::new(),
        )
    }

    pub fn watch_with(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        git: Option<&dyn Git>,
        board: Option<&dyn TicketBoard>,
        known_tips: &std::collections::HashMap<String, String>,
    ) -> Result<(), Failure> {
        let _part =
            tracing::info_span!(target: "spans", "check.part", step = "act", part = "refs_watch")
                .entered();
        if RefRepos::of(state_dir).folders().is_empty() {
            return Ok(());
        }
        let mut due: Vec<(String, String, Reads)> = Vec::new();
        for (key, _) in keep::Keep::on(ctx.conn).notes(READ)? {
            let (head, read) = Self::kept_reads(ctx.conn, &key);
            if head.is_empty() || read.is_empty() {
                continue;
            }
            let reviewed = PrivateHead::get(ctx.conn, &key)?;
            let same_head = ctx.picture(&key).is_ok_and(|p| p.head_str() == head);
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
        let tips: BTreeMap<String, String> = RefCommits::of(state_dir, git)
            .with_board(board)
            .with_known_tips(known_tips)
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
            let repos = Self::changes(state_dir, git, &read, &tips);
            if repos.is_empty() {
                if Self::marked(ctx.conn, &key).is_some() {
                    keep::Keep::on(ctx.conn).note_del(CHANGED, &key)?;
                    keep::Keep::on(ctx.conn).note_del(REPOS, &key)?;
                    if crate::ticketprint::TicketPrint::marked(ctx.conn, &key).is_none() {
                        PrivateHead::set(ctx.conn, &key, &head)?;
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
