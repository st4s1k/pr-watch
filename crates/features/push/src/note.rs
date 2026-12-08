use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PUSH_NOTE};
use prw_store::keep::{self, Say, SayEvent, SayMove};
use prw_types::failure::{usage, Failure};
use prw_types::footer::Footer;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use crate::post::{Post, Sent};

pub const MARKER: &str = "<!-- pr-watch:push-note -->";

pub struct PushNote<'a> {
    pub(crate) post: Post<'a>,
}

impl PushNote<'_> {
    pub fn read(file: &str) -> Result<String, Failure> {
        std::fs::read_to_string(file)
            .map_err(|why| usage(format!("the note file {file} cannot be read: {why}")))
    }

    pub fn keep_for(ctx: &mut Ctx, key: &str, text: &str) -> Result<(), Failure> {
        if text.trim().is_empty() {
            return Ok(());
        }
        keep::Keep::on(ctx.conn).note_put(PUSH_NOTE, key, text)?;
        Self::written(ctx, key)
    }

    fn written(ctx: &Ctx, key: &str) -> Result<(), Failure> {
        let written = SayMove {
            event: SayEvent::Write,
            who: Who::ANY_SESSION,
            why: "its session wrote it",
        };
        written.send(ctx.conn, ctx.reg, &Say::note_key(key), ctx.now)?;
        Ok(())
    }

    pub fn post_kept(&self, ctx: &mut Ctx, repo: &Repo, key: &str) {
        if let Err(why) = self.send_kept(ctx, repo, key) {
            log::action(&format!(
                "{key}: pushed, but the note was not posted: {}",
                why.line
            ));
        }
    }

    fn send_kept(&self, ctx: &mut Ctx, repo: &Repo, key: &str) -> Result<(), Failure> {
        let Some(text) = keep::Keep::on(ctx.conn).note_get(PUSH_NOTE, key)? else {
            return Ok(());
        };
        let number = key.parse::<PrKey>()?.number();
        Self::moved(ctx, key, SayEvent::Due, "its push landed")?;
        if !Self::moved(ctx, key, SayEvent::Claim, "one run posts it")? {
            return Ok(());
        }
        let body = Footer::Short.add(&format!("{MARKER}\n{text}"));
        let repo = self.post.signed(ctx, repo);
        let (event, why, sent) = Post::heard(self.post.writes.comment_once(&repo, number, &body));
        Self::moved(ctx, key, event, &why)?;
        if !matches!(sent, Sent::Posted) {
            log::action(&format!(
                "{key}: pushed, but the note was not posted: {why}"
            ));
            return Ok(());
        }
        log::action(&format!("{key}: the push note is posted"));
        if keep::Keep::on(ctx.conn).note_get(PUSH_NOTE, key)? == Some(text) {
            keep::Keep::on(ctx.conn).note_del(PUSH_NOTE, key)
        } else {
            Self::written(ctx, key)
        }
    }

    fn moved(ctx: &Ctx, key: &str, event: SayEvent, why: &str) -> Result<bool, Failure> {
        let say = SayMove {
            event,
            who: Who::App,
            why,
        };
        say.send(ctx.conn, ctx.reg, &Say::note_key(key), ctx.now)
    }
}

#[cfg(test)]
#[path = "tests/note.rs"]
mod tests;
