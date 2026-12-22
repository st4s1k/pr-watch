use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::call::found_at_limit;
use prw_pr::engine::Ctx;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::owner::Owner;
use prw_sessions::record::Record;
use prw_types::failure::{refused, usage, Failure};

pub struct FixSession<'a>(pub &'a str);

impl FixSession<'_> {
    pub fn lives(&self, ctx: &Ctx) -> Result<bool, Failure> {
        let worker = Record::worker_of_pr(ctx.conn, self.0).map_err(usage)?;
        Ok(worker.is_some_and(|worker| worker.kind == Kind::Fix))
    }

    fn is_claimed(&self, ctx: &Ctx) -> Result<bool, Failure> {
        let picture = ctx.picture(self.0)?;
        let owner = Owner::of(self.0, picture.ticket.as_ref(), &picture.branch, None);
        Ok(owner.claimed(ctx.conn)?.is_some())
    }

    pub fn takes(&self, ctx: &mut Ctx, from: &[Pr]) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, self.0)?;
        let called_by_limit = pr.is_your_call() && found_at_limit(&pr.kept().why).is_some();
        let may_leave = called_by_limit || from.contains(&pr.state());
        if may_leave && self.lives(ctx)? && !self.is_claimed(ctx)? {
            pr.fix_again(ctx, Who::App, "a fix session works on it")?;
        }
        Ok(())
    }

    pub fn no_job(&self, held: Result<Option<String>, Failure>, state_word: &str) -> Failure {
        let state = format!("no fix job runs on {}: it is {state_word}", self.0);
        refused(match held {
            Ok(held) => held.unwrap_or(state),
            Err(why) => format!("{state}; {}", why.line),
        })
    }
}

#[cfg(test)]
#[path = "tests/fixsession.rs"]
mod tests;
