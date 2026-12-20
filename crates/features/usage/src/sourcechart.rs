use num_traits::ToPrimitive;
use prw_answers::usage::{
    AxisTagRow, KpiCalendar, KpiFiveHour, KpiRunsOut, KpiWeek, RunOutRow, SourceKpis, SpendBandRow,
    SpendEndRow, UsageSource, WeekSeries,
};
use prw_types::clock::{self, DAY};
#[cfg(test)]
use serde_json::Value;

use crate::agy::SourceId;
use crate::day::DayBuilder;
use crate::fivehour::FiveHourBuilder;
use crate::limits::{self, Limits, Mode};
use crate::series::Snap;
use crate::words::UsageWords;
use crate::zigzag::{self, Lines, Point, Start, Zig};

const WEEK_SECS: f64 = 7.0 * 86_400.0;

pub struct SourceInput<'a> {
    pub id: SourceId,
    pub plan: &'a str,
    pub week_used: f64,
    pub week_reset: i64,
    pub window_used: Option<f64>,
    pub window_reset: Option<i64>,
    pub read_at: i64,
    pub prwatch_used: f64,
    pub snaps: &'a [Snap],
    pub limits: &'a Limits,
    pub held_line: &'a str,
    pub held_week: bool,
    pub now: i64,
}

pub struct SourceView;

impl SourceView {
    fn x_of(week_start: i64, at: i64) -> f64 {
        ((at - week_start).to_f64().unwrap_or_default() / WEEK_SECS * 100.0).clamp(0.0, 100.0)
    }

    fn day_marks(week_start: i64) -> Vec<(f64, String)> {
        let offset = clock::local_offset(week_start);
        let first = (week_start + offset).div_euclid(DAY);
        let mut found = vec![(0.0, UsageWords::weekday(first).to_string())];
        for n in 1..8 {
            let x = Self::x_of(week_start, first * DAY - offset + n * DAY);
            if x > 0.0 && x < 100.0 {
                found.push((
                    (x * 1000.0).round() / 1000.0,
                    UsageWords::weekday(first + n).to_string(),
                ));
            }
        }
        found
    }

    fn follow_anchor(week_start: i64, now: i64, snaps: &[Snap], week_used: f64) -> [f64; 2] {
        let offset = clock::local_offset(now);
        let midnight = (now + offset).div_euclid(DAY) * DAY - offset;
        let anchor = snaps
            .iter()
            .rev()
            .find(|s| s.at >= week_start && s.at <= midnight)
            .or_else(|| {
                snaps
                    .iter()
                    .find(|s| s.at >= week_start && s.at >= midnight)
            });
        match anchor {
            Some(s) => [Self::x_of(week_start, s.at), s.total],
            None => [Self::x_of(week_start, now), week_used],
        }
    }

    fn curve_points(call: impl Fn(f64) -> f64) -> Vec<[f64; 2]> {
        (0..=100)
            .map(|step| {
                let x = f64::from(step);
                [x, (call(x) * 1000.0).round() / 1000.0]
            })
            .collect()
    }

    fn week_steps(week_start: i64, week_reset: i64, limits: &Limits) -> Vec<[f64; 2]> {
        if limits.mode != Mode::Workdays {
            return Vec::new();
        }
        let mut out = Vec::new();
        for d in 0..7_i64 {
            let t0 = week_start + d * DAY;
            let t1 = (t0 + DAY).min(week_reset);
            let x0 = Self::x_of(week_start, t0);
            let x1 = Self::x_of(week_start, t1);
            let cap = (100.0 - limits.workdays_kept(t0, week_reset)).max(0.0);
            out.push([x0, cap]);
            out.push([x1, cap]);
        }
        out
    }

    fn spend_band(
        week_start: i64,
        limits: &Limits,
        follow_anchor: Option<[f64; 2]>,
        now: i64,
    ) -> Option<SpendBandRow> {
        if limits.mode != Mode::Calendar || limits.follow_line || limits.spend <= 0.0 {
            return None;
        }
        let spend_now = limits.spend_now(now);
        if spend_now <= 0.0 {
            return None;
        }
        let x_now = Self::x_of(week_start, now);
        let end_ts = limits.spend_end.or(limits.spend_at);
        let x_end = end_ts.map(|ts| Self::x_of(week_start, ts));
        let slope_x = 12.0 * zigzag::HOUR;
        let lift_at = |x: f64| -> f64 {
            if x < x_now {
                return 0.0;
            }
            let Some(xe) = x_end else {
                return limits.spend;
            };
            if x <= xe {
                return limits.spend;
            }
            if x >= xe + slope_x {
                return 0.0;
            }
            limits.spend * (1.0 - (x - xe) / slope_x)
        };
        let base_limits = Limits {
            spend: 0.0,
            ..limits.clone()
        };
        let mut base = Vec::new();
        let mut top = Vec::new();
        let steps = 40;
        for i in 0..=steps {
            let x = x_now + (100.0 - x_now) * f64::from(i) / f64::from(steps);
            let b = base_limits.pause_cal(x, now, follow_anchor, 0.0);
            let t = (b + lift_at(x)).min(100.0);
            base.push([x, b]);
            top.push([x, t]);
        }
        let end = end_ts
            .zip(x_end)
            .filter(|(_, x)| *x >= x_now && *x <= 100.0)
            .map(|(ts, x)| SpendEndRow {
                x,
                label: UsageWords::at(ts, now),
            });
        Some(SpendBandRow {
            base,
            top,
            label: format!("+{:.0} %", spend_now.round()),
            end,
        })
    }

