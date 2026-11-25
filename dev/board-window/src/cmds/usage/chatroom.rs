// `prw-dev run chat-room`: a UserPromptSubmit hook for the dev chat. On each prompt it adds one line to Claude's context: the
// week used, the week's line (from the week used now to 100 % at the reset, lines.rs) and the room that line climbs until the
// next 07:00 (the day's end is the reset's hour), so the chat starts agents only within it. Never blocks, always exit 0.
use super::lines::Line;
use super::logs::Logs;
use super::week::Reading;
use super::{World, DAY, WEEK};
use jiff::Timestamp;
use serde_json::{json, Value};
use std::io::Read;
use std::path::Path;

/// The dev chat's room, as one type
pub struct ChatRoom;

impl ChatRoom {
    /// The words for `now`, read as the gate reads the week; none with no calibration
    pub fn words(w: &World, now: i64) -> Option<String> {
        let rows = Logs::new(w).since(now - WEEK);
        let (used, reset) = Reading::week_now(w, now, &rows)?;
        let l = Line::week(used, now, reset);
        let until = Line::next_day(Line::day_start(now, reset, &w.tz), reset, &w.tz).min(reset);
        let room = l.climb(until);
        let date = |at: i64| w.said(at, "%Y-%m-%d");
        let when = if date(until) == date(now) {
            w.said(until, "today %H:%M")
        } else if date(until) == date(now + DAY) {
            w.said(until, "tomorrow %H:%M")
        } else {
            w.said(until, "%A %H:%M")
        };
        let rule = if room < 0.05 {
            "Start no agent the maintainer did not ask for."
        } else {
            "Start agents only within it."
        };
        Some(format!(
            "Week used {used:.1} %, line {:.1} % now and {:.1} % a day to {}, room {room:.1} % until {when} for everything. {rule}",
            l.y0,
            l.per_day(),
            w.said(reset, "%A %H:%M"),
        ))
    }

    /// What the hook prints: the words as context for Claude
    fn output(note: &str) -> String {
        json!({ "hookSpecificOutput": { "hookEventName": "UserPromptSubmit", "additionalContext": note } }).to_string()
    }

    /// The hook's one run: what to print, if anything. Anything failing: nothing
    fn said(tools: &Path) -> Option<String> {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).ok()?;
        let hook: Value = serde_json::from_str(&text).ok()?;
        if !crate::devchat::DevChat::is(&hook) {
            return None; // a worker tab plans nothing
        }
        Some(Self::output(&Self::words(
            &World::real(tools),
            Timestamp::now().as_millisecond(),
        )?))
    }

    /// The hook never blocks: exit 0
    pub fn main(tools: &Path) -> i32 {
        if let Some(said) = Self::said(tools) {
            println!("{said}");
        }
        0
    }
}
