use prw_core::log;
use prw_pr::engine::{Ctx, PUSH_NOTE, PUSH_NOTE_DUE};
use prw_store::keep;
use prw_types::failure::{usage, Failure};
use prw_types::footer::Footer;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;

use crate::post::Post;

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
        keep::Keep::on(ctx.conn).note_put(PUSH_NOTE, key, text)
    }

    pub fn post_kept(&self, ctx: &mut Ctx, repo: &Repo, key: &str) {
        let Ok(Some(text)) = keep::Keep::on(ctx.conn).note_get(PUSH_NOTE, key) else {
            return;
        };
        let Ok(pr_key) = key.parse::<PrKey>() else {
            return;
        };
        let again = keep::Keep::on(ctx.conn)
            .note_get(PUSH_NOTE_DUE, key)
            .is_ok_and(|due| due.is_some());
        let body = Footer::Short.add(&format!("{MARKER}\n{text}"));
        match self.post.comment(repo, pr_key.number(), &body, again) {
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

#[cfg(test)]
#[path = "tests/note.rs"]
mod tests;