    fn zig_path(
        input: &SourceInput<'_>,
        week_start: i64,
        cal_now: f64,
        follow_anchor: Option<[f64; 2]>,
        total_pts: &[[f64; 2]],
        free_from: f64,
    ) -> (Vec<[f64; 2]>, Option<f64>) {
        let now = input.now;
        let week_reset = input.week_reset;
        let series_points: Vec<Point> = total_pts.iter().map(|&[x, y]| Point { x, y }).collect();
        let Some(rate) = zigzag::usual_pace(&series_points) else {
            return (Vec::new(), None);
        };
        let zig = match input.limits.mode {
            Mode::Calendar => Zig::of(
                &Start {
                    at: Point {
                        x: cal_now,
                        y: input.week_used,
                    },
                    rate,
                    held: input.held_week,
                    rides: !input.limits.resume,
                },
                &Lines {
                    pause: &|x| input.limits.pause_cal(x, now, follow_anchor, 0.0),
                    go_on: &|x| {
                        let drop = if input.limits.resume {
                            input.limits.pace_gap()
                        } else {
                            0.0
                        };
                        input.limits.pause_cal(x, now, follow_anchor, drop)
                    },
                    budget: 100.0,
                    free_from,
                },
            ),
            Mode::Workdays => {
                let cap_at = |x: f64| {
                    let at = week_start + ((x / 100.0) * WEEK_SECS).round().to_i64().unwrap_or(0);
                    (100.0 - input.limits.workdays_kept(at, week_reset)).max(0.0)
                };
                Zig::of(
                    &Start {
                        at: Point {
                            x: cal_now,
                            y: input.week_used,
                        },
                        rate,
                        held: input.week_used >= cap_at(cal_now) - 1e-6,
                        rides: false,
                    },
                    &Lines {
                        pause: &cap_at,
                        go_on: &cap_at,
                        budget: 100.0,
                        free_from,
                    },
                )
            }
            Mode::Whole => Zig::of(
                &Start {
                    at: Point {
                        x: cal_now,
                        y: input.week_used,
                    },
                    rate,
                    held: false,
                    rides: true,
                },
                &Lines {
                    pause: &|_| 101.0,
                    go_on: &|_| 101.0,
                    budget: 100.0,
                    free_from: 0.0,
                },
            ),
        };
        let path: Vec<[f64; 2]> = zig.path.into_iter().map(|p| [p.x, p.y]).collect();
        (path, zig.out)
    }

