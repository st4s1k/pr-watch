use prw_core::config::Settings;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use crate::carry::Carry;
use crate::lease::Sent;
use crate::local::Local;
use crate::note::PushNote;
use crate::post::Post;
use crate::reword::Reword;
use crate::settleword::{SessionsHear, SettleWord};
use crate::yourcall::YourCall;
use crate::Error;
use prw_core::git::{said, Git};
use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_pr::engine::{Answer, Ctx};
use prw_pr::item::ItemEvent;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::picture::{Picture, Thread};
use prw_pr::request::PullRequest;
use prw_pr::treeread::TreeRead;
use prw_store::keep::{self, SayEvent, SayMove};
use prw_store::pushoutcome::PushOutcome;
use prw_types::failure::{refused, usage, Failure};
use prw_types::settings::Repo;

pub struct Push<'a> {
    pub(crate) git: &'a dyn Git,
    pub(crate) branches: &'a dyn GitHost,
    pub(crate) post: Post<'a>,
    pub(crate) sessions: &'a dyn Sessions,
    pub(crate) programs: &'a dyn Programs,
    pub(crate) jira: Option<&'a dyn TicketBoard>,
}

pub const REBASED_FROM: &str = "rebased-from";

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Pushed,
    LeaseLost,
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

    fn reason(&self) -> Option<&str> {
        match self {
            Outcome::Refused(words) => Some(words),
            Outcome::Pushed | Outcome::LeaseLost => None,
        }
    }
}

pub const HOLD: &str = "pushhold";

pub const LOST: &str = "pushlost";

