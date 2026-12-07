use prw_pr::call::Call;
use prw_pr::engine::Ctx;
use prw_types::clock;
use prw_types::failure::Failure;

use crate::record::Record;

pub struct Called<'a> {
    pub pr: &'a str,
    pub why: &'a str,
}

impl Called<'_> {
    pub fn keep(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let session = Record::of_pr(ctx.conn, self.pr).ok().flatten();
        Call {
            why: self.why.to_string(),
            session: session
                .as_ref()
                .map(|held| held.id.to_string())
                .unwrap_or_default(),
            at: clock::stamp(session.as_ref().map_or(ctx.now, |held| held.began)),
        }
        .put(ctx.conn, self.pr)
    }
}
