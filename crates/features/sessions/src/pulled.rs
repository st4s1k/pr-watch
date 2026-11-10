//! After PR Watch pushed a PR's fixes (the push folded them into the PR's one commit and force-pushed it), a Claude of
//! yours on the PR's branch whose checkout lacks that push hears once, at its prompt: "pull before you work". A copy
//! made before the push is behind, and work on it would land on the old commit. The session that held the PR for the
//! push hears nothing, nor one whose checkout has the push (pulled, or more on top of it), nor one you stopped telling
//! the PR's work; once the PR's head moves on (a later push), nobody does.
use std::process::Command;

use prw_cards::Card;
use prw_core::{keep, store::Connection};
use serde_json::Value;

use crate::record;
use crate::tell;

/// Whether the checkout in `folder` has the commit `sha` in its history.
#[allow(clippy::disallowed_methods)] // stray: no owner item yet
fn has(folder: &str, sha: &str) -> bool {
    Command::new("git")
        .args(["-C", folder, "merge-base", "--is-ancestor", sha, "HEAD"])
        .output()
        .is_ok_and(|run| run.status.success())
}

#[allow(clippy::disallowed_methods)] // stray: no owner item yet
fn branch(folder: &str) -> String {
    Command::new("git")
        .args(["-C", folder, "symbolic-ref", "--short", "-q", "HEAD"])
        .output()
        .map(|run| String::from_utf8_lossy(&run.stdout).trim().to_string())
        .unwrap_or_default()
}

/// The note for the Claude `session` in `folder` (a checkout of a PR's branch), or "": said once per push to each
/// session.
pub fn note(conn: &mut Connection, cards: &[Card], (folder, session): (&str, &str)) -> String {
    let branch = branch(folder);
    let Some(card) = cards.iter().find(|card| {
        card.open() && card.pic.mine && !branch.is_empty() && card.pic.branch == branch
    }) else {
        return String::new();
    };
    let pushed: Value = keep::note_get(conn, "pushed", &card.key)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let (sha, own) = (
        pushed["sha"].as_str().unwrap_or(""),
        pushed["own"].as_str().unwrap_or(""),
    );
    // the holder's id, and the Claude id the hook gives for it
    let holder = record::get(conn, own).ok().flatten();
    let is_holder = own == session || holder.is_some_and(|one| one.claude == session);
    let told = format!("pulled:{session}:{}@{sha}", card.key);
    if own.is_empty()
        || is_holder
        || sha.is_empty()
        || sha != card.pic.head
        || tell::stopped(conn, &card.key, session)
        || has(folder, sha)
        || keep::serve_get(conn, &told).ok().flatten().is_some()
        || keep::serve_put(conn, &told, "1").is_err()
    {
        return String::new();
    }
    format!(
        "PR Watch pushed {} on {}: pull before you work. Its own session folded the fixes of {} #{} into the PR's commit, so your copy is behind.\n",
        &sha[..sha.len().min(7)],
        branch,
        card.repo,
        card.number
    )
}
