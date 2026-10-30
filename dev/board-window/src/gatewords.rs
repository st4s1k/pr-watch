// What each choice of "Builds may use" does now, in words (the maintainer, 2026-10-30: "the menu says what each choice
// does now"): a menu row's note for every choice, whatever is picked, and the line under the dropdown for the picked
// one. As the terminal board's BuildsMay.tsx noteOf and nowLines, less the go-on time (said once, in the callout).
use crate::budget::allowed_of;
use crate::clock::workday_names;
use crate::curve::{shape_of, KEEP, KEEP_DAY, BUDGET, RATE};
use crate::gate::{builds_of, calendar_of, day_end_of, pace_ms, points_of, used_of};
use crate::gatebox::{day_name, tenth};
use crate::pause::{pause_at, pause_mark};
use crate::read::text;
use crate::theme::Tone;
use jiff::tz::TimeZone;
use serde_json::Value;

/// The gate's choices in the terminal board's order and words (reader/gatemode.ts MODES, BuildsMay.tsx LABELS)
pub const MODES: [(&str, &str); 8] = [
    ("auto", "auto"),
    ("auto-daily", "auto (daily)"),
    ("whole", "the whole week"),
    ("workdays", "all but my work days"),
    ("share", "all but a fixed share"),
    ("calendar", "up to the calendar"),
    ("budget", "their own budget"),
    ("rate", "their own rate"),
];

/// A number and its %, kept together when a line wraps
fn pct(n: f64) -> String {
    format!("{}\u{a0}%", tenth(n))
}

/// The same in whole numbers, for the lines that compare two
fn whole(n: f64) -> String {
    format!("{:.0}\u{a0}%", n)
}

fn or_num(u: &Value, field: &str, or: f64) -> f64 {
    u[field].as_f64().unwrap_or(or)
}

/// "Fri 17:00": where the builds are free from
fn free_words(u: &Value) -> String {
    let sh = shape_of(u);
    format!("{}\u{a0}{:02}:00", day_name(sh.free_day), sh.free_hour as i64)
}

/// The reset, "Mon 07:00"
fn reset_of(u: &Value) -> String {
    text(u, "week_resets").replace(" 02", "").replace(' ', "\u{a0}")
}

/// The work days left, by name; none with no pace line read
fn days_left(u: &Value, tz: &TimeZone) -> Option<Vec<String>> {
    let l = pace_ms(u, tz)?;
    Some(workday_names(l.now, l.to, day_end_of(u), tz))
}

/// The share kept for the work days left, % of the week: the work day's share for each, at most all of it; none with
/// no pace line read. Under a fixed share: that share
fn kept(mode: &str, u: &Value, tz: &TimeZone) -> Option<f64> {
    if mode == "share" {
        return Some(or_num(u, "gate_keep_set", KEEP));
    }
    let days = days_left(u, tz)?.len() as f64;
    Some((or_num(u, "gate_keep_day", KEEP_DAY) * days).min(100.0))
}

/// ": pause at 47.2 %" where the pause line is now, nothing when nothing pauses (the week's last 12 h, no calendar)
pub fn paused(u: &Value, tz: &TimeZone) -> String {
    match (pause_at(u, 0.0, tz), calendar_of(u, tz)) {
        (Some(_), Some(cal)) => format!(": pause at\u{a0}{}", pct(pause_mark(u, cal))),
        _ => String::new(),
    }
}

/// The choice's effect now, a menu row's note ("8 % a work day: stop at 84 % now"), from the live week whatever is picked
pub fn note(mode: &str, u: &Value, tz: &TimeZone) -> String {
    let stop = |kept: Option<f64>| kept.map_or(String::new(), |k| format!(": stop at\u{a0}{} now", pct(100.0 - k)));
    match mode {
        "whole" => "they never wait".into(),
        "workdays" => format!("{} a work day{}", pct(or_num(u, "gate_keep_day", KEEP_DAY)), stop(kept(mode, u, tz))),
        "share" => format!("{} kept{}", pct(or_num(u, "gate_keep_set", KEEP)), stop(kept(mode, u, tz))),
        "calendar" => format!("{} ahead at most{}", pct(points_of(u)), paused(u, tz)),
        "budget" => format!("{} of the week, spread evenly", pct(or_num(u, "gate_budget_set", BUDGET))),
        "rate" => format!("{} a day, no catching up", pct(or_num(u, "gate_rate", RATE))),
        "auto" => {
            let sh = shape_of(u);
            format!(
                "{} a day at first, then {} under the calendar; no limit from {}",
                pct(sh.start),
                pct(sh.under),
                free_words(u)
            )
        }
        _ => match u["gate_auto_day"].as_f64() {
            Some(day) => format!("keeps your {} a work day, the rest evenly", pct(day)),
            None => "learns your work day, the rest evenly".into(),
        },
    }
}

