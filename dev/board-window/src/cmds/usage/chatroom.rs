use super::lines::Line;
use super::logs::Logs;
use super::week::Reading;
use super::{World, DAY, WEEK};
use crate::cmds::devhome::DevHome;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde_json::Value;
use std::io::Read;
use std::path::Path;

pub struct ChatRoom;

const ITEM_AGENT_UNITS: f64 = 60_000.0;

impl ChatRoom {
    pub fn room(used: f64, now: i64, reset: i64, tz: &TimeZone) -> (Line, i64, f64) {
        let line = Line::week(used, now, reset);
        let until = Line::next_day(Line::day_start(now, reset, tz), reset, tz).min(reset);
        (line, until, line.climb(until))
    }

    pub fn until_words(w: &World, until: i64, now: i64) -> String {
        let date = |at: i64| w.said(at, "%Y-%m-%d");
        if date(until) == date(now) {
            w.said(until, "today %H:%M")
        } else if date(until) == date(now + DAY) {
            w.said(until, "tomorrow %H:%M")
        } else {
            w.said(until, "%A %H:%M")
        }
    }

    pub fn words(w: &World, now: i64) -> Option<String> {
        let rows = Logs::new(w).since(now - WEEK);
        let (used, reset) = Reading::week_now(w, now, &rows)?;
        let (l, until, room) = Self::room(used, now, reset, &w.tz);
        let when = Self::until_words(w, until, now);
        let cal = w.json(&w.usage("usage-calibration.json"));
        Some(Self::room_words(
            &w.said(now, "%H:%M"),
            used,
            &l,
            room,
            &when,
            &w.said(reset, "%A %H:%M"),
            cal.as_ref().and_then(Self::price),
        ))
    }

    pub fn price(cal: &Value) -> Option<f64> {
        cal["week_per_pct"]
            .as_f64()
            .filter(|p| *p > 0.0)
            .map(|p| ITEM_AGENT_UNITS / p)
    }

    fn agents_words(room: f64, price: Option<f64>) -> String {
        match price {
            Some(price) if price > 0.0 && room >= price => {
                format!(
                    " item agents: about {} fit, {price:.2} % each.",
                    (room / price).floor()
                )
            }
            Some(price) => format!(" item agents: none fit, {price:.2} % each."),
            None => String::new(),
        }
    }

    pub fn room_words(
        time: &str,
        used: f64,
        line: &Line,
        room: f64,
        when: &str,
        reset: &str,
        price: Option<f64>,
    ) -> String {
        let rule = if room < 0.05 {
            "no room: start only agents the maintainer asked for."
        } else {
            "start agents only within room."
        };
        format!(
            "now {time} · week: used {used:.1} %, line {:.1} % now +{:.1} %/day to {reset}, room {room:.1} % until {when} (all work). {rule}{}",
            line.y0,
            line.per_day(),
            Self::agents_words(room, price),
        )
    }

    fn output(note: &str, agy: bool) -> String {
        crate::devchat::DevChat::context_output(agy, "UserPromptSubmit", note).to_string()
    }

    fn said(tools: &Path) -> Option<String> {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).ok()?;
        let hook: Value = serde_json::from_str(&text).ok()?;
        if !crate::devchat::DevChat::is(&hook) {
            return None;
        }
        let usage = Self::words(&World::real(tools), Timestamp::now().as_millisecond());
        let mode = Self::mode(tools);
        let notes: Vec<String> = [mode, usage].into_iter().flatten().collect();
        (!notes.is_empty())
            .then(|| Self::output(&notes.join("\n\n"), crate::devchat::DevChat::is_agy(&hook)))
    }

    fn mode(tools: &Path) -> Option<String> {
        let home = DevHome::of(tools);
        let told_file = home.join("state/chat-mode-told");
        let told = std::fs::read_to_string(&told_file).ok();
        let now = crate::away::Away::here().mode();
        let note = crate::topics::mode_note(
            now.as_deref(),
            told.as_deref().map(str::trim).filter(|t| !t.is_empty()),
            &home.join("topics"),
        );
        match &now {
            Some(_) => {
                let _ = std::fs::write(&told_file, "away");
            }
            None => {
                let _ = std::fs::remove_file(&told_file);
            }
        }
        note
    }

    pub fn main(tools: &Path) -> i32 {
        if let Some(said) = Self::said(tools) {
            println!("{said}");
        }
        0
    }
}
