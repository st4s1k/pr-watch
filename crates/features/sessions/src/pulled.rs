//! After PR Watch pushed a PR's fixes (the push folded them into the PR's one commit and force-pushed it), a Claude of
//! yours on the PR's branch whose checkout lacks that push hears once, at its prompt: "pull before you work". A copy
//! made before the push is behind, and work on it would land on the old commit. The session that held the PR for the
//! push hears nothing, nor one whose checkout has the push (pulled, or more on top of it), nor one you stopped telling
//! the PR's work; once the PR's head moves on (a later push), nobody does.
use std::process::Command;

use prw_core::{keep, store::Connection};
use serde_json::Value;

use crate::record::Record;
use crate::tell::Tell;
use crate::yours::{OpenPr, Yours};

/// The Claude `session` in `folder`, a checkout of a PR's branch.
pub struct Pulled<'a> {
    pub folder: &'a str,
    pub session: &'a str,
}

impl Pulled<'_> {
    /// Whether the checkout in `folder` has the commit `sha` in its history.
    #[allow(clippy::disallowed_methods)] // stray: no owner item yet
    fn has(&self, sha: &str) -> bool {
        Command::new("git")
            .args([
                "-C",
                self.folder,
                "merge-base",
                "--is-ancestor",
                sha,
                "HEAD",
            ])
            .output()
            .is_ok_and(|run| run.status.success())
    }

    /// The note for the Claude `session` in `folder` (a checkout of a PR's branch), or "": said once per push to each
    /// session.
    pub fn note(&self, conn: &mut Connection, prs: &[OpenPr]) -> String {
        let session = self.session;
        let branch = Yours::git(self.folder, &["symbolic-ref", "--short", "-q", "HEAD"]);
        let Some(pr) = prs
            .iter()
            .find(|pr| pr.mine && !branch.is_empty() && pr.branch == branch)
        else {
            return String::new();
        };
        let pushed: Value = keep::Keep::on(conn)
            .note_get("pushed", &pr.key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let (sha, own) = (
            pushed["sha"].as_str().unwrap_or(""),
            pushed["own"].as_str().unwrap_or(""),
        );
        // the holder's id, and the Claude id the hook gives for it
        let holder = Record::get(conn, own).ok().flatten();
        let is_holder = own == session || holder.is_some_and(|one| one.claude == session);
        let told = format!("pulled:{session}:{}@{sha}", pr.key);
        if own.is_empty()
            || is_holder
            || sha.is_empty()
            || sha != pr.head
            || Tell::of(session, &pr.key).stopped(conn)
            || self.has(sha)
            || keep::Keep::on(conn)
                .serve_get(&told)
                .ok()
                .flatten()
                .is_some()
            || keep::Keep::on(conn).serve_put(&told, "1").is_err()
        {
            return String::new();
        }
        format!(
            "PR Watch pushed {} on {}: pull before you work. Its own session folded the fixes of {} #{} into the PR's commit, so your copy is behind.\n",
            &sha[..sha.len().min(7)],
            branch,
            pr.repo,
            pr.number
        )
    }
}
