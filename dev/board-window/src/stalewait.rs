// A refusal wait that a live quota read has made stale (2026-11-07: state/antigravity-gemini-until said "wait until Wed 11 Nov
// 02:17" while the quota read showed 100 % left, and builds stayed on Claude Sonnet). Each pool has one wait
// file (session/pool.rs names it and the pool's family in the read): antigravity-until for Claude and GPT models,
// antigravity-gemini-until for Gemini models. After each quota read (quota_read.rs) a pool's file is removed when every limit
// the read gives for that pool has TOO_LOW % (1 %) or more left (a pool is used until empty, 2026-11-22), the wait is still ahead
// of the read, and the file is older than the read (a refusal written after the read is newer news). A pool at 0 %, or one
// the read has no line for, keeps its wait.
use crate::reader::quota::Quota;
use crate::session::agy::TOO_LOW;
use crate::session::pool::Pool;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// A refusal wait the quota read has made stale, as one type
pub struct StaleWait;

impl StaleWait {
    /// Removes each pool's wait that `quota` shows is over
    pub fn clear(state: &Path, quota: &Quota) {
        for pool in Pool::ALL {
            let left: Vec<Option<u8>> = quota
                .limits
                .iter()
                .flatten()
                .filter(|l| l.family == pool.family())
                .map(|l| l.left)
                .collect();
            if !left.iter().any(Option::is_some) || left.iter().flatten().any(|n| *n < TOO_LOW) {
                continue; // not read, only "disabled", or at 0 % left
            }
            let file = pool.wait_file(state);
            let until = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| t.trim().parse::<i64>().ok());
            let written = std::fs::metadata(&file)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
            if until.is_some_and(|u| u > quota.at)
                && written.is_some_and(|w| (w.as_secs() as i64) < quota.at)
            {
                let _ = std::fs::remove_file(&file);
            }
        }
    }
}
