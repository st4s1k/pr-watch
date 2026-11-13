// The Log card's lines (the read in Rust, part 4): the last 30 stamped lines of queue.log (and the archive days before it),
// newest first, each "<when> <the text, cut at character 240>". It was `data.log` in devboard/hooks/reader/progress.ts.
// A queue.log that is not there is an error, drawn red, never an empty log.
use crate::Error;
use super::when;
use jiff::civil::DateTime;
use jiff::{Timestamp, Zoned};

/// Lines shown
const MOST: usize = 30;
/// The stamp "2026-10-31 09:00" and its space: the text starts at character 17 and is cut at 240
const TEXT: std::ops::Range<usize> = 17..240;

/// A line's stamp ("2026-10-31 09:00", in `now`'s zone), none for a line without one
fn stamp(line: &str, now: &Zoned) -> Option<Timestamp> {
    let head = line.get(..16)?.replace(' ', "T");
    Some(head.parse::<DateTime>().ok()?.to_zoned(now.time_zone().clone()).ok()?.timestamp())
}

/// The Log's lines of queue.log's `lines` (`there`: the file exists), seen at `now`
pub fn read(lines: &[String], there: bool, now: &Zoned) -> Result<Vec<String>, Error> {
    if !there {
        return Err(Error::Unread("state/queue.log is not there".into()));
    }
    let stamped: Vec<(Timestamp, &String)> = lines.iter().filter_map(|l| Some((stamp(l, now)?, l))).collect();
    let skip = stamped.len().saturating_sub(MOST);
    Ok(stamped[skip..]
        .iter()
        .rev()
        .map(|(at, line)| format!("{} {}", when::said(*at, now), line.chars().skip(TEXT.start).take(TEXT.len()).collect::<String>()))
        .collect())
}
