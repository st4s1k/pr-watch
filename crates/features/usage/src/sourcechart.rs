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

struct WeekPoints {
    total: Vec<[f64; 2]>,
    prwatch: Vec<[f64; 2]>,
    sessions: Vec<[f64; 2]>,
}

struct SourceWeek<'a> {
    input: &'a SourceInput<'a>,
    start: i64,
    cal_now: f64,
    follow_anchor: Option<[f64; 2]>,
    pause_now: f64,
    reset_words: String,
}

impl<'a> SourceWeek<'a> {
    fn of(input: &'a SourceInput<'a>) -> Self {
        let now = input.now;
        let start = input.week_reset - 7 * DAY;
        let cal_now = SourceView::x_of(start, now);
        let follow_anchor =
            (input.limits.mode == Mode::Calendar && input.limits.follow_line).then(|| {
                limits::follow_anchor(start, input.week_reset, now, input.snaps, input.week_used)
            });
        Self {
            input,
            start,
            cal_now,
            follow_anchor,
            pause_now: input.limits.pause_cal(cal_now, now, follow_anchor, 0.0),
            reset_words: UsageWords::at(input.week_reset, now),
        }
    }

    fn points(&self, week_snaps: &[Snap]) -> WeekPoints {
        let smoothed = Snap::smooth(
            week_snaps,
            self.input.now,
            self.input.week_used,
            self.input.prwatch_used,
        );
        let series = |value: fn(&Snap) -> f64| -> Vec<[f64; 2]> {
            smoothed
                .iter()
                .map(|s| [SourceView::x_of(self.start, s.at), value(s)])
                .collect()
        };
        WeekPoints {
            total: series(|s| s.total),
            prwatch: series(|s| s.prwatch),
            sessions: series(|s| (s.total - s.prwatch).max(0.0)),
        }
    }

    fn ahead(&self) -> f64 {
        self.input.week_used - self.cal_now
    }

    fn ahead_over_gate(&self) -> bool {
        self.input.limits.mode == Mode::Calendar && self.input.week_used > self.pause_now
    }

    fn pace_words(&self) -> String {
        let ahead = self.ahead();
        if ahead >= 0.05 {
            format!("{ahead:.1} % ahead")
        } else if ahead <= -0.05 {
            format!("{:.1} % to spare", -ahead)
        } else {
            "On pace".into()
        }
    }

    fn week_tone(&self) -> &'static str {
        if self.input.week_used >= 100.0 || self.ahead_over_gate() {
            "red"
        } else if self.ahead() > 0.0 {
            "amber"
        } else {
            "green"
        }
    }

    fn pace_tone(&self) -> &'static str {
        if self.ahead_over_gate() {
            "red"
        } else if self.ahead() > 0.0 {
            "amber"
        } else {
            "muted"
        }
    }

    fn run_out_words(&self, x: f64) -> String {
        UsageWords::at(SourceView::at_x(self.start, x), self.input.now)
    }

    fn runs_out_kpi(&self, run_out_x: Option<f64>) -> KpiRunsOut {
        let (value, tone) = if self.input.week_used >= 100.0 {
            ("Out".to_string(), "red")
        } else if let Some(x) = run_out_x {
            (self.run_out_words(x), "red")
        } else {
            (format!("Not before {}", self.reset_words), "green")
        };
        KpiRunsOut {
            value,
            tone: tone.to_string(),
            note: "at this week's pace".to_string(),
        }
    }

    fn pause_curve(&self, drop: f64, free_from: f64) -> Vec<[f64; 2]> {
        let limits = self.input.limits;
        if limits.mode != Mode::Calendar {
            return Vec::new();
        }
        let from = if limits.follow_line {
            let Some([x0, _]) = self.follow_anchor else {
                return Vec::new();
            };
            x0
        } else {
            0.0
        };
        SourceView::curve_points(from, free_from, |x| {
            limits.pause_cal(x, self.input.now, self.follow_anchor, drop)
        })
    }

    fn go_on_curve(&self, free_from: f64) -> Vec<[f64; 2]> {
        if !self.input.limits.resume {
            return Vec::new();
        }
        self.pause_curve(self.input.limits.pace_gap(), free_from)
    }

    fn follow_line(&self) -> Vec<[f64; 2]> {
        self.follow_anchor
            .map_or_else(Vec::new, |anchor| vec![anchor, [100.0, 100.0]])
    }

    fn axis_tags(&self) -> Vec<AxisTagRow> {
        let used = self.input.week_used;
        let mut tags = vec![AxisTagRow {
            words: format!("{:.0} %", used.round()),
            tone: self.week_tone().to_string(),
            y: used,
        }];
        if self.input.limits.mode == Mode::Calendar {
            tags.push(AxisTagRow {
                words: format!("Pause {:.0} %", self.pause_now.round()),
                tone: "violet".to_string(),
                y: self.pause_now,
            });
        }
        tags
    }

    fn five_hour_kpi(&self) -> Option<KpiFiveHour> {
        self.input.window_used.map(|w| KpiFiveHour {
            value: format!("{w:.0} %"),
            note: self.input.window_reset.map_or_else(String::new, |r| {
                format!("Resets {}", UsageWords::at(r, self.input.now))
            }),
            tone: "plain".to_string(),
        })
    }

    fn week_kpi(&self) -> KpiWeek {
        let held_line = self.input.held_line;
        KpiWeek {
            value: format!("{:.1} %", self.input.week_used),
            note: format!("Resets {}", self.reset_words),
            pace: self.pace_words(),
            pace_tone: self.pace_tone().to_string(),
            held: (!held_line.is_empty()).then(|| held_line.to_string()),
            held_tone: "amber".to_string(),
        }
    }

    fn summary(&self) -> String {
        let mut parts = vec![format!("{:.1} % week used", self.input.week_used)];
        if let Some(w) = self.input.window_used {
            parts.push(format!("{w:.0} % 5h used"));
        }
        parts.push(format!("resets {}", self.reset_words));
        if self.input.read_at > 0 {
            let read = UsageWords::at(self.input.read_at, self.input.now);
            parts.push(format!("read {read}"));
        }
        parts.join(" · ")
    }
}

