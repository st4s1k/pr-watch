use std::sync::Arc;

use arc_swap::ArcSwap;
use prw_answers::myprs::MyPrs;
use prw_answers::reviews::Reviews;
pub use prw_answers::slices::Slices;
use prw_cards::cover::Cover;
use prw_cards::mineband::MineBand;
use prw_cards::panel::{Bands, Panel};
use prw_cards::reviewband::ReviewBand;
use prw_cards::reviewqueue::ReviewQueue;
use prw_settings::file::ConfigFile;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::cards::CardRoutes;
use crate::errorslice::ErrorSlice;
use crate::failedread::FailedRead;
use crate::lookpress::LookPress;
use crate::runtime::AppRuntime;
use crate::slackslice::SlackSlice;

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
        let mut my_prs = CardRoutes::my_prs_from(
            &runtime.state_dir,
            &conn,
            runtime.parts.board(),
            &state.header,
            &state.repos,
            &state.my_prs,
            now,
        );
        let mut review_band = ReviewBand::window(&state.header, &state.repos, now);
        SlackSlice::attach_all(&conn, &mut my_prs, &mut review_band);
        found.mentions = Some(SlackSlice::read(
            &runtime.state_dir,
            &conn,
            runtime.parts.slack(),
        ));
        let bands = Bands {
            reviews: &review_band.bands,
            mine: &my_prs.band,
        };
        found.panel = Some(Panel::of_bands(
            &state.header,
            &state.repos,
            &state.my_prs,
            &update,
            now,
            cfg!(feature = "plus"),
            bands,
        ));
        found.my_prs = Some(my_prs);
        found.reviews = Some(Reviews {
            band: review_band,
            cover: Cover::typed(&state.header, &state.repos, now),
        });
        found.queue = Some(ReviewQueue::window_for(
            &state.header,
            &state.repos,
            &state.my_prs,
            now,
            cfg!(feature = "plus"),
        ));
        found.merged_source = Some(Arc::new(std::mem::take(&mut state.merged)));
        found.mine_keys = Some(MineBand::keys(&state.my_prs));
        let update_raw = state.update.as_ref().unwrap_or(&serde_json::Value::Null);
        found.update_line = Some(prw_updates::Line(update_raw).answer_typed());
        found.timeline = Some(std::mem::take(&mut state.timeline));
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
