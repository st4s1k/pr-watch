//! The push note: what a fix session says its push fixes. `prw fixes-staged --note <file>` keeps the text for the PR's
//! next push; the push that lands posts it as one comment in the PR's conversation. A push that does not land (Auto-push
//! off, a lost lease) leaves it kept for the push that does.
use prw_core::footer::Footer;
use prw_core::github::Github;
use prw_core::keep;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::wire::{usage, Failure};
use prw_pr::engine::{Ctx, PUSH_NOTE, PUSH_NOTE_DUE};

use crate::post::Post;
use crate::Error;

/// The first line of the comment: hidden on GitHub, it tells PR Watch the comment is its own, so a teammate's comment
/// before it is not read as answered by it.
pub const MARKER: &str = "<!-- pr-watch:push-note -->";

/// The note a fix session leaves for its push.
pub struct PushNote;

impl PushNote {
    /// The text of the note file a session wrote.
    pub fn read(file: &str) -> Result<String, Failure> {
        std::fs::read_to_string(file)
            .map_err(|why| usage(format!("the note file {file} cannot be read: {why}")))
    }

    /// Keep the note of the PR's next push, in place of one kept before; no text is no note.
    pub fn keep_for(ctx: &mut Ctx, key: &str, text: &str) -> Result<(), Failure> {
        if text.trim().is_empty() {
            return Ok(());
        }
        keep::Keep::on(ctx.conn).note_put(PUSH_NOTE, key, text)
    }

    /// After a push that landed: the kept note goes up as one comment, and only a comment that went up drops it. One GitHub
    /// did not take stays kept, marked due, and the next check posts it.
    pub fn post_kept(ctx: &mut Ctx, repo: &Repo, key: &str) {
        let Ok(Some(text)) = keep::Keep::on(ctx.conn).note_get(PUSH_NOTE, key) else {
            return;
        };
        let Ok(pr_key) = key.parse::<PrKey>() else {
            return;
        };
        let again = keep::Keep::on(ctx.conn)
            .note_get(PUSH_NOTE_DUE, key)
            .is_ok_and(|due| due.is_some());
        let posted = Github::find().map_err(Error::from).and_then(|github| {
            let pr = github.pr(repo, pr_key.number());
            Post::comment(&pr, &Footer::Short.add(&format!("{MARKER}\n{text}")), again)
        });
        match posted {
            Ok(()) => {
                let _ = keep::Keep::on(ctx.conn).note_del(PUSH_NOTE, key);
                let _ = keep::Keep::on(ctx.conn).note_del(PUSH_NOTE_DUE, key);
                log::action(&format!("{key}: the push note is posted"));
            }
            Err(why) => {
                let _ = keep::Keep::on(ctx.conn).note_put(PUSH_NOTE_DUE, key, "1");
                log::action(&format!(
                    "{key}: pushed, but the note was not posted, the next check tries again: {why}"
                ));
            }
        }
    }
}
