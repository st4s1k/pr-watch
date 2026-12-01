use super::found::Found;
use super::text::no_dots;
use super::Queue;
use crate::cmds::devhome::DevHome;
use crate::control::refused;
use crate::cmds::told::Told;
use crate::error::IoAt;
use crate::reader::doctors::{LANES, RUNNERS};
use crate::reader::items::{Item, Priority};
use crate::Error;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

pub(crate) type LaneRow = (&'static str, &'static str, &'static str);

const MAINTAINER: &str = "maintainer";

impl Priority {
    pub(crate) fn lane_of(word: &str) -> Option<LaneRow> {
        let rows = &LANES[..RUNNERS];
        let word = if word == "features" { "app" } else { word };
        let row = rows
            .iter()
            .find(|l| l.1 == word)
            .or_else(|| rows.iter().find(|l| l.0 == word));
        row.map(|l| (l.0, l.1, l.3))
    }

    fn plain(text: &str) -> String {
        no_dots(&text.split_whitespace().collect::<Vec<_>>().join(" ")).to_lowercase()
    }

    pub(crate) fn resolve(q: &Queue, lane: LaneRow, start: &str) -> Result<Found, Told> {
        let want = Priority::plain(start);
        let file_name = start.trim().trim_end_matches(".item");
        let all = q.items_in("queued", lane.0);
        let (exact, others): (Vec<Found>, Vec<Found>) = all
            .into_iter()
            .partition(|i| i.name == file_name || Priority::plain(&i.title) == want);
        let mut hits = if exact.is_empty() {
            others
                .into_iter()
                .filter(|i| !want.is_empty() && Priority::plain(&i.title).starts_with(&want))
                .collect()
        } else {
            exact
        };
        if hits.len() != 1 {
            let names: Vec<&str> = hits.iter().map(|h| h.name.as_str()).collect();
            let why = if hits.is_empty() {
                format!("no item called \"{start}\" in {}'s queue", lane.2)
            } else {
                format!(
                    "more than one item starts \"{start}\": {}",
                    names.join(", ")
                )
            };
            return Err(refused(why));
        }
        Ok(hits.remove(0))
    }

    pub fn convert(q: &Queue) -> Result<(), Error> {
        let state = DevHome::of(&q.tools).join("state");
        let mut written = vec![];
        for (id, name, ..) in &LANES[..RUNNERS] {
            for word in [id, name] {
                let file = state.join(format!("vip-{word}.json"));
                if file.is_file() {
                    written.extend(Priority::convert_file(q, id, file)?);
                }
            }
        }
        if written.is_empty() {
            return Ok(());
        }
        let mut add = vec!["add", "--"];
        add.extend(written.iter().map(String::as_str));
        q.branch.git(&add);
        q.branch.commit("queue: VIP marks are now priority high");
        Ok(())
    }

    fn convert_file(q: &Queue, lane: &str, file: PathBuf) -> Result<Vec<String>, Error> {
        let text = fs::read_to_string(&file).at(file.display().to_string())?;
        let marks: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
        let mut written = vec![];
        for item in q.pairs.in_dir(lane) {
            if marks.iter().any(|m| m["item"] == item.id.as_str()) {
                let high = Item {
                    priority: Some(item.priority().max(Priority::High)),
                    priority_by: Some(MAINTAINER.to_string()),
                    ..item
                };
                written.push(q.pairs.write("queued", &high.modern())?);
            }
        }
        fs::remove_file(&file).at(file.display().to_string())?;
        Ok(written)
    }
}
