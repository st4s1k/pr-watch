//! A session that takes a PR (`prw claim`) keeps Auto-fix from starting one; `prw unclaim` gives it back. A claim lasts
//! while the PR is in Fixing.
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::store::Connection;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;

const KIND: &str = "claim";

/// The claims on PRs.
pub struct Claim;

impl Claim {
    /// Who holds the claim of `key`, if anyone.
    pub fn held(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
        keep::note_get(conn, KIND, key)
    }

    /// `prw claim`: this session (the one that runs the word, else a terminal) takes the PR.
    pub fn take(ctx: &mut Ctx, pr: &PrKey) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let who = std::env::var("PR_WATCH_BACKGROUND").unwrap_or_else(|_| "a terminal".into());
        if let Some(other) = Self::held(ctx.conn, &key)?.filter(|other| *other != who) {
            return Err(refused(format!("{key} is claimed by {other}")));
        }
        keep::note_put(ctx.conn, KIND, &key, &who)?;
        Ok(format!("{key}: claimed by {who}\n"))
    }

    /// `prw unclaim`
    pub fn give_back(ctx: &mut Ctx, pr: &PrKey) -> Result<String, Failure> {
        let key = pr.to_string();
        keep::note_del(ctx.conn, KIND, &key)?;
        Ok(format!("{key}: not claimed\n"))
    }

    /// Claims of PRs that left Fixing go.
    pub fn clear_left(ctx: &mut Ctx, fixing: &[String]) -> Result<(), Failure> {
        for (key, _) in keep::notes(ctx.conn, KIND)? {
            if !fixing.contains(&key) {
                keep::note_del(ctx.conn, KIND, &key)?;
            }
        }
        Ok(())
    }
}
