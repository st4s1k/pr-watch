// The Usage card: up to four figures (the 5-hour window, the week, the calendar, when the week runs out) in a row
// when each fits in its cell with its name above it, else a column, "Week" or "Day" over the chart with what each line
// is beside it, the week as a chart (weekchart.rs) or one day of it (dayview.rs), then what the gate lets the builds
// use: three blocks straight in the section, split by hairlines, none in a box.
use crate::cards::split;
use crate::cmds::usage::gate::GateRun;
use crate::controls::Controls;
use crate::gatewords::GateWords;
use crate::quota;
use crate::read::{next_build, usage as usage_of};
use crate::reader::gaterule::{Mode, MODES};
use crate::reader::quota::{Limit, Quota, Span};
use crate::reader::usage::Usage;
use crate::run::cmd;
use crate::theme::{Tone, RED, TEXT2, TEXT3, VIOLET};
use crate::week::WeekAxis;
use crate::weekchart::WeekChart;
use crate::Board;
use crate::Error;
use eframe::egui::{RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;
pub use prw_ui::usage::{legend, swatch, Mark, Swatch};
use prw_ui::usage::{Figure, FigurePill};

/// The Usage card
pub struct UsageCard;

/// One row under the chart: its name, its words and their colour
pub struct SourceRow {
    pub name: String,
    pub words: String,
    pub colour: eframe::egui::Color32,
    /// Grey words after the row's own: "read 17:35"
    pub note: Option<String>,
}

impl UsageCard {
    pub fn usage(ui: &mut Ui, b: &mut Board) {
        crate::cards::section(
            ui,
            b,
            true,
            crate::cards::Head::new("USAGE", "Usage").facts(Self::plan_fact(&usage_of(&b.read))),
            |_, _| {},
            |ui, b| {
                let u = usage_of(&b.read);
                // three blocks, split by hairlines: the figures, the chart, the gate
                Self::figures(ui, &u);
                split(ui);
                let day = b.picks.get("chart").is_some_and(|p| p == "Day");
                if let Err(why) = &u.series {
                    ui.label(RichText::new(why).color(RED)); // the week hour by hour is not read: no chart, and why
                } else if day {
                    crate::dayview::DayView::day(ui, b, &u);
                } else {
                    ui.horizontal_wrapped(|ui| {
                        Self::chart_pick(ui, b);
                        legend(ui, &WeekChart::legend(&u));
                    });
                    WeekChart::week(ui, b, &u);
                }
                let s = crate::read::settings(&b.read);
                let mut rows = Self::source_rows(&u, s.api_credit);
                let now = Timestamp::now().as_second();
                rows.extend(Self::agy_rows(
                    &crate::read::quota(&b.read),
                    s.antigravity_on,
                    now,
                    &TimeZone::system(),
                ));
                Self::sources(ui, &rows);
                split(ui);
                Self::gate(ui, b, &u);
            },
        );
    }

    /// The rows under the chart: the month's extra usage and the API credit, only those with something to say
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
                    note: None,
                });
            }
        }
        match &u.credit {
            Ok(Some(c)) if credit_on || c.week > 0.0 => rows.push(SourceRow {
                name: "API credit".into(),
                words: format!("{} this week · {} since on", money(c.week), money(c.spent)),
                colour: TEXT2,
                note: None,
            }),
            Err(why) => rows.push(SourceRow {
                name: "API credit".into(),
                words: why.clone(),
                colour: RED,
                note: None,
            }),
            _ => {}
        }
        rows
    }

    /// The Antigravity rows from the last read of agy's quota, while its switch is on
    /// A row for each family in the order agy gave them ("week 9 % left · refills Sat 28 Nov · 5 h 100 %"), then a red row
    /// for each line it could not read; "read HH:MM" in grey beside the first. Not read yet, or agy failed, is one row too
    pub fn agy_rows(
        quota: &Option<Result<Quota, Error>>,
        on: bool,
        now: i64,
        zone: &TimeZone,
    ) -> Vec<SourceRow> {
        let row = |words: String, colour| SourceRow {
            name: "Antigravity".into(),
            words,
            colour,
            note: None,
        };
        let q = match quota {
            _ if !on => return vec![],
            None => return vec![row("not read yet".into(), TEXT3)],
            Some(Err(why)) => return vec![row(why.to_string(), RED)],
            Some(Ok(q)) => q,
        };
        let mut families: Vec<&str> = vec![];
        for l in q.limits.iter().flatten() {
            if !families.contains(&l.family.as_str()) {
                families.push(&l.family);
            }
        }
        let mut rows: Vec<SourceRow> = families
            .iter()
            .map(|family| {
                let of = |span| {
                    q.limits
                        .iter()
                        .flatten()
                        .find(|l| l.family == *family && l.span == span)
                };
                let left = |l: &Limit| l.left.map_or("off".into(), |n| format!("{n} % left"));
                let mut parts = vec![];
                if let Some(week) = of(Span::Week) {
                    parts.push(format!("week {}", left(week)));
                    if let Some(refill) = week
                        .refill
                        .filter(|r| *r > now)
                        .and_then(|r| Timestamp::from_second(r).ok())
                    {
                        parts.push(format!(
                            "refills {}",
                            refill.to_zoned(zone.clone()).strftime("%a %-d %b")
                        ));
                    }
                }
                if let Some(five) = of(Span::FiveHours) {
                    parts.push(format!(
                        "5 h {}",
                        five.left.map_or("off".into(), |n| format!("{n} %"))
                    ));
                }
                let tone =
                    quota::tone_of(q.limits.iter().flatten().filter(|l| l.family == *family));
                let colour = if tone == Tone::Plain {
                    TEXT2
                } else {
                    tone.colour()
                };
                let name = family
                    .trim_end_matches(" models")
                    .trim_end_matches(" Models");
                SourceRow {
                    name: name.into(),
                    words: parts.join(" · "),
                    colour,
                    note: None,
                }
            })
            .collect();
        rows.extend(
            q.limits
                .iter()
                .filter_map(|l| l.as_ref().err())
                .map(|why| row(why.clone(), RED)),
        );
        if let Some(first) = rows.first_mut() {
            first.note = Some(format!("read {}", quota::hm(q.at, zone)));
        }
        rows
    }

    /// The rows under a hairline; no rows, nothing drawn
    pub fn sources(ui: &mut Ui, rows: &[SourceRow]) {
        if rows.is_empty() {
            return;
        }
        split(ui);
        crate::parts::grid(ui, "source rows", 2, |ui| {
            for r in rows {
                crate::parts::row(ui, &r.name, |ui| {
                    ui.label(RichText::new(&r.words).color(r.colour));
                    if let Some(note) = &r.note {
                        ui.label(RichText::new(note).color(TEXT3));
                    }
                });
            }
        });
    }

    /// "Week" or "Day": which chart the card shows
    pub fn chart_pick(ui: &mut Ui, b: &mut Board) {
        Controls::pick(
            ui,
            b,
            "chart",
            "Week",
            &["Week", "Day"],
            &[],
            None,
            |_| vec![],
        ); // the view only
        if b.picks.get("chart").is_some_and(|p| p == "Week") {
            b.day = None;
        }
        ui.add_space(4.0);
    }

    /// The week's tone, from the number only: red once ahead of the calendar by more than the gate's points, amber when
    /// ahead, grey when not. The gate's hold is not in it
    pub fn tone(u: &Usage) -> Tone {
        let Some(ahead) = u
            .used()
            .zip(u.line().and_then(|l| l.calendar))
            .map(|(used, calendar)| used - calendar)
        else {
            return Tone::Plain; // not both known: no claim
        };
        if ahead > u.gate.points {
            Tone::Bad
        } else if ahead > 0.0 {
            Tone::Warn
        } else {
            Tone::Plain
        }
    }

    /// The pills beside the week: how far ahead or behind, then the gate's words in grey ("Waits for room · 17:35") while it
    /// holds the builds; the words say the time, so no hover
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

    /// The plan's name beside the card's title, when the login said it
    fn plan_fact(u: &Usage) -> Vec<crate::parts::Fact> {
        u.line()
            .filter(|l| !l.plan.is_empty())
            .map(|l| vec![crate::parts::fact(&l.plan, "plan", Tone::Plain)])
            .unwrap_or_default()
    }

    /// "Out" in red at 100 %; else when the week runs out, red; or "Not before <reset>" in green when it lasts to the reset
    pub fn runs_words(u: &Usage, reset: &str) -> (String, Tone) {
        if u.used().is_some_and(|used| used >= 100.0) {
            return ("Out".into(), Tone::Bad);
        }
        match WeekChart::runs_out(u) {
            Some(x) => (WeekAxis::when(x), Tone::Bad),
            None => (format!("Not before {reset}"), Tone::Good),
        }
    }

    /// The four figures (the 5-hour window, the week, the calendar, when the week runs out), drawn by `prw_ui::usage::figures`
    pub fn figures(ui: &mut Ui, u: &Usage) {
        let Some(line) = u.line() else {
            if let Err(why) = &u.line {
                ui.label(RichText::new(why).color(RED));
            }
            return;
        };
        let reset = line.reset();
        let (runs, runs_tone) = Self::runs_words(u, &reset);
        // a plan with no 5-hour limit has no such figure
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
                    note: "at this week's pace".into(),
                },
            ])
            .collect();
        prw_ui::usage::figures(ui, &all);
    }

    /// Your own sessions' share and PR Watch's: what is left of the week's use after the builds, and PR Watch's line; none while
    /// the week used or a course is not read: a course not read is not 0
    fn who(u: &Usage) -> Option<(f64, f64)> {
        let s = u
            .series()
            .filter(|s| !s.builds.is_empty() && !s.prwatch.is_empty())?;
        let last = |path: &[[f64; 2]]| path.last().map_or(0.0, |p| p[1]);
        let p = last(&s.prwatch);
        Some((u.used()? - last(&s.builds) - p, p))
    }

    /// The card's words on who used the week: a share that rounds to 0 says "0", never "-0"
    fn who_line(u: &Usage) -> Option<String> {
        let (s, p) = Self::who(u)?;
        let (s, p) = (GateRun::whole(s), GateRun::whole(p));
        Some(format!(
            "Your sessions {s}\u{a0}%, PR Watch {p}\u{a0}%: the gate never stops these."
        ))
    }

    /// What the gate lets the builds use, and what it never stops
    fn gate(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let tz = TimeZone::system();
        let mode = u.gate.mode;
        let shown = GateWords::label(mode);
        let labels: Vec<&str> = MODES.iter().map(|m| GateWords::label(*m)).collect();
        let notes: Vec<String> = MODES.iter().map(|m| GateWords::note(*m, u, &tz)).collect();
        // wrapped: at 640 wide the sentence ran past the card and widened every card under it. A no-break space keeps a
        // number with its % and a day with its time when a line wraps
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Builds may use").color(TEXT2));
            Controls::pick(
                ui,
                b,
                "builds may use",
                shown,
                &labels,
                &notes,
                None,
                |picked| {
                    // the gate keeps every number it holds; the pick changes the mode (cmds/gateset.rs)
                    let key = MODES
                        .iter()
                        .find(|m| GateWords::label(**m) == picked)
                        .map_or(Mode::Auto, |m| *m)
                        .key();
                    cmd(&["gate-set", &format!("{{\"mode\":\"{key}\"}}")])
                },
            );
            // while a lane waits for the gate: when the next build is
            let next = next_build(&b.read);
            if !next.is_empty() {
                ui.label(RichText::new(format!("Next build about {next}.")).color(TEXT2));
            }
        });
        // gate.json itself or its mode could not be read: why, in red, under the dropdown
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

/// Dollars as shown: a whole number "$50", else two decimals "$12.40"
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
