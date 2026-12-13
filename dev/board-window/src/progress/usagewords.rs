use super::gatenow::GateNow;
use super::lines::{Lines, LINE};
use crate::cmds::usage::figures::Figures as Line;
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use std::fmt::Write as _;

pub struct UsageWords<'a> {
    u: &'a Usage,
    l: &'a Line,
}

impl UsageWords<'_> {
    fn stop(&self) -> Option<String> {
        match self.u.gate.mode {
            Mode::Whole => Some("builds never wait".into()),
            Mode::Workdays => Some(format!(
                "builds stop at {} %",
                crate::gate::keep_line(self.u).map_or("unknown".to_string(), |k| k.to_string())
            )),
            Mode::Calendar => None,
        }
    }

    fn line_words(&self) -> Option<String> {
        let [line, room] = self.u.room.filter(|_| self.u.gate.follow_line)?;
        Some(format!(
            "the week's line is at {} %, room {} %",
            Lines::tenth(line),
            Lines::tenth(room)
        ))
    }

    fn parts(&self) -> Vec<String> {
        let (u, l) = (self.u, self.l);
        let g = GateNow::of(u, l);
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
        let head = if ahead > 0.0 && self.line_words().is_some() {
            format!(
                "{} % ahead ({})",
                Lines::tenth(ahead),
                self.line_words().unwrap_or_default()
            )
        } else if ahead > 0.0 {
            format!(
                "{} % ahead ({} % allowed)",
                Lines::tenth(ahead),
                crate::gatebox::tenth(crate::gate::points_of(u))
            )
        } else {
            "on pace".to_string()
        };
        [Some(head), opens].into_iter().flatten().collect()
    }

    fn words(&self) -> String {
        if let Some(stop) = self.stop() {
            return stop;
        }
        if self.l.free {
            return "no pause in the week's last 12 h".into();
        }
        let parts = self.parts();
        let pts = crate::gate::points_of(self.u);
        let ahead = if let Some([line, room]) = self.u.room.filter(|_| self.u.gate.follow_line) {
            format!(
                "the week's line at {} %, room {} %",
                Lines::tenth(line),
                Lines::tenth(room)
            )
        } else if pts == 0.0 {
            "the calendar".to_string()
        } else {
            format!("{} points ahead", crate::gatebox::tenth(pts))
        };
        format!(
            "builds pause past {ahead}{}",
            parts.iter().skip(1).fold(String::new(), |mut out, p| {
                let _ = write!(out, ", {p}");
                out
            })
        )
    }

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

    pub fn lines_for(
        step: crate::reader::sources::Step,
        pace: &Usage,
        claude: &Usage,
    ) -> Vec<String> {
        match step {
            crate::reader::sources::Step::Subscription => Self::lines(pace),
            crate::reader::sources::Step::Agy(_, crate::reader::sources::Way::Subscription) => {
                let mut rows = Self::lines(pace);
                if let Some(first) = rows.first_mut() {
                    *first = format!("  {} · {}", step.short_name(), first.trim_start());
                }
                rows
            }
            crate::reader::sources::Step::Api => match &claude.credit {
                Ok(Some(c)) => vec![format!(
                    "  {} · {} this week · {} since on",
                    step.short_name(),
                    crate::usage::money(c.week),
                    crate::usage::money(c.spent)
                )],
                Ok(None) => vec![format!("  {} · $0 this week", step.short_name())],
                Err(why) => vec![format!("  unknown usage: {why}")],
            },
            crate::reader::sources::Step::Agy(_, crate::reader::sources::Way::Api) => {
                vec![format!("  {} · API (not paced)", step.short_name())]
            }
        }
    }

    pub fn lines(u: &Usage) -> Vec<String> {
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
            UsageWords { u, l }.words()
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
