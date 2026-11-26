use crate::reviews::Reviews;
use std::collections::HashMap;

pub struct DrawLag {
    started_at: i64,
    seen: HashMap<String, (String, i64)>,
}

impl Default for DrawLag {
    fn default() -> Self {
        Self::new(prw_core::clock::now())
    }
}

impl DrawLag {
    pub fn new(started_at: i64) -> Self {
        Self {
            started_at,
            seen: HashMap::new(),
        }
    }

    pub fn record(&mut self, reviews: &Reviews, now: i64, mut emit: impl FnMut(&str, &str, i64)) {
        for band in &reviews.band.bands {
            for row in &band.rows {
                let Some(pass) = row.pass.as_ref().filter(|pass| !pass.state.is_empty()) else {
                    continue;
                };
                let entry = (pass.state.clone(), pass.since);
                if self.seen.get(&row.key) == Some(&entry) {
                    continue;
                }
                let prev = self.seen.insert(row.key.clone(), entry);
                if prev.is_some() || pass.since >= self.started_at {
                    let gap = (now - pass.since).max(0);
                    emit(&row.key, &pass.state, gap);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reviews::{Bands, PassState, ReviewBand, ReviewRow};

    fn reviews_with(key: &str, state: &str, since: i64) -> Reviews {
        Reviews {
            band: Bands {
                bands: vec![ReviewBand {
                    name: "reviewing".into(),
                    title: "Reviewing now".into(),
                    count: 1,
                    rows: vec![ReviewRow {
                        key: key.into(),
                        pass: Some(PassState {
                            state: state.into(),
                            since,
                        }),
                        ..ReviewRow::default()
                    }],
                    ..ReviewBand::default()
                }],
                ..Bands::default()
            },
            cover: None,
        }
    }

    #[test]
    fn logs_once_per_change_and_skips_historical_states_on_first_load() {
        let mut lag = DrawLag::new(1_000);
        let mut seen = Vec::new();
        let old = reviews_with("api#1", "reviewing", 900);
        lag.record(&old, 1_001, |k, s, g| {
            seen.push((k.to_string(), s.to_string(), g))
        });
        assert!(seen.is_empty());

        let next = reviews_with("api#1", "ended", 1_005);
        lag.record(&next, 1_006, |k, s, g| {
            seen.push((k.to_string(), s.to_string(), g))
        });
        lag.record(&next, 1_010, |k, s, g| {
            seen.push((k.to_string(), s.to_string(), g))
        });
        assert_eq!(seen, vec![("api#1".into(), "ended".into(), 1)]);
    }
}
