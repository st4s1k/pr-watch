//! What the fix session reports about its work: the line its card shows (`prw now`), a step that failed on the network
//! (`prw net-failed`) and the replies GitHub did not take (`prw post-replies`).
use std::path::Path;

use prw_core::wire::{refused, Failure};
use prw_core::{keep, settings};
use prw_pr::engine::Ctx;
use prw_push::{key_of, post};
use prw_sessions::record::{self, Change};

/// The steps that can fail on the network.
const STEPS: [&str; 2] = ["replies", "description"];

/// `prw now`: the live line of the session `id`; `waits` and `on` say what it waits for. Empty text clears it.
pub fn now(
    ctx: &mut Ctx,
    id: &str,
    text: &str,
    waits: Option<(&str, &str)>,
) -> Result<String, Failure> {
    let session = record::get(ctx.conn, id)
        .map_err(refused)?
        .ok_or_else(|| refused(format!("{id} is no session of PR Watch")))?;
    let line = match waits {
        Some((what, who)) => format!("{text} · waits for {what} on {who}"),
        None => text.to_string(),
    };
    let change = Change {
        state: None,
        event: &session.event,
        now: Some(&line),
        tool: None,
        restarted: None,
    };
    record::change(ctx.conn, id, &change, session.event_at).map_err(refused)?;
    Ok(if line.is_empty() {
        format!("{id}: line cleared\n")
    } else {
        format!("{id}: {line}\n")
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
    ctx.row(&key)?;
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
    ctx.row(&key)?;
    let watched = settings::repo(state_dir, repo)
        .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
    let due = keep::due_replies(ctx.conn, &key)?.len();
    let posted = post::due(ctx, &watched, &key);
    Ok(format!("{key}: {posted} of {due} due replies posted\n"))
}
