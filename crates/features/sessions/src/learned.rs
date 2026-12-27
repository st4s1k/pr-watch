use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use prw_answers::activity::ActivityRow;
use prw_store::keep::{self, Keep};
use prw_store::store::{AsRx, Db, Store, Tx};
use prw_types::clock;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};

use crate::atomicfile::{AtomicFile, LockScope};
use crate::learnedbatch::LearnedBatch;
use crate::learnedchange::LearnedChange;
use crate::learnedpending::LearnedPending;
pub use crate::learnedpending::PendingApply;

pub const ALL_SCOPE: &str = "all";
pub const RULES_NOTE: &str = "learned-rules";
pub const REV_NOTE: &str = "learned-rev";
pub const SEEN_NOTE: &str = "learned-seen";
pub const THREAD_SEEN_NOTE: &str = "learned-thread";
pub const RUN_NOTE: &str = "learned-run";
pub(crate) const REPO_PREFIX: char = 'r';
const ALL_PREFIX: char = 'a';

static REV_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LearnedRule {
    pub id: String,
    pub text: String,
    pub hits: u32,
    pub added_at: String,
    pub updated_at: String,
    pub source_pr: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum LearnedOp {
    Add { text: String },
    Merge { ids: Vec<String>, text: String },
    Refine { id: String, text: String },
    Delete { id: String, reason: String },
    Promote { id: String, text: String },
    Repeat { id: String, note: String },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PendingPromote {
    pub rule_id: String,
    pub repo: String,
    pub text: String,
    pub resolved: bool,
    pub accepted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LearnedRevision {
    pub rev_id: String,
    pub at: String,
    pub repo: String,
    pub pr: String,
    pub summary: String,
    pub detail: String,
    pub before_repo: Vec<LearnedRule>,
    pub after_repo: Vec<LearnedRule>,
    pub before_all: Vec<LearnedRule>,
    pub after_all: Vec<LearnedRule>,
    pub undone: bool,
    pub repeat: bool,
    pub pending_promote: Option<PendingPromote>,
    pub pending_apply: Option<PendingApply>,
}

pub struct LearnedRules;

impl LearnedRules {
    pub fn sanitize_repo(repo: &str) -> String {
        let mut clean = String::with_capacity(repo.len());
        let mut prev_dash = false;
        for ch in repo.chars() {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                clean.push(ch);
                prev_dash = false;
            } else if !prev_dash && !clean.is_empty() {
                clean.push('-');
                prev_dash = true;
            }
        }
        let clean = clean.trim_matches('-').to_string();
        if clean.is_empty() {
            "repo-unnamed".to_string()
        } else if clean.eq_ignore_ascii_case("learned-all") {
            "repo-learned-all".to_string()
        } else {
            clean
        }
    }

    pub fn repo_path(state_dir: &StateDir, repo: &str) -> PathBuf {
        state_dir
            .join("instructions")
            .join("learned")
            .join(format!("{}.md", Self::sanitize_repo(repo)))
    }

    pub fn all_path(state_dir: &StateDir) -> PathBuf {
        state_dir.join("instructions").join("learned-all.md")
    }

    pub fn render_markdown(rules: &[LearnedRule]) -> String {
        let mut out = String::new();
        for rule in rules {
            let trimmed = rule.text.trim();
            if !trimmed.is_empty() {
                out.push_str("- ");
                out.push_str(trimmed);
                out.push('\n');
            }
        }
        out
    }

    pub fn parse_markdown(
        text: &str,
        existing: &[LearnedRule],
        stamp: &str,
        source: &str,
        prefix: char,
    ) -> Vec<LearnedRule> {
        let mut next_num = Self::max_rule_num(existing, prefix);
        let mut out = Vec::new();
        for raw_line in text.lines() {
            let trimmed = raw_line.trim();
            let clean = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
                .unwrap_or(trimmed)
                .trim();
            if clean.is_empty() {
                continue;
            }
            if let Some(found) = existing.iter().find(|rule| {
                rule.text.trim() == clean && !out.iter().any(|r: &LearnedRule| r.id == rule.id)
            }) {
                out.push(found.clone());
            } else {
                next_num += 1;
                out.push(LearnedRule {
                    id: format!("{prefix}{next_num}"),
                    text: clean.to_string(),
                    hits: 1,
                    added_at: stamp.to_string(),
                    updated_at: stamp.to_string(),
                    source_pr: source.to_string(),
                });
            }
        }
        out
    }

    fn max_rule_num(rules: &[LearnedRule], prefix: char) -> u64 {
        rules
            .iter()
            .filter_map(|rule| rule.id.strip_prefix(prefix)?.parse::<u64>().ok())
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn next_id(rules: &[LearnedRule], prefix: char) -> String {
        format!("{prefix}{}", Self::max_rule_num(rules, prefix) + 1)
    }

    pub(crate) fn next_rev_id(now: i64) -> String {
        let seq = REV_SEQ.fetch_add(1, Ordering::Relaxed) % 10_000;
        format!("{now:013}-{seq:04}")
    }

    pub(crate) fn read_rx(rx: &impl AsRx, scope: &str) -> Result<Vec<LearnedRule>, Failure> {
        let Some(raw) = Keep::on(rx).note_get(RULES_NOTE, scope)? else {
            return Ok(Vec::new());
        };
        serde_json::from_str(&raw)
            .map_err(|why| refused(format!("learned rules unreadable: {why}")))
    }

    pub fn read(conn: &Db, scope: &str) -> Result<Vec<LearnedRule>, Failure> {
        Self::read_rx(conn, scope)
    }

    pub fn read_all(conn: &Db) -> Result<Vec<LearnedRule>, Failure> {
        Self::read_rx(conn, ALL_SCOPE)
    }

    pub fn revisions(conn: &Db) -> Result<Vec<LearnedRevision>, Failure> {
        let mut found = Vec::new();
        for (_, raw) in Keep::on(conn).notes(REV_NOTE)? {
            if let Ok(rev) = serde_json::from_str::<LearnedRevision>(&raw) {
                found.push(rev);
            }
        }
        found.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.rev_id.cmp(&a.rev_id)));
        Ok(found)
    }

    fn write_scope_tx(tx: &Tx<'_>, scope: &str, rules: &[LearnedRule]) -> Result<(), Failure> {
        if rules.is_empty() {
            keep::clear_note(tx, RULES_NOTE, scope)
        } else {
            let body = serde_json::to_string(rules)
                .map_err(|why| refused(format!("learned rules not saved: {why}")))?;
            keep::put_note(tx, RULES_NOTE, scope, &body)
        }
    }

    pub(crate) fn write_rev_tx(tx: &Tx<'_>, rev: &LearnedRevision) -> Result<(), Failure> {
        let body = serde_json::to_string(rev)
            .map_err(|why| refused(format!("learned revision not saved: {why}")))?;
        keep::put_note(tx, REV_NOTE, &rev.rev_id, &body)
    }

    fn render_scope_file(path: &Path, rules: &[LearnedRule]) -> std::io::Result<()> {
        let text = Self::render_markdown(rules);
        if text.is_empty() {
            AtomicFile::remove_if_exists(path)
        } else {
            AtomicFile::write(path, text.as_bytes())
        }
    }

    pub(crate) fn render_files_unlocked(
        state_dir: &StateDir,
        repo: &str,
        repo_rules: &[LearnedRule],
        all_rules: &[LearnedRule],
    ) -> Result<(), Failure> {
        Self::render_scope_file(&Self::all_path(state_dir), all_rules)
            .map_err(|why| refused(format!("learned-all.md not saved: {why}")))?;
        if !repo.is_empty() && repo != ALL_SCOPE {
            Self::render_scope_file(&Self::repo_path(state_dir, repo), repo_rules)
                .map_err(|why| refused(format!("{repo} learned rules not saved: {why}")))?;
        }
        Ok(())
    }

    pub(crate) fn locked_ops(
        conn: &Db,
        state_dir: &StateDir,
        pr: &PrKey,
        ops: &[LearnedOp],
        now: i64,
        run: impl FnOnce(
            &Tx<'_>,
            &str,
            &str,
            &str,
            &[LearnedOp],
            i64,
        ) -> Result<Option<LearnedRevision>, Failure>,
    ) -> Result<Option<LearnedRevision>, Failure> {
        let repo = pr.repo();
        if ops.is_empty() || repo.is_empty() {
            return Ok(None);
        }
        let pr_text = pr.to_string();
        let stamp = clock::stamp(now);
        AtomicFile::lock_and_run(
            state_dir,
            LockScope::Learned,
            |why| refused(format!("learned rules lock failed: {why}")),
            || {
                let rev =
                    conn.write::<_, Failure>(|tx| run(tx, repo, &pr_text, &stamp, ops, now))?;
                if let Some(rev) = &rev {
                    if rev.pending_apply.is_none() {
                        Self::render_files_unlocked(
                            state_dir,
                            &rev.repo,
                            &rev.after_repo,
                            &rev.after_all,
                        )?;
                    }
                }
                Ok(rev)
            },
        )
    }

    pub fn apply_ops(
        conn: &Db,
        state_dir: &StateDir,
        pr: &PrKey,
        ops: &[LearnedOp],
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        Self::locked_ops(conn, state_dir, pr, ops, now, Self::apply_ops_tx)
    }

    pub(crate) fn evaluate_tx<'a>(
        tx: &Tx<'_>,
        repo: &'a str,
        pr_text: &'a str,
        stamp: &'a str,
        ops: &[LearnedOp],
    ) -> Result<(Vec<LearnedRule>, Vec<LearnedRule>, LearnedBatch<'a>), Failure> {
        let before_repo = Self::read_rx(tx, repo)?;
        let before_all = Self::read_rx(tx, ALL_SCOPE)?;
        let mut batch = LearnedBatch {
            repo,
            pr_text,
            stamp,
            after_repo: before_repo.clone(),
            after_all: before_all.clone(),
            repeat: false,
            pending_promote: None,
            actions: Vec::new(),
            details: Vec::new(),
        };
        for op in ops {
            batch.apply(op);
        }
        Ok((before_repo, before_all, batch))
    }

    pub(crate) fn apply_ops_tx(
        tx: &Tx<'_>,
        repo: &str,
        pr_text: &str,
        stamp: &str,
        ops: &[LearnedOp],
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        let (before_repo, before_all, batch) = Self::evaluate_tx(tx, repo, pr_text, stamp, ops)?;
        if batch.after_repo == before_repo
            && batch.after_all == before_all
            && !batch.repeat
            && batch.pending_promote.is_none()
        {
            return Ok(None);
        }
        if batch.after_repo != before_repo {
            Self::write_scope_tx(tx, repo, &batch.after_repo)?;
        }
        if batch.after_all != before_all {
            Self::write_scope_tx(tx, ALL_SCOPE, &batch.after_all)?;
        }
        let summary = if batch.actions.is_empty() {
            format!("{repo}: updated learned rules")
        } else {
            format!("{repo}: {}", batch.actions.join(", "))
        };
        let rev = LearnedRevision {
            rev_id: Self::next_rev_id(now),
            at: stamp.to_string(),
            repo: repo.to_string(),
            pr: pr_text.to_string(),
            summary,
            detail: batch.details.join("\n"),
            before_repo,
            after_repo: batch.after_repo,
            before_all,
            after_all: batch.after_all,
            undone: false,
            repeat: batch.repeat,
            pending_promote: batch.pending_promote,
            pending_apply: None,
        };
        Self::write_rev_tx(tx, &rev)?;
        Ok(Some(rev))
    }

    pub fn stage_ops(
        conn: &Db,
        state_dir: &StateDir,
        pr: &PrKey,
        ops: &[LearnedOp],
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        LearnedPending::stage(conn, state_dir, pr, ops, now)
    }

    pub fn resolve_pending(
        conn: &Db,
        state_dir: &StateDir,
        rev_id: &str,
        accept: bool,
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        LearnedPending::resolve(conn, state_dir, rev_id, accept, now)
    }

    pub fn undo(
        conn: &Db,
        state_dir: &StateDir,
        rev_id: &str,
        now: i64,
    ) -> Result<LearnedRevision, Failure> {
        let stamp = clock::stamp(now);
        AtomicFile::lock_and_run(
            state_dir,
            LockScope::Learned,
            |why| refused(format!("learned rules lock failed: {why}")),
            || {
                let audit = conn.write::<_, Failure>(|tx| {
                    let raw = Keep::on(tx)
                        .note_get(REV_NOTE, rev_id)?
                        .ok_or_else(|| refused(format!("Unknown learned revision: {rev_id}")))?;
                    let mut target: LearnedRevision = serde_json::from_str(&raw)
                        .map_err(|why| refused(format!("learned revision unreadable: {why}")))?;
                    if target.undone {
                        return Err(refused(format!("Revision {rev_id} is already undone")));
                    }
                    let has_repo = !target.repo.is_empty() && target.repo != ALL_SCOPE;
                    let current_repo = if has_repo {
                        Self::read_rx(tx, &target.repo)?
                    } else {
                        Vec::new()
                    };
                    let current_all = Self::read_rx(tx, ALL_SCOPE)?;
                    let next_repo = if has_repo {
                        LearnedChange {
                            before: &target.before_repo,
                            after: &target.after_repo,
                            prefix: REPO_PREFIX,
                        }
                        .taken_back(&current_repo)?
                    } else {
                        Vec::new()
                    };
                    let next_all = LearnedChange {
                        before: &target.before_all,
                        after: &target.after_all,
                        prefix: ALL_PREFIX,
                    }
                    .taken_back(&current_all)?;
                    if next_repo != current_repo {
                        Self::write_scope_tx(tx, &target.repo, &next_repo)?;
                    }
                    if next_all != current_all {
                        Self::write_scope_tx(tx, ALL_SCOPE, &next_all)?;
                    }
                    target.undone = true;
                    if let Some(pending) = target.pending_promote.as_mut() {
                        pending.resolved = true;
                        pending.accepted = false;
                    }
                    if let Some(pending) = target.pending_apply.as_mut() {
                        pending.resolved = true;
                        pending.accepted = false;
                    }
                    Self::write_rev_tx(tx, &target)?;
                    let audit = LearnedRevision {
                        rev_id: Self::next_rev_id(now),
                        at: stamp.clone(),
                        repo: target.repo.clone(),
                        pr: target.pr.clone(),
                        summary: format!("Undid: {}", target.summary),
                        detail: format!("undid revision {rev_id}"),
                        before_repo: current_repo,
                        after_repo: next_repo,
                        before_all: current_all,
                        after_all: next_all,
                        undone: true,
                        repeat: false,
                        pending_promote: None,
                        pending_apply: None,
                    };
                    Self::write_rev_tx(tx, &audit)?;
                    Ok(audit)
                })?;
                Self::render_files_unlocked(
                    state_dir,
                    &audit.repo,
                    &audit.after_repo,
                    &audit.after_all,
                )?;
                Ok(audit)
            },
        )
    }

    pub fn resolve_promote(
        conn: &Db,
        state_dir: &StateDir,
        rev_id: &str,
        accept: bool,
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        let stamp = clock::stamp(now);
        AtomicFile::lock_and_run(
            state_dir,
            LockScope::Learned,
            |why| refused(format!("learned rules lock failed: {why}")),
            || {
                let applied = conn.write::<_, Failure>(|tx| {
                    let raw = Keep::on(tx)
                        .note_get(REV_NOTE, rev_id)?
                        .ok_or_else(|| refused(format!("Unknown learned revision: {rev_id}")))?;
                    let mut target: LearnedRevision = serde_json::from_str(&raw)
                        .map_err(|why| refused(format!("learned revision unreadable: {why}")))?;
                    if target.undone {
                        return Err(refused(format!("Revision {rev_id} was already undone")));
                    }
                    let pending = target
                        .pending_promote
                        .as_mut()
                        .ok_or_else(|| refused("Nothing to move to Every repo on this item"))?;
                    if pending.resolved {
                        return Err(refused("This promotion was already decided"));
                    }
                    let rule_id = pending.rule_id.clone();
                    let repo = pending.repo.clone();
                    let text = pending.text.clone();
                    pending.resolved = true;
                    pending.accepted = accept;
                    Self::write_rev_tx(tx, &target)?;
                    if !accept {
                        return Ok(None);
                    }
                    let before_repo = Self::read_rx(tx, &repo)?;
                    let before_all = Self::read_rx(tx, ALL_SCOPE)?;
                    let mut after_repo = before_repo.clone();
                    let mut after_all = before_all.clone();
                    let source = after_repo.iter().find(|r| r.id == rule_id).cloned();
                    after_repo.retain(|r| r.id != rule_id);
                    if !after_all.iter().any(|r| r.text.eq_ignore_ascii_case(&text)) {
                        let id = Self::next_id(&after_all, ALL_PREFIX);
                        let base = source.unwrap_or_default();
                        after_all.push(LearnedRule {
                            id,
                            text: text.clone(),
                            hits: base.hits.max(1),
                            added_at: if base.added_at.is_empty() {
                                stamp.clone()
                            } else {
                                base.added_at
                            },
                            updated_at: stamp.clone(),
                            source_pr: if base.source_pr.is_empty() {
                                target.pr.clone()
                            } else {
                                base.source_pr
                            },
                        });
                    }
                    Self::write_scope_tx(tx, &repo, &after_repo)?;
                    Self::write_scope_tx(tx, ALL_SCOPE, &after_all)?;
                    let rev = LearnedRevision {
                        rev_id: Self::next_rev_id(now),
                        at: stamp.clone(),
                        repo: repo.clone(),
                        pr: target.pr.clone(),
                        summary: format!("Moved rule from {repo} to Every repo"),
                        detail: format!("promote from {repo}: {text}"),
                        before_repo,
                        after_repo,
                        before_all,
                        after_all,
                        undone: false,
                        repeat: false,
                        pending_promote: None,
                        pending_apply: None,
                    };
                    Self::write_rev_tx(tx, &rev)?;
                    Ok(Some(rev))
                })?;
                if let Some(rev) = &applied {
                    Self::render_files_unlocked(
                        state_dir,
                        &rev.repo,
                        &rev.after_repo,
                        &rev.after_all,
                    )?;
                }
                Ok(applied)
            },
        )
    }

    pub fn replace_text(
        conn: &Db,
        state_dir: &StateDir,
        scope: &str,
        text: &str,
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        let clean_scope = scope.trim();
        if clean_scope.is_empty() {
            return Err(refused("Scope is required"));
        }
        let stamp = clock::stamp(now);
        AtomicFile::lock_and_run(
            state_dir,
            LockScope::Learned,
            |why| refused(format!("learned rules lock failed: {why}")),
            || {
                let rev = conn.write::<_, Failure>(|tx| {
                    let before_repo = if clean_scope == ALL_SCOPE {
                        Vec::new()
                    } else {
                        Self::read_rx(tx, clean_scope)?
                    };
                    let before_all = Self::read_rx(tx, ALL_SCOPE)?;
                    let (after_repo, after_all) = if clean_scope == ALL_SCOPE {
                        let parsed =
                            Self::parse_markdown(text, &before_all, &stamp, "manual", ALL_PREFIX);
                        (Vec::new(), parsed)
                    } else {
                        let parsed =
                            Self::parse_markdown(text, &before_repo, &stamp, "manual", REPO_PREFIX);
                        (parsed, before_all.clone())
                    };
                    if after_repo == before_repo && after_all == before_all {
                        return Ok(None);
                    }
                    if clean_scope == ALL_SCOPE {
                        Self::write_scope_tx(tx, ALL_SCOPE, &after_all)?;
                    } else {
                        Self::write_scope_tx(tx, clean_scope, &after_repo)?;
                    }
                    let place = if clean_scope == ALL_SCOPE {
                        "Every repo"
                    } else {
                        clean_scope
                    };
                    let rev = LearnedRevision {
                        rev_id: Self::next_rev_id(now),
                        at: stamp.clone(),
                        repo: if clean_scope == ALL_SCOPE {
                            String::new()
                        } else {
                            clean_scope.to_string()
                        },
                        pr: String::new(),
                        summary: format!("Edited learned rules for {place}"),
                        detail: format!("edited {place}"),
                        before_repo,
                        after_repo,
                        before_all,
                        after_all,
                        undone: false,
                        repeat: false,
                        pending_promote: None,
                        pending_apply: None,
                    };
                    Self::write_rev_tx(tx, &rev)?;
                    Ok(Some(rev))
                })?;
                if let Some(rev) = &rev {
                    Self::render_files_unlocked(
                        state_dir,
                        &rev.repo,
                        &rev.after_repo,
                        &rev.after_all,
                    )?;
                }
                Ok(rev)
            },
        )
    }

    pub fn clear_scope(
        conn: &Db,
        state_dir: &StateDir,
        scope: &str,
        now: i64,
    ) -> Result<Option<LearnedRevision>, Failure> {
        Self::replace_text(conn, state_dir, scope, "", now)
    }

    pub fn listed_typed(
        state_dir: &StateDir,
        repos: &[String],
    ) -> Result<Vec<prw_answers::instructions::LearnedFile>, Failure> {
        crate::instructionstyped::InstructionsTyped::learned_listed(state_dir, repos)
    }

    pub fn activity_rows_typed(state_dir: &StateDir, repos: &[Repo]) -> Vec<ActivityRow> {
        let Ok(conn) = Store::open_read(&state_dir.db()) else {
            return Vec::new();
        };
        Self::activity_rows_on_typed(&conn, repos)
    }

    pub fn activity_rows_on_typed(conn: &Db, repos: &[Repo]) -> Vec<ActivityRow> {
        let Ok(revs) = Self::revisions(conn) else {
            return Vec::new();
        };
        revs.into_iter()
            .map(|rev| {
                let repo = (!rev.repo.is_empty() && rev.repo != ALL_SCOPE).then_some(rev.repo);
                let number = rev.pr.parse::<PrKey>().ok().map(|key| key.number());
                let url = repo.as_deref().zip(number).and_then(|(name, num)| {
                    repos
                        .iter()
                        .find(|one| one.name.as_str() == name)
                        .map(|one| one.pr_url(num))
                });
                let changed = rev.before_repo != rev.after_repo || rev.before_all != rev.after_all;
                let rev_id = (!rev.undone && changed).then_some(rev.rev_id.clone());
                let promote_id = (!rev.undone)
                    .then_some(rev.pending_promote.as_ref())
                    .flatten()
                    .filter(|pending| !pending.resolved)
                    .map(|_| rev.rev_id.clone());
                ActivityRow {
                    at: rev.at,
                    kind: "learned".to_string(),
                    repo,
                    number,
                    url,
                    text: rev.summary,
                    detail: rev.detail,
                    rev_id,
                    undone: rev.undone,
                    repeat: rev.repeat,
                    promote_id,
                }
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/learned.rs"]
mod tests;