/// How far the builds are from their line: "24 % over it" in red, "1 % under it" in green
fn side(own: f64, allowed: f64) -> (String, Tone) {
    let n = (own.round() - allowed.round()).abs();
    let (word, tone) = if own > allowed { ("over", Tone::Bad) } else { ("under", Tone::Good) };
    let how = if n == 0.0 { "just".to_string() } else { whole(n) };
    (format!("{how} {word} it."), tone)
}

const WAIT: &str = "They wait now.";

/// The line under the dropdown for the picked choice, as sentences each with its tone; the lines that wait say so in red
pub fn now_line(mode: &str, u: &Value, tz: &TimeZone) -> Vec<(String, Tone)> {
    let plain = |words: String| (words, Tone::Plain);
    let wait = |over: bool| over.then(|| (WAIT.to_string(), Tone::Bad));
    let mut line = vec![];
    match mode {
        "whole" => line.push(plain("Builds never wait.".into())),
        "workdays" => {
            let days = days_left(u, tz);
            line.push(plain(match &days {
                None => "Work days left: not read.".into(),
                Some(d) if d.is_empty() => "No work day left: builds may use it all.".into(),
                Some(d) => format!(
                    "{} left: {} stays yours. Builds stop at {}.",
                    d.join(", "),
                    whole(kept(mode, u, tz).unwrap_or(0.0)),
                    whole(100.0 - kept(mode, u, tz).unwrap_or(0.0))
                ),
            }));
            line.extend(wait(kept(mode, u, tz).is_some_and(|k| used_of(u) > 100.0 - k)));
        }
        "share" => {
            let keep = or_num(u, "gate_keep_set", KEEP);
            line.push(plain(format!("Builds stop at {} of the week.", pct(100.0 - keep))));
            line.extend(wait(used_of(u) > 100.0 - keep));
        }
        "calendar" => {
            let on = !paused(u, tz).is_empty();
            let cal = calendar_of(u, tz).filter(|_| on).map(|c| pct(pause_mark(u, c)));
            line.push(plain(cal.map_or("On pace.".to_string(), |at| format!("Pause at\u{a0}{at}."))));
        }
        "budget" | "rate" => line.extend(own_line_words(mode, u, tz)),
        "auto" => {
            let allowed = allowed_of(u, tz);
            line.push(plain(match allowed {
                Some(a) if a >= 100.0 => format!("No limit until {}.", reset_of(u)),
                Some(a) => format!("Builds' line {} now; no limit from {}.", pct(a), free_words(u)),
                None => format!("No limit from {}.", free_words(u)),
            }));
            let over = u["gate_held"] == true || allowed.is_some_and(|a| builds_of(u) > a);
            line.extend(wait(over));
        }
        _ => line.push(plain(daily(u))),
    }
    line
}

/// Budget's and rate's: "Builds used 37 %; their share by now is 13 %," and how far over or under it; a rate's in the
/// day's numbers
fn own_line_words(mode: &str, u: &Value, tz: &TimeZone) -> Vec<(String, Tone)> {
    let plain = |words: String| (words, Tone::Plain);
    let (own, allowed) = (builds_of(u), allowed_of(u, tz));
    let from = u["gate_rate_from"].as_f64().filter(|_| mode == "rate");
    let (today, own, allowed) = match from {
        Some(from) => (true, (own - from).max(0.0), allowed.map(|a| a - from)),
        None => (false, own, allowed),
    };
    let used = format!("Builds used {}{}", whole(own), if today { " today" } else { "" });
    match allowed {
        None => vec![plain(format!("{used}."))],
        Some(allowed) => {
            let line = if today { "their line now is" } else { "their share by now is" };
            vec![plain(format!("{used}; {line} {},", whole(allowed))), side(own, allowed)]
        }
    }
}

/// Auto (daily)'s sentence, the maintainer's own words
fn daily(u: &Value) -> String {
    let room = (100.0 - or_num(u, "week_used", 0.0) - or_num(u, "gate_keep", 0.0)).max(0.0);
    format!(
        "You use about {:.1}\u{a0}% a work day, and {:.0}\u{a0}% stays yours. Builds get {room:.0}\u{a0}% until {}, \
         evenly.",
        or_num(u, "gate_auto_day", 0.0),
        or_num(u, "gate_keep", 0.0),
        reset_of(u)
    )
}
