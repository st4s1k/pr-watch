use crate::clock::Clock;
use crate::curve::WEEK_MS;
use crate::dayview::DayView;
use crate::fivehour::FiveHour;
use crate::gate::pace_ms;
use crate::gatebox::tenth;
use crate::limitmarks::LimitMarks;
use crate::limits::Limits;
use crate::parts::record;
use crate::paths::Paths;
use crate::reader::usage::Usage;
use crate::snapshot::Snapshot;
use crate::usage::{money, swatch, Swatch, UsageCard};
use crate::whole::Whole;
use crate::Board;
use eframe::egui::{self, Label, RichText, Ui};
use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_ui::theme::{self, regular, semibold, Palette, SMALL};
use prw_ui::weekchart::{RunOut, SpendBand, WeekChart as SharedWeekChart, WeekPlot};
use serde_json::Value;

const DAY_X: f64 = 100.0 / 7.0;
const MINUTE_MS: f64 = 60_000.0;

pub struct WeekChart;

impl WeekChart {
    pub fn legend(u: &Usage, t: &Palette) -> Vec<Swatch> {
        let week_colour = t.mark(UsageCard::week_tone(u).colour(t));
        let mut all = vec![Swatch::line("Week used", week_colour)];
        for (name, key, colour) in [
            ("Builds", "builds", t.mark(t.builds)),
            ("PR Watch", "prwatch", t.prwatch_mark),
        ] {
            if !Self::series(u, key).is_empty() {
                all.push(Swatch::line(name, colour));
            }
        }
        all.push(Swatch::line("Calendar", t.guide));
        all.push(Swatch::stepped("Daily budget", t.amber_mark));
        if !Snapshot::points(&Self::chart(u)["week_line"]).is_empty() {
            all.push(Swatch::dashed("Pace to reset", t.mark(t.builds)));
        }
        all.push(Swatch::dashed("Builds stop", t.red_mark));
        if !Snapshot::points(&Self::chart(u)["zig"]).is_empty() {
            all.push(Swatch::dotted("Estimated usage", week_colour));
        }
        for (key, name, colour) in [
            ("pause", "Pause", t.violet_mark),
            ("go_on", "Go on", t.green_mark),
        ] {
            if !Self::chart(u)["limits"][key].is_null() {
                all.push(Swatch::dashed(name, colour));
            }
        }
        if !Self::chart(u)["limits"]["spend"].is_null() {
            all.push(Swatch::band("Spend now", t.amber_mark));
        }
        if !Self::chart(u)["limits"]["ring"].is_null() {
            all.push(Swatch::ring("Builds go on", t.green_mark));
        }
        let tz = Self::zone(u);
        if FiveHour::of(u, &tz)
            .and_then(|fh| fh.week_limit(u, &tz))
            .is_some()
        {
            all.push(Swatch::line("5h limit", t.violet_mark));
        }
        if !Self::series(u, "extra").is_empty() {
            all.push(Swatch::line(Self::extra_name(u), t.violet_mark));
        }
        all
    }

