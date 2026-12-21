use crate::dayscale::{DayScale, DaySteps};
use crate::fivehour::{DayLadder, FiveHour};
use crate::limits::Limits;
use crate::reader::usage::Usage;
use crate::snapshot::Snapshot;
use crate::usage::{swatch, Swatch, UsageCard};
use crate::week::WeekAxis;
use crate::weekchart::WeekChart;
use crate::whole::Whole;
use crate::Board;
use eframe::egui::{self, Color32, Label, RichText, Ui};
use jiff::Timestamp;
use prw_ui::daychart::{DayChart, DayClip, DayHour, DayOutcome, DayPlot, DayRoom};
use prw_ui::theme::{self, semibold, Palette, Tone, BODY, SMALL};
use serde_json::Value;

fn who(t: &Palette) -> [(&'static str, &'static str, Color32); 3] {
    [
        ("Builds", "builds", t.builds),
        ("PR Watch", "prwatch", t.prwatch),
        ("Your sessions", "sessions", t.sessions),
    ]
}

pub struct DayView;

impl DayView {
    pub fn start(d: &Value) -> i64 {
        Whole::of(Snapshot::num(d, "start"))
    }

    fn clock_bounds(u: &Usage, d: &Value) -> (usize, usize, String, usize, usize) {
        let ms = Self::start(d);
        if ms <= 0 {
            return (7, 0, String::new(), 7, 0);
        }
        let tz = WeekChart::zone(u);
        let Ok(t0) = Timestamp::from_millisecond(ms) else {
            return (7, 0, String::new(), 7, 0);
        };
        let z0 = t0.to_zoned(tz.clone());
        let sh = usize::try_from(z0.hour()).unwrap_or(7);
        let sm = usize::try_from(z0.minute()).unwrap_or(0);
        let z1 = Timestamp::from_millisecond(ms + 24 * 3600 * 1000)
            .unwrap_or(t0)
            .to_zoned(tz);
        let eh = usize::try_from(z1.hour()).unwrap_or(sh);
        let em = usize::try_from(z1.minute()).unwrap_or(sm);
        let end_day = z1.strftime("%a").to_string();
        (sh, sm, end_day, eh, em)
    }

    fn hours(d: &Value, has_who: bool) -> Vec<DayHour> {
        if !has_who {
            return Vec::new();
        }
        Snapshot::list(&d["who"]["hours"])
            .iter()
            .enumerate()
            .map(|(hour, row)| DayHour {
                hour,
                total: Snapshot::num(row, "all"),
                builds: Snapshot::num(row, "builds"),
                prwatch: Snapshot::num(row, "prwatch"),
                sessions: Snapshot::num(row, "sessions"),
            })
            .collect()
    }

    fn draw_chart(
        ui: &mut Ui,
        u: &Usage,
        d: &Value,
        prev: Option<&str>,
        next: Option<&str>,
        active_5h: Option<DayClip>,
        ladder: Option<&DayLadder>,
    ) -> DayOutcome {
        let tok = theme::tokens(ui.ctx());
        let id = format!("day-chart-{}", Self::start(d));
        let (start_hour, start_min, end_day, end_hour, end_min) = Self::clock_bounds(u, d);
        let title = WeekChart::day_name(u, d);
        let today = d["today"].as_bool() == Some(true);
        let has_who = d["who"].is_object();
        let used = Snapshot::points(&d["used"]);
        let builds = if has_who {
            Snapshot::points(&d["who"]["bands"]["builds"])
        } else {
            Vec::new()
        };
        let prwatch = if has_who {
            Snapshot::points(&d["who"]["bands"]["prwatch"])
        } else {
            Vec::new()
        };
        let calendar = Snapshot::points(&d["calendar"]);
        let allowed = Snapshot::points(&d["allowed"]);
        let pause = Snapshot::points(&d["pause"]);
        let go_on = Snapshot::points(&d["go_on"]);
        let steps = DaySteps::of(d);
        let zig = if today {
            Snapshot::points(&d["zig"])
        } else {
            Vec::new()
        };
        let extra = Snapshot::points(&d["extra"]);
        let extra_name = WeekChart::extra_name(u);
        let cross = Snapshot::point(&d["cross"]);
        let room = (today && d["room"].is_object()).then(|| DayRoom {
            running: Snapshot::num(&d["room"], "running"),
            cost: Snapshot::num(&d["room"], "cost"),
            fits: d["room"]["fits"].as_bool() == Some(true),
            ring: Snapshot::point(&d["ring"]),
        });
        let hours = Self::hours(d, has_who);
        let lit = Limits::lit(ui.ctx());
        let plot = DayPlot {
            id: &id,
            title: &title,
            prev,
            next,
            start_hour,
            start_min,
            end_day: &end_day,
            end_hour,
            end_min,
            from: Snapshot::num(d, "from"),
            to: Snapshot::num(d, "to"),
            base: Snapshot::num(d, "base"),
            floor: Snapshot::num(d, "floor"),
            high: Snapshot::num(d, "high").max(1.0),
            week_colour: UsageCard::tone(u).colour(tok),
            used: &used,
            builds: &builds,
            prwatch: &prwatch,
            calendar: &calendar,
            allowed: &allowed,
            pause: &pause,
            go_on: &go_on,
            steps: &steps,
            zig: &zig,
            extra: &extra,
            extra_label: Some(extra_name),
            cross,
            room,
            hours: &hours,
            totals: None,
            active_5h,
            five_h_ladder: ladder.map_or(&[], |l| l.points.as_slice()),
            five_h_label: ladder.map(|l| l.label.as_str()),
            lit_line: lit.as_deref(),
            show_gate_legend: false,
            note: "",
        };
        let out = DayChart::show(ui, &plot);
        let rect = out.response.rect;
        crate::parts::record(ui, "DAY CHART", rect, rect);
        out
    }

