//! The stream's slices: the parts of /api/status the page puts in place when the stream sends them, with no full read.
//! `errors` (errorslice.rs): the Errors badge and the announcements of the last 15 minutes (the page's toasts); `session`: the passes
//! that run and their cards' locks.
use std::collections::HashMap;

use prw_core::clock;
use prw_core::prkey::PrKey;
use serde_json::{json, Map, Value};

use crate::app::Shared;
use crate::cards::CardRoutes;
use crate::errorslice::ErrorSlice;

/// What the stream sent last of each slice: a slice goes again only when it changed.
#[derive(Default)]
pub struct Sent(HashMap<&'static str, Value>);

impl Sent {
    /// The passes that run (`background.running`) and the lock and reason of each of their cards, from the page's state.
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
            let key = PrKey::new(repo, pr["number"].as_u64().unwrap_or(0)).to_string();
            if names.contains(&key.as_str()) {
                let card = json!({"lock": pr["background"]["progress"], "reason": pr["reason"]});
                cards.insert(key, card);
            }
        }
        json!({"running": running, "cards": cards})
    }

    /// Each slice as it is now; one that cannot be read is left out.
    pub fn read(shared: &Shared) -> Vec<(&'static str, Value)> {
        let mut found = Vec::new();
        if let Some(errors) = shared
            .reader()
            .ok()
            .and_then(|conn| ErrorSlice::of(&conn).read(clock::now()))
        {
            found.push(("errors", errors));
        }
        if let Ok(state) = CardRoutes::read_state(shared) {
            found.push(("session", Self::session(&state)));
        }
        found
    }

    /// The events of the slices in `now` that changed since the last call, each a line of the stream.
    pub fn changed(&mut self, now: Vec<(&'static str, Value)>) -> Vec<String> {
        let mut events = Vec::new();
        for (kind, slice) in now {
            if self.0.get(kind) == Some(&slice) {
                continue;
            }
            let mut event = slice.clone();
            event["kind"] = json!(kind);
            events.push(event.to_string());
            self.0.insert(kind, slice);
        }
        events
    }
}
