use std::sync::Arc;

use arc_swap::ArcSwap;
use prw_answers::myprs::MyPrs;
pub use prw_answers::slices::Slices;
use prw_cards::cover::Cover;
use prw_cards::mineband::MineBand;
use prw_cards::panel::{Bands, Panel};
use prw_cards::reviewband::ReviewBand;
use prw_cards::reviewqueue::ReviewQueue;
use prw_core::log::{self, Logs};
use prw_settings::file::ConfigFile;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::cards::CardRoutes;
use crate::errorslice::ErrorSlice;
use crate::failedread::FailedRead;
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
}

#[derive(Default)]
pub struct Sent(Arc<Slices>);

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

    pub fn read(runtime: &AppRuntime) -> Result<Slices, FailedRead> {
        let now = clock::now();
        let mut found = Slices::default();
        let conn = runtime
            .reader()
            .map_err(|why| FailedRead::new(Slices::default(), why))?;
        found.errors = ErrorSlice::of(&conn).read(now);
        found.ui = Some(LookPress::look_on_typed(&conn));
        let (mut state, update) =
            match CardRoutes::state_on_with_update(runtime, &conn, found.errors.as_ref()) {
                Ok(built) => built,
                Err(why) => return Err(FailedRead::new(found, why)),
            };
        let my_prs_raw = CardRoutes::my_prs_from(
            &runtime.state_dir,
            &conn,
            runtime.parts.board(),
            &state.rest,
            now,
        );
        let review_band = ReviewBand::window(&state.rest, now);
        let bands = Bands {
            reviews: &review_band,
            mine: &my_prs_raw["band"],
        };
        found.panel = Some(Panel::of_bands(
            &state.rest,
            &update,
            now,
            cfg!(feature = "plus"),
            bands,
        ));
        found.my_prs = Self::decode_slice(&runtime.state_dir, "my_prs", my_prs_raw);
        let reviews_raw = json!({
            "band": review_band,
            "cover": Cover::of(&state.rest, now),
        });
        found.reviews = Self::decode_slice(&runtime.state_dir, "reviews", reviews_raw);
        found.queue = Self::decode_slice(
            &runtime.state_dir,
            "queue",
            ReviewQueue::window_for(&state.rest, now, cfg!(feature = "plus")),
        );
        found.merged_source = Some(Arc::new(std::mem::take(&mut state.merged)));
        found.mine_keys = Some(MineBand::keys(&state.rest));
        found.update_line = Some(prw_updates::Line(&state.rest["update"]).answer_typed());
        found.timeline = Self::decode_slice(
            &runtime.state_dir,
            "timeline",
            state.rest["timeline"].take(),
        );
        Ok(found)
    }

    pub fn read_panel(runtime: &AppRuntime) -> Result<Slices, FailedRead> {
        let now = clock::now();
        let mut found = Slices::default();
        let conn = runtime
            .reader()
            .map_err(|why| FailedRead::new(Slices::default(), why))?;
        let errors = ErrorSlice::of(&conn).read(now);
        found.panel = Some(CardRoutes::panel_icon(runtime, &conn, errors.as_ref(), now));
        found.errors = errors;
        Ok(found)
    }

    pub fn diff(&mut self, next: Slices) -> Option<Arc<Slices>> {
        let next = next.over(&self.0);
        if next == *self.0 {
            return None;
        }
        self.0 = Arc::new(next);
        Some(Arc::clone(&self.0))
    }
}

#[cfg(test)]
#[path = "tests/loads.rs"]
mod loads;

#[cfg(test)]
#[path = "tests/sliceasks.rs"]
mod sliceasks;
