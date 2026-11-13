// The Parts row of the Tools In flight card, for an item built in parts: "Part 4 of 8 · last push 15:48 d4b4406 · 5 pushes
// today". The part comes from the item's own text (parts.rs); the pushes are the lane's "pushed <commit>
// to main" lines of queue.log today, under this item's "start:" lines. An item with no parts has no row. Rust only.
use super::flight::hm;
use super::items::same_title;
use super::lanes::{stamp_at, start_item, text};
use super::parts::parts_of;
use super::ship::pushed_sha;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// The part in hand of its total (none: the item does not say), today's pushes of the item and the last of them: when ("HH:MM") and its commit
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PartsRow {
    pub part: u32,
    pub total: Option<u32>,
    pub pushes: u32,
    pub last_push: Option<(String, String)>,
}

impl PartsRow {
    /// The row's words in three: "Part 4 of 8", then " · last push 15:48" up to the commit (a link), then
    /// " · 5 pushes today" after it. With no push today the row ends after the part
    pub fn words(&self) -> (String, String, String) {
        let head = format!("Part {}{}", self.part, self.total.map_or(String::new(), |t| format!(" of {t}")));
        let Some((at, _)) = &self.last_push else { return (head, String::new(), String::new()) };
        let pushes = if self.pushes == 1 { "1 push".to_string() } else { format!("{} pushes", self.pushes) };
        (head, format!(" · last push {at}"), format!(" · {pushes} today"))
    }

    /// The whole row as one line, its commit in place
    pub fn line(&self) -> String {
        let (head, before, after) = self.words();
        let commit = self.last_push.as_ref().map_or(String::new(), |(_, c)| format!(" {c}"));
        format!("{head}{before}{commit}{after}")
    }
}

/// The row of the item `title`, from its text `md` and its lane's lines of queue.log (`lines`, the tag off); none for an item
/// with no parts
pub fn read(md: &str, title: &str, lines: &[String], now: Timestamp) -> Option<PartsRow> {
    let parts = parts_of(md)?;
    let part = parts.next.as_ref().map_or(parts.built + 1, |p| p.n);
    let day = |at: Timestamp| at.to_zoned(TimeZone::system()).date();
    let (mut mine, mut pushes, mut last_push) = (false, 0, None);
    for l in lines {
        if text(l).starts_with("start: ") {
            mine = same_title(&start_item(l), title); // another item's pushes are not this one's
        } else if let (true, Some(commit), Some(at)) = (mine, pushed_sha(l), stamp_at(l)) {
            if day(at) == day(now) {
                pushes += 1;
                last_push = Some((hm(at), commit.to_string()));
            }
        }
    }
    Some(PartsRow { part, total: parts.total, pushes, last_push })
}
