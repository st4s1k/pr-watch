use prw_core::config::Settings;
use prw_core::table::Who;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_store::keep::{self, Say, SayEvent, SayMove};
use prw_types::failure::{refused, Failure};

pub struct ReplyDraft;

impl ReplyDraft {
    pub fn write(ctx: &mut Ctx, pr: &PrKey, thread: &str, text: &str) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let picture = ctx.picture(&key)?;
        let Some(open) = picture.threads.iter().find(|open| open.id == thread) else {
            return Err(refused(format!("{key} has no open comment {thread}")));
        };
        if !open.is_read(ctx.conn, &key) {
            return Err(refused(open.unread()));
        }
        keep::Replies::on(ctx.conn).put(ctx.reg, &key, thread, text, ctx.now)?;
        Ok(format!(
            "{key}: reply to {thread} kept, posted after the push\n"
        ))
    }

    pub fn discard(ctx: &mut Ctx, pr: &PrKey, thread: &str) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        if keep::Replies::on(ctx.conn).drop_draft(ctx.reg, &key, thread, ctx.now)? {
            return Ok(format!("{key}: the drafted reply to {thread} is dropped\n"));
        }
        let last = keep::Replies::on(ctx.conn).last(&key, thread)?;
        Err(refused(match last.map(|last| last.state) {
            Some(state @ (Say::Posted | Say::Sending)) => format!(
                "{key}: the reply to {thread} is {}: it cannot be dropped",
                state.id()
            ),
            _ => format!("no drafted reply on {thread}"),
        }))
    }

    fn push_due(ctx: &Ctx, key: &str, picture: &Picture) -> Result<bool, Failure> {
        let mut push_due = picture.staged.fixes;
        for open in picture.threads.iter().filter(|thread| !thread.answered) {
            push_due |=
                Self::said(ctx, key, &open.id)?.is_some_and(|word| word.starts_with("fixed"));
        }
        Ok(push_due)
    }

    fn not_changed_open(
        ctx: &Ctx,
        key: &str,
        picture: &Picture,
        thread: &str,
    ) -> Result<bool, Failure> {
        let open = picture
            .threads
            .iter()
            .any(|open| open.id == thread && !open.answered);
        Ok(open
            && Self::said(ctx, key, thread)?.is_some_and(|word| word.starts_with("not changed")))
    }

    pub fn posts_at_next_check(
        ctx: &Ctx,
        state_dir: &StateDir,
        key: &str,
        thread: &str,
    ) -> Result<bool, Failure> {
        if !Settings::of(state_dir).post_every_reply() {
            return Ok(false);
        }
        let picture = ctx.picture(key)?;
        if Self::push_due(ctx, key, &picture)? {
            return Ok(false);
        }
        Self::not_changed_open(ctx, key, &picture, thread)
    }

    pub fn not_changed_due(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        if !Settings::of(state_dir).post_every_reply() {
            return Ok(());
        }
        for key in PullRequest::open_keys(ctx)? {
            let written = keep::Replies::on(ctx.conn).written(&key)?;
            if written.is_empty() {
                continue;
            }
            let picture = ctx.picture(&key)?;
            if Self::push_due(ctx, &key, &picture)? {
                continue;
            }
            let unchanged = SayMove {
                event: SayEvent::Due,
                who: Who::App,
                why: "not changed, so no push is due",
            };
            for reply in written {
                if Self::not_changed_open(ctx, &key, &picture, &reply.thread)? {
                    keep::Replies::on(ctx.conn).move_to(ctx.reg, reply.id, &unchanged, ctx.now)?;
                }
            }
        }
        Ok(())
    }

    fn said(ctx: &Ctx, key: &str, thread: &str) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get("said", &format!("{key}/{thread}"))
    }
}

pub struct LocalPath;

impl LocalPath {
    pub const REFUSED: &'static str =
        "your reply is a file path, not the reply text: pass the text itself, for example --reply \"$(cat <file>)\"";

    pub fn of(text: &str) -> bool {
        let token = text.trim();
        if token.is_empty() || token.contains(char::is_whitespace) || token.contains("://") {
            return false;
        }
        token.starts_with('/')
            || token.starts_with("~/")
            || token.starts_with("./")
            || token.starts_with("../")
            || Self::windows_drive(token)
    }

    fn windows_drive(token: &str) -> bool {
        let bytes = token.as_bytes();
        bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/')
    }

    pub fn refuse(reply: Option<&str>) -> Result<(), Failure> {
        if reply.is_some_and(Self::of) {
            return Err(refused(Self::REFUSED));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/localpath.rs"]
mod tests;
