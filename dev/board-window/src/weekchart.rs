use crate::dayview::DayView;
use crate::gatebox::tenth;
use crate::limitmarks::LimitMarks;
use crate::limits::Limits;
use crate::parts::record;
use crate::paths::Paths;
use crate::read::{list, num, point, points};
use crate::reader::quota::{Quota, QuotaReading, Span};
use crate::reader::sources::Pool;
use crate::reader::usage::Usage;
use crate::usage::{money, swatch, Swatch, UsageCard};
use crate::week::WeekAxis;
use crate::whole::Whole;
use crate::Board;
use eframe::egui::{self, Label, RichText, Ui};
use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use num_traits::ToPrimitive;
use prw_ui::theme::{self, regular, semibold, Palette, Tone, SMALL};
use prw_ui::weekchart::{RunOut, SpendBand, WeekChart as SharedWeekChart, WeekPlot};
use serde_json::Value;

const DAY_X: f64 = 100.0 / 7.0;
const WEEK_SECS: i64 = 7 * 24 * 3600;
const WEEK_SECS_F64: f64 = 7.0 * 24.0 * 3600.0;

pub struct WeekChart;

impl WeekChart {
    pub fn legend(u: &Usage, t: &Palette) -> Vec<Swatch> {
        let mut all = vec![
            Swatch::line("Week used", UsageCard::tone(u).colour(t)),
            Swatch::line("Builds", t.builds),
            Swatch::line("PR Watch", t.prwatch),
            Swatch::line("Calendar", t.faint),
            Swatch::dashed("Week's line", t.builds),
        ];
        all.push(Swatch::dashed("Builds stop", t.red));
        all.push(Swatch::dashed("The week allows", t.muted));
        for (key, name, colour) in [("pause", "Pause", t.amber), ("go_on", "Go on", t.green)] {
            if !Self::chart(u)["limits"][key].is_null() {
                all.push(Swatch::dashed(name, colour));
            }
        }
        if !Self::chart(u)["limits"]["spend"].is_null() {
            all.push(Swatch::band("Spend now", t.amber));
        }
        if !Self::chart(u)["limits"]["ring"].is_null() {
            all.push(Swatch::ring("Builds go on", t.green));
        }
        if !Self::series(u, "extra").is_empty() {
            all.push(Swatch::line(Self::extra_name(u), t.violet));
        }
        all
    }

    pub fn pool_legend(tone: Tone, t: &Palette) -> Vec<Swatch> {
        vec![
            Swatch::line("Week used", tone.colour(t)),
            Swatch::line("Calendar", t.faint),
        ]
    }

    pub(crate) fn pool_run_out_x(used: f64, calendar: f64) -> Option<f64> {
        if used <= 0.0 || calendar <= 0.0 || used <= calendar || used >= 100.0 {
            return None;
        }
        let x = calendar * 100.0 / used;
        (x < 100.0).then_some(x)
    }

    fn pool_week_end(pool: Pool, quota: Option<&Quota>, history: &[QuotaReading]) -> Option<i64> {
        let from_quota = quota
            .filter(|q| q.error.is_none())
            .and_then(|q| {
                q.limits
                    .iter()
                    .find(|l| l.matches_pool(pool) && l.span == Span::Week)
            })
            .and_then(|l| l.refill.parse::<Timestamp>().ok())
            .map(Timestamp::as_second);
        from_quota.or_else(|| {
            history.iter().rev().find_map(|r| {
                r.limits
                    .iter()
                    .find(|l| l.matches_pool(pool) && l.span == Span::Week)
                    .and_then(|l| l.refill.parse::<Timestamp>().ok())
                    .map(Timestamp::as_second)
            })
        })
    }

