// Every lane's Later rows, from the item files in dev/queue/later/<folder>/ (the maintainer, 2026-10-27: a valuable cut
// item is kept there): its title, when it was queued, why it is kept (its `valuable` line), the id Queue it takes and
// its text; newest first. A file that fails its checks is a line in `bad`.
use super::items::{folder, lanes, Listed};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::room::plain;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// One later item: its title, the time it was queued ("10-22 23:24", "" when none), its valuable line, its id and its
/// text ("" when none)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LaterRow {
    pub title: String,
    pub day: String,
    pub valuable: String,
    pub id: String,
    #[serde(default)]
    pub md: String,
}

/// Each lane's later rows, keyed as the read keys its lanes
pub fn read(kept: &mut Kept, tools: &Path) -> Vec<(&'static str, Listed<LaterRow>)> {
    let queue = DevHome::of(&tools).join("queue");
    lanes()
        .map(|(dir, key)| {
            let made = folder(kept, &queue, &format!("later/{dir}"));
            let mut rows: Vec<_> = made
                .rows
                .into_iter()
                .map(|(item, md, _)| (item.queued.clone().unwrap_or_default(), item, md))
                .collect();
            rows.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
            let row = |(queued, item, md): (String, super::items::Item, String)| LaterRow {
                title: plain(&item.title),
                day: queued.get(5..).unwrap_or("").to_string(),
                valuable: item.valuable.unwrap_or_default(),
                id: item.id,
                md,
            };
            (
                key,
                Listed {
                    rows: rows.into_iter().map(row).collect(),
                    bad: made.bad,
                },
            )
        })
        .collect()
}
