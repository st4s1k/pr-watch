// The plain `usage` run (part 5 of the item "The devboard's usage figures and its own eight
// commands run in Rust"): the units used, the week (and the 5 h window when the plan has one) from the figures (figures.rs) in one line of words, per day, the biggest
// sessions (sessions.rs) and the builds' own share. The second line is what the get-usage skill reads: keep its words.
use super::figures::{figures_of, Figures};
use super::logs::{load_all, sum, Row};
use super::look::said;
use super::series::{parts, runner_ids, share};
use super::sessions;
use super::week::line_start;
use super::{World, WEEK};
use crate::reader::gaterule::{Gate, Mode};
use std::collections::BTreeMap;

const M: f64 = 1e6; // units are said in millions

/// The 5 h window's part of the second line, with its " · " after it; nothing on a plan with no 5 h window
fn window_part(f: &Figures) -> String {
    if f.no_window {
        return String::new();
    }
    let resets = &f.window_resets;
    match (f.window, f.estimated) {
        (Some(_), false) if resets == "none open" => "0 % of this 5 h window (none open) · ".into(),
        (Some(win), false) => format!("{win:.0} % of this 5 h window (resets {resets}) · "),
        (Some(win), true) => format!("≈ {win:.0} % of this 5 h window (resets {resets}) · "),
        (None, true) if !f.read_at.is_empty() => "the 5 h window of the last reading has ended · ".into(),
        (None, true) => "no 5 h window open · ".into(),
        (None, false) => String::new(),
    }
}

/// The builds' own use against their line, by the gate's mode, with its comma first; nothing when they have no line
fn builds_part(f: &Figures, g: &Gate) -> String {
    let Some(builds) = f.builds else { return String::new() };
    let (allowed, from) = (f.allowed.unwrap_or_default(), f.from.unwrap_or_default());
    match g.mode {
        Mode::Rate => format!(", builds {builds:.1} % of their {allowed:.1} % ({} % at the start, {} % a day)", g.rate_start, g.rate),
        Mode::AutoDaily => format!(
            ", builds {builds:.1} % of their {allowed:.1} % today (from {from:.1} %, {:.1} % a day), you about {:.1} % a work day",
            f.day_rate.unwrap_or_default(),
            f.day.unwrap_or_default()
        ),
        Mode::Auto if f.no_limit => format!(", builds {builds:.1} % of their {allowed:.1} % (they have no limit until {})", f.reset()),
        Mode::Auto => format!(", builds {builds:.1} % of their {allowed:.1} % ({:.1} % under the calendar)", f.calendar.unwrap_or_default() - allowed),
        Mode::Budget => format!(", builds {builds:.1} % of their {} %", g.budget),
        _ => String::new(),
    }
}

/// The second line when the week is known: the 5 h window, the week and its pace, the builds, the gate's times, the tenths
/// and where the numbers come from. Pure
pub fn second(f: &Figures, g: &Gate) -> String {
    let plan = if f.plan.is_empty() { String::new() } else { format!("{} · ", f.plan) };
    let mut s = format!("  {plan}{}{}{:.0} % of the week (resets {}), ", window_part(f), if f.estimated { "≈ " } else { "" }, f.week, f.week_resets);
    s += &format!("{:.0} % a day left to spend; calendar {:.1} %, {}", f.left_a_day.unwrap_or_default(), f.calendar.unwrap_or_default(), f.pace);
    if !f.refill.is_empty() {
        s += &format!(" since the refill of {}", f.refill);
    }
    s += &builds_part(f, g);
    if !f.back.is_empty() {
        s += &format!(", on pace again about {}", f.back);
    }
    if f.free {
        s += ", no pause now (the week's last 12 h)";
    } else if !f.opens.is_empty() {
        s += &format!(", no pause from {}", f.opens);
    }
    if let Some(used) = f.week_used {
        s += &format!(", {used} % with this Mac's use since it reached {:.0} %", f.week);
    }
    if !f.estimated {
        s += " (live, from Anthropic)";
    } else if !f.read_at.is_empty() {
        s += &format!(" (from the reading of {} on)", f.read_at);
    }
    s
}

/// The units of each day, in date order: "Mon 13 12.3 M · Tue 14 4.0 M"
fn per_day(w: &World, rows: &[Row]) -> String {
    let mut days: BTreeMap<String, (String, f64)> = BTreeMap::new();
    for r in rows {
        let day = days.entry(said(w, r.at, "%Y-%m-%d")).or_insert_with(|| (said(w, r.at, "%a %d"), 0.0));
        day.1 += r.units;
    }
    days.values().map(|(label, units)| format!("{label} {:.1} M", units / M)).collect::<Vec<_>>().join(" · ")
}

/// This Mac's midnight today, in ms
fn midnight(w: &World, now: i64) -> i64 {
    jiff::Timestamp::from_millisecond(now).ok().and_then(|t| t.to_zoned(w.tz.clone()).start_of_day().ok()).map_or(now, |z| z.timestamp().as_millisecond())
}