    fn pool_points(
        pool: Pool,
        quota: Option<&Quota>,
        history: &[QuotaReading],
        start: i64,
        end: i64,
    ) -> Vec<[f64; 2]> {
        let mut raw: Vec<(i64, f64)> = history
            .iter()
            .filter(|r| r.at >= start && r.at <= end)
            .filter_map(|r| {
                let left = r
                    .limits
                    .iter()
                    .find(|l| l.matches_pool(pool) && l.span == Span::Week)
                    .and_then(|l| l.left)?;
                Some((r.at, f64::from(100_u8.saturating_sub(left))))
            })
            .collect();
        raw.sort_by_key(|(at, _)| *at);
        if let Some(q) = quota.filter(|q| q.error.is_none() && q.at >= start && q.at <= end) {
            if let Some(left) = q
                .limits
                .iter()
                .find(|l| l.matches_pool(pool) && l.span == Span::Week)
                .and_then(|l| l.left)
            {
                let used = f64::from(100_u8.saturating_sub(left));
                if raw.last().is_none_or(|(at, _)| q.at > *at) {
                    raw.push((q.at, used));
                }
            }
        }
        raw.into_iter()
            .map(|(at, used)| {
                let x = ((at - start).to_f64().unwrap_or(0.0) / WEEK_SECS_F64 * 100.0)
                    .clamp(0.0, 100.0);
                [x, used]
            })
            .collect()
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

    fn pool_day_marks(start: i64, end: i64, tz: &TimeZone) -> Vec<(f64, &'static str)> {
        let Ok(start_ts) = Timestamp::from_second(start) else {
            return vec![];
        };
        let start_date = start_ts.to_zoned(tz.clone()).date();
        let mut marks = Vec::new();
        for d in 1_i64..=7 {
            let Ok(date) = start_date.checked_add(d.days()) else {
                continue;
            };
            let Ok(midnight) = date.at(0, 0, 0, 0).to_zoned(tz.clone()) else {
                continue;
            };
            let ts = midnight.timestamp().as_second();
            if ts > start && ts < end {
                let x = (ts - start).to_f64().unwrap_or(0.0) / WEEK_SECS_F64 * 100.0;
                marks.push((x, Self::weekday_short(date.weekday())));
            }
        }
        marks
    }

    fn pool_when(start: i64, x: f64, tz: &TimeZone) -> String {
        let offset = (x.clamp(0.0, 100.0) / 100.0 * WEEK_SECS_F64)
            .round()
            .to_i64()
            .unwrap_or(0);
        Timestamp::from_second(start + offset).map_or_else(
            |_| String::new(),
            |ts| ts.to_zoned(tz.clone()).strftime("%a %H:%M").to_string(),
        )
    }

    fn pool_hover(
        ui: &mut Ui,
        start: i64,
        x: f64,
        used: &[[f64; 2]],
        colour: egui::Color32,
        tz: &TimeZone,
    ) {
        let t = theme::tokens(ui.ctx());
        let nearest = used
            .iter()
            .copied()
            .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
            .filter(|p| (p[0] - x).abs() < 2.0);
        let at_x = nearest.map_or(x, |p| p[0]);
        ui.add(
            Label::new(
                RichText::new(Self::pool_when(start, at_x, tz))
                    .font(semibold(SMALL))
                    .color(t.text),
            )
            .extend(),
        );
        if let Some([cal_x, used_y]) = nearest {
            egui::Grid::new("pool chart point")
                .num_columns(2)
                .spacing([12.0, 2.0])
                .show(ui, |ui| {
                    for (name, value, c) in [
                        ("Week used", format!("{used_y:.0} %"), colour),
                        ("Calendar", format!("{cal_x:.1} %"), t.faint),
                    ] {
                        ui.label(RichText::new(name).font(regular(SMALL)).color(c));
                        ui.label(RichText::new(value).font(semibold(SMALL)).color(t.text));
                        ui.end_row();
                    }
                });
        }
    }

    pub fn pool(ui: &mut Ui, pool: Pool, quota: Option<&Quota>, history: &[QuotaReading]) {
        let t = theme::tokens(ui.ctx());
        let Some(end) = Self::pool_week_end(pool, quota, history) else {
            return;
        };
        let tz = TimeZone::system();
        let start = end - WEEK_SECS;
        let used = Self::pool_points(pool, quota, history, start, end);
        let tone = used
            .last()
            .map_or(Tone::Plain, |&[x, y]| UsageCard::pool_tone(y, x));
        let week_colour = tone.colour(t);
        let run_out = used
            .last()
            .and_then(|&[x, y]| Self::pool_run_out_x(y, x))
            .map(|x| RunOut {
                x,
                label: Self::pool_when(start, x, &tz),
            });
        let plot = WeekPlot {
            id: "pool-week",
            top: 100.0,
            week_colour,
            day_marks: Self::pool_day_marks(start, end, &tz),
            lit_day: None,
            staircase: vec![],
            plan_lines: vec![],
            week_line: vec![],
            quiet_from: None,
            free_at: None,
            pause_line: vec![],
            go_on_line: vec![],
            spend: None,
            ring: None,
            extra: vec![],
            extra_label: None,
            allowed: None,
            prwatch: vec![],
            builds: vec![],
            used: used.clone(),
            ahead: vec![],
            wait_dot: None,
            run_out,
            lit_line: None,
            tags: vec![],
        };
        let outcome = SharedWeekChart::show(ui, &plot);
        let rect = outcome.response.rect;
        record(ui, "WEEK CHART", rect, rect);
        if let Some(at) = outcome.hover {
            outcome.response.on_hover_ui_at_pointer(|ui| {
                Self::pool_hover(ui, start, at.x, &used, week_colour, &tz);
            });
        }
    }

    pub(crate) fn extra_name(u: &Usage) -> &'static str {
        if Self::cap(u).is_some() {
            "Extra usage"
        } else {
            "Past 100 % (estimate)"
        }
    }

