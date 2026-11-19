//! What a PR's sessions and its folder say, gathered for the read of a PR (`prw_pr::reread::World`): a PR past its
//! limit is read again, and the app reads once more before it puts a PR in Your call itself (`yourcall`).
use prw_core::checkouts::Checkouts;
use prw_core::claimed;
use prw_core::git::Git;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_pr::engine::Ctx;
use prw_pr::reread::World;
use prw_sessions::record::Record;

use crate::checkout::Checkout;

/// The world of one PR.
pub struct WorldOf<'a>(pub &'a PrKey);

impl WorldOf<'_> {
    /// The ticket of the PR and its story: a build session is started on the ticket with no PR, so it is found by them.
    fn tickets_of(ctx: &Ctx, key: &str) -> Vec<String> {
        let ticket = ctx
            .picture(key)
            .map(|picture| picture.ticket)
            .unwrap_or_default();
        let story = claimed::Claims(ctx.conn).story_of(&ticket);
        [ticket]
            .into_iter()
            .chain(story)
            .filter(|one| !one.is_empty())
            .collect()
    }

    /// Whether `one` is a session of the `owner` kind on the PR `key`: a build session by its ticket, the others by the PR.
    fn works(one: &Record, owner: Option<Kind>, key: &str, tickets: &[String]) -> bool {
        match owner {
            Some(Kind::Build) => one.kind == Kind::Build && tickets.contains(&one.key),
            Some(kind) => one.kind == kind && one.pr == key,
            None => false,
        }
    }

    /// Whether `one` began for the stay kept since `since`. A build session is started on the ticket and not on a state, so
    /// any build session of the ticket counts: one that began and then ended is the watch's, not a session never started.
    fn began_for(one: &Record, since: i64) -> bool {
        one.kind == Kind::Build || one.began >= since
    }

    /// What the PR's sessions and its folder say (a session in the folder that is the owner is no other), for a state
    /// kept since `since` that a session of `owner` works.
    pub fn read(&self, ctx: &Ctx, owner: Option<Kind>, since: i64) -> World {
        let key = self.0.to_string();
        let tickets = Self::tickets_of(ctx, &key);
        let of_owner = |one: &&Record| Self::works(one, owner, &key, &tickets);
        let folder = Checkouts::new(ctx.state_dir).pr_worktree(self.0);
        let git = Git::find().ok();
        let head = ctx
            .picture(&key)
            .map(|picture| picture.head)
            .unwrap_or_default();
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
            stopped_from: git
                .as_ref()
                .filter(|_| folder.exists())
                .and_then(|git| git.rebasing_from(&folder)),
            folder_head: git
                .as_ref()
                .filter(|_| folder.join(".git").exists())
                .and_then(|git| git.run(&folder, &["rev-parse", "HEAD"]).ok()),
            unsaved: git.as_ref().map_or(0, |git| {
                Checkouts::new(ctx.state_dir)
                    .leftovers(git, self.0, &head)
                    .len()
            }),
        }
    }
}

#[cfg(test)]
#[path = "tests/world.rs"]
mod tests;
