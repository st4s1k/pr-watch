//! The push job: fold the staged fixes into the PR's one commit (its message kept), push with a lease on the head its
//! owner read, post the replies, move the items, and end the job with its outcome.
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use std::path::Path;

use prw_core::git::{said, Git};
use prw_core::settings::Repo;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{keep, log};
use prw_pr::engine::{Answer, Ctx};
use prw_pr::item::ItemEvent;
use prw_pr::items::PrItem;
use prw_pr::picture::Picture;
use prw_sessions::tell::Tell;

use crate::carry::Carry;
use crate::lease::Sent;
use crate::local::Local;
use crate::note::PushNote;
use crate::post::Post;
use crate::treeread::TreeRead;
use crate::yourcall::YourCall;
use crate::Error;
use prw_pr::items::ItemRow;
use prw_pr::request::PullRequest;

/// The push job: held back, run, and what it leaves behind.
pub struct Push;

/// The note that keeps the head a push replaced (key: the PR): a PR built on it is moved `--onto` the new head from it.
pub const REBASED_FROM: &str = "rebased-from";

/// How a push ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Pushed,
    LeaseLost,
    /// The remote refused the push: git's words. The staged row stays; the PR is your call.
    Refused(String),
}

impl Outcome {
    pub fn word(&self) -> &'static str {
        match self {
            Outcome::Pushed => "pushed",
            Outcome::LeaseLost => "lease_lost",
            Outcome::Refused(_) => "push_refused",
        }
    }

    /// Why the PR is your call: git's words of a refused push.
    fn reason(&self) -> Option<&str> {
        match self {
            Outcome::Refused(words) => Some(words),
            Outcome::Pushed | Outcome::LeaseLost => None,
        }
    }
}

/// The note of why a staged push waits (key: the PR): the card shows it.
pub const HOLD: &str = "pushhold";

/// The note that a push lost its lease (key: the PR): the head it read. The card says "not pushed: pushed meanwhile"
/// until the next check reads a head other than that one.
pub const LOST: &str = "pushlost";

// The word to the session that holds the PR once its fixes are pushed: what PR Watch did, and what is left for the
// session. PR Watch never resolves a thread: the session settles them itself.
/// The rule of the pr-fix skill for the threads after a push.
const SETTLE: &str = "resolve the threads that are fixed with `prw resolve`, and keep open, with a reply saying why, the ones you disagree with or that wait on something";

impl Push {
    /// Why the staged fixes of `key` are not pushed yet: your own checkout forbids it (local.rs). The reason is kept for
    /// the card; a push that may go clears it. None: nothing is staged, or nothing holds it.
    pub fn held(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<Option<String>, Failure> {
        let pr_key: PrKey = key.parse()?;
        let name = pr_key.repo();
        let Some(staged) = keep::Keep::on(ctx.conn).staged(key)? else {
            return Ok(None);
        };
        let repo = Settings::of(state_dir)
            .repo(name)
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        let branch = ctx.picture(key)?.branch;
        let git = Git::find().map_err(usage)?;
        let why = Local::problem(
            &git,
            &repo,
            Path::new(&staged.folder),
            &branch,
            [&staged.head, &staged.read],
        );
        match &why {
            Some(text) => keep::Keep::on(ctx.conn).note_put(HOLD, key, text)?,
            None => keep::Keep::on(ctx.conn).note_del(HOLD, key)?,
        }
        Ok(why)
    }

    /// Run the push job `job` of `key` and end it: (how it ended, the done's answer).
    pub fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        job: &str,
    ) -> Result<(Outcome, Answer), Failure> {
        let pr_key: PrKey = key.parse()?;
        let name = pr_key.repo();
        let repo = Settings::of(state_dir)
            .repo(name)
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        let outcome = match keep::Keep::on(ctx.conn).staged(key)? {
            Some(staged) => {
                let picture = ctx.picture(key)?;
                let branch = picture.branch;
                if branch.is_empty() {
                    return Err(refused(format!(
                        "{key} has no branch kept: nothing to push to"
                    )));
                }
                let git = Git::find().map_err(usage)?;
                let ids = Self::staged_ids(ctx, key)?;
                let outcome = Self::fold_and_push(&git, &staged, &branch).map_err(|why| {
                    log::action(&format!("{key}: push failed: {why}"));
                    usage(format!(
                        "{key}: the push failed, the next check tries again: {why}"
                    ))
                })?;
                let pushed = (outcome == Outcome::Pushed)
                    .then(|| git.run(Path::new(&staged.folder), &["rev-parse", "HEAD"]))
                    .and_then(Result::ok);
                if let Some(head) = &pushed {
                    // a rebased branch's push is level with its base: its lease was on another head than the one it grew from
                    Picture::moved(ctx, key, head, staged.read != staged.head)?;
                    if staged.read != staged.head {
                        Carry::after_push(
                            ctx,
                            &git,
                            Path::new(&staged.folder),
                            key,
                            &picture.base,
                            head,
                        );
                    }
                    Self::record(ctx, key, head, &ids)?;
                    keep::Keep::on(ctx.conn).note_put(REBASED_FROM, key, &staged.read)?;
                    if Local::follow(&git, &repo, &branch, &staged.head, head) {
                        log::action(&format!(
                            "{key}: your local branch {branch} moved to the pushed head"
                        ));
                    }
                }
                Self::end(ctx, &repo, key, job, &outcome)?;
                if outcome == Outcome::LeaseLost {
                    keep::Keep::on(ctx.conn).note_put(LOST, key, &staged.read)?;
                    TreeRead::forget(ctx, key)?;
                }
                if let Some(head) = &pushed {
                    TreeRead::after_push(
                        ctx,
                        &git,
                        Path::new(&staged.folder),
                        key,
                        &staged.read,
                        head,
                        job,
                    );
                    Self::tell_pushed(ctx, state_dir, key, head, &ids);
                }
                outcome
            }
            None => Outcome::Pushed,
        };
        let answer = match &outcome {
            Outcome::Refused(words) => {
                log::action(&format!("{key}: the push is refused: {words}"));
                YourCall {
                    key,
                    job,
                    word: outcome.word(),
                    because: words,
                    moves: false,
                }
                .send(ctx)?
            }
            Outcome::Pushed | Outcome::LeaseLost => {
                PullRequest::done_because(ctx, key, outcome.word(), job, outcome.reason())?
            }
        };
        Ok((outcome, answer))
    }

