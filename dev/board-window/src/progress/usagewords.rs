// What the usage gate does this week, in /progress's words (the TypeScript reader's words.ts gateWords and usage, gate.ts
// gateParts, gateOf, todayOf, stopWords and gatepause.ts overPause), on the typed Usage: "37.4 % of the week · calendar 33.0 % ·
// 4 points ahead" and the gate's words after it: "builds pause past 5 points ahead, builds go on about Thu 14:20, no pause from
// Sun 20:00", "builds never wait", "builds stop at 80 %", or the builds' own line ("builds 36 % of their 40 %").
use super::gatenow::GateNow;
use super::lines::{Lines, LINE};
use crate::budget::allowed_of;
use crate::cmds::usage::figures::Figures as Line;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;

/// The usage gate's words for one figures line
pub struct UsageWords<'a> {
    u: &'a Usage,
    l: &'a Line,
    tz: &'a TimeZone,
}

impl UsageWords<'_> {
    /// What the gate says builds do under a choice that keeps a share, or none: "builds never wait" (the whole week), "builds stop
    /// at 84 %" (work days, a share); none in the others
    fn stop(&self) -> Option<String> {
        match self.u.gate.mode {
            Mode::Whole => Some("builds never wait".into()),
            Mode::Workdays | Mode::Share => Some(format!(
                "builds stop at {} %",
                crate::gate::keep_line(self.u).map_or("unknown".to_string(), |k| k.to_string())
            )),
            _ => None,
        }
    }

    /// The gate's words in parts, from the most to the least needed; none when it is off
    fn parts(&self) -> Vec<String> {
        let (u, l) = (self.u, self.l);
        let g = GateNow::of(u, l, self.tz);
        if !g.on {
            return vec![];
        }
        if l.free {
            return vec!["no pause in the week's last 12 h".into()];
        }
        let opens = (!l.opens.is_empty()).then(|| format!("no pause from {}", l.opens));
        let back = if l.back.is_empty() {
            None
        } else {
            Some(format!("builds go on about {}", l.back))
        };
        let ahead = GateNow::ahead(l);
        // a day's line (rate, auto daily): what the builds used today and their line today
        if let (true, Some(allowed), Some(from)) = (
            u.gate.mode.day_line(),
            allowed_of(u, self.tz),
            u.rate_from(),
        ) {
            let own = (GateNow::builds(u) - from).max(0.0);
            let head = format!(
                "builds {} % of their {} % today",
                Lines::round(own),
                Lines::round(allowed - from)
            );
            return [Some(head), back.filter(|_| g.waits), opens]
                .into_iter()
                .flatten()
                .collect();
        }
        if let Some(budget) = u.budget() {
            let head = format!(
                "builds {} % of their {} %",
                Lines::round(GateNow::builds(u)),
                budget
            );
            return [Some(head), back.filter(|_| g.waits), opens]
                .into_iter()
                .flatten()
                .collect();
        }
        if g.waits {
            return [
                Some(format!("{} % ahead", Lines::tenth(ahead))),
                back,
                opens,
            ]
            .into_iter()
            .flatten()
            .collect();
        }
        let head = if ahead > 0.0 {
            format!(
                "{} % ahead ({} % allowed)",
                Lines::tenth(ahead),
                u.gate.points
            )
        } else {
            "on pace".to_string()
        };
        [Some(head), opens].into_iter().flatten().collect()
    }

    /// What the usage gate does, by what builds may use
    fn words(&self) -> String {
        if let Some(stop) = self.stop() {
            return stop;
        }
        if self.l.free {
            return "no pause in the week's last 12 h".into();
        }
        let parts = self.parts();
        if self.u.gate.mode.own_line() {
            return parts.join(", ");
        }
        let ahead = if self.u.gate.points != 0.0 {
            format!("{} points ahead", self.u.gate.points)
        } else {
            "the calendar".to_string()
        };
        format!(
            "builds pause past {ahead}{}",
            parts
                .iter()
                .skip(1)
                .map(|p| format!(", {p}"))
                .collect::<String>()
        )
    }

    /// "4 points ahead", "3 points to spare" as the line says the pace; an old line's "12 % ahead" is points too
    fn pace(pace: &str) -> String {
        for (side, word) in [
            (" % ahead", "ahead"),
            (" % behind", "to spare"),
            (" % to spare", "to spare"),
        ] {
            if let Some(num) = pace.strip_suffix(side) {
                return format!("{num} points {word}");
            }
        }
        pace.to_string()
    }

    /// Usage in one line: the week against the calendar and the gate, the gate on a line of its own when both do not fit (the week
    /// only: the 5-hour windows never run out, 2026-10-04). A line that cannot be read: unknown, with why
    pub fn lines(u: &Usage, tz: &TimeZone) -> Vec<String> {
        let l = match &u.line {
            Ok(l) => l,
            Err(why) => return vec![format!("  unknown usage: {why}")],
        };
        let mut parts = vec![format!(
            "{} % of the week",
            Lines::tenth(u.used().unwrap_or(l.week))
        )];
        if let Some(cal) = l.calendar {
            parts.push(format!("calendar {} %", Lines::tenth(cal)));
            parts.push(UsageWords::pace(&l.pace));
        }
        let week = format!(
            "  {}",
            parts
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        );
        let gate = if l.calendar.is_some() {
            UsageWords { u, l, tz }.words()
        } else {
            String::new()
        };
        if gate.is_empty() {
            return vec![week];
        }
        let one = format!("{week} · {gate}");
        if Lines::width(&one) <= LINE {
            vec![one]
        } else {
            vec![week, Lines::cut(&format!("  {gate}"), LINE)]
        }
    }
}
