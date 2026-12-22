use prw_core::git::Git;
use prw_pr::autofix::{CLAIMED as KIND, CLAIMED_SESSION as SESSION};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::listed::Listed;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;

const TERMINAL: &str = "a terminal";

pub struct Claim;

impl Claim {
    pub fn held(conn: &Db, key: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(conn).note_get(KIND, key)
    }

    pub fn take(ctx: &mut Ctx, pr: &PrKey, git: Option<&dyn Git>) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let picture = ctx.picture(&key)?;
        let background = std::env::var("PR_WATCH_BACKGROUND").ok();
        let yours = match background {
            Some(_) => None,
            None => Owner::of(&key, picture.ticket.as_ref(), &picture.branch, git)
                .holder(ctx.conn, ctx.state_dir)?,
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

    pub fn give_back(ctx: &mut Ctx, pr: &PrKey) -> Result<String, Failure> {
        let key = pr.to_string();
        Self::drop(ctx.conn, &key)?;
        Ok(format!("{key}: not claimed\n"))
    }

    fn drop(conn: &Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(KIND, key)?;
        keep::Keep::on(conn).note_del(SESSION, key)
    }

    pub fn clear_gone(conn: &mut Db, open: &[String]) -> Result<(), Failure> {
        let ours = Record::all_but_lost(conn).map_err(usage)?;
        let yours = Listed::yours(&ours.read);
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
                match ours.read.iter().find(|record| record.id.as_str() == who) {
                    Some(record) => record.state != "ended",
                    None => {
                        ours.lost.iter().all(|row| row.id != who)
                            && yours.iter().any(|one| Owner::called(one) == who)
                    }
                }
            };
            if !open.contains(&key) || !alive {
                if !alive && open.contains(&key) {
                    prw_core::log::action(&format!("{key}: cleared stale claim by {who}"));
                }
                Self::drop(conn, &key)?;
            }
        }
        Ok(())
    }
}
