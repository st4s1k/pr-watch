// A time said as pr-watch says it (devboard/hooks/reader/clock.ts when): 14:41, yesterday 14:41, Sat 14:41, 26 Sept 14:41.
// One helper for every card that says a time.
use jiff::{Timestamp, Zoned};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec"];

/// `at` as the words for a time seen at `now`, in `now`'s time zone (this Mac's)
pub fn said(at: Timestamp, now: &Zoned) -> String {
    let at = at.to_zoned(now.time_zone().clone());
    let days = now.date().since(at.date()).map_or(0, |span| span.get_days());
    let hm = at.strftime("%H:%M");
    match days {
        0 => hm.to_string(),
        1 => format!("yesterday {hm}"),
        d if d < 7 => format!("{} {hm}", at.strftime("%a")),
        _ => format!("{} {} {hm}", at.day(), MONTHS[at.month() as usize - 1]),
    }
}
