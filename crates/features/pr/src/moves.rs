//! A handed change that moves the branch ("... onto <sha>") needs no answer once a newer change is handed or the PR's
//! head is the commit it names. It is closed with the words the card shows: "replaced by h3", "done in <sha>".
use prw_core::keep;
use prw_core::table::Who;
use prw_core::wire::Failure;

use crate::engine::Ctx;
use crate::item::ItemEvent;
use crate::items::{ItemRow, PrItem};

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

/// The handed changes of one PR that move the branch.
pub struct Moves<'a> {
    key: &'a str,
}

impl<'a> Moves<'a> {
    pub fn of(key: &'a str) -> Moves<'a> {
        Moves { key }
    }

    /// The open handed changes that move the branch, with the commit each names.
    fn open_moves(&self, ctx: &Ctx) -> Result<Vec<(ItemRow, String)>, Failure> {
        let key = self.key;
        let mut found = Vec::new();
        for row in ItemRow::list(ctx, key)? {
            if row.kind != "change" || row.state != "open" {
                continue;
            }
            let what = keep::Keep::on(ctx.conn).note_get(WHAT, &format!("{key}/{}", row.item))?;
            if let Some(sha) = what.as_deref().and_then(moved_onto) {
                let sha = sha.to_string();
                found.push((row, sha));
            }
        }
        Ok(found)
    }

    fn close(&self, ctx: &mut Ctx, id: &str, words: &str) -> Result<(), Failure> {
        let key = self.key;
        PrItem::of(key, id)
            .machine(ctx.conn)?
            .advance(ItemEvent::Carried, Who::App)
            .why(words)
            .send(ctx.conn, ctx.reg, ctx.now)?;
        keep::Keep::on(ctx.conn).note_put(CLOSED, &format!("{key}/{id}"), words)
    }

    /// A change `newer` was handed: the moves before it are replaced.
    pub fn replace_older(&self, ctx: &mut Ctx, newer: &str) -> Result<(), Failure> {
        for (row, _) in self.open_moves(ctx)? {
            if row.item != newer {
                self.close(ctx, &row.item, &format!("replaced by {newer}"))?;
            }
        }
        Ok(())
    }

    /// The PR's head is the commit a move names: the push carried it.
    pub fn settle_by_head(&self, ctx: &mut Ctx, head: &str) -> Result<(), Failure> {
        for (row, sha) in self.open_moves(ctx)? {
            if head.starts_with(&sha) {
                self.close(ctx, &row.item, &format!("done in {sha}"))?;
            }
        }
        Ok(())
    }
}
