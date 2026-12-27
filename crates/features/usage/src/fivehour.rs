use num_traits::ToPrimitive;
use prw_answers::usage::FiveHourSeries;
use prw_types::clock::local_time;
use prw_types::quotaseries::QuotaSeries;
use prw_types::usagesums::UsageSums;

use crate::series::Snap;

const FIVE_HOURS: i64 = 5 * 3600;
const HOUR: i64 = 3600;

pub struct FiveHourBuilder;

impl FiveHourBuilder {
    fn climb(points: &[[f64; 2]], from: f64, to: f64) -> f64 {
        UsageSums::climb(points, from, to)
    }

    pub fn build_typed(
        window: Option<f64>,
        window_reset: Option<i64>,
        snaps: &[Snap],
        now: i64,
    ) -> Option<FiveHourSeries> {
        let (used, end) = (window?, window_reset?);
        let used = used.clamp(0.0, 100.0);
        let start = end - FIVE_HOURS;
        let clamped_now = now.clamp(start, end);
        let now_h = ((clamped_now - start).to_f64().unwrap_or_default()
            / HOUR.to_f64().unwrap_or(1.0))
        .clamp(0.0, 5.0);
        let pace_now = (now_h / 5.0 * 100.0).clamp(0.0, 100.0);
        let ticks: Vec<String> = (0..=5).map(|i| local_time(start + i * HOUR)).collect();
        let start_hm = ticks[0].clone();
        let reset_hm = ticks[5].clone();

        let raw: Vec<(i64, f64, f64)> = snaps.iter().map(|s| (s.at, s.total, s.prwatch)).collect();
        let smoothed = QuotaSeries::smooth_split(&raw, QuotaSeries::GRID_STEP);
        let total_pts: Vec<[f64; 2]> = smoothed
            .iter()
            .map(|&(at, total, _)| [at.to_f64().unwrap_or_default(), total])
            .collect();
        let prw_pts: Vec<[f64; 2]> = smoothed
            .iter()
            .map(|&(at, _, prwatch)| [at.to_f64().unwrap_or_default(), prwatch])
            .collect();

        let from_s = start.to_f64().unwrap_or_default();
        let now_s = clamped_now.to_f64().unwrap_or_default();
        let climbed_total = Self::climb(&total_pts, from_s, now_s);
        let (used_pts, prwatch_pts, has_split, prwatch_pct) =
            if climbed_total > 1e-6 && !smoothed.is_empty() {
                let scale = used / climbed_total;
                let mut xs = vec![from_s];
                xs.extend(
                    smoothed
                        .iter()
                        .map(|&(at, _, _)| at.to_f64().unwrap_or_default())
                        .filter(|&t| t > from_s && t < now_s),
                );
                xs.push(now_s);
                xs.dedup_by(|a, b| (*a - *b).abs() < f64::EPSILON);
                let mut u_out = Vec::with_capacity(xs.len());
                let mut p_out = Vec::with_capacity(xs.len());
                for t in xs {
                    let h = ((t - from_s) / HOUR.to_f64().unwrap_or(1.0)).clamp(0.0, 5.0);
                    let dt = Self::climb(&total_pts, from_s, t);
                    let dp = Self::climb(&prw_pts, from_s, t);
                    let yu = (dt * scale).clamp(0.0, 100.0);
                    let yp = (dp.min(dt) * scale).clamp(0.0, yu);
                    u_out.push([h, yu]);
                    p_out.push([h, yp]);
                }
                let total_prw = (Self::climb(&prw_pts, from_s, now_s).min(climbed_total) * scale)
                    .clamp(0.0, used);
                (u_out, p_out, true, total_prw)
            } else {
                (vec![[0.0, 0.0], [now_h, used]], Vec::new(), false, 0.0)
            };

        let used_whole = used.round().max(0.0);
        let split_words = if has_split {
            let p = prwatch_pct.round().clamp(0.0, used_whole);
            let s = (used_whole - p).max(0.0);
            format!(" (PR Watch {p:.0} %, Your sessions {s:.0} %)")
        } else {
            String::new()
        };
        let diff = (used - pace_now).round();
        let pace_words = if diff > 0.0 {
            format!("{diff:.0} % over 5h pace")
        } else if diff < 0.0 {
            format!("{:.0} % under 5h pace", -diff)
        } else {
            "on 5h pace".into()
        };
        let summary = format!(
            "{used_whole:.0} % of 5h window used{split_words} · {pace_words} · Resets {reset_hm}"
        );
        Some(FiveHourSeries {
            start,
            end,
            now_h,
            used,
            pace_now,
            start_hm,
            reset_hm,
            ticks,
            used_pts,
            prwatch_pts,
            has_split,
            summary,
        })
    }
}

#[cfg(test)]
#[path = "tests/fivehour.rs"]
mod tests;
