//! A session's call (`prw check-call`, `prw conflicts-call`): the reason it gave, with the session that gave it and when.
use prw_core::clock;
use prw_core::wire::Failure;
use prw_pr::call::Call;
use prw_pr::engine::Ctx;

use crate::record::Record;

/// The call a check or conflict session made on one PR.
pub struct Called<'a> {
    pub pr: &'a str,
    pub why: &'a str,
}

impl Called<'_> {
    /// Keeps the call of the live session that holds the PR; with none live, the reason alone.
    pub fn keep(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let session = Record::of_pr(ctx.conn, self.pr).ok().flatten();
        Call {
            why: self.why.to_string(),
            session: session
                .as_ref()
                .map(|held| held.id.clone())
                .unwrap_or_default(),
            at: clock::stamp(session.as_ref().map_or(ctx.now, |held| held.began)),
        }
        .put(ctx.conn, self.pr)
    }
}
