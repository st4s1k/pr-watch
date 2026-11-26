use std::process::Command;

use prw_core::{keep, store::Connection};
use serde_json::Value;

use crate::record::Record;
use crate::tell::Tell;
use crate::yours::{OpenPr, Yours};

pub struct Pulled<'a> {
    pub folder: &'a str,
    pub session: &'a str,
}

impl Pulled<'_> {
    #[allow(clippy::disallowed_methods)]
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
