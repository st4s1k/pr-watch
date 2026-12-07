use prw_core::table::Who;
use prw_store::keep;
use prw_types::failure::Failure;

use crate::engine::Ctx;
use crate::item::ItemEvent;
use crate::items::{ItemRow, PrItem};

pub const WHAT: &str = "change";
pub const CLOSED: &str = "closed";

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

pub struct Moves<'a> {
    key: &'a str,
}

impl<'a> Moves<'a> {
    pub fn of(key: &'a str) -> Moves<'a> {
        Moves { key }
    }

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

    pub fn replace_older(&self, ctx: &mut Ctx, newer: &str) -> Result<(), Failure> {
        for (row, _) in self.open_moves(ctx)? {
            if row.item != newer {
                self.close(ctx, &row.item, &format!("replaced by {newer}"))?;
            }
        }
        Ok(())
    }

    pub fn settle_by_head(&self, ctx: &mut Ctx, head: &str) -> Result<(), Failure> {
        for (row, sha) in self.open_moves(ctx)? {
            if head.starts_with(&sha) {
                self.close(ctx, &row.item, &format!("done in {sha}"))?;
            }
        }
        Ok(())
    }
}
