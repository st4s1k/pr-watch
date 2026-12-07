use crate::reviews::Reviews;
use std::collections::HashMap;

const AWAY_AFTER: i64 = 12;

#[derive(Clone, Copy)]
struct Watched {
    since: i64,
    last: i64,
}

pub struct DrawLag {
    watched: Option<Watched>,
    seen: HashMap<String, (String, i64)>,
}

impl Default for DrawLag {
    fn default() -> Self {
        Self::new(prw_types::clock::now())
    }
}

impl DrawLag {
    pub fn new(started_at: i64) -> Self {
        Self {
            watched: Some(Watched {
                since: started_at,
                last: started_at,
            }),
            seen: HashMap::new(),
        }
    }

    pub fn look_away(&mut self) {
        self.watched = None;
    }

    fn watched_since(&mut self, now: i64) -> i64 {
        let since = self
            .watched
            .filter(|watched| now - watched.last <= AWAY_AFTER)
            .map_or(now, |watched| watched.since);
        self.watched = Some(Watched { since, last: now });
        since
    }

    pub fn record(&mut self, reviews: &Reviews, now: i64, mut emit: impl FnMut(&str, &str, i64)) {
        let watched_since = self.watched_since(now);
        for band in &reviews.band.bands {
            for row in &band.rows {
                let Some(pass) = row.pass.as_ref().filter(|pass| !pass.state.is_empty()) else {
                    continue;
                };
                let entry = (pass.state.clone(), pass.since);
                if self.seen.get(&row.key) == Some(&entry) {
                    continue;
                }
                self.seen.insert(row.key.clone(), entry);
                if pass.since >= watched_since {
                    let gap = (now - pass.since).max(0);
                    emit(&row.key, &pass.state, gap);
                }
            }
        }
    }
}
