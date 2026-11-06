//! A rebase that changed no patch keeps the private review of your PR: the head it read moves to the rebased head and
//! its findings, marks kept, follow main's changes to their lines, so no new pass reads what it has read.
use std::path::Path;

use prw_core::git::Git;
use prw_core::keep;
use prw_core::wire::Failure;
use prw_pr::engine::{Ctx, PRIVATE};
use prw_pr::items::DETAIL;

use crate::linemap;

/// Move the private review of `key` from the head `old` (the one the rebase started from) to `new`. True when the
/// review had read `old` and moved; false when it had read some other head, or none.
pub fn review(
    ctx: &mut Ctx,
    git: &Git,
    folder: &Path,
    key: &str,
    (old, new): (&str, &str),
) -> Result<bool, Failure> {
    if keep::note_get(ctx.conn, PRIVATE, key)?.as_deref() != Some(old) {
        return Ok(false);
    }
    for (item, kind) in keep::items_of(ctx.conn, key)? {
        if kind != "finding" {
            continue;
        }
        let at = format!("{key}/{item}");
        let Some(mut found) = keep::note_get(ctx.conn, DETAIL, &at)?
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        else {
            continue;
        };
        let (file, line) = (
            found["file"].as_str().unwrap_or_default().to_string(),
            found["line"].as_u64().and_then(|l| u32::try_from(l).ok()),
        );
        if let (false, Some(line)) = (file.is_empty(), line) {
            found["line"] = linemap::moved(git, folder, (old, new), (&file, line)).into();
            keep::note_put(ctx.conn, DETAIL, &at, &found.to_string())?;
        }
    }
    keep::note_put(ctx.conn, PRIVATE, key, new)?;
    Ok(true)
}
