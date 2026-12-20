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
        let now = clock::now();
        let mut found = Vec::new();
        let Ok(conn) = runtime.reader() else {
            return found;
        };
        if let Some(errors) = ErrorSlice::of(&conn).read(now) {
            found.push(("errors", errors));
        }
        found.push(("ui", Backend::look_on(&conn)));
        if let Ok((state, update)) = CardRoutes::state_on_with_update(runtime, &conn) {
            found.push(("session", Self::session(&state)));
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
            found.push((
                "reviews",
                json!({
                    "band": ReviewBand::window(&state, now),
                    "cover": Cover::of(&state, now),
                }),
            ));
            found.push((
                "queue",
                ReviewQueue::window_for(&state, now, cfg!(feature = "plus")),
            ));
            found.push((
                "panel",
                Panel::of_for(&state, &update, now, cfg!(feature = "plus")),
            ));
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
