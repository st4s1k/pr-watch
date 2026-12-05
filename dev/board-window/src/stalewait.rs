use crate::reader::quota::Quota;
use crate::reader::sources::{Pool, Step, Way};
use crate::session::pool::KeyRest;
use crate::session::quota::PoolQuota;
use jiff::Timestamp;
use std::fs;
use std::path::Path;

pub struct StaleWait;

impl StaleWait {
    pub fn clear(state: &Path, quota: &Quota) {
        if quota.error.is_some() {
            return;
        }
        for pool in [Pool::Claude, Pool::Gemini] {
            if !PoolQuota::has_pool(quota, pool) || PoolQuota::exhausted(quota, pool) {
                continue;
            }
            let step = Step::Agy(pool, Way::Subscription);
            if KeyRest::why(state, step) != KeyRest::QUOTA_WHY {
                continue;
            }
            let name = KeyRest::until_file(step);
            let file = state.join(&name);
            let until = fs::read_to_string(&file)
                .ok()
                .and_then(|t| KeyRest::of_text(&t, &name).ok().flatten());
            let written = fs::metadata(&file)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| Timestamp::try_from(t).ok())
                .map(Timestamp::as_second);
            if until.is_some_and(|u| u > quota.at) && written.is_some_and(|w| w < quota.at) {
                KeyRest::clear(state, step);
            }
        }
    }
}
