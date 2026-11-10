//! The fix session's words about a PR's items and comments: `open`, `ack`, `not-mine` and `reply`. The session moves
//! an item only while the fix job owns the PR; each word prints one line (`open`, one per open thing).
use prw_core::prkey::PrKey;
use std::path::Path;

use prw_core::wire::{refused, Failure};
use prw_core::{clock, keep};
use prw_pr::debate;
use prw_pr::engine::Ctx;
use prw_pr::items::{self, ItemRow, FIXED_AT, SAID};
use prw_pr::picture::Thread;
use prw_pr::request::PullRequest;
use prw_pr::seen;

use crate::{finding, fix_job, message, place, staged};

/// The states of an item the session can still answer.
pub(crate) const ANSWERABLE: [&str; 4] = ["open", "asked", "debating", "agreed"];
/// The note of when a word on a failing check was kept (key: `<pr>/<item>`).
pub(crate) const SAID_AT: &str = "saidat";
/// The states a finding can be closed from as not this PR's.
const CLOSABLE: [&str; 3] = ["open", "asked", "debating"];

/// How many characters of a drafted reply `prw open` shows.
const DRAFT_SHOWN: usize = 300;

fn item(ctx: &Ctx, key: &str, id: &str) -> Result<Option<ItemRow>, Failure> {
    Ok(items::list(ctx, key)?
        .into_iter()
        .find(|row| row.item == id))
}

fn by(job: &str) -> String {
    format!("session:{job}")
}

/// A drafted reply as one line, cut at 300 characters.
fn cut(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match one.char_indices().nth(DRAFT_SHOWN) {
        Some((end, _)) => format!("{}…", &one[..end]),
        None => one,
    }
}

/// `prw open`: the open items of the PR and the open comments of teammates, one line each.
pub fn open(ctx: &Ctx, key: &str) -> Result<String, Failure> {
    let kept = PullRequest::load(ctx, key)?.into_kept();
    let picture = ctx.picture(key)?;
    let mut lines = String::new();
    for row in items::list(ctx, key)? {
        if ANSWERABLE.contains(&row.state.as_str()) || row.state == "your_call" {
            lines.push_str(&format!("{} {} {}\n", row.item, row.kind, row.word));
            if let Some(text) = finding::text(ctx, key, &row.item).filter(|_| row.kind == "finding")
            {
                lines.push_str(&format!("  {text}\n"));
            }
        }
    }
    for thread in &picture.threads {
        lines.push_str(&format!(
            "{} comment by {} at {} on {}:{}: {}\n",
            thread.id,
            message::author(thread),
            thread.at,
            thread.path,
            thread.line,
            message::fold(&thread.body)
        ));
        for later in message::later(thread) {
            lines.push_str(&format!("  {later}\n"));
        }
        if let Some(draft) = keep::draft_reply(ctx.conn, key, &thread.id)? {
            lines.push_str(&format!("  Your drafted reply: {}\n", cut(&draft.body)));
        }
    }
    if lines.is_empty() {
        lines = format!("{key}: nothing open ({})\n", ctx.word(&kept.state));
    }
    Ok(lines)
}

/// `prw ack`: the session has read these (all that are open when none is named).
pub fn ack(ctx: &mut Ctx, key: &str, ids: &[&str]) -> Result<String, Failure> {
    PullRequest::load(ctx, key)?;
    let picture = ctx.picture(key)?;
    let rows = items::list(ctx, key)?;
    let asked: Vec<String> = if ids.is_empty() {
        rows.iter()
            .filter(|row| ANSWERABLE.contains(&row.state.as_str()))
            .map(|row| row.item.clone())
            .chain(picture.threads.iter().map(|thread| thread.id.clone()))
            .collect()
    } else {
        ids.iter().map(ToString::to_string).collect()
    };
    for id in &asked {
        let known = rows.iter().any(|row| &row.item == id)
            || picture.threads.iter().any(|thread| thread.named(id));
        if !known {
            return Err(refused(format!("{key} has no open {id}")));
        }
    }
    for id in &asked {
        let mark = picture
            .threads
            .iter()
            .find(|thread| thread.named(id))
            .map_or_else(|| id.clone(), Thread::mark);
        keep::note_put(
            ctx.conn,
            seen::READ,
            &format!("{key}/{mark}"),
            &ctx.now.to_string(),
        )?;
    }
    Ok(format!("{key}: read {}\n", asked.join(", ")))
}

