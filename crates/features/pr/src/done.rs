//! `prw state done <key> <outcome> --job <id>`: an owner ends its job. The table picks the next state, by the
//! priority, and the answer names its owner to start. A done from a job that does not own the state is kept and taken
//! once the row allows.
use prw_core::keep::{self, Done};
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};

use crate::engine::{Answer, Ctx};
use crate::jobs::Job;
use crate::pr::Pr;
use crate::request::PullRequest;

/// The job's kind: its id starts with it.
fn kind_of(job: &str) -> &str {
    job.split('-').next().unwrap_or(job)
}

pub fn apply(ctx: &mut Ctx, key: &str, word: &str, job: &str) -> Result<Answer, Failure> {
    apply_because(ctx, key, word, job, None)
}

/// `apply` that gives the move's reason (the card shows it) instead of "<job> done: <word>".
pub fn apply_because(
    ctx: &mut Ctx,
    key: &str,
    word: &str,
    job: &str,
    because: Option<&str>,
) -> Result<Answer, Failure> {
    let pr = PullRequest::load(ctx, key)?;
    let (kept, state) = (pr.kept(), pr.state());
    let outcome = Job::parse(kind_of(job))
        .and_then(|job| job.outcome(word))
        .ok_or_else(|| {
            usage(format!(
                "{job} is a {} job and has no outcome {word}",
                kind_of(job)
            ))
        })?;
    let mut answer = Answer::new(key, pr.id());
    match keep::done_state(ctx.conn, key, job)? {
        Done::Taken => {
            answer.why = format!("{job} was done already");
            return Ok(answer);
        }
        Done::New | Done::Waiting => {}
    }
    if kept.job != job {
        keep::put_done(ctx.conn, key, job, word, false, ctx.now)?;
        answer.kept = true;
        answer.why = format!(
            "{word} of {job} waits for its turn: {key} is {}{}",
            ctx.word(&kept.state),
            if kept.job.is_empty() {
                String::new()
            } else {
                format!(" (job {})", kept.job)
            }
        );
        return Ok(answer);
    }
    let picture = ctx.picture(key)?;
    let to = state.next(outcome, &picture).ok_or_else(|| {
        refused(format!(
            "{word} does not end what {} runs",
            ctx.word(&kept.state)
        ))
    })?;
    let who = if matches!(to, Pr::Merged | Pr::Closed) && !matches!(state, Pr::Merging) {
        Who::Check
    } else {
        Who::App
    };
    let why = because.map_or_else(|| format!("{job} done: {word}"), str::to_string);
    answer = pr.advance(ctx, to, who, &why)?;
    keep::put_done(ctx.conn, key, job, word, true, ctx.now)?;
    take_waiting(ctx, key, &mut answer)?;
    Ok(answer)
}

/// The key just entered a state with a job: a done that waited for that job is taken now (and the next one after it).
pub fn take_waiting(ctx: &mut Ctx, key: &str, answer: &mut Answer) -> Result<(), Failure> {
    while let Some(start) = answer.start.clone() {
        let Some(word) = keep::waiting_done(ctx.conn, key, &start.job)? else {
            return Ok(());
        };
        let taken = apply(ctx, key, &word, &start.job)?;
        answer.state = taken.state;
        answer.moved = true;
        answer.start = taken.start;
    }
    Ok(())
}
