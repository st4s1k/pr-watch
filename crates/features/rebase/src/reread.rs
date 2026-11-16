//! A PR past its state's limit is read again from the world, once a stay: its sessions and its folder here, GitHub in
//! the picture (`World::reread` decides). It moves when they say another state, and nothing parks. A park a limit
//! wrote before this read is lifted first.
use prw_core::check::Round;
use prw_core::claimed;
use prw_core::config::Settings;
use prw_core::door;
use prw_core::git::Git;
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_core::{checkouts, log};
use prw_pr::engine::{Ctx, PR};
use prw_pr::late::Late;
use prw_pr::pictures::Pictures;
use prw_pr::request::PullRequest;
use prw_pr::reread::{Reread as Said, World};
use prw_push::checkout::Checkout;
use prw_sessions::record::Record;

use crate::unsaved::Worktree;

/// How the line of a park at a limit ended, before a limit read the key again.
const OLD_PARK: &str = " minutes: parked";

/// The read again, as a step of the check.
pub(crate) struct Reread;

impl Reread {
    pub(crate) fn run(round: &mut Round) {
        let keys: Vec<String> = Pictures::found(round.found)
            .iter()
            .map(|picture| picture.key.clone())
            .collect();
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        for key in keys {
            if let Err(why) = Self::each(ctx, state_dir, &key) {
                log::action(&format!(
                    "{}: read again at its limit: {}",
                    PrKey::shown_of(&key),
                    why.line
                ));
            }
        }
    }

    fn each(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<(), Failure> {
        let Some(kept) = door::read(ctx.conn, PR, key)? else {
            return Ok(());
        };
        if kept.parked && !kept.why.ends_with(OLD_PARK) {
            return Ok(());
        }
        if Said::said(ctx.conn, key, kept.since).is_some() {
            return Ok(());
        }
        let Some(def) = ctx.table()?.state(&kept.state).copied() else {
            return Ok(());
        };
        if kept.parked {
            door::ParkedLine {
                tbl: PR,
                key,
                line: &kept.why,
            }
            .unpark(ctx.conn)?;
        }
        let settings = Settings::of(state_dir);
        let late =
            Late::of(ctx.conn, ctx.auto_fix).state(PR, key, kept.since, def, &settings, ctx.now)?;
        if !late.is_some_and(|lived| lived.limit.is_some_and(|limit| limit.rereads())) {
            return Ok(());
        }
        let pr = PullRequest::load(ctx, key)?;
        let pr_key: PrKey = key.parse()?;
        let place = Worktree {
            state_dir,
            pr: &pr_key,
        };
        let found = Self::world(&place, ctx, def.owner.session(), kept.since).reread(&pr, ctx)?;
        let mut line = format!(
            "{}: read again at its limit: {}",
            PrKey::shown_of(key),
            found.words
        );
        if let Some(to) = found.to {
            let why = format!("read again at its limit: {}", found.words);
            let mut moved = pr.enter(ctx, to, Who::App, &why)?;
            PullRequest::take_waiting(ctx, key, &mut moved)?;
            line.push_str(&format!(", moved to {}", ctx.word(to.id())));
        }
        Said::keep(ctx.conn, key, kept.since, &found.words)?;
        log::action(&line);
        Ok(())
    }

    /// The ticket of the PR and its story: a build session is started on the ticket with no PR, so it is found by them.
    fn tickets_of(ctx: &Ctx, key: &str) -> Vec<String> {
        let ticket = ctx
            .picture(key)
            .map(|picture| picture.ticket)
            .unwrap_or_default();
        let story = claimed::story_of(ctx.conn, &ticket);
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

    /// What the PR's sessions and its folder say (a session in the folder that is the owner is no other), for a state kept since `since` that a session of `owner` works.
    fn world(place: &Worktree, ctx: &Ctx, owner: Option<Kind>, since: i64) -> World {
        let key = place.pr.to_string();
        let tickets = Self::tickets_of(ctx, &key);
        let of_owner = |one: &&Record| Self::works(one, owner, &key, &tickets);
        let folder = place.folder();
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
                checkouts::leftovers(git, place.state_dir, place.pr, &head).len()
            }),
        }
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
