//! What the fix session reports about its work: the line its card shows (`prw now`), a step that failed on the network
//! (`prw net-failed`) and the replies GitHub did not take (`prw post-replies`).
use std::path::Path;

use prw_core::wire::{refused, Failure};
use prw_core::{keep, settings};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_push::{key_of, post};
use prw_sessions::event::one_line;
use prw_sessions::record::{self, Line};

/// The steps that can fail on the network.
const STEPS: [&str; 2] = ["replies", "description"];

/// `prw now`: the live line of the session `id`; `waits` and `on` say what it waits for and on whom. Empty text clears it.
pub fn now(
    ctx: &mut Ctx,
    id: &str,
    text: &str,
    waits: Option<(&str, &str)>,
) -> Result<String, Failure> {
    record::get(ctx.conn, id)
        .map_err(refused)?
        .ok_or_else(|| refused(format!("{id} is no session of PR Watch")))?;
    let (waits, on) = waits.unwrap_or_default();
    let line = Line {
        doing: one_line(text),
        waits: waits.into(),
        on: on.into(),
        at: if text.is_empty() { 0 } else { ctx.now },
    };
    record::set_line(ctx.conn, id, &line).map_err(refused)?;
    Ok(match (text.is_empty(), waits.is_empty()) {
        (true, _) => format!("{id}: line cleared\n"),
        (false, true) => format!("{id}: {}\n", line.doing),
        (false, false) => format!("{id}: {}; waits for {waits} ({on})\n", line.doing),
    })
}

/// `prw net-failed <step> <error>`: kept, and the session is told once when GitHub answers again.
pub fn net_failed(
    ctx: &mut Ctx,
    (repo, number): (&str, u64),
    step: &str,
    error: &str,
) -> Result<String, Failure> {
    let key = key_of(repo, number);
    PullRequest::load(ctx, &key)?;
    if !STEPS.contains(&step) {
        return Err(refused(format!("{step} is no step: {}", STEPS.join(", "))));
    }
    keep::note_put(ctx.conn, "net", &format!("{key}/{step}"), error)?;
    Ok(format!(
        "{key}: {step} failed on the network, you are told when GitHub answers again\n"
    ))
}

/// `prw post-replies`: the replies that are due and not posted go up now.
pub fn post_replies(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, number): (&str, u64),
) -> Result<String, Failure> {
    let key = key_of(repo, number);
    PullRequest::load(ctx, &key)?;
    let watched = settings::repo(state_dir, repo)
        .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
    let due = keep::due_replies(ctx.conn, &key)?.len();
    let posted = post::due(ctx, &watched, &key);
    Ok(format!("{key}: {posted} of {due} due replies posted\n"))
}
