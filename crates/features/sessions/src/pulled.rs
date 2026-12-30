use std::path::Path;

use prw_core::git::Git;
use prw_core::log;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::outside::{Outside, RULE};
use prw_types::SessionId;
use serde_json::Value;

use crate::record::Record;
use crate::tell::Tell;
use crate::yours::OpenPr;

pub struct Pulled<'a> {
    pub folder: &'a str,
    pub session: &'a str,
    pub git: &'a dyn Git,
}

impl Pulled<'_> {
    fn has(&self, sha: &str) -> bool {
        self.git.is_ancestor(Path::new(self.folder), sha, "HEAD")
    }

    fn stays_silent(&self, conn: &Db, key: &str) -> bool {
        Tell::of(self.session, key)
            .stopped(conn)
            .unwrap_or_else(|why| {
                log::action(&format!(
                    "{key}: {} was not told to pull: its notes could not be read: {why}",
                    self.session
                ));
                true
            })
    }

    pub fn note(&self, conn: &mut Db, prs: &[OpenPr]) -> String {
        let session = self.session;
        let Some(branch) = self.git.current_branch(Path::new(self.folder)) else {
            return String::new();
        };
        let Some(pr) = prs.iter().find(|pr| pr.mine && pr.branch == branch) else {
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
        let holder = own
            .parse::<SessionId>()
            .ok()
            .and_then(|id| Record::get(conn, &id).ok().flatten());
        let is_holder = own == session
            || holder.is_some_and(|one| {
                one.conversation
                    .as_ref()
                    .is_some_and(|conv| conv.as_str() == session)
            });
        let told = format!("pulled:{session}:{}@{sha}", pr.key);
        if own.is_empty()
            || is_holder
            || sha.is_empty()
            || sha != pr.head
            || self.has(sha)
            || keep::Keep::on(conn)
                .serve_get(&told)
                .ok()
                .flatten()
                .is_some()
            || self.stays_silent(conn, &pr.key)
            || keep::Keep::on(conn).serve_put(&told, "1").is_err()
        {
            return String::new();
        }
        format!(
            "PR Watch pushed {} on {}: pull before you work. Its own session folded the fixes of {} #{} into the PR's commit, so your copy is behind.\n{RULE}\n",
            &sha[..sha.len().min(7)],
            Outside::wrap("PR branch", None, &branch),
            pr.repo,
            pr.number
        )
    }
}

#[cfg(test)]
#[path = "tests/pulled.rs"]
mod tests;
