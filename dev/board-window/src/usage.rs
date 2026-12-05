use crate::cards::split;
use crate::cmds::usage::gate::GateRun;
use crate::controls::Controls;
use crate::gatewords::GateWords;
use crate::read::{next_build, quota as quota_of, usage as usage_of};
use crate::reader::gaterule::{Mode, MODES};
use crate::reader::quota::{Quota, Span};
use crate::reader::sources::Pool;
use crate::reader::usage::Usage;
use crate::run::cmd;
use crate::theme::{Tone, RED, TEXT2, TEXT3, VIOLET};
use crate::week::WeekAxis;
use crate::weekchart::WeekChart;
use crate::Board;
use eframe::egui::{RichText, Ui};
use jiff::tz::TimeZone;
pub use prw_ui::usage::{legend, swatch, Mark, Swatch};
use prw_ui::usage::{Figure, FigurePill};

pub struct UsageCard;

pub struct SourceRow {
    pub name: String,
    pub words: String,
    pub colour: eframe::egui::Color32,
}

impl UsageCard {
    pub fn usage(ui: &mut Ui, b: &mut Board) {
        crate::cards::section(
            ui,
            b,
            true,
            &crate::cards::Head::new("USAGE", "Usage").facts(Self::plan_fact(&usage_of(&b.read))),
            |_, _| {},
            |ui, b| {
                let u = usage_of(&b.read);
                Self::figures(ui, &u);
                split(ui);
                let day = b.picks.get("chart").is_some_and(|p| p == "Day");
                if let Err(why) = &u.series {
                    ui.label(RichText::new(why).color(RED));
                    ui.horizontal_wrapped(|ui| Self::mode_pick(ui, b, &u));
                } else if day {
                    crate::dayview::DayView::day(ui, b, &u);
                } else {
                    ui.horizontal_wrapped(|ui| {
                        Self::chart_pick(ui, b);
                        Self::mode_pick(ui, b, &u);
                        legend(ui, &WeekChart::legend(&u));
                    });
                    WeekChart::week(ui, b, &u);
                }
                let s = crate::read::settings(&b.read);
                let q = quota_of(&b.read);
                let mut rows = Self::source_rows(&u, s.api_credit);
                rows.extend(Self::agy_rows(s.antigravity_on, q.as_ref()));
                Self::sources(ui, &rows);
                split(ui);
                Self::gate(ui, b, &u);
            },
        );
    }

    pub fn source_rows(u: &Usage, credit_on: bool) -> Vec<SourceRow> {
        let mut rows = vec![];
        if let Some(line) = u.line() {
            if let Some(used) = line.extra_used {
                let words = match line.extra_limit.filter(|c| *c > 0.0) {
                    Some(cap) => format!(
                        "{} of {} this month · {:.0} %",
                        money(used),
                        money(cap),
                        used / cap * 100.0
                    ),
                    None => format!("{} this month", money(used)),
                };
                rows.push(SourceRow {
                    name: "Extra usage".into(),
                    words,
                    colour: VIOLET,
                });
            }
        }
        match &u.credit {
            Ok(Some(c)) if credit_on || c.week > 0.0 => rows.push(SourceRow {
                name: "Claude API credit".into(),
                words: format!("{} this week · {} since on", money(c.week), money(c.spent)),
                colour: TEXT2,
            }),
            Err(why) => rows.push(SourceRow {
                name: "Claude API credit".into(),
                words: why.clone(),
                colour: RED,
            }),
            _ => {}
        }
        rows
    }

