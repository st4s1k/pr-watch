use std::path::PathBuf;

use prw_core::git::Git;
use prw_core::session::Kind;
use prw_pr::engine::Ctx;
use prw_pr::lane::CtxLane;
use prw_pr::reread::World;
use prw_sessions::record::Record;
use prw_store::checkouts::Checkouts;
use prw_store::claimed;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::CommitSha;

use crate::checkout::Checkout;

struct WorldDb {
    owner_alive: bool,
    owner_began: bool,
    in_folder: Option<String>,
    folder: PathBuf,
    head: Option<CommitSha>,
}

pub struct WorldOf<'a> {
    pub pr: &'a PrKey,
    pub git: &'a dyn Git,
    pub checkouts: Checkouts<'a>,
}

impl WorldOf<'_> {
    fn tickets_of(ctx: &Ctx, ticket: Option<prw_types::TicketKey>) -> Vec<prw_types::TicketKey> {
        let Some(ticket) = ticket else {
            return Vec::new();
        };
        let story = claimed::Claims(ctx.conn).story_of(&ticket);
        [Some(ticket), story].into_iter().flatten().collect()
    }

    fn works(
        one: &Record,
        owner: Option<Kind>,
        key: &str,
        tickets: &[prw_types::TicketKey],
    ) -> bool {
        match owner {
            Some(Kind::Build) => {
                one.kind == Kind::Build
                    && matches!(&one.key, prw_sessions::SessionKey::Ticket(t) if tickets.contains(t))
            }
            Some(kind) => one.kind == kind && one.pr == key,
            None => false,
        }
    }

    fn began_for(one: &Record, since: i64) -> bool {
        one.kind == Kind::Build || one.began >= since
    }

    fn read_db(ctx: &Ctx, pr: &PrKey, owner: Option<Kind>, since: i64) -> Result<WorldDb, Failure> {
        let key = pr.to_string();
        let picture = ctx.picture(&key)?;
        let tickets = Self::tickets_of(ctx, picture.ticket);
        let of_owner = |one: &&Record| Self::works(one, owner, &key, &tickets);
        let folder = ctx.state_dir.pr_worktree(pr);
        let head = picture.head;
        Ok(WorldDb {
            owner_alive: Record::live(ctx.conn)
                .map_err(|why| Failure {
                    code: 1,
                    ..Failure::from(why)
                })?
                .iter()
                .any(|one| of_owner(&one)),
            owner_began: !Record::all_that(
                ctx.conn,
                |one| of_owner(&one) && Self::began_for(one, since),
                |row| !row.ended || row.may_be_of(&key, &tickets),
            )
            .map_err(|why| Failure {
                code: 1,
                ..Failure::from(why)
            })?
            .is_empty(),
            in_folder: Checkout::session_in(ctx, &folder)?
                .filter(|one| !of_owner(&one))
                .map(|one| format!("{} session {}", one.kind.word(), one.id)),
            folder,
            head,
        })
    }

    fn finish(&self, db: WorldDb) -> World {
        let folder = &db.folder;
        World {
            owner_alive: db.owner_alive,
            owner_began: db.owner_began,
            in_folder: db.in_folder,
            stopped_from: folder
                .exists()
                .then(|| self.git.rebasing_from(folder))
                .flatten(),
            folder_head: folder
                .join(".git")
                .exists()
                .then(|| self.git.head(folder).ok())
                .flatten()
                .map(|sha| sha.to_string()),
            unsaved: self
                .checkouts
                .leftovers(
                    self.pr,
                    db.head.as_ref(),
                    prw_store::checkouts::Leftovers::OffHead,
                )
                .len(),
        }
    }

    pub fn read(&self, ctx: &Ctx, owner: Option<Kind>, since: i64) -> Result<World, Failure> {
        Self::read_db(ctx, self.pr, owner, since).map(|db| self.finish(db))
    }

    pub fn read_in(
        &self,
        lane: &impl CtxLane,
        owner: Option<Kind>,
        since: i64,
    ) -> Result<World, Failure> {
        let db = lane.read(|ctx| Self::read_db(ctx, self.pr, owner, since))??;
        Ok(self.finish(db))
    }
}

#[cfg(test)]
#[path = "tests/world.rs"]
mod tests;