    fn cap(u: &Usage) -> Option<f64> {
        u.series().and_then(|s| s.extra_cap)
    }

    pub(crate) fn series(u: &Usage, key: &str) -> Vec<[f64; 2]> {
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
        let end = v["end"].as_object().and_then(|e| {
            Some(RunOut {
                x: e.get("x")?.as_f64()?,
                label: e.get("label")?.as_str()?.to_string(),
            })
        });
        Some(SpendBand {
            base: points(&v["base"]),
            top: points(&v["top"]),
            label: v["label"].as_str().unwrap_or_default().to_string(),
            end,
        })
    }

    pub fn staircase(u: &Usage) -> Vec<[f64; 2]> {
        if u.gate.follow_line && u.follow.is_some() {
            return points(&Self::chart(u)["week_line"]);
        }
        list(&Self::chart(u)["steps"])
            .iter()
            .flat_map(|s| [[num(s, "from"), num(s, "y")], [num(s, "to"), num(s, "y")]])
            .collect()
    }

    pub fn allowed_piece(u: &Usage) -> Option<[[f64; 2]; 2]> {
        let day = list(&Self::chart(u)["days"])
            .iter()
            .find(|d| d["today"].as_bool() == Some(true))?;
        let (start, end) = (point(&day["allowed"][0])?, point(&day["allowed"][1])?);
        let base = num(day, "base");
        Some([[start[0], base], [end[0], base + end[1]]])
    }

    fn day_at(u: &Usage, x: f64) -> Option<&Value> {
        list(&Self::chart(u)["days"])
            .iter()
            .find(|d| x >= num(d, "from") && x < num(d, "to").min(100.0))
    }

    pub fn day_name(u: &Usage, day: &Value) -> String {
        let d = Whole::of(((num(day, "from") + 0.01) / DAY_X).floor());
        WeekAxis::date(u.pace_line.as_ref().map_or("", |l| l.from.as_str()), d)
    }