    pub fn agy_rows(on: bool, quota: Option<&Quota>) -> Vec<SourceRow> {
        if !on {
            return vec![];
        }
        let Some(q) = quota else {
            return vec![SourceRow {
                name: "Antigravity".into(),
                words: "not read yet".into(),
                colour: TEXT3,
            }];
        };
        if let Some(err) = &q.error {
            return vec![SourceRow {
                name: "Antigravity".into(),
                words: err.clone(),
                colour: RED,
            }];
        }
        if q.limits.is_empty() {
            return vec![SourceRow {
                name: "Antigravity".into(),
                words: "not read yet".into(),
                colour: TEXT3,
            }];
        }
        let read_hm = jiff::Timestamp::from_second(q.at).map_or_else(
            |_| String::new(),
            |t| {
                t.to_zoned(TimeZone::system())
                    .strftime("read %H:%M")
                    .to_string()
            },
        );
        let mut rows = Vec::new();
        for (pool, label) in [
            (Pool::Claude, "Antigravity Claude"),
            (Pool::Gemini, "Antigravity Gemini"),
        ] {
            let matching: Vec<_> = q.limits.iter().filter(|l| l.matches_pool(pool)).collect();
            if matching.is_empty() {
                continue;
            }
            let five_h = matching
                .iter()
                .find(|l| l.span == Span::FiveHours)
                .and_then(|l| l.left)
                .map(|n| format!("{n} % 5h left"));
            let week = matching
                .iter()
                .find(|l| l.span == Span::Week)
                .and_then(|l| l.left)
                .map(|n| format!("{n} % week left"));
            let parts: Vec<String> = [five_h, week]
                .into_iter()
                .flatten()
                .chain((!read_hm.is_empty()).then(|| read_hm.clone()))
                .collect();
            if parts.is_empty() {
                continue;
            }
            let empty = matching.iter().any(|l| l.left == Some(0));
            rows.push(SourceRow {
                name: label.into(),
                words: parts.join(" · "),
                colour: if empty { RED } else { TEXT2 },
            });
        }
        if rows.is_empty() {
            rows.push(SourceRow {
                name: "Antigravity".into(),
                words: "not read yet".into(),
                colour: TEXT3,
            });
        }
        rows
    }

    pub fn sources(ui: &mut Ui, rows: &[SourceRow]) {
        if rows.is_empty() {
            return;
        }
        split(ui);
        crate::parts::grid(ui, "source rows", 2, |ui| {
            for r in rows {
                crate::parts::row(ui, &r.name, |ui| {
                    ui.label(RichText::new(&r.words).color(r.colour));
                });
            }
        });
    }

    pub fn chart_pick(ui: &mut Ui, b: &mut Board) {
        Controls::pick(ui, b, "chart", "Week", &["Week", "Day"], None, |_| vec![]);
        if b.picks.get("chart").is_some_and(|p| p == "Week") {
            b.day = None;
        }
        ui.add_space(4.0);
    }

    pub fn tone(u: &Usage) -> Tone {
        let Some(ahead) = u
            .used()
            .zip(u.line().and_then(|l| l.calendar))
            .map(|(used, calendar)| used - calendar)
        else {
            return Tone::Plain;
        };
        if ahead > crate::gate::points_of(u) {
            Tone::Bad
        } else if ahead > 0.0 {
            Tone::Warn
        } else {
            Tone::Plain
        }
    }

    fn week_pills(u: &Usage) -> Vec<FigurePill> {
        let mut all = vec![FigurePill {
            words: u.line().map_or(String::new(), |l| l.pace.clone()),
            tone: Self::tone(u),
            hover: String::new(),
        }];
        if let Some(p) = &u.held {
            let (words, tone) = GateWords::hold(p);
            all.push(FigurePill {
                words,
                tone,
                hover: String::new(),
            });
        }
        all
    }

    fn plan_fact(u: &Usage) -> Vec<crate::parts::Fact> {
        u.line()
            .filter(|l| !l.plan.is_empty())
            .map(|l| vec![crate::parts::fact(&l.plan, "plan", Tone::Plain)])
            .unwrap_or_default()
    }

    pub fn runs_words(u: &Usage, reset: &str) -> (String, Tone) {
        if u.used().is_some_and(|used| used >= 100.0) {
            return ("Out".into(), Tone::Bad);
        }
        match WeekChart::runs_out(u) {
            Some(x) => (WeekAxis::when(x), Tone::Bad),
            None => (format!("Not before {reset}"), Tone::Good),
        }
    }

