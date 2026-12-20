use num_traits::ToPrimitive;
use prw_answers::usage::{DayHourRow, DaySeries, DayTotalsRow};
use prw_types::clock::{self, DAY};
use prw_types::usagesums::UsageSums;
use prw_types::whole::Whole;
#[cfg(test)]
use serde_json::Value;

use crate::limits::{Limits, Mode};
use crate::series::Snap;
use crate::words::UsageWords;

const WEEK_SECS: f64 = 7.0 * 86_400.0;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub struct DayBuilder;

struct GateCurves {
    pause: Vec<[f64; 2]>,
    go_on: Vec<[f64; 2]>,
    steps: Vec<[f64; 2]>,
}

struct DaySpan {
    start: i64,
    end: i64,
    start_hour: u8,
    start_min: u8,
    end_day: String,
    end_hour: u8,
    end_min: u8,
    from_x: f64,
    to_x: f64,
    today: bool,
    label: String,
    short: String,
}

impl DayBuilder {
    fn x_of(week_start: i64, at: i64) -> f64 {
        ((at - week_start).to_f64().unwrap_or_default() / WEEK_SECS * 100.0).clamp(0.0, 100.0)
    }

    fn interp(series: &[[f64; 2]], x: f64) -> f64 {
        UsageSums::height_at(series, x)
    }

    fn clip_series(series: &[[f64; 2]], low: f64, high: f64) -> Vec<[f64; 2]> {
        if series.is_empty() || high <= low {
            return Vec::new();
        }
        let mut out = vec![[low, Self::interp(series, low)]];
        for &[x, y] in series {
            if x > low && x < high {
                out.push([x, y]);
            }
        }
        let last_x = series.last().map_or(low, |p| p[0]);
        if last_x >= high {
            out.push([high, Self::interp(series, high)]);
        } else if last_x > low {
            out.push([last_x, series.last().map_or(0.0, |p| p[1])]);
        }
        out
    }

    fn day_spans(week_start: i64, now: i64) -> Vec<DaySpan> {
        let offset = clock::local_offset(week_start);
        let first_day = (week_start + offset).div_euclid(DAY);
        let now_day = (now + clock::local_offset(now)).div_euclid(DAY);
        let week_end = week_start + 7 * DAY;
        let mut out = Vec::new();
        for d in 0..8_i64 {
            let day_idx = first_day + d;
            let day_midnight = day_idx * DAY - offset;
            let start = day_midnight.max(week_start);
            let end = (day_midnight + DAY).min(week_end);
            if end <= week_start || start >= week_end {
                continue;
            }
            let start_rem = (start + offset).rem_euclid(DAY);
            let start_hour = u8::try_from(start_rem / 3600).unwrap_or(0);
            let start_min = u8::try_from((start_rem % 3600) / 60).unwrap_or(0);
            let end_local = end + offset;
            let end_rem = end_local.rem_euclid(DAY);
            let end_day = UsageWords::weekday(end_local.div_euclid(DAY)).to_string();
            let end_hour = u8::try_from(end_rem / 3600).unwrap_or(0);
            let end_min = u8::try_from((end_rem % 3600) / 60).unwrap_or(0);
            let civil = clock::Civil::of_days(day_idx);
            let short = UsageWords::weekday(day_idx);
            let month = MONTHS[usize::try_from(civil.month.saturating_sub(1))
                .unwrap_or(0)
                .min(11)];
            let label = format!("{short} {} {month}", civil.day);
            out.push(DaySpan {
                start,
                end,
                start_hour,
                start_min,
                end_day,
                end_hour,
                end_min,
                from_x: Self::x_of(week_start, start),
                to_x: Self::x_of(week_start, end),
                today: day_idx == now_day,
                label,
                short: short.to_string(),
            });
        }
        out
    }

    fn hours_for(
        week_start: i64,
        span: &DaySpan,
        total_series: &[[f64; 2]],
        prw_series: &[[f64; 2]],
    ) -> (Vec<DayHourRow>, DayTotalsRow) {
        let hour_count = ((span.end - span.start + 3599) / 3600).clamp(1, 24);
        let mut rows = Vec::with_capacity(usize::try_from(hour_count).unwrap_or(24));
        let (mut sum_t, mut sum_p, mut sum_s) = (0.0, 0.0, 0.0);
        let (mut max_t, mut max_p, mut max_s) = (0.0_f64, 0.0_f64, 0.0_f64);
        for h in 0..hour_count {
            let t0 = span.start + h * 3600;
            let t1 = (t0 + 3600).min(span.end);
            let x0 = Self::x_of(week_start, t0);
            let x1 = Self::x_of(week_start, t1);
            let dt = (Self::interp(total_series, x1) - Self::interp(total_series, x0)).max(0.0);
            let dp = (Self::interp(prw_series, x1) - Self::interp(prw_series, x0))
                .max(0.0)
                .min(dt);
            let ds = (dt - dp).max(0.0);
            sum_t += dt;
            sum_p += dp;
            sum_s += ds;
            max_t = max_t.max(dt);
            max_p = max_p.max(dp);
            max_s = max_s.max(ds);
            rows.push(DayHourRow {
                hour: u8::try_from(h).unwrap_or(0),
                total: (dt * 100.0).round() / 100.0,
                prwatch: (dp * 100.0).round() / 100.0,
                sessions: (ds * 100.0).round() / 100.0,
            });
        }
        let totals = DayTotalsRow {
            total: (sum_t * 10.0).round() / 10.0,
            prwatch: (sum_p * 10.0).round() / 10.0,
            sessions: (sum_s * 10.0).round() / 10.0,
            max_total: (max_t * 10.0).round() / 10.0,
            max_prwatch: (max_p * 10.0).round() / 10.0,
            max_sessions: (max_s * 10.0).round() / 10.0,
        };
        (rows, totals)
    }

