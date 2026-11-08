//! `prw state change <key>`: a change you asked for in a chat is a fact of the PR, kept until its owner's done, then
//! Reworking, owned by the ticket's build session. The merge holds while it is open.
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};

use crate::engine::{Answer, Ctx};
use crate::flow::takes;
use crate::jobs::Job;
use crate::pr::{self, Pr};

pub fn ask(ctx: &mut Ctx, key: &str, why: &str) -> Result<Answer, Failure> {
    let (kept, state) = ctx.row(key)?;
    if matches!(state, Pr::Merged | Pr::Closed) {
        return Err(refused(format!(
            "{key} is {}: nothing to change",
            ctx.word(&kept.state)
        )));
    }
    keep::put_change(ctx.conn, key, why, ctx.now)?;
    let picture = ctx.picture(key)?;
    let mut answer = Answer::new(key, pr::id(state));
    match takes(state, &picture) {
        Some(to) => answer = ctx.advance(key, &kept, to, Who::App, "a change was asked")?,
        None if Job::of(state).is_some() => answer.why = "waits for the owner's done".into(),
        None => {}
    }
    Ok(answer)
}
