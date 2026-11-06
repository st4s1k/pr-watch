//! The push note: what a fix session says its push fixes. `prw fixes-staged --note <file>` keeps the text for the PR's
//! next push; the push that lands posts it as one comment in the PR's conversation. A push that does not land (Auto-push
//! off, a lost lease) leaves it kept for the push that does.
use prw_core::keep;
use prw_core::log;
use prw_core::settings::Repo;
use prw_core::wire::{usage, Failure};
use prw_pr::engine::Ctx;

use crate::post;

/// The first line of the comment: hidden on GitHub, it tells PR Watch the comment is its own, so a teammate's comment
/// before it is not read as answered by it.
pub const MARKER: &str = "<!-- pr-watch:push-note -->";
const KIND: &str = "push_note";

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
    keep::note_put(ctx.conn, KIND, key, text)
}

/// After a push that landed: the kept note goes up as one comment. It is dropped first, so it is never posted twice;
/// it is only a note, so one GitHub did not take is said in the actions log and not tried again.
pub fn post_kept(ctx: &mut Ctx, repo: &Repo, key: &str) {
    let Ok(Some(text)) = keep::note_get(ctx.conn, KIND, key) else {
        return;
    };
    let Ok((_, number)) = crate::split(key) else {
        return;
    };
    if keep::note_del(ctx.conn, KIND, key).is_err() {
        return;
    }
    match post::comment(repo, &number.to_string(), &format!("{MARKER}\n{text}")) {
        Ok(()) => log::action(&format!("{key}: the push note is posted")),
        Err(why) => log::action(&format!(
            "{key}: pushed, but the note was not posted: {why}"
        )),
    }
}
