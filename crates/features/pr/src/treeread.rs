use std::path::Path;

use prw_core::git::Git;
use prw_core::log;
use prw_core::table::Who;
use prw_store::keep;
use prw_types::failure::Failure;
use serde_json::{json, Value};

use crate::engine::{Ctx, PassEnded, PrivateHead};
use crate::item::ItemEvent;
use crate::items::{ItemRow, PrItem};
use crate::lane::{CtxLane, DirectCtx};

pub const READ_TREE: &str = "read-tree";

pub struct TreeRead;

impl TreeRead {
    pub fn begin(
        ctx: &Ctx,
        git: &dyn Git,
        key: &str,
        head: &str,
        whole: bool,
    ) -> Result<(), Failure> {
        Self::forget(ctx, key)?;
        let Some(staged) = keep::Keep::on(ctx.conn).staged(key)? else {
            return Ok(());
        };
        let rows: Vec<ItemRow> = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "staged")
            .collect();
        let folder = Path::new(&staged.folder);
        let has_finding = rows.iter().any(|row| row.kind == "finding");
        if !whole
            || !has_finding
            || staged.head.as_ref().map(prw_types::CommitSha::as_str) != Some(head)
            || staged.read.as_ref().map(prw_types::CommitSha::as_str) != Some(head)
        {
            return Ok(());
        }
        if git
            .head(folder)
            .ok()
            .as_ref()
            .map(prw_types::CommitSha::as_str)
            != Some(head)
            || !matches!(git.unsaved(folder), Ok(false))
        {
            return Ok(());
        }
        let Ok(tree) = git.write_tree(folder) else {
            return Ok(());
        };
        let note = json!({"head": head, "tree": tree, "ended": false});
        keep::Keep::on(ctx.conn).note_put(READ_TREE, key, &note.to_string())
    }

    pub fn end(ctx: &Ctx, key: &str, ids: &[String]) -> Result<(), Failure> {
        let Some(mut note) = Self::note(ctx, key)? else {
            return Ok(());
        };
        note["ended"] = json!(true);
        note["ids"] = json!(ids);
        keep::Keep::on(ctx.conn).note_put(READ_TREE, key, &note.to_string())
    }

    pub fn forget(ctx: &Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(READ_TREE, key)
    }

    pub fn after_push(
        ctx: &mut Ctx,
        git: &dyn Git,
        folder: &Path,
        key: &str,
        replaced: &str,
        head: &str,
        job: &str,
    ) {
        Self::after_push_in(&DirectCtx::on(ctx), git, folder, key, replaced, head, job);
    }

    pub fn after_push_in(
        lane: &impl CtxLane,
        git: &dyn Git,
        folder: &Path,
        key: &str,
        replaced: &str,
        head: &str,
        job: &str,
    ) {
        if let Err(why) = Self::mark_in(lane, git, folder, key, replaced, head, job) {
            log::action(&format!(
                "{key}: the read tree was not carried: {}",
                why.line
            ));
        }
        let key_s = key.to_string();
        match lane.write(move |ctx| Self::forget(ctx, &key_s)) {
            Ok(Ok(())) => {}
            Ok(Err(why)) | Err(why) => {
                log::action(&format!("{key}: the read tree stays: {}", why.line));
            }
        }
    }

    fn mark_in(
        lane: &impl CtxLane,
        git: &dyn Git,
        folder: &Path,
        key: &str,
        replaced: &str,
        head: &str,
        job: &str,
    ) -> Result<(), Failure> {
        let Some(note) = lane.read(|ctx| Self::note(ctx, key))?? else {
            return Ok(());
        };
        let pushed = git.tree_of(folder, head);
        if note["ended"] != json!(true)
            || note["head"] != json!(replaced)
            || pushed.ok().map(Value::from) != Some(note["tree"].clone())
        {
            return Ok(());
        }
        let named: Vec<String> = note["ids"].as_array().map_or_else(Vec::new, |ids| {
            ids.iter()
                .filter_map(|id| id.as_str().map(String::from))
                .collect()
        });
        let (key_s, head_s, job_s) = (key.to_string(), head.to_string(), job.to_string());
        lane.write(move |ctx| {
            PrivateHead::set(ctx.conn, &key_s, &head_s)?;
            PassEnded::keep(ctx.conn, &key_s, &head_s, ctx.now)?;
            for row in ItemRow::list(ctx, &key_s)? {
                if row.state != "pushed" || !named.iter().any(|id| id == &row.item) {
                    continue;
                }
                let moved =
                    PrItem::of(&key_s, &row.item).advance(ctx, ItemEvent::Read, Who::App, &job_s);
                if let Err(why) = moved {
                    log::action(&format!("{key_s}: item {} stays: {}", row.item, why.line));
                }
            }
            Ok::<_, Failure>(())
        })??;
        log::action(&format!(
            "{key}: the push is the tree the private review read: the new head counts as reviewed"
        ));
        Ok(())
    }

    fn note(ctx: &Ctx, key: &str) -> Result<Option<Value>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(READ_TREE, key)?
            .and_then(|text| serde_json::from_str(&text).ok()))
    }
}
