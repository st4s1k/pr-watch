use crate::cards::split;
use crate::cmds::usage::gate::GateRun;
use crate::controls::Controls;
use crate::fivehour::FiveHour;
use crate::gatewords::GateWords;
use crate::reader::gaterule::{Mode, MODES};
use crate::reader::quota::{Quota, Span};
use crate::reader::settings::Settings;
use crate::reader::sources::{Pool, Step, Way};
use crate::reader::usage::Usage;
use crate::reader::when::When;
use crate::run::cmd;
use crate::session::masters::Masters;
use crate::sources::Sources;
use crate::weekchart::WeekChart;
use crate::Board;
use eframe::egui::{Label, RichText, Ui};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::usage::{keep_beside, Figure, FigurePill};
pub use prw_ui::usage::{legend, swatch, Mark, Swatch};
use prw_ui::widgets::SWITCH_WIDTH;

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

    fn source_name(step: Step) -> &'static str {
        match step {
            Step::Subscription => "Claude subscription",
            Step::Agy(pool, Way::Subscription) => Self::pool_name(pool),
            other => other.short_name(),
        }
    }

    pub fn source_heading(step: Step) -> String {
        format!("{} · in use", Self::source_name(step))
    }

    pub fn week_source(u: &Usage) -> &'static str {
        u.pool
            .map_or_else(|| Self::source_name(Step::Subscription), Self::pool_name)
    }

    pub fn head_facts(u: &Usage, step: Step, q: Option<&Quota>) -> Vec<crate::parts::Fact> {
        match step {
            Step::Subscription => Self::plan_fact(u),
            Step::Agy(pool, Way::Subscription) => {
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
            s if s.is_api() => vec![crate::parts::fact(s.short_name(), "in use", Tone::Plain)],
            _ => Self::plan_fact(u),
        }
    }

    pub fn api_figures(ui: &mut Ui, step: Step, claude: &Usage) {
        let t = theme::tokens(ui.ctx());
        if step == Step::Api {
            match &claude.credit {
                Ok(Some(c)) => prw_ui::usage::figures(
                    ui,
                    &[
                        Figure {
                            name: "This week".into(),
                            value: money(c.week),
                            tone: Tone::Plain,
                            pills: vec![],
                            note: "Claude API credit".into(),
                        },
                        Figure {
                            name: "Since on".into(),
                            value: money(c.spent),
                            tone: Tone::Plain,
                            pills: vec![],
                            note: "total spent".into(),
                        },
                    ],
                ),
                Ok(None) => prw_ui::usage::figures(
                    ui,
                    &[Figure {
                        name: "Claude API credit".into(),
                        value: "$0".into(),
                        tone: Tone::Plain,
                        pills: vec![],
                        note: "nothing spent yet".into(),
                    }],
                ),
                Err(why) => {
                    ui.label(RichText::new(why).color(t.red));
                }
            }
        } else {
            prw_ui::usage::figures(
                ui,
                &[Figure {
                    name: step.short_name().into(),
                    value: "API".into(),
                    tone: Tone::Plain,
                    pills: vec![],
                    note: "not paced by a weekly limit".into(),
                }],
            );
        }
    }

    pub fn usage(ui: &mut Ui, b: &mut Board) {
        let step = Sources::in_use(&b.snap.settings);
        let facts = Self::head_facts(&b.snap.usage, step, b.snap.quota.as_ref().as_ref());
        crate::cards::section(
            ui,
            b,
            true,
            &crate::cards::Head::new("USAGE", "Usage").facts(facts),
            |_, _| {},
            Self::body,
        );
    }

    fn use_row(ui: &mut Ui, b: &mut Board, s: &Settings, step: Step, pinned: Option<Step>) {
        let tok = theme::tokens(ui.ctx());
        let face = match pinned {
            Some(pin) => format!("{} \u{b7} pinned", pin.label()),
            None => Self::source_heading(step),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Use").color(tok.muted));
            Sources::pin_picker(ui, b, s, "Build usage source", &face);
            if pinned.is_some()
                && prw_ui::controls::box_button(ui, "Auto")
                    .on_hover_text("Return to priority order")
                    .clicked()
            {
                Sources::set_pin(b, None);
            }
        });
    }

    pub fn body(ui: &mut Ui, b: &mut Board) {
        let tok = theme::tokens(ui.ctx());
        let snap = std::sync::Arc::clone(&b.snap);
        let claude = &snap.usage;
        let u = snap.pace_usage();
        let s = &snap.settings;
        let q = snap.quota.as_ref().as_ref();
        let pinned = Sources::effective_pinned(b, s);
        let step = pinned.unwrap_or_else(|| Sources::in_use(s));
        let pool = u.pool;
        Self::use_row(ui, b, s, step, pinned);
        if step.is_api() {
            Self::api_figures(ui, step, claude);
            let mut rows = Vec::new();
            if s.on.is_on(Step::Subscription) {
                rows.push(Self::claude_row(claude, tok));
            }
            rows.extend(Self::agy_rows_except(s.on, q, None, tok));
            rows.extend(Self::source_rows(
                claude,
                false,
                step != Step::Api && s.on.is_on(Step::Api),
                tok,
            ));
            Self::sources(ui, &rows);
            return;
        }
        Self::figures(ui, u);
        split(ui);
        let five = FiveHour::of(u, &WeekChart::zone(u));
        let has_5h = five.is_some();
        if !has_5h && b.picks.get("chart").is_some_and(|p| p == "5h") {
            b.picks.insert("chart".into(), "Week".into());
        }
        let view = b
            .picks
            .get("chart")
            .cloned()
            .unwrap_or_else(|| "Week".into());
        if let Err(why) = &u.series {
            ui.label(RichText::new(why).color(tok.red));
        }
        ui.horizontal_wrapped(|ui| Self::chart_pick(ui, b, has_5h));
        ui.horizontal_wrapped(|ui| Self::mode_pick(ui, b, u));
        if view == "5h" {
            if let Some(fh) = &five {
                fh.show(ui);
            }
        } else if view == "Day" {
            crate::dayview::DayView::day(ui, b, u);
        } else {
            ui.horizontal_wrapped(|ui| legend(ui, &WeekChart::legend(u, tok)));
            WeekChart::week(ui, b, u);
        }
        let mut rows = Vec::new();
        if step != Step::Subscription && s.on.is_on(Step::Subscription) {
            rows.push(Self::claude_row(claude, tok));
        }
        rows.extend(Self::agy_rows_except(s.on, q, pool, tok));
        rows.extend(Self::source_rows(
            claude,
            step == Step::Subscription,
            step != Step::Api && s.on.is_on(Step::Api),
            tok,
        ));
        Self::sources(ui, &rows);
        split(ui);
        Self::gate(ui, b, u);
    }

    fn used_words(week: Option<f64>, window: Option<f64>, then: [Option<String>; 2]) -> String {
        let week = week.map(|n| format!("{n:.1} % week used"));
        let window = window.map(|n| format!("{n:.0} % 5h used"));
        let parts: Vec<String> = [week, window].into_iter().chain(then).flatten().collect();
        parts.join(" · ")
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
                let resets = (!reset.is_empty()).then(|| format!("resets {reset}"));
                SourceRow {
                    name: "Claude".into(),
                    words: Self::used_words(Some(week), line.window, [resets, None]),
                    colour: t.muted,
                }
            }
        }
    }

    pub fn source_rows(
        u: &Usage,
        show_extra: bool,
        credit_on: bool,
        t: &Palette,
    ) -> Vec<SourceRow> {
        let mut rows = vec![];
        if show_extra {
            if let Some(line) = u.line() {
                if let Some(used) = line.extra_used {
                    let words = match line.extra_limit.filter(|c| *c > 0.0) {
                        Some(cap) => format!(
                            "{} of {} this month · {:.0}\u{a0}%",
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
        }
        if credit_on {
            match &u.credit {
                Ok(Some(c)) => rows.push(SourceRow {
                    name: "Claude API credit".into(),
                    words: format!("{} this week · {} since on", money(c.week), money(c.spent)),
                    colour: t.muted,
                }),
                Err(why) => rows.push(SourceRow {
                    name: "Claude API credit".into(),
                    words: why.clone(),
                    colour: t.red,
                }),
                Ok(None) => {}
            }
        }
        rows
    }

    pub fn agy_rows(on: bool, quota: Option<&Quota>, t: &Palette) -> Vec<SourceRow> {
        Self::agy_rows_except(Masters::two(false, on), quota, None, t)
    }

    pub fn agy_rows_except(
        on: Masters,
        quota: Option<&Quota>,
        skip: Option<Pool>,
        t: &Palette,
    ) -> Vec<SourceRow> {
        let pool_on = |pool| skip != Some(pool) && on.is_on(Step::Agy(pool, Way::Subscription));
        if !pool_on(Pool::Claude) && !pool_on(Pool::Gemini) {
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
            if !pool_on(pool) {
                continue;
            }
            let matching: Vec<_> = q.limits.iter().filter(|l| l.matches_pool(pool)).collect();
            if matching.is_empty() {
                continue;
            }
            let week_lim = matching.iter().find(|l| l.span == Span::Week);
            if let Some(lim) = week_lim.filter(|l| l.is_exhausted()) {
                let end = lim.refill.parse::<Timestamp>().ok();
                let back = end.map(|end| format!("back {}", When::ends(end, at, &tz, "")));
                rows.push(SourceRow {
                    name: label.into(),
                    words: Self::used_words(Some(100.0), None, [back, None]),
                    colour: t.red,
                });
                continue;
            }
            let window = matching
                .iter()
                .find(|l| l.span == Span::FiveHours)
                .and_then(|l| l.used());
            let resets = week_lim
                .filter(|l| l.left.is_some_and(|n| n > 0.0))
                .and_then(|l| l.refill.parse::<Timestamp>().ok())
                .map(|end| {
                    end.to_zoned(tz.clone())
                        .strftime("resets %a %H:%M")
                        .to_string()
                });
            let read = (!read_hm.is_empty()).then(|| read_hm.clone());
            let words = Self::used_words(week_lim.and_then(|l| l.used()), window, [resets, read]);
            if words.is_empty() {
                continue;
            }
            let empty = matching.iter().any(|l| l.is_exhausted());
            rows.push(SourceRow {
                name: label.into(),
                words,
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
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new("Other active sources")
                .font(theme::semibold(theme::SMALL))
                .color(t.muted),
        );
        crate::parts::grid(ui, "source rows", 2, |ui| {
            for r in rows {
                crate::parts::row(ui, &r.name, |ui| {
                    ui.add(Label::new(RichText::new(&r.words).color(r.colour)).wrap());
                });
            }
        });
    }

    pub fn chart_pick(ui: &mut Ui, b: &mut Board, has_5h: bool) {
        let active = b
            .picks
            .get("chart")
            .map_or("Week", String::as_str)
            .to_string();
        if let Some(opt) = prw_ui::usage::chart_pick(ui, &active, has_5h) {
            b.press(format!("chart: {opt}"), vec![]);
            b.picks.insert("chart".into(), opt.to_string());
            if opt == "Week" {
                b.day = None;
            }
        }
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

    pub fn week_tone(u: &Usage) -> Tone {
        let Some((used, calendar)) = u.used().zip(u.line().and_then(|l| l.calendar)) else {
            return Tone::Muted;
        };
        let ahead = used - calendar;
        if used >= 100.0 || ahead > crate::gate::points_of(u) {
            Tone::Red
        } else if ahead > 0.0 {
            Tone::Amber
        } else {
            Tone::Green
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

    fn resets(what: &str, at: &str) -> String {
        if at.is_empty() {
            format!("No {what} runs")
        } else {
            format!("Resets {at}")
        }
    }

    pub fn runs_words(u: &Usage, reset: &str) -> (String, Tone) {
        if u.used().is_some_and(|used| used >= 100.0) {
            return ("Out".into(), Tone::Red);
        }
        match WeekChart::runs_out(u) {
            Some(x) => (WeekChart::when(u, x), Tone::Red),
            None if reset.is_empty() => ("Not this week".into(), Tone::Green),
            None => (format!("Not before {reset}"), Tone::Green),
        }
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
                    let was = WeekChart::when(u, base);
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
            note: Self::resets("window", &line.window_resets),
        });
        let all: Vec<Figure> = window
            .into_iter()
            .chain([
                Figure {
                    name: "This week".into(),
                    value: format!("{:.1} %", line.week_used.unwrap_or(line.week)),
                    tone: Tone::Plain,
                    pills: Self::week_pills(u),
                    note: Self::resets("week", &reset),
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

    pub fn who_line(u: &Usage) -> Option<String> {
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
            let name = "Follow pace to reset";
            keep_beside(ui, name, SWITCH_WIDTH);
            ui.label(RichText::new(name).color(t.muted));
            Controls::flip(ui, b, name, u.gate.follow_line, |on| {
                cmd(&["gate-set", &format!("{{\"follow_line\":{on}}}")])
            });
        }
    }

    fn gate(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let t = theme::tokens(ui.ctx());
        let tz = TimeZone::system();
        let mode = u.gate.mode;
        let next = b.snap.next_build();
        if u.held.is_none() && !next.is_empty() {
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
                ui.add(Label::new(RichText::new(words).color(colour)).wrap());
            }
        });
        let every = "Paces every weekly subscription source.".to_string();
        for line in Self::who_line(u).into_iter().chain([every]) {
            ui.add(Label::new(RichText::new(line).color(t.faint)).wrap());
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
