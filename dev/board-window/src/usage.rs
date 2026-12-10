use crate::cards::split;
use crate::cmds::usage::gate::GateRun;
use crate::cmds::usage::look::Pace;
use crate::controls::Controls;
use crate::gatewords::GateWords;
use crate::read::{next_build, quota as quota_of, quota_history, usage as usage_of};
use crate::reader::gaterule::{Mode, MODES};
use crate::reader::quota::{Quota, Span};
use crate::reader::settings::Settings;
use crate::reader::sources::{Pool, Step, Way};
use crate::reader::usage::Usage;
use crate::reader::when::When;
use crate::run::cmd;
use crate::sources::Sources;
use crate::week::WeekAxis;
use crate::weekchart::WeekChart;
use crate::Board;
use eframe::egui::{RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_ui::theme::{self, Palette, Tone};
pub use prw_ui::usage::{legend, swatch, Mark, Swatch};
use prw_ui::usage::{Figure, FigurePill};

pub struct UsageCard;

pub struct SourceRow {
    pub name: String,
    pub words: String,
    pub colour: eframe::egui::Color32,
}

impl UsageCard {
    pub fn active_pool(s: &Settings) -> Option<Pool> {
        match Sources::in_use(s) {
            Step::Agy(pool, Way::Subscription) => Some(pool),
            _ => None,
        }
    }

    pub fn pool_name(pool: Pool) -> &'static str {
        match pool {
            Pool::Claude => "Antigravity Claude",
            Pool::Gemini => "Antigravity Gemini",
        }
    }

    pub fn pool_tone(used: f64, calendar: f64) -> Tone {
        if used >= 100.0 {
            Tone::Red
        } else if used > calendar {
            Tone::Amber
        } else {
            Tone::Plain
        }
    }

    fn pool_tone_of(pool: Pool, quota: Option<&Quota>) -> Tone {
        let Some(q) = quota.filter(|q| q.error.is_none()) else {
            return Tone::Plain;
        };
        let Some(lim) = q
            .limits
            .iter()
            .find(|l| l.matches_pool(pool) && l.span == Span::Week)
        else {
            return Tone::Plain;
        };
        let Some(left) = lim.left else {
            return Tone::Plain;
        };
        let Ok(end) = lim.refill.parse::<Timestamp>() else {
            return Tone::Plain;
        };
        let start = end.as_second() - 7 * 24 * 3600;
        let cal = ((q.at - start).to_f64().unwrap_or(0.0) / (7.0 * 24.0 * 3600.0) * 100.0)
            .clamp(0.0, 100.0);
        Self::pool_tone(f64::from(100_u8.saturating_sub(left)), cal)
    }

    pub fn head_facts(u: &Usage, pool: Option<Pool>, q: Option<&Quota>) -> Vec<crate::parts::Fact> {
        let Some(pool) = pool else {
            return Self::plan_fact(u);
        };
        let mut all = vec![crate::parts::fact(
            Self::pool_name(pool),
            "in use",
            Tone::Plain,
        )];
        if let Some(hm) = q
            .filter(|q| q.error.is_none() && q.at > 0)
            .and_then(|q| Timestamp::from_second(q.at).ok())
            .map(|t| t.to_zoned(TimeZone::system()).strftime("%H:%M").to_string())
        {
            all.push(crate::parts::fact(hm, "read", Tone::Plain));
        }
        all
    }

    pub fn usage(ui: &mut Ui, b: &mut Board) {
        let s = crate::read::settings(&b.read);
        let u = usage_of(&b.read);
        let q = quota_of(&b.read);
        let pool = Self::active_pool(&s);
        crate::cards::section(
            ui,
            b,
            true,
            &crate::cards::Head::new("USAGE", "Usage").facts(Self::head_facts(
                &u,
                pool,
                q.as_ref(),
            )),
            |_, _| {},
            Self::body,
        );
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        let tok = theme::tokens(ui.ctx());
        let u = usage_of(&b.read);
        let s = crate::read::settings(&b.read);
        let q = quota_of(&b.read);
        if let Some(pool) = Self::active_pool(&s) {
            let history = quota_history(&b.read);
            Self::pool_figures(ui, pool, q.as_ref());
            split(ui);
            let tone = Self::pool_tone_of(pool, q.as_ref());
            ui.horizontal_wrapped(|ui| {
                legend(ui, &WeekChart::pool_legend(tone, tok));
            });
            WeekChart::pool(ui, pool, q.as_ref(), &history);
            let mut rows = vec![Self::claude_row(&u, tok)];
            rows.extend(Self::agy_rows_except(
                s.on.any_agy(),
                q.as_ref(),
                Some(pool),
                tok,
            ));
            rows.extend(Self::source_rows(&u, s.on.is_on(Step::Api), tok));
            Self::sources(ui, &rows);
            split(ui);
            ui.label(RichText::new("Claude subscription").color(tok.muted));
            ui.horizontal_wrapped(|ui| Self::mode_pick(ui, b, &u));
            Self::gate(ui, b, &u);
            return;
        }
        Self::figures(ui, &u);
        split(ui);
        let day = b.picks.get("chart").is_some_and(|p| p == "Day");
        if let Err(why) = &u.series {
            ui.label(RichText::new(why).color(tok.red));
            ui.horizontal_wrapped(|ui| Self::mode_pick(ui, b, &u));
        } else if day {
            crate::dayview::DayView::day(ui, b, &u);
        } else {
            ui.horizontal_wrapped(|ui| {
                Self::chart_pick(ui, b);
                Self::mode_pick(ui, b, &u);
                legend(ui, &WeekChart::legend(&u, tok));
            });
            WeekChart::week(ui, b, &u);
        }
        let mut rows = Self::source_rows(&u, s.on.is_on(Step::Api), tok);
        rows.extend(Self::agy_rows(s.on.any_agy(), q.as_ref(), tok));
        Self::sources(ui, &rows);
        split(ui);
        Self::gate(ui, b, &u);
    }

    pub fn claude_row(u: &Usage, t: &Palette) -> SourceRow {
        match &u.line {
            Err(why) => SourceRow {
                name: "Claude".into(),
                words: why.clone(),
                colour: t.red,
            },
            Ok(line) => {
                let week = line.week_used.unwrap_or(line.week);
                let reset = line.reset();
                let mut parts = vec![format!("{week:.1} % week used")];
                if let Some(w) = line.window {
                    parts.push(format!("{w:.0} % 5h used"));
                }
                if !reset.is_empty() {
                    parts.push(format!("resets {reset}"));
                }
                SourceRow {
                    name: "Claude".into(),
                    words: parts.join(" · "),
                    colour: t.muted,
                }
            }
        }
    }

    pub fn source_rows(u: &Usage, credit_on: bool, t: &Palette) -> Vec<SourceRow> {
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
                    colour: t.violet,
                });
            }
        }
        match &u.credit {
            Ok(Some(c)) if credit_on || c.week > 0.0 => rows.push(SourceRow {
                name: "Claude API credit".into(),
                words: format!("{} this week · {} since on", money(c.week), money(c.spent)),
                colour: t.muted,
            }),
            Err(why) => rows.push(SourceRow {
                name: "Claude API credit".into(),
                words: why.clone(),
                colour: t.red,
            }),
            _ => {}
        }
        rows
    }

    pub fn agy_rows(on: bool, quota: Option<&Quota>, t: &Palette) -> Vec<SourceRow> {
        Self::agy_rows_except(on, quota, None, t)
    }

    pub fn agy_rows_except(
        on: bool,
        quota: Option<&Quota>,
        skip: Option<Pool>,
        t: &Palette,
    ) -> Vec<SourceRow> {
        if !on {
            return vec![];
        }
        let Some(q) = quota else {
            if skip.is_some() {
                return vec![];
            }
            return vec![SourceRow {
                name: "Antigravity".into(),
                words: "not read yet".into(),
                colour: t.faint,
            }];
        };
        if let Some(err) = &q.error {
            if skip.is_some() {
                return vec![];
            }
            return vec![SourceRow {
                name: "Antigravity".into(),
                words: err.clone(),
                colour: t.red,
            }];
        }
        if q.limits.is_empty() {
            if skip.is_some() {
                return vec![];
            }
            return vec![SourceRow {
                name: "Antigravity".into(),
                words: "not read yet".into(),
                colour: t.faint,
            }];
        }
        let tz = TimeZone::system();
        let at = Timestamp::from_second(q.at).unwrap_or_else(|_| Timestamp::now());
        let read_hm = Timestamp::from_second(q.at).map_or_else(
            |_| String::new(),
            |t| t.to_zoned(tz.clone()).strftime("read %H:%M").to_string(),
        );
        let mut rows = Vec::new();
        for (pool, label) in [
            (Pool::Claude, "Antigravity Claude"),
            (Pool::Gemini, "Antigravity Gemini"),
        ] {
            if skip == Some(pool) {
                continue;
            }
            let matching: Vec<_> = q.limits.iter().filter(|l| l.matches_pool(pool)).collect();
            if matching.is_empty() {
                continue;
            }
            let week_lim = matching.iter().find(|l| l.span == Span::Week);
            if let Some(lim) = week_lim.filter(|l| l.left == Some(0)) {
                let words = lim.refill.parse::<Timestamp>().ok().map_or_else(
                    || "0 % week left".into(),
                    |end| format!("0 % week left · back {}", When::ends(end, at, &tz, "")),
                );
                rows.push(SourceRow {
                    name: label.into(),
                    words,
                    colour: t.red,
                });
                continue;
            }
            let five_h = matching
                .iter()
                .find(|l| l.span == Span::FiveHours)
                .and_then(|l| l.left)
                .map(|n| format!("{n} % 5h left"));
            let week = week_lim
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
                colour: if empty { t.red } else { t.muted },
            });
        }
        if rows.is_empty() && skip.is_none() {
            rows.push(SourceRow {
                name: "Antigravity".into(),
                words: "not read yet".into(),
                colour: t.faint,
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
            return Tone::Muted;
        };
        if ahead > crate::gate::points_of(u) {
            Tone::Red
        } else if ahead > 0.0 {
            Tone::Amber
        } else {
            Tone::Muted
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
            return ("Out".into(), Tone::Red);
        }
        match WeekChart::runs_out(u) {
            Some(x) => (WeekAxis::when(x), Tone::Red),
            None => (format!("Not before {reset}"), Tone::Green),
        }
    }

    fn pool_runs_words(
        week_used: Option<f64>,
        calendar: Option<f64>,
        week_end: Option<Timestamp>,
        week_reset: &str,
        tz: &TimeZone,
    ) -> (String, Tone) {
        if week_used.is_some_and(|u| u >= 100.0) {
            return ("Out".into(), Tone::Red);
        }
        let (Some(used), Some(cal), Some(end)) = (week_used, calendar, week_end) else {
            return ("unknown".into(), Tone::Plain);
        };
        if let Some(x) = WeekChart::pool_run_out_x(used, cal) {
            let start = end.as_second() - 7 * 24 * 3600;
            let offset = (x / 100.0 * (7.0 * 24.0 * 3600.0))
                .round()
                .to_i64()
                .unwrap_or(0);
            if let Ok(ts) = Timestamp::from_second(start + offset) {
                let label = ts.to_zoned(tz.clone()).strftime("%a %H:%M").to_string();
                return (label, Tone::Red);
            }
        }
        (format!("Not before {week_reset}"), Tone::Green)
    }

    pub fn pool_figures(ui: &mut Ui, pool: Pool, quota: Option<&Quota>) {
        let t = theme::tokens(ui.ctx());
        let Some(q) = quota else {
            ui.label(RichText::new("not read yet").color(t.faint));
            return;
        };
        if let Some(err) = &q.error {
            ui.label(RichText::new(err).color(t.red));
            return;
        }
        let matching: Vec<_> = q.limits.iter().filter(|l| l.matches_pool(pool)).collect();
        if matching.is_empty() {
            ui.label(RichText::new("not read yet").color(t.faint));
            return;
        }
        let tz = TimeZone::system();
        let at = Timestamp::from_second(q.at).unwrap_or_else(|_| Timestamp::now());
        let five_h = matching
            .iter()
            .find(|l| l.span == Span::FiveHours)
            .and_then(|l| {
                let left = l.left?;
                let used = 100_u8.saturating_sub(left);
                let note = l
                    .refill
                    .parse::<Timestamp>()
                    .ok()
                    .map_or_else(String::new, |end| {
                        format!("Resets {}", When::ends(end, at, &tz, ""))
                    });
                Some(Figure {
                    name: "5-hour window".into(),
                    value: format!("{used} %"),
                    tone: Tone::Plain,
                    pills: vec![],
                    note,
                })
            });
        let week_lim = matching.iter().find(|l| l.span == Span::Week);
        let week_used = week_lim
            .and_then(|l| l.left)
            .map(|left| f64::from(100_u8.saturating_sub(left)));
        let week_end = week_lim.and_then(|l| l.refill.parse::<Timestamp>().ok());
        let week_reset = week_end
            .map(|end| When::ends(end, at, &tz, ""))
            .unwrap_or_default();
        let calendar = week_end.map(|end| {
            let start = end.as_second() - 7 * 24 * 3600;
            let elapsed = (at.as_second() - start).to_f64().unwrap_or(0.0);
            (elapsed / (7.0 * 24.0 * 3600.0) * 100.0).clamp(0.0, 100.0)
        });
        let week_pills = week_used
            .zip(calendar)
            .map(|(used, cal)| {
                vec![FigurePill {
                    words: Pace::side(used, cal),
                    tone: Self::pool_tone(used, cal),
                    hover: String::new(),
                }]
            })
            .unwrap_or_default();
        let (runs, runs_tone) =
            Self::pool_runs_words(week_used, calendar, week_end, &week_reset, &tz);
        let all: Vec<Figure> = five_h
            .into_iter()
            .chain([
                Figure {
                    name: "This week".into(),
                    value: week_used.map_or("unknown".into(), |u| format!("{u:.0} %")),
                    tone: Tone::Plain,
                    pills: week_pills,
                    note: if week_reset.is_empty() {
                        String::new()
                    } else {
                        format!("Resets {week_reset}")
                    },
                },
                Figure {
                    name: "Calendar".into(),
                    value: calendar.map_or("unknown".into(), |c| format!("{c:.1} %")),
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

    pub fn figures(ui: &mut Ui, u: &Usage) {
        let t = theme::tokens(ui.ctx());
        let Some(line) = u.line() else {
            if let Err(why) = &u.line {
                ui.label(RichText::new(why).color(t.red));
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
        let t = theme::tokens(ui.ctx());
        let tz = TimeZone::system();
        let labels: Vec<&str> = MODES.iter().map(|m| GateWords::label(*m)).collect();
        let notes: Vec<String> = MODES.iter().map(|m| GateWords::note(*m, u, &tz)).collect();
        ui.label(RichText::new("Builds may use").color(t.muted));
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
            ui.label(RichText::new("Follow the week's line").color(t.muted));
            Controls::flip(ui, b, "Follow the week's line", u.gate.follow_line, |on| {
                cmd(&["gate-set", &format!("{{\"follow_line\":{on}}}")])
            });
        }
    }

    fn gate(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let t = theme::tokens(ui.ctx());
        let tz = TimeZone::system();
        let mode = u.gate.mode;
        let next = next_build(&b.read);
        if !next.is_empty() {
            ui.label(RichText::new(format!("Next build about {next}.")).color(t.muted));
        }
        for why in ["gate.json", "mode"]
            .iter()
            .filter_map(|key| u.gate.bad.get(*key))
        {
            ui.label(RichText::new(why).color(t.red));
        }
        crate::gatebox::grid(ui, b, u, &tz);
        ui.horizontal_wrapped(|ui| {
            for (words, tone) in GateWords::now_line(mode, u, &tz) {
                let colour = if matches!(tone, Tone::Plain | Tone::Muted) {
                    t.faint
                } else {
                    tone.colour(t)
                };
                ui.label(RichText::new(words).color(colour));
            }
        });
        if let Some(line) = Self::who_line(u) {
            ui.label(RichText::new(line).color(t.faint));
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
