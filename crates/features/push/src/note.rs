use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::{self, Ctx};
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_store::keep::{Say, SayEvent, SayMove};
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
        engine::PushNote::set(ctx.conn, key, text)?;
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
        self.post_kept_in(&DirectCtx::on(ctx), repo, key);
    }

    pub fn post_kept_in(&self, lane: &impl CtxLane, repo: &Repo, key: &str) {
        if let Err(why) = self.send_kept_in(lane, repo, key) {
            log::action(&format!(
                "{key}: pushed, but the note was not posted: {}",
                why.line
            ));
        }
    }

    fn send_kept_in(&self, lane: &impl CtxLane, repo: &Repo, key: &str) -> Result<(), Failure> {
        let resolved = self.post.resolved(repo);
        let key_s = key.to_string();
        let claimed = lane.write(move |ctx| {
            let Some(text) = engine::PushNote::get(ctx.conn, &key_s)? else {
                return Ok::<_, Failure>(None);
            };
            Self::moved(ctx, &key_s, SayEvent::Due, "its push landed")?;
            if !Self::moved(ctx, &key_s, SayEvent::Claim, "one run posts it")? {
                return Ok(None);
            }
            let repo = Post::noted(ctx, resolved);
            Ok(Some((text, repo)))
        })??;
        let Some((text, repo)) = claimed else {
            return Ok(());
        };
        let number = key.parse::<PrKey>()?.number();
        let body = Footer::Short.add(&format!("{MARKER}\n{text}"));
        let (event, why, sent) = Post::heard(self.post.host.comment_once(&repo, number, &body));
        let posted = matches!(sent, Sent::Posted);
        let (key_s, why_s, text_s) = (key.to_string(), why.clone(), text);
        lane.write(move |ctx| {
            Self::moved(ctx, &key_s, event, &why_s)?;
            if posted {
                if engine::PushNote::get(ctx.conn, &key_s)? == Some(text_s) {
                    engine::PushNote::clear(ctx.conn, &key_s)?;
                } else {
                    Self::written(ctx, &key_s)?;
                }
            }
            Ok::<_, Failure>(())
        })??;
        if posted {
            log::action(&format!("{key}: the push note is posted"));
        } else {
            log::action(&format!(
                "{key}: pushed, but the note was not posted: {why}"
            ));
        }
        Ok(())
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
