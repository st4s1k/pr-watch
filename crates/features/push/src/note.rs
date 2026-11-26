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

pub const MARKER: &str = "<!-- pr-watch:push-note -->";

pub struct PushNote;

impl PushNote {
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
            let body = Footer::Short.add(&format!("{MARKER}\n{text}"));
            Post::comment(&github, repo, pr_key.number(), &body, again)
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