    pub fn day(ui: &mut Ui, b: &mut Board, u: &Usage) {
        let tok = theme::tokens(ui.ctx());
        let days = Snapshot::list(&u.chart["days"]).to_vec();
        let at = days
            .iter()
            .position(|d| b.day == Some(Self::start(d)))
            .or_else(|| days.iter().position(|d| d["today"].as_bool() == Some(true)))
            .or(days.len().checked_sub(1));
        let Some(i) = at else {
            ui.label(RichText::new("The day's hours are not read yet.").color(tok.faint));
            ui.horizontal_wrapped(|ui| UsageCard::mode_pick(ui, b, u));
            return;
        };
        let d = &days[i];
        let tz = WeekChart::zone(u);
        let five = FiveHour::of(u, &tz);
        let clip = five.as_ref().and_then(|fh| {
            fh.day_clip(
                Self::start(d),
                Snapshot::num(d, "from"),
                Snapshot::num(d, "to"),
            )
            .map(|c| DayClip {
                x0: c.x0,
                x1: c.x1,
                left_in: c.left_in,
                right_in: c.right_in,
                used: fh.used,
            })
        });
        let ladder = five.as_ref().and_then(|fh| {
            fh.day_ladder(
                u,
                &tz,
                Self::start(d),
                Snapshot::num(d, "from"),
                Snapshot::num(d, "to"),
                Snapshot::num(d, "base"),
            )
        });
        ui.horizontal_wrapped(|ui| UsageCard::chart_pick(ui, b, five.is_some()));
        ui.horizontal_wrapped(|ui| UsageCard::mode_pick(ui, b, u));
        let short = |day: &Value| {
            WeekChart::day_name(u, day)
                .chars()
                .take(3)
                .collect::<String>()
        };
        let prev = i.checked_sub(1).map(|j| short(&days[j]));
        let next = days.get(i + 1).map(short);
        let out = Self::draw_chart(
            ui,
            u,
            d,
            prev.as_deref(),
            next.as_deref(),
            clip,
            ladder.as_ref(),
        );
        if out.prev_clicked {
            if let Some(j) = i.checked_sub(1) {
                b.day = Some(Self::start(&days[j]));
            }
        }
        if out.next_clicked {
            if let Some(after) = days.get(i + 1) {
                b.day = Some(Self::start(after));
            }
        }
        if out.back_clicked {
            b.picks.insert("chart".into(), "Week".into());
            b.day = None;
        }
        if let Some(words) = Self::calendar_under(u, d) {
            ui.add(Label::new(RichText::new(words).color(tok.faint)).wrap());
        }
        if d["today"].as_bool() == Some(true) {
            ui.add_space(4.0);
            Self::pace(ui, d);
            Self::room(ui, u, d);
        }
        if let Some(fh) = five.as_ref().filter(|_| clip.is_some()) {
            fh.day_summary(ui);
        }
        ui.add_space(6.0);
        Self::table(ui, d);
    }

    pub fn has_week_from_now(d: &Value) -> bool {
        d["today"].as_bool() == Some(true)
            && !DayScale::runs(
                &Snapshot::points(&d["zig"]),
                Snapshot::num(d, "floor"),
                Snapshot::num(d, "high"),
            )
            .is_empty()
    }

    pub fn calendar_under(u: &Usage, d: &Value) -> Option<String> {
        let until = match &d["calendar_up"] {
            Value::Null => return None,
            Value::String(_) => "all day".to_string(),
            x => format!(
                "until {}",
                WeekChart::when(u, x.as_f64()?).split_once(' ')?.1
            ),
        };
        Some(format!("The calendar is under this day's start {until}."))
    }

    fn pace(ui: &mut Ui, d: &Value) {
        let t = theme::tokens(ui.ctx());
        let words = match Snapshot::point(&d["cross"]) {
            Some(_) => "At this week's pace, the week runs out within this day.",
            None => "At this week's pace, the week lasts past this day.",
        };
        ui.add(Label::new(RichText::new(words).color(t.faint)).wrap());
    }

