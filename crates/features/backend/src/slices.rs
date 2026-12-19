use std::collections::HashMap;
use std::sync::Arc;

use arc_swap::ArcSwap;
use prw_cards::cover::Cover;
use prw_cards::panel::Panel;
use prw_cards::reviewband::ReviewBand;
use prw_cards::reviewqueue::ReviewQueue;
use prw_settings::file::ConfigFile;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Map, Value};

use crate::cards::CardRoutes;
use crate::errorslice::ErrorSlice;
use crate::routes::Backend;
use crate::runtime::AppRuntime;

thread_local! {
    pub static TT_PIECES: std::cell::RefCell<Vec<(&'static str, f64)>> = const { std::cell::RefCell::new(Vec::new()) };
}
pub static TT_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub static TT_READ_CPU_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn tt_mark(name: &'static str, last: &mut f64) {
    let now = prw_core::spans::thread_cpu_ms();
    TT_PIECES.with(|pieces| pieces.borrow_mut().push((name, now - *last)));
    *last = now;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slices {
    pub status: Value,
    pub my_prs: Value,
    pub reviews: Value,
    pub queue: Value,
    pub panel: Value,
    pub errors: Value,
    pub session: Value,
    pub ui: Value,
}

impl Slices {
    pub fn new_store() -> Arc<ArcSwap<Slices>> {
        Arc::new(ArcSwap::from_pointee(Slices::default()))
    }

    pub fn config_stamped(state_dir: &StateDir, mut found: Value) -> Value {
        if let Some(map) = found.as_object_mut() {
            map.insert(
                "configStamp".into(),
                json!(ConfigFile::of(state_dir).stamp()),
            );
        }
        found
    }

    #[must_use]
    pub fn apply(&self, now: &[(&'static str, Value)]) -> Slices {
        let mut next = self.clone();
        for (kind, value) in now {
            match *kind {
                "status" => next.status = value.clone(),
                "my_prs" => next.my_prs = value.clone(),
                "reviews" => next.reviews = value.clone(),
                "queue" => next.queue = value.clone(),
                "panel" => next.panel = value.clone(),
                "errors" => next.errors = value.clone(),
                "session" => next.session = value.clone(),
                "ui" => next.ui = value.clone(),
                _ => {}
            }
        }
        next
    }

    pub fn update(store: &ArcSwap<Slices>, now: &[(&'static str, Value)]) {
        store.rcu(|current| current.apply(now));
    }
}

#[derive(Default)]
pub struct Sent(HashMap<&'static str, Value>);

impl Sent {
    pub fn session(state: &Value) -> Value {
        let running = &state["background"]["running"];
        let names: Vec<&str> = running
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
        let others = list(&state["repos"]).into_iter().flat_map(|repo| {
            let name = repo["name"].as_str().unwrap_or_default().to_string();
            list(&repo["prs"])
                .into_iter()
                .map(move |pr| (name.clone(), pr))
        });
        let mine = list(&state["myPrs"])
            .into_iter()
            .map(|pr| (pr["repo"].as_str().unwrap_or_default().to_string(), pr));
        let mut cards = Map::new();
        for (repo, pr) in others.chain(mine) {
            let number = prw_types::PrNumber::new(pr["number"].as_u64().unwrap_or(0));
            let key = repo
                .parse()
                .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number))
                .to_string();
            if names.contains(&key.as_str()) {
                let card = json!({"lock": pr["background"]["progress"], "reason": pr["reason"]});
                cards.insert(key, card);
            }
        }
        json!({"running": running, "cards": cards})
    }

    pub fn read(runtime: &AppRuntime) -> Vec<(&'static str, Value)> {
        let began = prw_core::spans::thread_cpu_ms();
        let mut last = began;
        let found = Self::read_marked(runtime, &mut last);
        let spent = prw_core::spans::thread_cpu_ms() - began;
        TT_READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        TT_READ_CPU_US.fetch_add(
            (spent * 1000.0) as u64,
            std::sync::atomic::Ordering::Relaxed,
        );
        found
    }

    fn read_marked(runtime: &AppRuntime, last: &mut f64) -> Vec<(&'static str, Value)> {
        let now = clock::now();
        let mut found = Vec::new();
        let Ok(conn) = runtime.reader() else {
            return found;
        };
        tt_mark("conn", last);
        if let Some(errors) = ErrorSlice::of(&conn).read(now) {
            found.push(("errors", errors));
        }
        tt_mark("errors", last);
        found.push(("ui", Backend::look_on(&conn)));
        tt_mark("ui", last);
        if let Ok(state) = CardRoutes::state_on(runtime, &conn) {
            tt_mark("state(status)", last);
            found.push(("session", Self::session(&state)));
            tt_mark("session", last);
            found.push((
                "my_prs",
                CardRoutes::my_prs_from(
                    &runtime.state_dir,
                    &conn,
                    runtime.parts.board(),
                    &state,
                    now,
                ),
            ));
            tt_mark("my_prs", last);
            found.push((
                "reviews",
                json!({
                    "band": ReviewBand::window(&state, now),
                    "cover": Cover::of(&state, now),
                }),
            ));
            tt_mark("reviews", last);
            found.push((
                "queue",
                ReviewQueue::window_for(&state, now, cfg!(feature = "plus")),
            ));
            tt_mark("queue", last);
            found.push(("panel", Panel::of_for(&state, now, cfg!(feature = "plus"))));
            tt_mark("panel", last);
            found.push(("status", state));
        }
        found
    }

    pub fn diff(&mut self, now: &[(&'static str, Value)]) -> Vec<(&'static str, Value)> {
        let mut changed = Vec::new();
        for (kind, slice) in now {
            if self.0.get(kind) == Some(slice) {
                continue;
            }
            self.0.insert(kind, slice.clone());
            changed.push((*kind, slice.clone()));
        }
        changed
    }
}

#[cfg(test)]
#[path = "tests/loads.rs"]
mod loads;
