//! The card's presses on a PR of yours, as the page sends them: Send to my session, the Auto-fix and Auto-push switches
//! and Tell.
//! Each answers `(ok, message)` in the toast's words.
use std::path::Path;

use prw_core::checkouts::{FIX_STOPPED, REBASE_STOPPED, UNSAVED};
use prw_core::table::Who;
use prw_core::{keep, settings};
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_pr::request::PullRequest;
use prw_push::checkout::{self, Press};
use prw_push::key_of;
use prw_sessions::{owner, record};
use serde_json::Value;

use crate::message::{self, Open};
use crate::{act, autofix, comments, tell};

pub type Said = (bool, String);

/// The card's own Auto-push switch (`auto_push`).
const PUSH_SWITCH: &str = "auto_push";

/// The press's PR: a watched repo's open PR of yours. (key, repo, number, how the toast names it)
fn pr_of(
    ctx: &Ctx,
    state_dir: &Path,
    request: &Value,
) -> Result<(String, String, u64, String), String> {
    let name = request["repo"].as_str().unwrap_or_default();
    let number = request["pr"].as_u64().unwrap_or_default();
    if prw_core::settings::repo(state_dir, name).is_none() || number == 0 {
        return Err("which PR?".into());
    }
    let key = key_of(name, number);
    let toast = format!("{name} #{number}");
    let open =
        PullRequest::is_open_at(ctx, &key) && ctx.picture(&key).is_ok_and(|picture| picture.mine);
    if open {
        Ok((key, name.into(), number, toast))
    } else {
        Err(format!("{toast} is not one of your open PRs"))
    }
}