    /// The ids of the items the staged fixes are for.
    fn staged_ids(ctx: &Ctx, key: &str) -> Result<Vec<String>, Failure> {
        Ok(ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "staged")
            .map(|row| row.item)
            .collect())
    }

    /// The push the card's Push step lists: the head it made and the items it fixed (the note `pushed`, key: the PR).
    fn record(ctx: &mut Ctx, key: &str, head: &str, ids: &[String]) -> Result<(), Failure> {
        // `own`: the session that held the PR for this push; a copy of yours made before it hears of it (sessions/pulled.rs)
        let own =
            prw_sessions::tell::Tell::holder(ctx.conn, key).map_or_else(String::new, |one| one.id);
        let note = serde_json::json!({"sha": head, "ids": ids, "own": own}).to_string();
        keep::Keep::on(ctx.conn).note_put("pushed", key, &note)
    }

    /// The staged fixes become the PR's commit, and go up with a lease on the head that was read.
    fn fold_and_push(git: &Git, staged: &keep::Staged, branch: &str) -> Result<Outcome, Error> {
        let folder = Path::new(&staged.folder);
        let broken = |why| Error::Git(said(why));
        let nothing_staged = git.run(folder, &["diff", "--cached", "--quiet"]).is_ok();
        if !nothing_staged {
            git.run(folder, &["commit", "--amend", "--no-edit", "--quiet"])
                .map_err(broken)?;
        }
        Ok(match Sent::send(git, folder, branch, &staged.read)? {
            Sent::Pushed => Outcome::Pushed,
            Sent::Lost => Outcome::LeaseLost,
            Sent::Refused(words) => Outcome::Refused(words),
        })
    }

    /// What a push leaves behind: pushed, the items go to Pushed and the note and the replies are posted; lost, the items
    /// are open again and the replies, which told of fixes that did not go up, are dropped; the note stays for the push
    /// that lands.
    fn end(
        ctx: &mut Ctx,
        repo: &Repo,
        key: &str,
        job: &str,
        outcome: &Outcome,
    ) -> Result<(), Failure> {
        let event = match outcome {
            Outcome::Pushed => ItemEvent::Push,
            Outcome::LeaseLost => ItemEvent::Unstage,
            // a refused push ends nothing: the staged rows and the replies stay
            Outcome::Refused(_) => return Ok(()),
        };
        for row in ItemRow::list(ctx, key)?
            .iter()
            .filter(|row| row.state == "staged")
        {
            let moved = PrItem::of(key, &row.item).advance(ctx, event, Who::App, job);
            if let Err(why) = moved {
                log::action(&format!("{key}: item {} stays: {}", row.item, why.line));
            }
        }
        keep::Keep::on(ctx.conn).clear_staged(key)?;
        keep::Keep::on(ctx.conn).note_del(HOLD, key)?;
        match outcome {
            Outcome::Pushed => {
                PushNote::post_kept(ctx, repo, key);
                keep::Replies::on(ctx.conn).all_due(key)?;
                Post::due(ctx, repo, key);
            }
            Outcome::LeaseLost => keep::Replies::on(ctx.conn).drop_written(key)?,
            Outcome::Refused(_) => {}
        }
        Ok(())
    }

    /// The text: the push, the items it fixed, and the threads to settle.
    fn pushed_text(key: &PrKey, head: &str, ids: &[String]) -> String {
        let (repo, number) = (key.repo(), key.number());
        let fixes = if ids.is_empty() {
            String::new()
        } else {
            format!(", which fixes {}", ids.join(", "))
        };
        format!(
            "PR Watch pushed {}{fixes}, and posted your replies. Now {SETTLE}. `prw threads {repo} {number}` lists them with their ids.",
            head.get(..7).unwrap_or(head)
        )
    }

    /// Tell the session that holds the PR, if one does, that its fixes are pushed. A word that did not arrive is only logged.
    fn tell_pushed(ctx: &Ctx, state_dir: &StateDir, key: &str, head: &str, ids: &[String]) {
        let (Some(session), Ok(named)) = (Tell::holder(ctx.conn, key), key.parse::<PrKey>()) else {
            return;
        };
        if let Err(why) = Tell::send(state_dir, &session, &Self::pushed_text(&named, head, ids)) {
            log::action(&format!(
                "{key}: the session {} was not told of the push: {why}",
                session.id
            ));
        }
    }
}