/// `prw not-mine`: the findings (all the open ones when none is named) are not for this PR. A comment of a teammate
/// goes back by its id (or the card's label, `c1`): it is kept as not changed with the why, and nothing is drafted for
/// GitHub.
pub fn not_mine(ctx: &mut Ctx, key: &str, why: &str, ids: &[&str]) -> Result<String, Failure> {
    let job = fix_job(ctx, key)?;
    let picture = ctx.picture(key)?;
    let thread_of = |id: &str| {
        picture
            .threads
            .iter()
            .find(|thread| thread.named(id) || picture.label(&thread.id) == id)
            .map(|thread| thread.id.clone())
    };
    let (threads, ids): (Vec<&str>, Vec<&str>) = ids.iter().partition(|id| thread_of(id).is_some());
    let asked: Vec<String> = if ids.is_empty() && threads.is_empty() {
        items::list(ctx, key)?
            .into_iter()
            .filter(|row| CLOSABLE.contains(&row.state.as_str()))
            .map(|row| row.item)
            .collect()
    } else {
        ids.iter().map(ToString::to_string).collect()
    };
    if asked.is_empty() && threads.is_empty() {
        return Err(refused(format!("{key} has no open item to close")));
    }
    for id in &asked {
        match item(ctx, key, id)? {
            Some(row) if CLOSABLE.contains(&row.state.as_str()) => {}
            Some(row) => {
                return Err(refused(format!(
                    "{id} is {}: it cannot be not mine",
                    row.word
                )))
            }
            None => return Err(refused(format!("{key} has no item {id}"))),
        }
    }
    for id in &asked {
        items::mov(ctx, key, id, "not_relevant", &by(&job), &job, None)?;
        keep::note_put(ctx.conn, "said", &format!("{key}/{id}"), why)?;
    }
    let mut closed = asked;
    for id in threads.iter().filter_map(|id| thread_of(id)) {
        keep::note_put(
            ctx.conn,
            "said",
            &format!("{key}/{id}"),
            &format!("not changed: {why}"),
        )?;
        if let Some(thread) = picture.threads.iter().find(|thread| thread.id == id) {
            seen::said_for(ctx.conn, key, thread)?;
        }
        closed.push(id);
    }
    Ok(format!("{key}: {} not mine\n", closed.join(", ")))
}

/// An item fixed in the worktree: Open, Asked and Debating agree first.
pub fn fixed(ctx: &mut Ctx, key: &str, id: &str, job: &str) -> Result<(), Failure> {
    let row = item(ctx, key, id)?.ok_or_else(|| refused(format!("{key} has no item {id}")))?;
    if !ANSWERABLE.contains(&row.state.as_str()) && row.state != "fixed_locally" {
        return Err(refused(format!("{id} is {}: nothing to fix", row.word)));
    }
    if CLOSABLE.contains(&row.state.as_str()) {
        items::mov(ctx, key, id, "agree", &by(job), job, None)?;
    }
    if row.state != "fixed_locally" {
        items::mov(ctx, key, id, "fixed", &by(job), job, None)?;
    }
    Ok(())
}