/// `usage` with no arguments, as the lines it prints
pub fn report(w: &World, now: i64) -> String {
    let rows = load_all(w, now - WEEK);
    let g = Gate::read(w.json(&w.state("gate.json")).as_ref());
    let total = |since: i64| sum(&rows, |r| r.at >= since) / M;
    let mut out = vec![format!("last 5 h {:.1} M · today {:.1} M · 7 days {:.1} M units", total(now - 5 * super::HOUR), total(midnight(w, now)), total(now - WEEK))];
    let figures = figures_of(w, now, &rows);
    out.push(match &figures {
        Ok((f, _, _)) => second(f, &g),
        Err(why) => format!("  ({why})"),
    });
    out.push(format!("per day: {}", per_day(w, &rows)));
    out.push("biggest this week:".into());
    out.extend(sessions::lines(w, &rows, 8));
    if let Ok((_, used, week_reset)) = figures {
        let begin = line_start(w, week_reset, now);
        let (mine, theirs) = parts(&rows, &w.projects().to_string_lossy(), &runner_ids(w, begin));
        out.push(format!(
            "builds {:.1} % of the week since {} (the runners' own sessions) · PR Watch {:.1} %",
            share(&mine, &rows, used, begin, now),
            said(w, begin, "%a %H:%M"),
            share(&theirs, &rows, used, begin, now)
        ));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live() -> Figures {
        Figures {
            window: Some(37.0),
            window_resets: "16:00".into(),
            week: 41.0,
            week_resets: "Mon 02 07:00".into(),
            week_used: Some(41.3),
            calendar: Some(50.0),
            pace: "8.7 % to spare".into(),
            opens: "Sun 20:00".into(),
            refill: "Wed 10:00".into(),
            left_a_day: Some(12.0),
            ..Figures::default()
        }
    }

    #[test]
    fn second_line_says_each_source() {
        let g = Gate::default();
        assert_eq!(
            second(&live(), &g),
            "  37 % of this 5 h window (resets 16:00) · 41 % of the week (resets Mon 02 07:00), 12 % a day left to spend; \
             calendar 50.0 %, 8.7 % to spare since the refill of Wed 10:00, no pause from Sun 20:00, \
             41.3 % with this Mac's use since it reached 41 % (live, from Anthropic)"
        );
        let anchored = Figures { estimated: true, window: None, read_at: "Tue 10:00".into(), week_used: None, refill: String::new(), ..live() };
        assert_eq!(
            second(&anchored, &g),
            "  the 5 h window of the last reading has ended · ≈ 41 % of the week (resets Mon 02 07:00), 12 % a day left to spend; \
             calendar 50.0 %, 8.7 % to spare, no pause from Sun 20:00 (from the reading of Tue 10:00 on)"
        );
        let estimate = Figures { read_at: String::new(), free: true, opens: String::new(), back: "Thu 14:20".into(), ..anchored };
        assert_eq!(
            second(&estimate, &g),
            "  no 5 h window open · ≈ 41 % of the week (resets Mon 02 07:00), 12 % a day left to spend; \
             calendar 50.0 %, 8.7 % to spare, on pace again about Thu 14:20, no pause now (the week's last 12 h)"
        );
        let none_open = Figures { window_resets: "none open".into(), window: Some(0.0), ..live() };
        assert!(second(&none_open, &g).starts_with("  0 % of this 5 h window (none open) · 41 % of the week"));
        let no_window = Figures { window: None, window_resets: String::new(), ..live() };
        assert!(second(&no_window, &g).starts_with("  41 % of the week"));
    }

    #[test]
    fn builds_words_follow_the_mode() {
        let with = |mode: Mode, f: Figures| builds_part(&f, &Gate { mode, budget: 40.0, ..Gate::default() });
        let base = Figures { builds: Some(3.1), allowed: Some(4.0), from: Some(2.0), calendar: Some(5.0), week_resets: "Mon 02 07:00".into(), ..Figures::default() };
        assert_eq!(with(Mode::Rate, base.clone()), ", builds 3.1 % of their 4.0 % (0 % at the start, 5 % a day)");
        let daily = Figures { day_rate: Some(1.2), day: Some(7.6), ..base.clone() };
        assert_eq!(with(Mode::AutoDaily, daily), ", builds 3.1 % of their 4.0 % today (from 2.0 %, 1.2 % a day), you about 7.6 % a work day");
        assert_eq!(with(Mode::Auto, base.clone()), ", builds 3.1 % of their 4.0 % (1.0 % under the calendar)");
        let free = Figures { allowed: Some(100.0), no_limit: true, ..base.clone() };
        let full = Figures { allowed: Some(100.0), ..base.clone() }; // the curve at 100 %, not yet free
        assert_eq!(with(Mode::Auto, free), ", builds 3.1 % of their 100.0 % (they have no limit until Mon 07:00)");
        assert_eq!(with(Mode::Auto, full), ", builds 3.1 % of their 100.0 % (-95.0 % under the calendar)");
        assert_eq!(with(Mode::Budget, base.clone()), ", builds 3.1 % of their 40 %");
        assert_eq!(with(Mode::Whole, Figures { builds: None, ..base }), "");
    }
}
