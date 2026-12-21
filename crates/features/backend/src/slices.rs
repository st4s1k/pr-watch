use std::collections::BTreeMap;
use std::sync::Arc;

use arc_swap::ArcSwap;
use prw_answers::myprs::MyPrs;
pub use prw_answers::slices::Slices;
use prw_answers::slices::{
    FixSwitches, ProgressDid, ProgressStep, ReviewProgress, ReviewSwitches, SessionCardSlice,
    SessionSlice, StatusSlice, WatcherSlice,
};
use prw_answers::updates::UpdateStatus;
use prw_cards::cover::Cover;
use prw_cards::mineband::MineBand;
use prw_cards::panel::{Bands, Panel};
use prw_cards::reviewband::ReviewBand;
use prw_cards::reviewqueue::ReviewQueue;
use prw_core::log::{self, Logs};
use prw_settings::file::ConfigFile;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::cards::CardRoutes;
use crate::errorslice::ErrorSlice;
use crate::lookpress::LookPress;
use crate::runtime::AppRuntime;

pub struct SliceStore;

impl SliceStore {
    pub fn new_store() -> Arc<ArcSwap<Slices>> {
        Arc::new(ArcSwap::from_pointee(Slices::default()))
    }

    pub fn stamp_my_prs(state_dir: &StateDir, mut my_prs: MyPrs) -> MyPrs {
        my_prs.config_stamp = ConfigFile::of(state_dir).stamp();
        my_prs
    }

    pub fn update(store: &ArcSwap<Slices>, next: &Slices) {
        store.rcu(|current| current.merged(next));
    }
}

#[derive(Default)]
pub struct Sent(Slices);

impl Sent {
    pub(crate) fn decode_slice<T: DeserializeOwned>(
        state_dir: &StateDir,
        name: &str,
        raw: Value,
    ) -> Option<T> {
        match serde_json::from_value(raw) {
            Ok(slice) => Some(slice),
            Err(why) => {
                Logs::new(state_dir)
                    .line(log::ACTIONS, &format!("slice {name} decode failed: {why}"));
                None
            }
        }
    }

    fn review_progress(progress: &Value) -> Option<ReviewProgress> {
        if !progress.is_object() {
            return None;
        }
        let steps = progress["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|step| ProgressStep {
                name: step["name"].as_str().unwrap_or_default().to_string(),
                what: step["what"].as_str().unwrap_or_default().to_string(),
                state: step["state"].as_str().unwrap_or_default().to_string(),
                why: step["why"].as_str().map(str::to_string),
                actions: step["actions"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok()),
            })
            .collect();
        let did = progress["did"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| {
                let items = row.as_array()?;
                Some(ProgressDid {
                    step: items.first()?.as_str().unwrap_or_default().to_string(),
                    what: items.get(1)?.as_str().unwrap_or_default().to_string(),
                    why: items.get(2)?.as_str().unwrap_or_default().to_string(),
                    count: items
                        .get(3)?
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .unwrap_or(0),
                    kind: items.get(4)?.as_str().unwrap_or_default().to_string(),
                })
            })
            .collect();
        Some(ReviewProgress {
            step: progress["step"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0),
            of: progress["of"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(0),
            name: progress["name"].as_str().unwrap_or_default().to_string(),
            detail: progress["detail"].as_str().unwrap_or_default().to_string(),
            waiting: progress["waiting"].as_str().map(str::to_string),
            actions: progress["actions"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok()),
            steps,
            did,
            changed_at: progress["changedAt"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        })
    }

    pub fn session(state: &Value) -> SessionSlice {
        let running_val = &state["background"]["running"];
        let running: Vec<String> = running_val
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let others = state["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|repo| {
                let name = repo["name"].as_str().unwrap_or_default();
                repo["prs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(move |pr| (name, pr))
            });
        let mine = state["myPrs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|pr| (pr["repo"].as_str().unwrap_or_default(), pr));
        let mut cards = BTreeMap::new();
        for (repo, pr) in others.chain(mine) {
            let number = prw_types::PrNumber::new(pr["number"].as_u64().unwrap_or(0));
            let key = repo
                .parse()
                .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number))
                .to_string();
            if running.iter().any(|one| one == &key) {
                cards.insert(
                    key,
                    SessionCardSlice {
                        lock: Self::review_progress(&pr["background"]["progress"]),
                        reason: pr["reason"].as_str().map(str::to_string),
                    },
                );
            }
        }
        SessionSlice { running, cards }
    }