    pub fn week(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let t = theme::tokens(ui.ctx());
        let chart = Self::chart(u);
        let limits = &chart["limits"];
        let lit = ui
            .ctx()
            .data(|d| d.get_temp::<f64>(Self::lit_id()))
            .and_then(|x| Self::day_at(u, x).cloned());
        let extra = Self::series(u, "extra");
        let extra_label = (!extra.is_empty()).then(|| {
            Self::cap(u).map_or_else(|| WeekAxis::when(100.0), |c| format!("{} cap", money(c)))
        });
        let plot = WeekPlot {
            id: "week",
            top: Limits::top(u),
            week_colour: UsageCard::tone(u).colour(t),
            day_marks: WeekAxis::days(),
            lit_day: lit
                .as_ref()
                .map(|d| [num(d, "from").max(0.0), num(d, "to").min(100.0)]),
            staircase: Self::staircase(u),
            plan_lines: vec![],
            week_line: points(&chart["week_line"]),
            quiet_from: limits["quiet"].as_f64(),
            free_at: None,
            pause_line: points(&limits["pause"]),
            go_on_line: points(&limits["go_on"]),
            spend: Self::spend_band(&limits["spend"]),
            ring: point(&limits["ring"]),
            extra,
            extra_label,
            allowed: Self::allowed_piece(u),
            prwatch: Self::series(u, "prwatch"),
            builds: Self::series(u, "builds"),
            used: Self::series(u, "points"),
            ahead: points(&chart["zig"]),
            wait_dot: None,
            run_out: Self::runs_out(u).map(|x| RunOut {
                x,
                label: WeekAxis::when(x),
            }),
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
            .and_then(|x| Self::day_at(u, x).map(|d| num(d, "start")));
        let is = hovered.and_then(|x| Self::day_at(u, x).map(|d| num(d, "start")));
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
                    RichText::new(WeekAxis::when(x))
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
                RichText::new(WeekAxis::when(p[0]))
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
                let mut rows = vec![
                    (
                        "Week used",
                        format!("{:.1} %", p[1]),
                        UsageCard::tone(u).colour(tok),
                    ),
                    ("Builds", format!("{:.1} %", y("builds")), tok.builds),
                    ("Your sessions", format!("{yours:.1} %"), tok.sessions),
                    ("PR Watch", format!("{:.1} %", y("prwatch")), tok.prwatch),
                ];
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

    fn limit_rows(u: &Usage, x: f64, tok: &Palette) -> Vec<(&'static str, String, egui::Color32)> {
        let (l, g) = (&u.chart["limits"], &u.gate);
        let at = |key: &str| {
            Some(points(&l[key])).filter(|p| {
                p.first()
                    .zip(p.last())
                    .is_some_and(|(a, b)| a[0] <= x && x <= b[0])
            })
        };
        let mut rows = vec![];
        if let Some(path) = at("pause") {
            rows.push((
                "Pause",
                format!(
                    "{} % · Ahead at most {} %",
                    tenth(Paths(&path).height_at(x)),
                    tenth(g.points)
                ),
                tok.amber,
            ));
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
                format!("from {}", WeekAxis::when(from)),
                tok.muted,
            ));
        }
        if let Some(from) = l["free"].as_f64() {
            rows.push((
                "No limit",
                format!("from {}", WeekAxis::when(from)),
                tok.muted,
            ));
        }
        if let Some(ring) = point(&l["ring"]) {
            rows.push(("Builds go on", WeekAxis::when(ring[0]), tok.green));
        }
        rows
    }

    pub fn day_split(ui: &mut Ui, u: &Usage, d: &Value) {
        let t = theme::tokens(ui.ctx());
        let used = d["who"]["total"]["all"]
            .as_f64()
            .or_else(|| points(&d["used"]).last().map(|p| p[1]))
            .unwrap_or(0.0);
        let allowed = point(&d["allowed"][1]).map_or(0.0, |p| p[1]);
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
        let total = &d["who"]["total"];
        egui::Grid::new(("day split", DayView::start(d)))
            .num_columns(2)
            .spacing([12.0, 2.0])
            .show(ui, |ui| {
                for (name, key, colour) in [
                    ("Builds", "builds", t.builds),
                    ("Your sessions", "sessions", t.sessions),
                    ("PR Watch", "prwatch", t.prwatch),
                ] {
                    ui.horizontal(|ui| {
                        swatch(ui, &Swatch::band(name, colour));
                        ui.label(RichText::new(name).font(regular(SMALL)).color(t.muted));
                    });
                    ui.label(
                        RichText::new(format!("{:.1} %", num(total, key)))
                            .font(semibold(SMALL))
                            .color(t.text),
                    );
                    ui.end_row();
                }
            });
    }
}