    fn weekday_short(day: Weekday) -> &'static str {
        match day {
            Weekday::Monday => "Mon",
            Weekday::Tuesday => "Tue",
            Weekday::Wednesday => "Wed",
            Weekday::Thursday => "Thu",
            Weekday::Friday => "Fri",
            Weekday::Saturday => "Sat",
            Weekday::Sunday => "Sun",
        }
    }

    fn week_start(u: &Usage) -> Option<i64> {
        let tz = Self::zone(u);
        pace_ms(u, &tz)
            .map(|pace| pace.from)
            .or_else(|| Clock::iso(&u.series()?.start, &tz))
    }

    fn start(u: &Usage) -> i64 {
        Self::week_start(u).unwrap_or_else(|| Timestamp::now().as_millisecond())
    }

    fn at_x(u: &Usage, x: f64) -> i64 {
        let minutes = x.clamp(0.0, 100.0) / 100.0 * WEEK_MS / MINUTE_MS;
        Self::start(u) + Whole::of(minutes.round() * MINUTE_MS)
    }

    pub fn said(u: &Usage, ms: i64, pattern: &str) -> String {
        Timestamp::from_millisecond(ms).map_or_else(
            |_| String::new(),
            |at| at.to_zoned(Self::zone(u)).strftime(pattern).to_string(),
        )
    }

    pub fn caption(u: &Usage) -> String {
        let name = UsageCard::week_source(u);
        let day = |ms| Self::said(u, ms, "%a %-d %b %H:%M");
        match Self::week_start(u) {
            Some(from) => format!(
                "{name} · {} to {}",
                day(from),
                day(from + Whole::of(WEEK_MS))
            ),
            None => format!("{name} · no week yet"),
        }
    }

    pub fn zone(u: &Usage) -> TimeZone {
        Self::chart(u)["zone"]
            .as_str()
            .and_then(|name| TimeZone::get(name).ok())
            .unwrap_or_else(TimeZone::system)
    }

    pub fn marks(u: &Usage) -> Vec<(f64, &'static str)> {
        let (start, tz) = (Self::start(u), Self::zone(u));
        let Some(first) = Clock::date_of(start, &tz) else {
            return vec![];
        };
        (1..=7)
            .filter_map(|d| {
                let midnight = Clock::at(first, d, 0, &tz)?;
                let x = (midnight - start).to_f64()? / WEEK_MS * 100.0;
                let day = Clock::date_of(midnight, &tz)?.weekday();
                (x > 0.0 && x < 100.0).then(|| (x, Self::weekday_short(day)))
            })
            .collect()
    }

    pub fn when(u: &Usage, x: f64) -> String {
        Self::said(u, Self::at_x(u, x), "%a %H:%M")
    }

    pub fn extra_name(u: &Usage) -> &'static str {
        if Self::cap(u).is_some() {
            "Extra usage"
        } else {
            "Past 100 % (estimate)"
        }
    }

    fn cap(u: &Usage) -> Option<f64> {
        u.series().and_then(|s| s.extra_cap)
    }

    pub fn series(u: &Usage, key: &str) -> Vec<[f64; 2]> {
        u.series().map_or(vec![], |s| match key {
            "points" => s.points.clone(),
            "builds" => s.builds.clone(),
            "extra" => s.extra.clone(),
            _ => s.prwatch.clone(),
        })
    }

    fn chart(u: &Usage) -> &Value {
        &u.chart
    }

    pub fn runs_out(u: &Usage) -> Option<f64> {
        Self::chart(u)["out"].as_f64()
    }

    pub fn runs_out_base(u: &Usage) -> Option<f64> {
        Self::chart(u)["out_base"].as_f64()
    }

    fn spend_band(v: &Value) -> Option<SpendBand> {
        if v.is_null() {
            return None;
        }
        let end = v["end"].as_f64().map(|x| RunOut {
            x,
            label: String::new(),
        });
        Some(SpendBand {
            base: Snapshot::points(&v["base"]),
            top: Snapshot::points(&v["top"]),
            label: v["label"].as_str().unwrap_or_default().to_string(),
            end,
        })
    }

    pub fn daily_ladder() -> Vec<[f64; 2]> {
        let mut pts = Vec::with_capacity(14);
        for d in 0..7u8 {
            let x0 = f64::from(d) * DAY_X;
            let x1 = (f64::from(d + 1) * DAY_X).min(100.0);
            pts.push([x0, x1]);
            pts.push([x1, x1]);
        }
        pts
    }

    pub fn staircase(u: &Usage) -> Vec<[f64; 2]> {
        Snapshot::list(&Self::chart(u)["steps"])
            .iter()
            .flat_map(|s| {
                [
                    [Snapshot::num(s, "from"), Snapshot::num(s, "y")],
                    [Snapshot::num(s, "to"), Snapshot::num(s, "y")],
                ]
            })
            .collect()
    }

    fn day_at(u: &Usage, x: f64) -> Option<&Value> {
        Snapshot::list(&Self::chart(u)["days"])
            .iter()
            .find(|d| x >= Snapshot::num(d, "from") && x < Snapshot::num(d, "to").min(100.0))
    }

    pub fn day_name(u: &Usage, day: &Value) -> String {
        let start = match DayView::start(day) {
            ms if ms > 0 => ms,
            _ => Self::at_x(u, Snapshot::num(day, "from")),
        };
        Self::said(u, start, "%a %-d %b")
    }

    pub fn week(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let t = theme::tokens(ui.ctx());
        ui.add(Label::new(RichText::new(Self::caption(u)).color(t.faint)).truncate());
        let chart = Self::chart(u);
        let limits = &chart["limits"];
        let lit = ui
            .ctx()
            .data(|d| d.get_temp::<f64>(Self::lit_id()))
            .and_then(|x| Self::day_at(u, x).cloned());
        let extra = Self::series(u, "extra");
        let extra_label = (!extra.is_empty()).then(|| {
            Self::cap(u).map_or_else(|| Self::when(u, 100.0), |c| format!("{} cap", money(c)))
        });
        let tz = Self::zone(u);
        let five_h_limit = FiveHour::of(u, &tz).and_then(|fh| fh.week_limit(u, &tz));
        let plot = WeekPlot {
            id: "week",
            top: Limits::top(u),
            week_colour: t.mark(UsageCard::week_tone(u).colour(t)),
            day_marks: Self::marks(u),
            lit_day: lit.as_ref().map(|d| {
                [
                    Snapshot::num(d, "from").max(0.0),
                    Snapshot::num(d, "to").min(100.0),
                ]
            }),
            staircase: Self::staircase(u),
            daily_ladder: Self::daily_ladder(),
            week_line: Snapshot::points(&chart["week_line"]),
            quiet_from: limits["quiet"].as_f64(),
            pause_line: Snapshot::points(&limits["pause"]),
            go_on_line: Snapshot::points(&limits["go_on"]),
            spend: Self::spend_band(&limits["spend"]),
            ring: Snapshot::point(&limits["ring"]),
            extra,
            extra_label,
            allowed: None,
            prwatch: Self::series(u, "prwatch"),
            builds: Self::series(u, "builds"),
            used: Self::series(u, "points"),
            ahead: Snapshot::points(&chart["zig"]),
            run_out: Self::runs_out(u).map(|x| RunOut {
                x,
                label: Self::when(u, x),
            }),
            five_h_limit,
            lit_line: Limits::lit(ui.ctx()),
            tags: LimitMarks::tags(u, t),
        };
        let outcome = SharedWeekChart::show(ui, &plot);
        let rect = outcome.response.rect;
        record(ui, "WEEK CHART", rect, rect);
        let at = outcome.hover;
        let hovered = at.and_then(|at| Self::day_at(u, at.x).map(|_| at.x));
        let was = ui
            .ctx()
            .data(|d| d.get_temp::<f64>(Self::lit_id()))
            .and_then(|x| Self::day_at(u, x).map(|d| Snapshot::num(d, "start")));
        let is = hovered.and_then(|x| Self::day_at(u, x).map(|d| Snapshot::num(d, "start")));
        ui.ctx().data_mut(|d| match hovered {
            Some(x) => {
                d.insert_temp(Self::lit_id(), x);
            }
            None => {
                d.remove::<f64>(Self::lit_id());
            }
        });
        if was != is {
            ui.ctx().request_repaint();
        }
        if let Some(at) = at {
            let day = Self::day_at(u, at.x).cloned();
            if outcome.response.clicked() {
                if let Some(d) = &day {
                    b.day = Some(DayView::start(d));
                    b.picks.insert("chart".into(), "Day".into());
                }
            }
            outcome
                .response
                .on_hover_ui_at_pointer(|ui| Self::hover(ui, u, at.x, day.as_ref()));
        }
    }

    fn lit_id() -> egui::Id {
        egui::Id::unique("board-window-week-day-lit")
    }

    pub fn hover(ui: &mut Ui, u: &Usage, x: f64, day: Option<&Value>) {
        let tok = theme::tokens(ui.ctx());
        if let Some(d) = day {
            Self::day_split(ui, u, d);
            ui.separator();
        }
        let at = |k| {
            Self::series(u, k)
                .into_iter()
                .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
        };
        let Some(p) = at("points").filter(|p| (p[0] - x).abs() < 1.0) else {
            ui.add(
                Label::new(
                    RichText::new(Self::when(u, x))
                        .font(semibold(SMALL))
                        .color(tok.text),
                )
                .extend(),
            );
            return;
        };
        let y = |k| at(k).map_or(0.0, |q| q[1]);
        ui.add(
            Label::new(
                RichText::new(Self::when(u, p[0]))
                    .font(semibold(SMALL))
                    .color(tok.text),
            )
            .extend(),
        );
        egui::Grid::new("chart point")
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                let yours = (p[1] - y("builds") - y("prwatch")).max(0.0);
                let mut rows = vec![(
                    "Week used",
                    format!("{:.1} %", p[1]),
                    UsageCard::tone(u).colour(tok),
                )];
                if !Self::series(u, "builds").is_empty() {
                    rows.extend([
                        ("Builds", format!("{:.1} %", y("builds")), tok.builds),
                        ("Your sessions", format!("{yours:.1} %"), tok.sessions),
                        ("PR Watch", format!("{:.1} %", y("prwatch")), tok.prwatch),
                    ]);
                }
                rows.extend(Self::extra_row(u, x, tok));
                rows.extend(Self::reset_row(u, x).map(|levels| ("Reset", levels, tok.muted)));
                rows.extend(Self::limit_rows(u, x, tok));
                for (name, value, colour) in rows {
                    ui.label(RichText::new(name).font(regular(SMALL)).color(colour));
                    ui.label(RichText::new(value).font(semibold(SMALL)).color(tok.text));
                    ui.end_row();
                }
            });
        if day.is_some() {
            ui.label(
                RichText::new("Click to open this day")
                    .font(regular(SMALL))
                    .color(tok.faint),
            );
        }
    }

    fn extra_row(u: &Usage, x: f64, t: &Palette) -> Option<(&'static str, String, egui::Color32)> {
        let cap = Self::cap(u)?;
        let line = Self::series(u, "extra");
        let (first, last) = (line.first()?, line.last()?);
        if x < first[0] || x > last[0] {
            return None;
        }
        let level = line.iter().take_while(|p| p[0] <= x).last()?[1];
        let spent = (level - 100.0).max(0.0);
        Some((
            "Extra usage",
            format!(
                "{} of {} cap · {spent:.0} %",
                money(spent / 100.0 * cap),
                money(cap)
            ),
            t.violet,
        ))
    }

    fn reset_row(u: &Usage, x: f64) -> Option<String> {
        let fall = u.series()?.falls.iter().find(|f| (f.x - x).abs() < 1.0)?;
        Some(format!(
            "{}{:.0} % to {:.0} %",
            if fall.estimate { "≈ " } else { "" },
            fall.before,
            fall.after
        ))
    }

    pub fn limit_rows(
        u: &Usage,
        x: f64,
        tok: &Palette,
    ) -> Vec<(&'static str, String, egui::Color32)> {
        let (l, g) = (&u.chart["limits"], &u.gate);
        let at = |key: &str| {
            Some(Snapshot::points(&l[key])).filter(|p| {
                p.first()
                    .zip(p.last())
                    .is_some_and(|(a, b)| a[0] <= x && x <= b[0])
            })
        };
        let mut rows = vec![];
        if let Some(path) = at("pause") {
            let text = if g.follow_line {
                format!(
                    "{} % · set at the day's start",
                    tenth(Paths(&path).height_at(x))
                )
            } else {
                format!(
                    "{} % · Ahead at most {} %",
                    tenth(Paths(&path).height_at(x)),
                    tenth(g.points)
                )
            };
            rows.push(("Pause", text, tok.violet));
        }
        if let Some(path) = at("go_on") {
            rows.push((
                "Go on",
                format!(
                    "{} % · Lower to go on {} %",
                    tenth(Paths(&path).height_at(x)),
                    tenth(g.gap)
                ),
                tok.green,
            ));
        }
        if let Some(from) = l["quiet"].as_f64() {
            rows.push((
                "No pause",
                format!("from {}", Self::when(u, from)),
                tok.muted,
            ));
        }
        if let Some(from) = l["free"].as_f64() {
            rows.push((
                "No limit",
                format!("from {}", Self::when(u, from)),
                tok.muted,
            ));
        }
        if let Some(ring) = Snapshot::point(&l["ring"]) {
            rows.push(("Builds go on", Self::when(u, ring[0]), tok.green));
        }
        rows
    }

    pub fn day_split(ui: &mut Ui, u: &Usage, d: &Value) {
        let t = theme::tokens(ui.ctx());
        let used = d["who"]["total"]["all"]
            .as_f64()
            .or_else(|| Snapshot::points(&d["used"]).last().map(|p| p[1]))
            .unwrap_or(0.0);
        let allowed = Snapshot::point(&d["allowed"][1]).map_or(0.0, |p| p[1]);
        let (diff, over) = ((used - allowed).abs(), used > allowed);
        ui.label(
            RichText::new(Self::day_name(u, d))
                .font(semibold(SMALL))
                .color(t.text),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                RichText::new(format!("{used:.1} % used,"))
                    .font(regular(SMALL))
                    .color(t.muted),
            );
            let (words, colour) = if over {
                ("over", t.amber)
            } else {
                ("under", t.green)
            };
            ui.label(
                RichText::new(format!("{diff:.1} % {words}"))
                    .font(semibold(SMALL))
                    .color(colour),
            );
            ui.label(
                RichText::new(format!("the {allowed:.1} % allowed"))
                    .font(regular(SMALL))
                    .color(t.muted),
            );
        });
        if d["who"].is_object() {
            let total = &d["who"]["total"];
            egui::Grid::new(("day split", DayView::start(d)))
                .num_columns(2)
                .spacing([12.0, 2.0])
                .show(ui, |ui| {
                    for (name, key, colour) in [
                        ("Builds", "builds", t.mark(t.builds)),
                        ("Your sessions", "sessions", t.sessions_mark),
                        ("PR Watch", "prwatch", t.prwatch_mark),
                    ] {
                        ui.horizontal(|ui| {
                            swatch(ui, &Swatch::band(name, colour));
                            ui.label(RichText::new(name).font(regular(SMALL)).color(t.muted));
                        });
                        ui.label(
                            RichText::new(format!("{:.1} %", Snapshot::num(total, key)))
                                .font(semibold(SMALL))
                                .color(t.text),
                        );
                        ui.end_row();
                    }
                });
        }
    }
}
