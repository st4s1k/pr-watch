use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use prw_types::failure::{refused, usage, Failure};

pub struct FixSession<'a>(pub &'a str);

impl FixSession<'_> {
    pub fn lives(&self, ctx: &Ctx) -> Result<bool, Failure> {
        let worker = Record::worker_of_pr(ctx.conn, self.0).map_err(usage)?;
        Ok(worker.is_some_and(|worker| worker.kind == Kind::Fix))
    }

    pub fn takes(&self, ctx: &mut Ctx, from: &[Pr]) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, self.0)?;
        if from.contains(&pr.state()) && self.lives(ctx)? {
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
