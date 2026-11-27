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