pub struct SourceView;

impl SourceView {
    fn x_of(week_start: i64, at: i64) -> f64 {
        limits::calendar_pct(week_start, week_start + 7 * DAY, at)
    }

    fn at_x(week_start: i64, x: f64) -> i64 {
        week_start
            + ((x / 100.0) * limits::WEEK_SECS)
                .round()
                .to_i64()
                .unwrap_or(0)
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

    fn curve_points(from: f64, to: f64, call: impl Fn(f64) -> f64) -> Vec<[f64; 2]> {
        if from > to {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut x = from;
        let step = 1.0;
        loop {
            let y = (call(x) * 1000.0).round() / 1000.0;
            out.push([x, y.min(100.0)]);
            if y >= 100.0 || x >= to {
                break;
            }
            x = (x + step).min(to);
        }
        out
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
            let cap = limits.workday_cap(t0, week_reset);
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
                    input
                        .limits
                        .workday_cap(Self::at_x(week_start, x), week_reset)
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
        let week = SourceWeek::of(input);
        let week_start = week.start;
        let cal_now = week.cal_now;
        let anchor = week.follow_anchor;
        let week_snaps: Vec<Snap> = input
            .snaps
            .iter()
            .copied()
            .filter(|s| s.at >= week_start)
            .collect();
        let points = week.points(&week_snaps);
        let free_from = 100.0 - f64::from(limits::LAST_HOURS) * zigzag::HOUR;
        let (zig, run_out_x) =
            Self::zig_path(input, week_start, cal_now, anchor, &points.total, free_from);

        UsageSource {
            id: input.id.key().to_string(),
            name: input.id.label().to_string(),
            plan: input.plan.to_string(),
            read_at: input.read_at,
            summary: week.summary(),
            kpis: SourceKpis {
                five_hour: week.five_hour_kpi(),
                week: week.week_kpi(),
                calendar: KpiCalendar {
                    value: format!("{cal_now:.1} %"),
                    note: "of the week gone".to_string(),
                },
                runs_out: week.runs_out_kpi(run_out_x),
            },
            week: WeekSeries {
                top: 104.0,
                week_tone: week.week_tone().to_string(),
                week_start,
                week_reset,
                day_marks: Self::day_marks(week_start),
                total: points.total,
                prwatch: points.prwatch,
                sessions: points.sessions,
                pause: week.pause_curve(0.0, free_from),
                go_on: week.go_on_curve(free_from),
                spend: Self::spend_band(week_start, input.limits, anchor, now),
                steps: Self::week_steps(week_start, week_reset, input.limits),
                week_line: week.follow_line(),
                zig,
                quiet_from: free_from,
                run_out: run_out_x.map(|x| RunOutRow {
                    x,
                    label: week.run_out_words(x),
                }),
                tags: week.axis_tags(),
            },
            days: DayBuilder::build_typed(
                week_start,
                now,
                &week_snaps,
                input.week_used,
                input.prwatch_used,
                input.limits,
                anchor,
            ),
            five_hour: FiveHourBuilder::build_typed(
                input.window_used,
                input.window_reset,
                &Snap::smooth(input.snaps, now, input.week_used, input.prwatch_used),
                now,
            ),
        }
    }

    #[cfg(test)]
    pub fn json(input: &SourceInput<'_>) -> Value {
        serde_json::to_value(Self::typed(input)).unwrap_or(Value::Null)
    }
}
