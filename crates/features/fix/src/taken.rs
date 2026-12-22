use prw_core::session::Kind;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;

pub struct Taken<'a>(pub &'a PrKey);

impl Taken<'_> {
    pub fn refuse_yours(&self, ctx: &Ctx) -> Result<(), Failure> {
        let pr = self.0;
        let key = pr.to_string();
        let row_took =
            PullRequest::read(ctx, &key)?.is_some_and(|row| ctx.fix_took(&key, row.kept().since));
        let ticket = ctx.picture(&key)?.ticket;
        let took = row_took || prw_pr::autofix::FixOwner::took_ticket(ctx.conn, ticket.as_ref());
        if !took || Self::by_the_fix_session(ctx)? {
            return Ok(());
        }
        Err(refused(format!(
            "{} #{} is taken: PR Watch's own session fixes it now",
            pr.repo(),
            pr.number()
        )))
    }

    fn by_the_fix_session(ctx: &Ctx) -> Result<bool, Failure> {
        let caller = std::env::var("PR_WATCH_BACKGROUND")
            .ok()
            .and_then(|id| id.parse().ok())
            .map(|sid| Record::get(ctx.conn, &sid))
            .transpose()
            .map_err(usage)?
            .flatten();
        Ok(caller.is_some_and(|one| one.kind != Kind::Mine))
    }
}

#[cfg(test)]
#[path = "tests/taken.rs"]
mod tests;