/// An item closed with no code in the commit (a description edit, a reply redrafted): Agreed, then Done by `edited`.
pub(crate) fn edited(ctx: &mut Ctx, key: &str, id: &str, job: &str) -> Result<(), Failure> {
    let row = item(ctx, key, id)?.ok_or_else(|| refused(format!("{key} has no item {id}")))?;
    if !ANSWERABLE.contains(&row.state.as_str()) {
        return Err(refused(format!("{id} is {}: nothing to fix", row.word)));
    }
    if CLOSABLE.contains(&row.state.as_str()) {
        items::mov(ctx, key, id, "agree", &by(job), job, None)?;
    }
    items::mov(ctx, key, id, "edited", &by(job), job, None)?;
    Ok(())
}

/// Where a fix is, as the session says it: the worktree it made it in, or a diff file of it.
#[derive(Clone, Copy)]
pub enum Fix<'a> {
    Folder(&'a str),
    Diff(&'a str),
    /// A finding about the description or the title, made true by `gh pr edit` (the mark of the edit is checked first).
    Description,
}

impl Fix<'_> {
    /// The place the review reads the fix from; refused when there is nothing there.
    fn place(self) -> Result<String, Failure> {
        match self {
            Fix::Folder(folder) => {
                let at = place(Some(folder))?;
                staged(&at)?;
                Ok(at)
            }
            Fix::Description => Ok(String::new()),
            Fix::Diff(file) if Path::new(file).is_file() => Ok(file.into()),
            Fix::Diff(file) => Err(refused(format!(
                "say where the fix is: {file} is no diff file (--diff <file>)"
            ))),
        }
    }
}

/// `prw reply <id> <text> [--folder | --diff]` on an item: with the place of the fix it is fixed locally, and the
/// review reads the change there before the push; without, the answer is a dispute and the review weighs it. On a
/// teammate's comment it is the draft posted after the push. On a failing check the word is kept for the card only:
/// the review has nothing to weigh there.
pub fn reply(
    ctx: &mut Ctx,
    (repo, number): (&str, u64),
    (id, text): (&str, &str),
    fix: Option<Fix>,
) -> Result<String, Failure> {
    let key = PrKey::new(repo, number).to_string();
    let Some(row) = item(ctx, &key, id)? else {
        return prw_push::reply::write(ctx, repo, number, id, text);
    };
    if row.kind == "check" && fix.is_none() {
        keep::note_put(ctx.conn, "said", &format!("{key}/{id}"), text)?;
        keep::note_put(
            ctx.conn,
            SAID_AT,
            &format!("{key}/{id}"),
            &clock::stamp(ctx.now),
        )?;
        return Ok(format!("{key}: {id} word kept on the card\n"));
    }
    let job = fix_job(ctx, &key)?;
    let said = if let Some(Fix::Description) = fix {
        if !finding::about_description(ctx, &key, id) {
            return Err(refused(format!(
                "{id} is about the code: stage the fix and say --folder"
            )));
        }
        edited(ctx, &key, id, &job)?;
        "fixed by the edit of the description"
    } else if let Some(fix) = fix {
        let at = fix.place()?;
        fixed(ctx, &key, id, &job)?;
        keep::note_put(ctx.conn, FIXED_AT, &format!("{key}/{id}"), &at)?;
        "fixed locally"
    } else {
        match row.state.as_str() {
            "open" | "asked" | "debating" => {}
            "your_call" => {
                let why =
                    keep::note_get(ctx.conn, SAID, &format!("{key}/{id}"))?.unwrap_or_default();
                return Err(refused(format!(
                    "{id} went to you ({why}): answer it no more, you pick on the card"
                )));
            }
            _ => {
                return Err(refused(format!(
                    "{id} is {}: say where the fix is",
                    row.word
                )))
            }
        }
        if let Some(why) = debate::answered(ctx, (&key, id), &row.state, (&by(&job), &job))? {
            return Ok(format!("{key}: {id} goes to you ({why})\n"));
        }
        "answered, the review reads it"
    };
    keep::note_put(ctx.conn, "said", &format!("{key}/{id}"), text)?;
    Ok(format!("{key}: {id} {said}\n"))
}
