//! `prw state change <key>`: a change you asked for in a chat is a fact of the PR, kept until its owner's done, then
//! Reworking, owned by the ticket's build session. The merge holds while it is open.
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};

use crate::engine::{Answer, Ctx};
use crate::jobs::Job;
use crate::request::PullRequest;

pub fn ask(ctx: &mut Ctx, key: &str, why: &str) -> Result<Answer, Failure> {
    let pr = PullRequest::load(ctx, key)?;
    if !pr.is_open() {
        return Err(refused(format!(
            "{key} is {}: nothing to change",
            ctx.word(&pr.kept().state)
        )));
    }
    keep::put_change(ctx.conn, key, why, ctx.now)?;
    let picture = pr.picture(ctx)?;
    let mut answer = Answer::new(key, pr.id());
    match pr.takes(&picture) {
        Some(to) => answer = pr.advance(ctx, to, Who::App, "a change was asked")?,
        None if Job::of(pr.state()).is_some() => answer.why = "waits for the owner's done".into(),
        None => {}
    }
    Ok(answer)
}