    fn room(ui: &mut Ui, u: &Usage, d: &Value) {
        let tok = theme::tokens(ui.ctx());
        let r = &d["room"];
        if !r.is_object() {
            return;
        }
        let cost = Snapshot::num(r, "cost") + Snapshot::num(r, "running");
        let took = match r["minutes"].as_f64() {
            Some(m) => format!(" and {m:.0}\u{a0}min"),
            None => String::new(),
        };
        let size = format!("about {cost:.1}\u{a0}% of the week{took}");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if r["fits"].as_bool() == Some(true) {
                ui.label(RichText::new("The next build fits").color(Tone::Green.colour(tok)));
                ui.label(
                    RichText::new(format!("under the builds' line: {size}.")).color(tok.faint),
                );
                return;
            }
            let at = r["at"]
                .as_f64()
                .and_then(|ms| WeekAxis::x_at(ms, u.series().map_or("", |s| s.start.as_str())));
            ui.label(RichText::new("The next build waits").color(tok.red));
            if let Some(x) = at {
                ui.label(RichText::new("till").color(tok.faint));
                ui.label(
                    RichText::new(WeekChart::when(u, x).replace(' ', "\u{a0}"))
                        .font(semibold(BODY))
                        .color(tok.amber),
                );
            }
            ui.label(
                RichText::new(format!("for room under the builds' line: {size}.")).color(tok.faint),
            );
        });
    }

    fn table(ui: &mut Ui, d: &Value) {
        let t = theme::tokens(ui.ctx());
        if d["who"].is_object() {
            let w = who(t);
            let (total, most) = (&d["who"]["total"], &d["who"]["most"]);
            egui::Grid::new(("day table", Self::start(d)))
                .num_columns(3)
                .spacing([24.0, 4.0])
                .show(ui, |ui| {
                    for head in ["", "That day", "An hour at most"] {
                        ui.label(RichText::new(head).font(semibold(SMALL)).color(t.faint));
                    }
                    ui.end_row();
                    for (name, key, colour) in [w[0], w[2], w[1]] {
                        ui.horizontal(|ui| {
                            swatch(ui, &Swatch::band(name, colour));
                            ui.label(RichText::new(name).color(t.muted));
                        });
                        ui.label(
                            RichText::new(format!("{:.1} %", Snapshot::num(total, key)))
                                .font(semibold(BODY))
                                .color(t.text),
                        );
                        ui.label(
                            RichText::new(format!("{:.1} %", Snapshot::num(most, key)))
                                .color(t.muted),
                        );
                        ui.end_row();
                    }
                    ui.label(RichText::new("All").color(t.muted));
                    ui.label(
                        RichText::new(format!("{:.1} %", Snapshot::num(total, "all")))
                            .font(semibold(BODY))
                            .color(t.text),
                    );
                    ui.label(
                        RichText::new(format!("{:.1} %", Snapshot::num(most, "all")))
                            .color(t.muted),
                    );
                    ui.end_row();
                    if let Some(back) = d["who"]["gave_back"].as_f64() {
                        ui.label(RichText::new("Resets gave back").color(t.faint));
                        ui.label(RichText::new(format!("≈ {back:.0} %")).color(t.muted));
                        ui.end_row();
                    }
                });
        }
        let (from, to) = (Snapshot::num(d, "from"), Snapshot::num(d, "to"));
        let allowed = Snapshot::point(&d["allowed"][1]).map_or(0.0, |p| p[1]);
        let days = ((100.0 - from) / (to - from).max(1e-9)).round();
        let left = 100.0 - Snapshot::num(d, "base");
        ui.add(
            Label::new(
                RichText::new(format!(
                    "The week allowed {allowed:.1}\u{a0}% that day: {left:.1}\u{a0}% left over {days:.0} days."
                ))
                .color(t.faint),
            )
            .wrap(),
        );
    }

    #[cfg(test)]
    fn chart(ui: &mut Ui, u: &Usage, d: &Value) -> DayOutcome {
        let tz = WeekChart::zone(u);
        let five = FiveHour::of(u, &tz);
        let clip = five.as_ref().and_then(|fh| {
            fh.day_clip(
                Self::start(d),
                Snapshot::num(d, "from"),
                Snapshot::num(d, "to"),
            )
            .map(|c| DayClip {
                x0: c.x0,
                x1: c.x1,
                left_in: c.left_in,
                right_in: c.right_in,
                used: fh.used,
            })
        });
        let ladder = five.as_ref().and_then(|fh| {
            fh.day_ladder(
                u,
                &tz,
                Self::start(d),
                Snapshot::num(d, "from"),
                Snapshot::num(d, "to"),
                Snapshot::num(d, "base"),
            )
        });
        Self::draw_chart(ui, u, d, None, None, clip, ladder.as_ref())
    }
}

#[cfg(test)]
#[path = "tests/dayview.rs"]
mod tests;
