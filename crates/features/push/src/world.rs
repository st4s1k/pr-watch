use prw_core::git::Git;
use prw_core::session::Kind;
use prw_pr::engine::Ctx;
use prw_pr::reread::World;
use prw_sessions::record::Record;
use prw_store::checkouts::Checkouts;
use prw_store::claimed;
use prw_types::prkey::PrKey;

use crate::checkout::Checkout;

pub struct WorldOf<'a> {
    pub pr: &'a PrKey,
    pub git: &'a dyn Git,
    pub checkouts: Checkouts<'a>,
}

impl WorldOf<'_> {
    fn tickets_of(ctx: &Ctx, key: &str) -> Vec<prw_types::TicketKey> {
        let Some(ticket) = ctx.picture(key).ok().and_then(|picture| picture.ticket) else {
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

    pub fn read(&self, ctx: &Ctx, owner: Option<Kind>, since: i64) -> World {
        let key = self.pr.to_string();
        let tickets = Self::tickets_of(ctx, &key);
        let of_owner = |one: &&Record| Self::works(one, owner, &key, &tickets);
        let folder = ctx.state_dir.pr_worktree(self.pr);
        let head = ctx.picture(&key).ok().and_then(|picture| picture.head);
        World {
            owner_alive: Record::live(ctx.conn)
                .unwrap_or_default()
                .iter()
                .any(|one| of_owner(&one)),
            owner_began: Record::all(ctx.conn)
                .unwrap_or_default()
                .iter()
                .any(|one| of_owner(&one) && Self::began_for(one, since)),
            in_folder: Checkout::session_in(ctx, &folder)
                .filter(|one| !of_owner(&one))
                .map(|one| format!("{} session {}", one.kind.word(), one.id)),
            stopped_from: folder
                .exists()
                .then(|| self.git.rebasing_from(&folder))
                .flatten(),
            folder_head: folder
                .join(".git")
                .exists()
                .then(|| self.git.head(&folder).ok())
                .flatten()
                .map(|sha| sha.to_string()),
            unsaved: self
                .checkouts
                .leftovers(
                    self.pr,
                    head.as_ref(),
                    prw_store::checkouts::Leftovers::OffHead,
                )
                .len(),
        }
    }
}

#[cfg(test)]
#[path = "tests/world.rs"]
mod tests;
