use std::cell::OnceCell;

use prw_core::config::Settings;
use prw_core::git::said;
use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::items::SAID;
use prw_pr::picture::{Picture, Thread};
use prw_pr::request::PullRequest;
use prw_store::checkouts::Checkouts;
use prw_store::keep;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;

use crate::ask::Ask;
use crate::fixes::Fixes;
use crate::hand::Hand;

pub(crate) const ASK_SEEN: &str = "messageaskseen";
pub(crate) const ASK_DONE: &str = "messageaskdone";

const MOST: usize = 400;

pub struct MessageAsks<'a> {
    pub parts: &'a Fixes<'a>,
}

impl MessageAsks<'_> {
    pub fn run(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let keys = PullRequest::free_keys(ctx)?;
        PullRequest::each(ctx, &keys, |ctx, key| self.of_pr(ctx, key))
    }

    fn of_pr(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let picture = ctx.shared_picture(key)?;
        if !picture.mine {
            return Ok(());
        }
        let head = OnceCell::new();
        let waiting = picture.threads.iter().map(|thread| (thread, thread.open()));
        let resolved = picture
            .resolved_threads
            .iter()
            .map(|thread| (thread, false));
        for (thread, open) in waiting.chain(resolved) {
            if Ask::about_message(thread) {
                self.one(ctx, key, &picture, thread, open, &head)?;
            }
        }
        Ok(())
    }

    fn one(
        &self,
        ctx: &mut Ctx,
        key: &str,
        picture: &Picture,
        thread: &Thread,
        open: bool,
        head: &OnceCell<Option<String>>,
    ) -> Result<(), Failure> {
        let name = format!("{key}/{}", thread.id);
        let notes = keep::Keep::on(ctx.conn);
        if notes.note_get(ASK_DONE, &name)?.is_some() {
            return Ok(());
        }
        let said = notes.note_get(SAID, &name)?.unwrap_or_default();
        if said.starts_with(Thread::UNCHANGED) || said.starts_with("your call") {
            return Ok(());
        }
        let seen = notes.note_get(ASK_SEEN, &name)?;
        if open && seen.is_some() {
            return Ok(());
        }
        let message = head.get_or_init(|| self.read(key, picture));
        let Some(message) = message.clone() else {
            return Ok(());
        };
        if open {
            return keep::Keep::on(ctx.conn).note_put(ASK_SEEN, &name, &message);
        }
        if seen.is_some_and(|seen| seen != message) {
            return keep::Keep::on(ctx.conn).note_put(ASK_DONE, &name, "met");
        }
        self.hand(ctx, key, thread, &message)?;
        keep::Keep::on(ctx.conn).note_put(ASK_DONE, &name, "handed")
    }

    fn read(&self, key: &str, picture: &Picture) -> Option<String> {
        match self.message_of(key, picture) {
            Ok(message) => Some(message),
            Err(why) => {
                let line = format!("{key}: the head's message was not read: {}", why.line);
                log::action(&line);
                None
            }
        }
    }

    fn message_of(&self, key: &str, picture: &Picture) -> Result<String, Failure> {
        let pr: PrKey = key.parse()?;
        let repo = pr
            .repo_name()
            .and_then(|name| Settings::of(self.parts.state_dir).repo(&name))
            .ok_or_else(|| refused(format!("{} is not a watched repo", pr.repo())))?;
        let Some(head) = &picture.head else {
            return Err(refused("no head is kept"));
        };
        let clone = Checkouts::new(self.parts.state_dir, self.parts.git, self.parts.host)
            .clone_fetch_pr(&repo, pr.number())
            .map_err(|why| refused(why.to_string()))?;
        self.parts
            .git
            .message(&clone, head.as_str())
            .map_err(|why| refused(said(why)))
    }

    fn hand(
        &self,
        ctx: &mut Ctx,
        key: &str,
        thread: &Thread,
        message: &str,
    ) -> Result<(), Failure> {
        let pr: PrKey = key.parse()?;
        let said: String = message.split_whitespace().collect::<Vec<_>>().join(" ");
        let said: String = said.chars().take(MOST).collect();
        let what = format!(
            "fix the commit message: {} asked for it and the head still says \"{said}\". Write the true message to a file and settle with `--message-file <file>`",
            thread.by
        );
        let by = "PR Watch";
        Hand {
            state_dir: self.parts.state_dir,
            sessions: self.parts.sessions,
        }
        .change(ctx, &pr, &what, Some(&thread.url), None, by)
        .map(drop)
    }
}

#[cfg(test)]
#[path = "tests/messageasks.rs"]
mod tests;
