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
use serde_json::{json, Value};

use crate::atomicfile::{AtomicFile, LockScope};

pub const ALL_SCOPE: &str = "all";
pub const RULES_NOTE: &str = "learned-rules";
pub const REV_NOTE: &str = "learned-rev";
pub const SEEN_NOTE: &str = "learned-seen";
pub const THREAD_SEEN_NOTE: &str = "learned-thread";
pub const RUN_NOTE: &str = "learned-run";
const REPO_PREFIX: char = 'r';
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

    fn next_id(rules: &[LearnedRule], prefix: char) -> String {
        format!("{prefix}{}", Self::max_rule_num(rules, prefix) + 1)
    }

    fn next_rev_id(now: i64) -> String {
        let seq = REV_SEQ.fetch_add(1, Ordering::Relaxed) % 10_000;
        format!("{now:013}-{seq:04}")
    }

    fn read_rx(rx: &impl AsRx, scope: &str) -> Result<Vec<LearnedRule>, Failure> {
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

    fn write_rev_tx(tx: &Tx<'_>, rev: &LearnedRevision) -> Result<(), Failure> {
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

    fn render_files_unlocked(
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

    pub fn apply_ops(
        conn: &Db,
        state_dir: &StateDir,
        pr: &PrKey,
        ops: &[LearnedOp],
        now: i64,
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
                let rev = conn.write::<_, Failure>(|tx| {
                    let before_repo = Self::read_rx(tx, repo)?;
                    let before_all = Self::read_rx(tx, ALL_SCOPE)?;
                    let mut after_repo = before_repo.clone();
                    let mut after_all = before_all.clone();
                    let mut repeat = false;
                    let mut pending_promote: Option<PendingPromote> = None;
                    let mut actions: Vec<String> = Vec::new();
                    let mut details: Vec<String> = Vec::new();

                    for op in ops {
                        match op {
                            LearnedOp::Add { text } => {
                                let clean = text.trim();
                                if clean.is_empty()
                                    || after_repo
                                        .iter()
                                        .any(|r| r.text.eq_ignore_ascii_case(clean))
                                {
                                    continue;
                                }
                                let id = Self::next_id(&after_repo, REPO_PREFIX);
                                after_repo.push(LearnedRule {
                                    id,
                                    text: clean.to_string(),
                                    hits: 1,
                                    added_at: stamp.clone(),
                                    updated_at: stamp.clone(),
                                    source_pr: pr_text.clone(),
                                });
                                actions.push(format!("added \"{clean}\""));
                                details.push(format!("add: {clean}"));
                            }
                            LearnedOp::Merge { ids, text } => {
                                let clean = text.trim();
                                if ids.is_empty() || clean.is_empty() {
                                    continue;
                                }
                                let matched: Vec<LearnedRule> = after_repo
                                    .iter()
                                    .filter(|r| ids.iter().any(|id| id == &r.id))
                                    .cloned()
                                    .collect();
                                if matched.is_empty() {
                                    continue;
                                }
                                after_repo.retain(|r| !ids.iter().any(|id| id == &r.id));
                                let hits = matched.iter().map(|r| r.hits).sum::<u32>().max(1);
                                let added_at = matched
                                    .iter()
                                    .map(|r| r.added_at.as_str())
                                    .min()
                                    .unwrap_or(&stamp)
                                    .to_string();
                                let id = Self::next_id(&after_repo, REPO_PREFIX);
                                after_repo.push(LearnedRule {
                                    id,
                                    text: clean.to_string(),
                                    hits,
                                    added_at,
                                    updated_at: stamp.clone(),
                                    source_pr: pr_text.clone(),
                                });
                                actions.push(format!("merged {} rules", matched.len()));
                                details.push(format!("merge ({}): {clean}", ids.join(", ")));
                            }
                            LearnedOp::Refine { id, text } => {
                                let clean = text.trim();
                                if let Some(rule) = after_repo.iter_mut().find(|r| r.id == *id) {
                                    if !clean.is_empty() && rule.text != clean {
                                        rule.text = clean.to_string();
                                        rule.updated_at.clone_from(&stamp);
                                        actions.push(format!("updated {id}"));
                                        details.push(format!("refine {id}: {clean}"));
                                    }
                                }
                            }
                            LearnedOp::Delete { id, reason } => {
                                let before_len = after_repo.len();
                                after_repo.retain(|r| r.id != *id);
                                if after_repo.len() < before_len {
                                    actions.push(format!("removed {id}"));
                                    details.push(format!("delete {id}: {reason}"));
                                }
                            }
                            LearnedOp::Promote { id, text } => {
                                let clean = text.trim();
                                if pending_promote.is_none()
                                    && after_repo.iter().any(|r| r.id == *id)
                                    && !clean.is_empty()
                                {
                                    pending_promote = Some(PendingPromote {
                                        rule_id: id.clone(),
                                        repo: repo.to_string(),
                                        text: clean.to_string(),
                                        resolved: false,
                                        accepted: false,
                                    });
                                    actions.push("asked to move a rule to Every repo".to_string());
                                    details.push(format!("promote {id}: {clean}"));
                                }
                            }
                            LearnedOp::Repeat { id, note } => {
                                let mut hit = false;
                                if let Some(rule) = after_repo.iter_mut().find(|r| r.id == *id) {
                                    rule.hits = rule.hits.saturating_add(1);
                                    rule.updated_at.clone_from(&stamp);
                                    hit = true;
                                } else if let Some(rule) =
                                    after_all.iter_mut().find(|r| r.id == *id)
                                {
                                    rule.hits = rule.hits.saturating_add(1);
                                    rule.updated_at.clone_from(&stamp);
                                    hit = true;
                                }
                                if hit {
                                    repeat = true;
                                    actions.push(format!("repeat comment on {id}"));
                                    details.push(format!("repeat {id}: {note}"));
                                }
                            }
                        }
                    }

                    if after_repo == before_repo
                        && after_all == before_all
                        && !repeat
                        && pending_promote.is_none()
                    {
                        return Ok(None);
                    }

                    if after_repo != before_repo {
                        Self::write_scope_tx(tx, repo, &after_repo)?;
                    }
                    if after_all != before_all {
                        Self::write_scope_tx(tx, ALL_SCOPE, &after_all)?;
                    }
                    let summary = if actions.is_empty() {
                        format!("{repo}: updated learned rules")
                    } else {
                        format!("{repo}: {}", actions.join(", "))
                    };
                    let rev = LearnedRevision {
                        rev_id: Self::next_rev_id(now),
                        at: stamp.clone(),
                        repo: repo.to_string(),
                        pr: pr_text.clone(),
                        summary,
                        detail: details.join("\n"),
                        before_repo,
                        after_repo,
                        before_all,
                        after_all,
                        undone: false,
                        repeat,
                        pending_promote,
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
                    let restore_repo = has_repo && target.before_repo != target.after_repo;
                    let restore_all = target.before_all != target.after_all;
                    let current_repo = if has_repo {
                        Self::read_rx(tx, &target.repo)?
                    } else {
                        Vec::new()
                    };
                    let current_all = Self::read_rx(tx, ALL_SCOPE)?;
                    let next_repo = if restore_repo {
                        Self::write_scope_tx(tx, &target.repo, &target.before_repo)?;
                        target.before_repo.clone()
                    } else {
                        current_repo.clone()
                    };
                    let next_all = if restore_all {
                        Self::write_scope_tx(tx, ALL_SCOPE, &target.before_all)?;
                        target.before_all.clone()
                    } else {
                        current_all.clone()
                    };
                    target.undone = true;
                    if let Some(pending) = target.pending_promote.as_mut() {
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

    pub fn listed(state_dir: &StateDir, repos: &[String]) -> Vec<Value> {
        let Ok(conn) = Store::open_read(&state_dir.db()) else {
            return Vec::new();
        };
        let Ok(notes) = Keep::on(&conn).notes(RULES_NOTE) else {
            return Vec::new();
        };
        let mut entries: Vec<(String, Vec<LearnedRule>)> = notes
            .into_iter()
            .filter_map(|(scope, raw)| {
                let rules: Vec<LearnedRule> = serde_json::from_str(&raw).ok()?;
                (!rules.is_empty()).then_some((scope, rules))
            })
            .collect();
        entries.sort_by(|(a, _), (b, _)| match (a == ALL_SCOPE, b == ALL_SCOPE) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.cmp(b),
        });
        entries
            .into_iter()
            .map(|(scope, rules)| {
                let place = if scope == ALL_SCOPE {
                    "Every repo".to_string()
                } else {
                    scope.clone()
                };
                let watched = scope == ALL_SCOPE || repos.iter().any(|repo| repo == &scope);
                json!({
                    "scope": scope,
                    "place": place,
                    "watched": watched,
                    "steps": "Plan and build, Private review, Fix",
                    "text": Self::render_markdown(&rules),
                    "count": rules.len(),
                })
            })
            .collect()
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

    pub fn activity_rows_on(conn: &Db, repos: &[Repo]) -> Vec<Value> {
        Self::activity_rows_on_typed(conn, repos)
            .into_iter()
            .map(|row| serde_json::to_value(row).unwrap_or(Value::Null))
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/learned.rs"]
mod tests;