    fn gate_curves(
        span: &DaySpan,
        now: i64,
        week_reset: i64,
        limits: &Limits,
        follow_anchor: Option<[f64; 2]>,
    ) -> GateCurves {
        let (pause, go_on) = if limits.mode == Mode::Calendar {
            let drop = if limits.resume {
                limits.pace_gap()
            } else {
                0.0
            };
            let steps = 16;
            let p_pts: Vec<[f64; 2]> = (0..=steps)
                .map(|k| {
                    let x =
                        span.from_x + (span.to_x - span.from_x) * f64::from(k) / f64::from(steps);
                    [x, limits.pause_cal(x, now, follow_anchor, 0.0)]
                })
                .collect();
            let g_pts: Vec<[f64; 2]> = if limits.resume {
                (0..=steps)
                    .map(|k| {
                        let x = span.from_x
                            + (span.to_x - span.from_x) * f64::from(k) / f64::from(steps);
                        [x, limits.pause_cal(x, now, follow_anchor, drop)]
                    })
                    .collect()
            } else {
                Vec::new()
            };
            (p_pts, g_pts)
        } else {
            (Vec::new(), Vec::new())
        };
        let steps = if limits.mode == Mode::Workdays {
            let cap = (100.0 - limits.workdays_kept(span.start, week_reset)).max(0.0);
            vec![[span.from_x, cap], [span.to_x, cap]]
        } else {
            Vec::new()
        };
        GateCurves {
            pause,
            go_on,
            steps,
        }
    }

    fn one_day(
        span: DaySpan,
        week_start: i64,
        now: i64,
        total_pts: &[[f64; 2]],
        prw_pts: &[[f64; 2]],
        limits: &Limits,
        follow_anchor: Option<[f64; 2]>,
    ) -> DaySeries {
        let week_reset = week_start + 7 * DAY;
        let used = Self::clip_series(total_pts, span.from_x, span.to_x);
        let prwatch = Self::clip_series(prw_pts, span.from_x, span.to_x);
        let calendar = vec![[span.from_x, span.from_x], [span.to_x, span.to_x]];
        let base = Self::interp(total_pts, span.from_x);
        let allowed_val = UsageSums::allowed_day(base, span.from_x, span.to_x);
        let allowed = vec![
            [span.from_x, base],
            [span.to_x, (base + allowed_val).min(100.0)],
        ];
        let GateCurves {
            pause,
            go_on,
            steps,
        } = Self::gate_curves(&span, now, week_reset, limits, follow_anchor);
        let mut high = used
            .iter()
            .chain(pause.iter())
            .map(|p| p[1])
            .fold(base + 5.0, f64::max)
            .min(100.0);
        let low = used
            .iter()
            .chain(pause.iter())
            .chain(go_on.iter())
            .chain(allowed.iter())
            .chain(steps.iter())
            .map(|p| p[1])
            .fold(base, f64::min);
        let floor = ((low / 10.0).floor() * 10.0).max(0.0);
        if high - floor < 5.0 {
            high = (floor + 5.0).min(100.0);
        }
        let (hours, totals) = Self::hours_for(week_start, &span, total_pts, prw_pts);
        let days_left =
            Whole::of(((100.0 - span.from_x) / (span.to_x - span.from_x).max(1e-9)).round()).max(1);
        let left = (100.0 - base).max(0.0);
        let note = format!(
            "The week allowed {allowed_val:.1} % that day: {left:.1} % left over {days_left} days."
        );
        DaySeries {
            start: span.start,
            end: span.end,
            start_hour: span.start_hour,
            start_min: span.start_min,
            end_day: span.end_day,
            end_hour: span.end_hour,
            end_min: span.end_min,
            label: span.label,
            short: span.short,
            today: span.today,
            from: span.from_x,
            to: span.to_x,
            base: (base * 10.0).round() / 10.0,
            floor: (floor * 10.0).round() / 10.0,
            high: (high * 10.0).round() / 10.0,
            used,
            prwatch,
            calendar,
            allowed,
            pause,
            go_on,
            steps,
            hours,
            totals,
            note,
        }
    }

    pub fn build_typed(
        week_start: i64,
        now: i64,
        snaps: &[Snap],
        used_now: f64,
        prw_now: f64,
        limits: &Limits,
        follow_anchor: Option<[f64; 2]>,
    ) -> Vec<DaySeries> {
        let week_snaps: Vec<Snap> = snaps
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
        let x_now = Self::x_of(week_start, now);
        if total_pts.last().is_none_or(|p| x_now > p[0]) {
            total_pts.push([x_now, used_now]);
            prw_pts.push([x_now, prw_now]);
        }
        Self::day_spans(week_start, now)
            .into_iter()
            .map(|span| {
                Self::one_day(
                    span,
                    week_start,
                    now,
                    &total_pts,
                    &prw_pts,
                    limits,
                    follow_anchor,
                )
            })
            .collect()
    }

    #[cfg(test)]
    pub fn build(
        week_start: i64,
        now: i64,
        snaps: &[Snap],
        used_now: f64,
        prw_now: f64,
        limits: &Limits,
        follow_anchor: Option<[f64; 2]>,
    ) -> Vec<Value> {
        Self::build_typed(
            week_start,
            now,
            snaps,
            used_now,
            prw_now,
            limits,
            follow_anchor,
        )
        .into_iter()
        .map(|day| serde_json::to_value(day).unwrap_or(Value::Null))
        .collect()
    }
}
