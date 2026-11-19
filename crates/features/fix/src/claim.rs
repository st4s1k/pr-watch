//! A session that takes a PR (`prw claim`) keeps PR Watch's own sessions off it, in every stage; `prw unclaim` gives it
//! back. A claim lasts until `prw unclaim`, until the PR closes or merges, or until the claiming session ends.
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::store::Connection;
use prw_core::wire::{refused, usage, Failure};
use prw_pr::autofix::{CLAIMED as KIND, CLAIMED_SESSION as SESSION};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;

/// Who a claim of no session at all is by.
const TERMINAL: &str = "a terminal";

/// The claims on PRs.
pub struct Claim;

impl Claim {
    /// Who holds the claim of `key`, if anyone.
    pub fn held(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(KIND, key)
    }

    /// `prw claim`: this session takes the PR: the one PR Watch started that runs the word, else your session that holds
    /// the PR's ticket, else a terminal.
    pub fn take(ctx: &mut Ctx, pr: &PrKey) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let picture = ctx.picture(&key)?;
        let background = std::env::var("PR_WATCH_BACKGROUND").ok();
        let yours = match background {
            Some(_) => None,
            None => {
                Owner::of(&key, &picture.ticket, &picture.branch).holder(ctx.conn, ctx.state_dir)
            }
        };
        let who = background
            .or_else(|| yours.as_ref().map(|one| Owner::called(one).to_string()))
            .unwrap_or_else(|| TERMINAL.into());
        if let Some(other) = Self::held(ctx.conn, &key)?.filter(|other| *other != who) {
            return Err(refused(format!("{key} is claimed by {other}")));
        }
        keep::Keep::on(ctx.conn).note_put(KIND, &key, &who)?;
        match yours {
            Some(one) => keep::Keep::on(ctx.conn).note_put(SESSION, &key, &one.session)?,
            None => keep::Keep::on(ctx.conn).note_del(SESSION, &key)?,
        }
        Ok(format!("{key}: claimed by {who}\n"))
    }

    /// `prw unclaim`
    pub fn give_back(ctx: &mut Ctx, pr: &PrKey) -> Result<String, Failure> {
        let key = pr.to_string();
        Self::drop(ctx.conn, &key)?;
        Ok(format!("{key}: not claimed\n"))
    }

    fn drop(conn: &Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(KIND, key)?;
        keep::Keep::on(conn).note_del(SESSION, key)
    }

    /// The claims of a PR that is not open, or whose session ended, go. A terminal never ends. A session of yours is
    /// kept by its Claude Code id, so a rename keeps its claim and the claim takes the new name.
    pub fn clear_gone(conn: &mut Connection, open: &[String]) -> Result<(), Failure> {
        let ours = Record::all(conn).map_err(usage)?;
        let yours = Listed::yours(&ours);
        for (key, who) in keep::Keep::on(conn).notes(KIND)? {
            let id = keep::Keep::on(conn).note_get(SESSION, &key)?;
            let alive = if who == TERMINAL {
                true
            } else if let Some(id) = id {
                let one = yours.iter().find(|one| one.session == id);
                if let Some(one) = one.filter(|one| Owner::called(one) != who) {
                    keep::Keep::on(conn).note_put(KIND, &key, Owner::called(one))?;
                }
                one.is_some()
            } else {
                match ours.iter().find(|record| record.id == who) {
                    Some(record) => record.state != "ended",
                    None => yours.iter().any(|one| Owner::called(one) == who),
                }
            };
            if !open.contains(&key) || !alive {
                Self::drop(conn, &key)?;
            }
        }
        Ok(())
    }
}
