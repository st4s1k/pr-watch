use num_traits::ToPrimitive;
use prw_types::clock;
use serde_json::{json, Value};

use crate::series::Snap;

const FIVE_HOURS: i64 = 5 * 3600;
const HOUR: i64 = 3600;

pub struct FiveHourBuilder;

impl FiveHourBuilder {
    fn hm(secs: i64) -> String {
        clock::local_time(secs)
    }

    fn climb(points: &[(f64, f64)], from: f64, to: f64) -> f64 {
        if points.is_empty() || to <= from {
            return 0.0;
        }
        let val_at = |x: f64| {
            if x <= points[0].0 {
                return points[0].1;
            }
            for w in points.windows(2) {
                if x <= w[1].0 {
                    let span = (w[1].0 - w[0].0).max(1e-9);
                    return w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / span;
                }
            }
            points.last().map_or(0.0, |p| p.1)
        };
        let mut walk = vec![(from, val_at(from))];
        walk.extend(points.iter().copied().filter(|(x, _)| *x > from && *x < to));
        walk.push((to, val_at(to)));
        walk.windows(2).map(|w| (w[1].1 - w[0].1).max(0.0)).sum()
    }

    pub fn build(
        window: Option<f64>,
        window_reset: Option<i64>,
        snaps: &[Snap],
        now: i64,
    ) -> Value {
        let (Some(used), Some(end)) = (window, window_reset) else {
            return Value::Null;
        };
        let used = used.clamp(0.0, 100.0);
        let start = end - FIVE_HOURS;
        let clamped_now = now.clamp(start, end);
        let now_h = ((clamped_now - start).to_f64().unwrap_or_default()
            / HOUR.to_f64().unwrap_or(1.0))
        .clamp(0.0, 5.0);
        let pace_now = (now_h / 5.0 * 100.0).clamp(0.0, 100.0);
        let ticks: Vec<String> = (0..=5).map(|i| Self::hm(start + i * HOUR)).collect();
        let start_hm = ticks[0].clone();
        let reset_hm = ticks[5].clone();

        let total_pts: Vec<(f64, f64)> = snaps
            .iter()
            .map(|s| (s.at.to_f64().unwrap_or_default(), s.total))
            .collect();
        let prw_pts: Vec<(f64, f64)> = snaps
            .iter()
            .map(|s| (s.at.to_f64().unwrap_or_default(), s.prwatch))
            .collect();

        let from_s = start.to_f64().unwrap_or_default();
        let now_s = clamped_now.to_f64().unwrap_or_default();
        let climbed_total = Self::climb(&total_pts, from_s, now_s);
        let (used_pts, prwatch_pts, has_split, prwatch_pct, sessions_pct) =
            if climbed_total > 1e-6 && !snaps.is_empty() {
                let scale = used / climbed_total;
                let mut xs = vec![from_s];
                xs.extend(
                    snaps
                        .iter()
                        .map(|s| s.at.to_f64().unwrap_or_default())
                        .filter(|&t| t > from_s && t < now_s),
                );
                xs.push(now_s);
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
                let total_sess = (used - total_prw).max(0.0);
                (u_out, p_out, true, total_prw, total_sess)
            } else {
                (
                    vec![[0.0, 0.0], [now_h, used]],
                    Vec::new(),
                    false,
                    0.0,
                    used,
                )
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
        json!({
            "start": start,
            "end": end,
            "nowH": now_h,
            "used": used,
            "paceNow": pace_now,
            "startHm": start_hm,
            "resetHm": reset_hm,
            "ticks": ticks,
            "usedPts": used_pts,
            "prwatchPts": prwatch_pts,
            "hasSplit": has_split,
            "prwatchPct": prwatch_pct,
            "sessionsPct": sessions_pct,
            "summary": summary,
        })
    }
}
