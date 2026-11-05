//! A handed change that moves the branch ("... onto <sha>") needs no answer once a newer change is handed or the PR's
//! head is the commit it names. It is closed with the words the card shows: "replaced by h3", "done in <sha>".
use prw_core::door::{self, Call};
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::Failure;

use crate::engine::Ctx;
use crate::items::{self, ItemRow, ITEM};

/// The note of what a handed change asks (key: `<pr>/<h-id>`).
pub const WHAT: &str = "change";
/// The note of why a handed change needs no answer (key: `<pr>/<h-id>`).
pub const CLOSED: &str = "closed";

/// The commit a change says the branch moves onto: the word after "onto", 7 to 40 hex digits.
pub fn moved_onto(what: &str) -> Option<&str> {
    let words: Vec<&str> = what.split_whitespace().collect();
    words.windows(2).find_map(|pair| {
        let sha = pair[1].trim_end_matches(|c: char| !c.is_ascii_alphanumeric());
        let hex = sha
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        (pair[0] == "onto" && (7..=40).contains(&sha.len()) && hex).then_some(sha)
    })
}

/// The open handed changes that move the branch, with the commit each names.
fn open_moves(ctx: &Ctx, key: &str) -> Result<Vec<(ItemRow, String)>, Failure> {
    let mut found = Vec::new();
    for row in items::list(ctx, key)? {
        if row.kind != "change" || row.state != "open" {
            continue;
        }
        let what = keep::note_get(ctx.conn, WHAT, &format!("{key}/{}", row.item))?;
        if let Some(sha) = what.as_deref().and_then(moved_onto) {
            let sha = sha.to_string();
            found.push((row, sha));
        }
    }
    Ok(found)
}

fn close(ctx: &mut Ctx, key: &str, id: &str, words: &str) -> Result<(), Failure> {
    let at = format!("{key}/{id}");
    let call = Call {
        tbl: ITEM,
        key: &at,
        event: "carried",
        by: Who::App.word(),
        version: None,
        why: Some(words),
        job_kind: None,
    };
    door::move_key(ctx.conn, ctx.reg, &call, ctx.now)?;
    keep::note_put(ctx.conn, CLOSED, &at, words)
}

/// A change `newer` was handed: the moves before it are replaced.
pub fn replace_older(ctx: &mut Ctx, key: &str, newer: &str) -> Result<(), Failure> {
    for (row, _) in open_moves(ctx, key)? {
        if row.item != newer {
            close(ctx, key, &row.item, &format!("replaced by {newer}"))?;
        }
    }
    Ok(())
}

/// The PR's head is the commit a move names: the push carried it.
pub fn settle_by_head(ctx: &mut Ctx, key: &str, head: &str) -> Result<(), Failure> {
    for (row, sha) in open_moves(ctx, key)? {
        if head.starts_with(&sha) {
            close(ctx, key, &row.item, &format!("done in {sha}"))?;
        }
    }
    Ok(())
}