fn ids_of(request: &Value) -> Vec<String> {
    let one = request["id"].as_str().map(String::from);
    let many = request["ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().map(String::from));
    one.into_iter().chain(many).collect()
}

/// Send to my session: the open work (or the ids named) goes to your session, with Auto-fix on or off.
pub fn send(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let (key, _, _, toast) = match pr_of(ctx, state_dir, request) {
        Ok(found) => found,
        Err(why) => return (false, why),
    };
    let Ok(picture) = ctx.picture(&key) else {
        return (false, format!("{toast}: its picture is not readable"));
    };
    let Ok(open) = Open::read(ctx, &key, &picture) else {
        return (false, format!("{toast}: its items are not readable"));
    };
    let ids = ids_of(request);
    let open = if ids.is_empty() {
        open
    } else {
        open.only(&ids, &picture)
    };
    if open.is_empty() {
        return (false, format!("{toast}: no open findings to send"));
    }
    let Some(session) = tell::holder(ctx.conn, &key) else {
        let on = if picture.ticket.is_empty() {
            &picture.branch
        } else {
            &picture.ticket
        };
        return (false, format!("{toast}: no Claude session on {on} to tell"));
    };
    if tell::stopped(ctx.conn, &key, &session.id) {
        return (
            false,
            format!(
                "{toast}: you stopped telling {}: Tell again first",
                session.id
            ),
        );
    }
    let text = message::work(
        ctx,
        &key,
        &picture,
        &open,
        Some(&session.folder)
            .filter(|f| !f.is_empty())
            .map(String::as_str),
    );
    let ids = open.ids();
    match tell::send(state_dir, &session, &text) {
        Ok(()) => {
            let _ = tell::heard(ctx.conn, (&session.id, &key), &open.heard(), ctx.now);
            (
                true,
                format!(
                    "{toast}: {} to your session {}",
                    ids.replace(',', ", "),
                    session.id
                ),
            )
        }
        Err(why) => (
            false,
            format!("{toast}: {} did not take it: {why}", session.id),
        ),
    }
}

/// The PR's own Auto-fix switch (`on`): off, nothing more goes by itself.
pub fn switch(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let (key, _, _, toast) = match pr_of(ctx, state_dir, request) {
        Ok(found) => found,
        Err(why) => return (false, why),
    };
    if !settings::auto_fix(state_dir) {
        return (false, format!("{toast}: Auto-fix is off in Settings"));
    }
    let on = request["on"].as_bool() == Some(true);
    if let Err(why) = keep::put_switch(ctx.conn, &key, prw_pr::autofix::SWITCH, on) {
        return (false, format!("{toast}: not kept: {}", why.line));
    }
    if on {
        (
            true,
            format!("{toast}: Auto-fix on: its open work goes to a session by itself"),
        )
    } else {
        (
            true,
            format!("{toast}: Auto-fix off: nothing goes to a session by itself"),
        )
    }
}

/// The PR's own Auto-push switch (`on`), beside its Auto-fix: it needs both that and the global Auto-push.
pub fn push_switch(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let (key, _, _, toast) = match pr_of(ctx, state_dir, request) {
        Ok(found) => found,
        Err(why) => return (false, why),
    };
    if !settings::auto_push(state_dir) {
        return (false, format!("{toast}: Auto-push is off in Settings"));
    }
    if !autofix::on(ctx.conn, state_dir, &key).unwrap_or(false) {
        return (
            false,
            format!("{toast}: its Auto-fix is off: nothing is pushed by itself"),
        );
    }
    let on = request["on"].as_bool() == Some(true);
    if let Err(why) = keep::put_switch(ctx.conn, &key, PUSH_SWITCH, on) {
        return (false, format!("{toast}: not kept: {}", why.line));
    }
    if on {
        (true, format!("{toast}: Auto-push on: PR Watch pushes at its next turn once every finding is settled and your session said its fixes are staged"))
    } else {
        (
            true,
            format!("{toast}: Auto-push off: the settled fixes stay staged for your push"),
        )
    }
}

/// Keep or Throw away the unsaved changes of the PR's checkout. Keep then starts the fix session in that folder; a
/// clash starts none. While your session holds the PR's ticket neither starts one: the next check does, once the hold
/// is gone.
fn unsaved_press(
    ctx: &mut Ctx,
    state_dir: &Path,
    (key, toast, picture): (&str, &str, &Picture),
    how: Press,
) -> Said {
    let Ok((repo, number)) = prw_push::split(key) else {
        return (false, format!("{toast}: which PR?"));
    };
    if let Err(why) = checkout::press(ctx, state_dir, (repo, number), how) {
        return (false, format!("{toast}: {}", why.line));
    }
    let held = owner::held(ctx.conn, state_dir, (key, &picture.ticket, &picture.branch));
    let (Press::Keep, None) = (how, &held) else {
        let done = match how {
            Press::Keep => format!("{toast}: changes kept"),
            Press::Throw => {
                format!("{toast}: unsaved changes thrown away, the checkout is at the PR's head")
            }
        };
        return moved_on(ctx, state_dir, (key, picture), (done, held));
    };
    let Ok(open) = Open::read(ctx, key, picture) else {
        return (false, format!("{toast}: its items are not readable"));
    };
    match act::start(ctx, state_dir, key, picture, &open) {
        Ok(said) => (true, format!("{toast}: changes kept, {said}")),
        Err(why) => (false, format!("{toast}: changes kept, {why}")),
    }
}

/// Throw away done (and Keep, under a hold): a PR in Your call because of these unsaved changes goes on as Keep would
/// send it, on the clean copy: after a failed fix start the fix session starts at the head (not while `held`: the next
/// check starts it once the hold is gone), after a blocked rebase the PR is Behind main so the next check rebases it. A
/// PR in any other state or for another reason only has its copy cleaned. `done` says what was done to the copy.
fn moved_on(
    ctx: &mut Ctx,
    state_dir: &Path,
    (key, picture): (&str, &Picture),
    (done, held): (String, Option<String>),
) -> Said {
    let clean = match &held {
        Some(line) => format!("{done}; {line}"),
        None => done,
    };
    let Some(pr) = PullRequest::load(ctx, key)
        .ok()
        .filter(PullRequest::is_your_call)
    else {
        return (true, clean);
    };
    let rebase = match pr.kept().why.as_str() {
        why if !why.contains(UNSAVED) => return (true, clean),
        why if why.starts_with(FIX_STOPPED) => false,
        why if why.starts_with(REBASE_STOPPED) => true,
        _ => return (true, clean),
    };
    let why = "Unsaved changes thrown away";
    let sent = if rebase {
        pr.fall_behind(ctx, Who::You, why)
    } else {
        pr.fix_again(ctx, Who::You, why)
    };
    if let Err(why) = sent {
        return (false, format!("{clean}, but not sent on: {}", why.line));
    }
    if rebase {
        return (
            true,
            format!("{clean}; back in Behind main: the next check rebases it"),
        );
    }
    if held.is_some() {
        return (
            true,
            format!("{clean}; back in Fixing: its fix session starts once your session is gone"),
        );
    }
    let Ok(open) = Open::read(ctx, key, picture) else {
        return (false, format!("{clean}; its items are not readable"));
    };
    match act::start(ctx, state_dir, key, picture, &open) {
        Ok(said) => (true, format!("{clean}; {said}")),
        Err(why) => (false, format!("{clean}; {why}")),
    }
}

/// The telling row: `start` the fix session now, `give`/`switch` the work to the session picked.
pub fn tell_row(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let (key, _, _, toast) = match pr_of(ctx, state_dir, request) {
        Ok(found) => found,
        Err(why) => return (false, why),
    };
    let Ok(picture) = ctx.picture(&key) else {
        return (false, format!("{toast}: its picture is not readable"));
    };
    let unsaved = match request["do"].as_str() {
        Some("keep") => Some(Press::Keep),
        Some("throw") => Some(Press::Throw),
        _ => None,
    };
    if let Some(how) = unsaved {
        return unsaved_press(ctx, state_dir, (&key, &toast, &picture), how);
    }
    let Ok(open) = Open::read(ctx, &key, &picture) else {
        return (false, format!("{toast}: its items are not readable"));
    };
    match request["do"].as_str().unwrap_or_default() {
        "start" if open.is_empty() => (false, format!("{toast}: nothing open for a fix session")),
        "start" => match act::start(ctx, state_dir, &key, &picture, &open) {
            Ok(said) => (true, format!("{toast}: {said}")),
            Err(why) => (false, format!("{toast}: {why}")),
        },
        "give" | "switch" => {
            let id = request["session"].as_str().unwrap_or_default();
            let Some(session) = record::get(ctx.conn, id)
                .ok()
                .flatten()
                .filter(|s| s.state != "ended")
            else {
                return (false, format!("{toast}: {id} is not a session that runs"));
            };
            let ids = ids_of(request);
            let open = if ids.is_empty() {
                open
            } else {
                open.only(&ids, &picture)
            };
            let text = message::work(
                ctx,
                &key,
                &picture,
                &open,
                Some(&session.folder)
                    .filter(|f| !f.is_empty())
                    .map(String::as_str),
            );
            match tell::send(state_dir, &session, &text) {
                Ok(()) => {
                    let _ = tell::heard(ctx.conn, (&session.id, &key), &open.heard(), ctx.now);
                    (true, format!("{toast}: given to {}", session.id))
                }
                Err(why) => (
                    false,
                    format!("{toast}: {} did not take it: {why}", session.id),
                ),
            }
        }
        "stop" | "again" => {
            let id = request["session"].as_str().unwrap_or_default();
            if id.is_empty() {
                return (false, format!("{toast}: which session?"));
            }
            let name = request["name"]
                .as_str()
                .filter(|name| !name.is_empty())
                .unwrap_or(id);
            let stop = request["do"] == "stop";
            let done = if stop {
                tell::stop(ctx.conn, &key, id)
            } else {
                tell::again(ctx.conn, &key, id)
            };
            match done {
                Ok(()) if stop => (
                    true,
                    format!(
                        "{toast}: stopped telling {name}: nothing more about this PR goes to it"
                    ),
                ),
                Ok(()) => (
                    true,
                    format!("{toast}: telling {name} again: the open findings go first"),
                ),
                Err(why) => (false, format!("{toast}: not kept: {}", why.line)),
            }
        }
        other => (false, format!("{toast}: {other} is not a way to tell")),
    }
}

fn said(result: Result<String, prw_core::wire::Failure>) -> Said {
    match result {
        Ok(line) => (true, line.trim().to_string()),
        Err(why) => (false, why.line),
    }
}

/// A teammate's comment Mark: a word of yours on it, here only.
pub fn mark(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let (_, repo, number, _) = match pr_of(ctx, state_dir, request) {
        Ok(found) => found,
        Err(why) => return (false, why),
    };
    let id = request["id"].as_str().unwrap_or_default();
    let mark = request["mark"].as_str().unwrap_or_default();
    said(comments::mark(ctx, (&repo, number), id, mark))
}

/// A teammate's comment Post: the draft of its reply goes up now, once.
pub fn post(ctx: &mut Ctx, state_dir: &Path, request: &Value) -> Said {
    let (_, repo, number, _) = match pr_of(ctx, state_dir, request) {
        Ok(found) => found,
        Err(why) => return (false, why),
    };
    let id = request["id"].as_str().unwrap_or_default();
    said(comments::post(ctx, state_dir, (&repo, number), id))
}