    pub fn typed(input: &SourceInput<'_>) -> UsageSource {
        let now = input.now;
        let week_reset = input.week_reset;
        let week_start = week_reset - 7 * DAY;
        let cal_now = Self::x_of(week_start, now);
        let reset_words = UsageWords::at(week_reset, now);

        let week_snaps: Vec<Snap> = input
            .snaps
            .iter()
            .copied()
            .filter(|s| s.at >= week_start)
            .collect();
        let mut total_pts: Vec<[f64; 2]> = week_snaps
            .iter()
            .map(|s| [Self::x_of(week_start, s.at), s.total])
            .collect();
        let mut prw_pts: Vec<[f64; 2]> = week_snaps
            .iter()
            .map(|s| [Self::x_of(week_start, s.at), s.prwatch])
            .collect();
        let mut sess_pts: Vec<[f64; 2]> = week_snaps
            .iter()
            .map(|s| [Self::x_of(week_start, s.at), (s.total - s.prwatch).max(0.0)])
            .collect();
        if total_pts.last().is_none_or(|p| cal_now > p[0]) {
            let prw = input.prwatch_used.clamp(0.0, input.week_used);
            total_pts.push([cal_now, input.week_used]);
            prw_pts.push([cal_now, prw]);
            sess_pts.push([cal_now, (input.week_used - prw).max(0.0)]);
        }

        let follow_anchor = (input.limits.mode == Mode::Calendar && input.limits.follow_line)
            .then(|| Self::follow_anchor(week_start, now, &week_snaps, input.week_used));
        let pause_now = input.limits.pause_cal(cal_now, now, follow_anchor, 0.0);
        let diff = input.week_used - cal_now;
        let pace_words = if diff >= 0.05 {
            format!("+{diff:.1} % ahead")
        } else if diff <= -0.05 {
            format!("{diff:.1} % behind")
        } else {
            "On pace".into()
        };
        let ahead_over_gate = input.limits.mode == Mode::Calendar && input.week_used > pause_now;
        let week_tone = if input.week_used >= 100.0 || ahead_over_gate {
            "red"
        } else if diff > 0.0 {
            "amber"
        } else {
            "green"
        };
        let pace_tone = if ahead_over_gate {
            "red"
        } else if diff > 0.0 {
            "amber"
        } else {
            "muted"
        };

        let free_from = 100.0 - f64::from(limits::LAST_HOURS) * zigzag::HOUR;
        let (zig_pts, run_out_x) = Self::zig_path(
            input,
            week_start,
            cal_now,
            follow_anchor,
            &total_pts,
            free_from,
        );
        let run_out = run_out_x.map(|x| {
            let at = week_start + ((x / 100.0) * WEEK_SECS).round().to_i64().unwrap_or(0);
            RunOutRow {
                x,
                label: UsageWords::at(at, now),
            }
        });
        let (runs_out_val, runs_out_tone) = if input.week_used >= 100.0 {
            ("Out".to_string(), "red")
        } else if let Some(x) = run_out_x {
            let at = week_start + ((x / 100.0) * WEEK_SECS).round().to_i64().unwrap_or(0);
            (UsageWords::at(at, now), "red")
        } else {
            (format!("Not before {reset_words}"), "green")
        };

        let (pause_curve, go_on_curve) = if input.limits.mode == Mode::Calendar {
            let drop = if input.limits.resume {
                input.limits.pace_gap()
            } else {
                0.0
            };
            let pause = Self::curve_points(|x| input.limits.pause_cal(x, now, follow_anchor, 0.0));
            let go_on = if input.limits.resume {
                Self::curve_points(|x| input.limits.pause_cal(x, now, follow_anchor, drop))
            } else {
                Vec::new()
            };
            (pause, go_on)
        } else {
            (Vec::new(), Vec::new())
        };

        let week_line = match follow_anchor {
            Some([x0, y0]) => vec![[x0, y0], [100.0, 100.0]],
            None => Vec::new(),
        };
        let steps = Self::week_steps(week_start, week_reset, input.limits);
        let spend = Self::spend_band(week_start, input.limits, follow_anchor, now);

        let mut tags = vec![AxisTagRow {
            words: format!("{:.0} %", input.week_used.round()),
            tone: week_tone.to_string(),
            y: input.week_used,
        }];
        if input.limits.mode == Mode::Calendar {
            tags.push(AxisTagRow {
                words: format!("Pause {:.0} %", pause_now.round()),
                tone: "violet".to_string(),
                y: pause_now,
            });
        }

        let five_hour_kpi = input.window_used.map(|w| KpiFiveHour {
            value: format!("{w:.0} %"),
            note: input.window_reset.map_or_else(String::new, |r| {
                format!("Resets {}", UsageWords::at(r, now))
            }),
            tone: "plain".to_string(),
        });
        let held_opt = (!input.held_line.is_empty()).then(|| input.held_line.to_string());
        let mut summary_parts = vec![format!("{:.1} % week used", input.week_used)];
        if let Some(w) = input.window_used {
            summary_parts.push(format!("{w:.0} % 5h used"));
        }
        summary_parts.push(format!("resets {reset_words}"));
        if input.read_at > 0 {
            summary_parts.push(format!("read {}", UsageWords::at(input.read_at, now)));
        }

        let days = DayBuilder::build_typed(
            week_start,
            now,
            &week_snaps,
            input.week_used,
            input.prwatch_used,
            input.limits,
            follow_anchor,
        );
        let five_hour =
            FiveHourBuilder::build_typed(input.window_used, input.window_reset, input.snaps, now);

        UsageSource {
            id: input.id.key().to_string(),
            name: input.id.label().to_string(),
            plan: input.plan.to_string(),
            read_at: input.read_at,
            summary: summary_parts.join(" · "),
            kpis: SourceKpis {
                five_hour: five_hour_kpi,
                week: KpiWeek {
                    value: format!("{:.1} %", input.week_used),
                    note: format!("Resets {reset_words}"),
                    pace: pace_words,
                    pace_tone: pace_tone.to_string(),
                    held: held_opt,
                    held_tone: "amber".to_string(),
                },
                calendar: KpiCalendar {
                    value: format!("{cal_now:.1} %"),
                    note: "of the week gone".to_string(),
                },
                runs_out: KpiRunsOut {
                    value: runs_out_val,
                    tone: runs_out_tone.to_string(),
                    note: "at this week's pace".to_string(),
                },
            },
            week: WeekSeries {
                top: 104.0,
                week_tone: week_tone.to_string(),
                week_start,
                week_reset,
                day_marks: Self::day_marks(week_start),
                total: total_pts,
                prwatch: prw_pts,
                sessions: sess_pts,
                pause: pause_curve,
                go_on: go_on_curve,
                spend,
                steps,
                week_line,
                zig: zig_pts,
                quiet_from: free_from,
                run_out,
                tags,
            },
            days,
            five_hour,
        }
    }

    #[cfg(test)]
    pub fn json(input: &SourceInput<'_>) -> Value {
        serde_json::to_value(Self::typed(input)).unwrap_or(Value::Null)
    }
}