    fn status_slice(state: &Value, update: &UpdateStatus) -> StatusSlice {
        let open_prs = state["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|repo| repo["prs"].as_array().map_or(0, Vec::len))
            .sum();
        let merged_count = state["merged"]["mine"].as_array().map_or(0, Vec::len)
            + state["merged"]["prs"].as_array().map_or(0, Vec::len);
        StatusSlice {
            configured: state["configured"] == true,
            loading: state["loading"] == true,
            config_problem: state["configProblem"]["text"].as_str().map(str::to_string),
            title: state["title"].as_str().unwrap_or_default().to_string(),
            update: update.clone(),
            both_providers: state["bothProviders"] == true,
            fixes: FixSwitches {
                auto_fix: state["autoFix"]["on"] == true,
                auto_push: state["autoPush"]["on"] == true,
                auto_merge: state["autoMerge"]["on"] == true,
            },
            reviews: ReviewSwitches {
                mine_review: state["mineReview"]["on"] == true,
                auto_review: state["autoReview"]["enabled"] == true,
                auto_rebase: state["autoRebase"]["on"] == true,
            },
            watcher: WatcherSlice {
                off: !state["watcher"]["off"].is_null(),
                paused: !state["watcher"]["paused"].is_null(),
                checking: state["watcher"]["checking"] == true,
            },
            open_prs,
            my_prs_count: state["myPrs"].as_array().map_or(0, Vec::len),
            merged_count,
        }
    }

    pub fn read(runtime: &AppRuntime) -> Slices {
        let now = clock::now();
        let mut found = Slices::default();
        let Ok(conn) = runtime.reader() else {
            return found;
        };
        found.errors = ErrorSlice::of(&conn).read(now);
        found.ui = Some(LookPress::look_on_typed(&conn));
        if let Ok((mut state, update)) = CardRoutes::state_on_with_update(runtime, &conn) {
            found.session = Some(Self::session(&state));
            let my_prs_raw = CardRoutes::my_prs_from(
                &runtime.state_dir,
                &conn,
                runtime.parts.board(),
                &state,
                now,
            );
            let review_band = ReviewBand::window(&state, now);
            let bands = Bands {
                reviews: &review_band,
                mine: &my_prs_raw["band"],
            };
            found.panel = Some(Panel::of_bands(
                &state,
                &update,
                now,
                cfg!(feature = "plus"),
                bands,
            ));
            found.my_prs = Self::decode_slice(&runtime.state_dir, "my_prs", my_prs_raw);
            let reviews_raw = json!({
                "band": review_band,
                "cover": Cover::of(&state, now),
            });
            found.reviews = Self::decode_slice(&runtime.state_dir, "reviews", reviews_raw);
            found.queue = Self::decode_slice(
                &runtime.state_dir,
                "queue",
                ReviewQueue::window_for(&state, now, cfg!(feature = "plus")),
            );
            found.merged_source = Some(state["merged"].clone());
            found.mine_keys = Some(MineBand::keys(&state));
            found.update_line = Some(prw_updates::Line(&state["update"]).answer_typed());
            found.status = Some(Self::status_slice(&state, &update));
            found.timeline =
                Self::decode_slice(&runtime.state_dir, "timeline", state["timeline"].take());
        }
        found
    }

    pub fn read_panel(runtime: &AppRuntime) -> Slices {
        let now = clock::now();
        let mut found = Slices::default();
        let Ok(conn) = runtime.reader() else {
            return found;
        };
        let errors = ErrorSlice::of(&conn).read(now);
        found.panel = Some(CardRoutes::panel_icon(runtime, &conn, errors.as_ref(), now));
        found.errors = errors;
        found
    }

    pub fn diff(&mut self, next: &Slices) -> bool {
        let merged = self.0.merged(next);
        if merged == self.0 {
            return false;
        }
        self.0 = merged;
        true
    }
}

#[cfg(test)]
#[path = "tests/loads.rs"]
mod loads;

#[cfg(test)]
#[path = "tests/sliceasks.rs"]
mod sliceasks;
