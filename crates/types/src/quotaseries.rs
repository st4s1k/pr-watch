use num_traits::ToPrimitive;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuotaSpan {
    pub from: i64,
    pub to: i64,
    pub from_u: f64,
    pub to_u: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum QuotaStep {
    Span(QuotaSpan),
    Fall { at: i64, before: f64, after: f64 },
}

pub struct QuotaSeries;

impl QuotaSeries {
    pub const REFILL_DROP: f64 = 1.0;
    pub const GRID_STEP: i64 = 900;

    pub fn fell(was: f64, now: f64) -> bool {
        now < was - Self::REFILL_DROP
    }

    pub fn steps(quota: &[(i64, f64)], anchor_at: Option<i64>) -> Vec<QuotaStep> {
        if quota.is_empty() {
            return Vec::new();
        }
        let mut sorted = quota.to_vec();
        sorted.sort_by_key(|(at, _)| *at);
        let mut steps = Vec::new();
        let (mut anchor_t, mut anchor_u) = match anchor_at {
            Some(start) if sorted[0].0 > start => (start, 0.0),
            _ => sorted[0],
        };
        for &(t, u) in &sorted {
            if t < anchor_t {
                continue;
            }
            if t == anchor_t {
                if Self::fell(anchor_u, u) {
                    steps.push(QuotaStep::Fall {
                        at: t,
                        before: anchor_u,
                        after: u,
                    });
                    anchor_u = u;
                }
                continue;
            }
            if u > anchor_u {
                steps.push(QuotaStep::Span(QuotaSpan {
                    from: anchor_t,
                    to: t,
                    from_u: anchor_u,
                    to_u: u,
                }));
                anchor_t = t;
                anchor_u = u;
            } else if Self::fell(anchor_u, u) {
                steps.push(QuotaStep::Span(QuotaSpan {
                    from: anchor_t,
                    to: t,
                    from_u: anchor_u,
                    to_u: anchor_u,
                }));
                steps.push(QuotaStep::Fall {
                    at: t,
                    before: anchor_u,
                    after: u,
                });
                anchor_t = t;
                anchor_u = u;
            }
        }
        if let Some(&(last_t, _)) = sorted.last() {
            if last_t > anchor_t {
                steps.push(QuotaStep::Span(QuotaSpan {
                    from: anchor_t,
                    to: last_t,
                    from_u: anchor_u,
                    to_u: anchor_u,
                }));
            }
        }
        steps
    }

    pub fn smooth_split(snaps: &[(i64, f64, f64)], grid_step: i64) -> Vec<(i64, f64, f64)> {
        if snaps.is_empty() {
            return Vec::new();
        }
        let mut sorted = snaps.to_vec();
        sorted.sort_by_key(|(at, _, _)| *at);
        let quota: Vec<(i64, f64)> = sorted.iter().map(|&(at, total, _)| (at, total)).collect();
        let steps = Self::steps(&quota, None);
        let step = grid_step.max(1);
        let mut out = Vec::new();
        let mut cur_p = sorted[0].2.clamp(0.0, sorted[0].1.max(0.0));
        for (idx, item) in steps.iter().enumerate() {
            match *item {
                QuotaStep::Span(span) => {
                    let before_fall = matches!(
                        steps.get(idx + 1),
                        Some(QuotaStep::Fall { at, .. }) if *at == span.to
                    );
                    let end_p = if before_fall {
                        cur_p.clamp(0.0, span.to_u.max(0.0))
                    } else {
                        Self::prwatch_at(&sorted, span.to)
                            .unwrap_or(cur_p)
                            .clamp(0.0, span.to_u.max(0.0))
                    };
                    Self::push_span(&mut out, span, cur_p, end_p, step);
                    cur_p = end_p;
                }
                QuotaStep::Fall { at, before, after } => {
                    let after_u = after.max(0.0);
                    let raw_p = Self::prwatch_at(&sorted, at).unwrap_or(cur_p);
                    let prw_after = if raw_p > after_u && before > 0.0 {
                        (cur_p * (after_u / before)).clamp(0.0, after_u)
                    } else {
                        raw_p.clamp(0.0, after_u)
                    };
                    Self::push_point(&mut out, at, after_u, prw_after);
                    cur_p = prw_after;
                }
            }
        }
        if out.is_empty() {
            let (at, total, prw) = sorted[sorted.len() - 1];
            Self::push_point(&mut out, at, total, prw);
        }
        out
    }

    fn prwatch_at(sorted: &[(i64, f64, f64)], target: i64) -> Option<f64> {
        sorted
            .iter()
            .rev()
            .find(|&&(at, _, _)| at == target)
            .map(|&(_, _, prw)| prw)
    }

    fn push_span(
        out: &mut Vec<(i64, f64, f64)>,
        span: QuotaSpan,
        from_p: f64,
        to_p: f64,
        step: i64,
    ) {
        let dur = (span.to - span.from).max(1).to_f64().unwrap_or(1.0);
        let mut at = span.from;
        loop {
            let frac = (at - span.from).to_f64().unwrap_or(0.0) / dur;
            let total = span.from_u + (span.to_u - span.from_u) * frac;
            let prwatch = from_p + (to_p - from_p) * frac;
            Self::push_point(out, at, total, prwatch);
            if at >= span.to {
                break;
            }
            at = (at + step).min(span.to);
        }
    }

    fn push_point(out: &mut Vec<(i64, f64, f64)>, at: i64, total: f64, prwatch: f64) {
        let total = total.max(0.0);
        let prwatch = prwatch.clamp(0.0, total);
        if out
            .last()
            .is_some_and(|&(lt, lu, _)| lt == at && (lu - total).abs() < 1e-9)
        {
            return;
        }
        out.push((at, total, prwatch));
    }
}

#[cfg(test)]
#[path = "tests/quotaseries.rs"]
mod tests;
