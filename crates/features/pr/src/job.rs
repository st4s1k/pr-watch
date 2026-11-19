//! `prw state job <key> <job> take|give`: the owner asks before each job. Fixes staged or pushing own the branch: no
//! rebase starts; a rebase that lands anyway (yours) parks the push with one line.
use prw_core::door;
use prw_core::keep;
use prw_core::wire::{usage, Failure};

use crate::engine::{Ctx, PR};
use crate::jobs::Job;
use crate::pr::Pr;
use crate::request::PullRequest;

#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    Go,
    Wait(String),
    Park(String),
}

impl Reply {
    pub fn word(&self) -> &'static str {
        match self {
            Reply::Go => "go",
            Reply::Wait(_) => "wait",
            Reply::Park(_) => "park",
        }
    }

    pub fn why(&self) -> &str {
        match self {
            Reply::Go => "",
            Reply::Wait(why) | Reply::Park(why) => why,
        }
    }

    /// The owner asks before each job: take or give.
    pub fn ask(
        ctx: &mut Ctx,
        key: &str,
        job: &str,
        verb: &str,
        by: &str,
    ) -> Result<Reply, Failure> {
        let pr = PullRequest::load(ctx, key)?;
        let (kept, state) = (pr.kept(), pr.state());
        let owns = kept.job == job;
        match verb {
            "give" if owns => return Ok(Reply::Go),
            "give" => return Ok(Reply::Wait(format!("{job} does not own {key}"))),
            "take" => {}
            _ => return Err(usage("usage: prw state job <key> <job> take|give")),
        }
        let rebase = Job::of_id(job) == Some(Job::Rebase);
        let pushing = matches!(state, Pr::Staged | Pr::Pushing)
            || keep::Keep::on(ctx.conn).items_in(key, "staged")? > 0;
        if rebase && pushing && !owns {
            if by == "you" {
                let line = format!(
                    "a rebase landed while {} owned the branch: look at the push",
                    ctx.word(&kept.state)
                );
                door::ParkedLine {
                    tbl: PR,
                    key,
                    line: &line,
                }
                .park(ctx.conn)?;
                return Ok(Reply::Park(line));
            }
            return Ok(Reply::Wait("fixes are staged: the push comes first".into()));
        }
        if owns {
            return Ok(Reply::Go);
        }
        let owner = if kept.job.is_empty() {
            "nobody".to_string()
        } else {
            kept.job.clone()
        };
        Ok(Reply::Wait(format!(
            "{} is run by {owner}",
            ctx.word(&kept.state)
        )))
    }
}
