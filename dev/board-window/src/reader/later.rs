use super::items::{folder, lanes, Listed};
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::room::plain;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LaterRow {
    pub title: String,
    pub day: String,
    pub valuable: String,
    pub id: String,
    #[serde(default)]
    pub md: String,
}

pub fn read(kept: &mut Kept, tools: &Path) -> Vec<(&'static str, Listed<LaterRow>)> {
    let queue = DevHome::of(tools).join("queue");
    lanes()
        .map(|(dir, key)| {
            let made = folder(kept, &queue, &format!("later/{dir}"));
            let mut rows: Vec<_> = made
                .rows
                .into_iter()
                .map(|(item, md, _)| (item.queued.clone().unwrap_or_default(), item, md))
                .collect();
            rows.sort_by(|a, b| b.0.cmp(&a.0));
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