impl<'a> Push<'a> {
    pub fn of(
        git: &'a dyn Git,
        writes: &'a dyn GitHost,
        reads: &'a dyn GitHost,
        branches: &'a dyn GitHost,
        sessions: &'a dyn Sessions,
        programs: &'a dyn Programs,
        jira: Option<&'a dyn TicketBoard>,
    ) -> Push<'a> {
        Push {
            git,
            branches,
            post: Post::of(writes, reads),
            sessions,
            programs,
            jira,
        }
    }

    #[must_use]
    pub fn with_account(mut self, account: Option<&'a dyn GitHost>) -> Self {
        self.post = self.post.with_account(account);
        self
    }

    pub fn held(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
    ) -> Result<Option<String>, Failure> {
        let pr_key: PrKey = key.parse()?;
        let name = pr_key.repo();
        let Some(staged) = keep::Keep::on(ctx.conn).staged(key)? else {
            return Ok(None);
        };
        let repo = pr_key
            .repo_name()
            .and_then(|repo| Settings::of(state_dir).repo_with_login(&repo, self.post.account))
            .ok_or_else(|| refused(format!("{name} is not a watched repo")))?;
        let branch = ctx.picture(key)?.branch;
        let staged_head = staged
            .head
            .as_ref()
            .map_or("", prw_types::CommitSha::as_str);
        let staged_read = staged
            .read
            .as_ref()
            .map_or("", prw_types::CommitSha::as_str);
        let why = Local::problem(
            self.git,
            &repo,
            Path::new(&staged.folder),
            &branch,
            [staged_head, staged_read],
        );
        match &why {
            Some(text) => keep::Keep::on(ctx.conn).note_put(HOLD, key, text)?,
            None => keep::Keep::on(ctx.conn).note_del(HOLD, key)?,
        }
        Ok(why)
    }

    pub fn run(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        job: &str,
    ) -> Result<(Outcome, Answer), Failure> {
        let pr_key: PrKey = key.parse()?;
        let name = pr_key.repo();
        let repo = pr_key
            .repo_name()
            .and_then(|repo| Settings::of(state_dir).repo_with_login(&repo, self.post.account))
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
                let git = self.git;
                let ids = Self::staged_ids(ctx, key)?;
                let message = Reword(key).kept(ctx)?;
                let outcome = self
                    .fold_and_push(&staged, &branch, message)
                    .map_err(|why| {
                        log::action(&format!("{key}: push failed: {why}"));
                        usage(format!(
                            "{key}: the push failed, the next check tries again: {why}"
                        ))
                    })?;
                let pushed = (outcome == Outcome::Pushed)
                    .then(|| git.head(Path::new(&staged.folder)))
                    .and_then(Result::ok);
                let why = match &outcome {
                    Outcome::LeaseLost => {
                        "someone pushed to the branch meanwhile; the fixes are unstaged"
                    }
                    Outcome::Pushed | Outcome::Refused(_) => outcome.reason().unwrap_or_default(),
                };
                let head = pushed
                    .as_ref()
                    .map_or_else(String::new, ToString::to_string);
                Self::keep_outcome(ctx, key, outcome.word(), why, head);
                if let Some(head) = &pushed {
                    let staged_head = staged
                        .head
                        .as_ref()
                        .map_or("", prw_types::CommitSha::as_str);
                    let staged_read = staged
                        .read
                        .as_ref()
                        .map_or("", prw_types::CommitSha::as_str);
                    let head_str = head.as_str();
                    Picture::moved(ctx, key, head, staged.read != staged.head)?;
                    if staged.read != staged.head {
                        Carry::after_push(
                            ctx,
                            git,
                            Path::new(&staged.folder),
                            key,
                            &picture.base,
                            head_str,
                        );
                    }
                    Self::record(ctx, key, head_str, &ids)?;
                    keep::Keep::on(ctx.conn).note_put(REBASED_FROM, key, staged_read)?;
                    if Local::follow(git, &repo, &branch, staged_head, head) {
                        log::action(&format!(
                            "{key}: your local branch {branch} moved to the pushed head"
                        ));
                    }
                }
                self.end(ctx, &repo, key, job, &outcome)?;
                if outcome == Outcome::LeaseLost {
                    let staged_read = staged
                        .read
                        .as_ref()
                        .map_or("", prw_types::CommitSha::as_str);
                    keep::Keep::on(ctx.conn).note_put(LOST, key, staged_read)?;
                    TreeRead::forget(ctx, key)?;
                }
                if let Some(head) = &pushed {
                    let staged_read = staged
                        .read
                        .as_ref()
                        .map_or("", prw_types::CommitSha::as_str);
                    TreeRead::after_push(
                        ctx,
                        git,
                        Path::new(&staged.folder),
                        key,
                        staged_read,
                        head.as_str(),
                        job,
                    );
                    SettleWord {
                        hears: &SessionsHear::of(
                            state_dir,
                            self.sessions,
                            self.programs,
                            self.jira,
                            self.git,
                        ),
                    }
                    .after_push(ctx.conn, key, head.as_str(), &ids);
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
                .send(ctx, self.git, self.branches)?
            }
            Outcome::Pushed | Outcome::LeaseLost => {
                PullRequest::done_because(ctx, key, outcome.word(), job, outcome.reason())?
            }
        };
        Ok((outcome, answer))
    }

    pub(crate) fn keep_outcome(ctx: &Ctx, key: &str, word: &str, why: &str, head: String) {
        let outcome = PushOutcome {
            at: ctx.now,
            word: word.into(),
            why: why.into(),
            head,
        };
        if let Err(failed) = outcome.put(ctx.conn, key) {
            log::action(&format!(
                "{key}: the push outcome is not kept: {}",
                failed.line
            ));
        }
    }

    fn staged_ids(ctx: &Ctx, key: &str) -> Result<Vec<String>, Failure> {
        Ok(ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "staged")
            .map(|row| row.item)
            .collect())
    }

    fn record(ctx: &mut Ctx, key: &str, head: &str, ids: &[String]) -> Result<(), Failure> {
        let own = prw_sessions::tell::Tell::holder(ctx.conn, key)
            .map_or_else(String::new, |one| one.id.to_string());
        let note = serde_json::json!({"sha": head, "ids": ids, "own": own}).to_string();
        keep::Keep::on(ctx.conn).note_put("pushed", key, &note)
    }

    fn fold_and_push(
        &self,
        staged: &keep::Staged,
        branch: &str,
        message: Option<String>,
    ) -> Result<Outcome, Error> {
        let folder = Path::new(&staged.folder);
        let broken = |why| Error::Git(said(why));
        let reworded = match &message {
            Some(text) => self.git.message(folder, "HEAD").map_err(broken)? != *text,
            None => false,
        };
        if self.git.staged(folder) || reworded {
            self.git.amend(folder, message).map_err(broken)?;
        }
        let Some(read) = &staged.read else {
            return Err(Error::Refused("staged read head is missing".into()));
        };
        Ok(match Sent::send(self.git, folder, branch, read)? {
            Sent::Pushed => Outcome::Pushed,
            Sent::Lost => Outcome::LeaseLost,
            Sent::Refused(words) => Outcome::Refused(words),
        })
    }

    fn end(
        &self,
        ctx: &mut Ctx,
        repo: &Repo,
        key: &str,
        job: &str,
        outcome: &Outcome,
    ) -> Result<(), Failure> {
        let event = match outcome {
            Outcome::Pushed => ItemEvent::Push,
            Outcome::LeaseLost => ItemEvent::Unstage,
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
        match outcome {
            Outcome::Pushed => {
                let carried = SayMove {
                    event: SayEvent::Due,
                    who: Who::App,
                    why: "the push carried it",
                };
                keep::Replies::on(ctx.conn).move_written(ctx.reg, key, &carried, ctx.now)?;
            }
            Outcome::LeaseLost => {
                let written = keep::Replies::on(ctx.conn).written(key)?;
                let lost = SayMove {
                    event: SayEvent::Drop,
                    who: Who::App,
                    why: "the push lost its lease",
                };
                keep::Replies::on(ctx.conn).move_written(ctx.reg, key, &lost, ctx.now)?;
                Self::reopen_dropped_comments(ctx, key, &written)?;
            }
            Outcome::Refused(_) => {}
        }
        keep::Keep::on(ctx.conn).clear_staged(key)?;
        keep::Keep::on(ctx.conn).note_del(HOLD, key)?;
        if *outcome == Outcome::Pushed {
            Reword(key).forget(ctx)?;
            PushNote { post: self.post }.post_kept(ctx, repo, key);
            self.post.due(ctx, repo, key);
        }
        Ok(())
    }

    fn reopen_dropped_comments(
        ctx: &mut Ctx,
        key: &str,
        written: &[keep::Reply],
    ) -> Result<(), Failure> {
        for reply in written {
            let note = format!("{key}/{}", reply.thread);
            let mark = keep::Keep::on(ctx.conn)
                .note_get(Thread::SAID_FOR, &note)?
                .unwrap_or_else(|| reply.thread.clone());
            PrItem::of(key, &reply.thread).clear_said(ctx.conn)?;
            Thread::clear_said_for(ctx.conn, key, &reply.thread)?;
            keep::Keep::on(ctx.conn).note_del(Thread::READ, &format!("{key}/{mark}"))?;
        }
        if !written.is_empty() {
            if let Some(session) = prw_sessions::tell::Tell::holder(ctx.conn, key) {
                prw_sessions::tell::Tell::of(session.id.as_str(), key).forget_told(ctx.conn)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/push.rs"]
mod tests;