    pub fn figures(ui: &mut Ui, u: &Usage) {
        let Some(line) = u.line() else {
            if let Err(why) = &u.line {
                ui.label(RichText::new(why).color(RED));
            }
            return;
        };
        let reset = line.reset();
        let (runs, runs_tone) = Self::runs_words(u, &reset);
        let now = crate::gate::now_ms(u, &TimeZone::system());
        let active = u.gate.mode == Mode::Calendar
            && !u.gate.follow_line
            && crate::spend::spend_now(&u.gate, now) > 0.0;
        let runs_note = if active {
            match WeekChart::runs_out_base(u) {
                Some(base) => {
                    let was = WeekAxis::when(base);
                    if was == runs {
                        "at this week's pace".into()
                    } else {
                        format!("was {was}")
                    }
                }
                None if WeekChart::runs_out(u).is_some() => format!("was not before {reset}"),
                None => "at this week's pace".into(),
            }
        } else {
            "at this week's pace".into()
        };
        let window = line.window.map(|w| Figure {
            name: "5-hour window".into(),
            value: format!("{w:.0} %"),
            tone: Tone::Plain,
            pills: vec![],
            note: format!("Resets {}", line.window_resets),
        });
        let all: Vec<Figure> = window
            .into_iter()
            .chain([
                Figure {
                    name: "This week".into(),
                    value: format!("{:.1} %", line.week_used.unwrap_or(line.week)),
                    tone: Tone::Plain,
                    pills: Self::week_pills(u),
                    note: format!("Resets {reset}"),
                },
                Figure {
                    name: "Calendar".into(),
                    value: line
                        .calendar
                        .map_or("unknown".to_string(), |c| format!("{c:.1} %")),
                    tone: Tone::Plain,
                    pills: vec![],
                    note: "of the week gone".into(),
                },
                Figure {
                    name: "Runs out".into(),
                    value: runs,
                    tone: runs_tone,
                    pills: vec![],
                    note: runs_note,
                },
            ])
            .collect();
        prw_ui::usage::figures(ui, &all);
    }

    fn who(u: &Usage) -> Option<(f64, f64)> {
        let s = u
            .series()
            .filter(|s| !s.builds.is_empty() && !s.prwatch.is_empty())?;
        let last = |path: &[[f64; 2]]| path.last().map_or(0.0, |p| p[1]);
        let p = last(&s.prwatch);
        Some((u.used()? - last(&s.builds) - p, p))
    }

    fn who_line(u: &Usage) -> Option<String> {
        let (s, p) = Self::who(u)?;
        let (s, p) = (GateRun::whole(s), GateRun::whole(p));
        Some(format!(
            "Your sessions {s}\u{a0}%, PR Watch {p}\u{a0}%: the gate never stops these."
        ))
    }

    pub fn mode_pick(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let tz = TimeZone::system();
        let labels: Vec<&str> = MODES.iter().map(|m| GateWords::label(*m)).collect();
        let notes: Vec<String> = MODES.iter().map(|m| GateWords::note(*m, u, &tz)).collect();
        ui.label(RichText::new("Builds may use").color(TEXT2));
        Controls::pick_noted(
            ui,
            b,
            "builds may use",
            GateWords::label(u.gate.mode),
            &labels,
            &notes,
            |picked| {
                let key = MODES
                    .iter()
                    .find(|m| GateWords::label(**m) == picked)
                    .map_or(Mode::default(), |m| *m)
                    .key();
                cmd(&["gate-set", &format!("{{\"mode\":\"{key}\"}}")])
            },
        );
        if u.gate.mode == Mode::Calendar {
            ui.label(RichText::new("Follow the week's line").color(TEXT2));
            Controls::flip(ui, b, "Follow the week's line", u.gate.follow_line, |on| {
                cmd(&["gate-set", &format!("{{\"follow_line\":{on}}}")])
            });
        }
    }

    fn gate(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let tz = TimeZone::system();
        let mode = u.gate.mode;
        let next = next_build(&b.read);
        if !next.is_empty() {
            ui.label(RichText::new(format!("Next build about {next}.")).color(TEXT2));
        }
        for why in ["gate.json", "mode"]
            .iter()
            .filter_map(|key| u.gate.bad.get(*key))
        {
            ui.label(RichText::new(why).color(RED));
        }
        crate::gatebox::grid(ui, b, u, &tz);
        ui.horizontal_wrapped(|ui| {
            for (words, tone) in GateWords::now_line(mode, u, &tz) {
                let colour = if tone == Tone::Plain {
                    TEXT3
                } else {
                    tone.colour()
                };
                ui.label(RichText::new(words).color(colour));
            }
        });
        if let Some(line) = Self::who_line(u) {
            ui.label(RichText::new(line).color(TEXT3));
        }
    }
}

pub fn money(usd: f64) -> String {
    if usd.fract() == 0.0 {
        format!("${usd:.0}")
    } else {
        format!("${usd:.2}")
    }
}

#[cfg(test)]
#[path = "tests/usage.rs"]
mod tests;
