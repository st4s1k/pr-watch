//! A check that ran past its limit is ended, not only left behind: what it started stops, and what it would start next
//! fails at once, so no gh or git command of it runs any more. The next check starts clean.
use std::time::Duration;

use prw_core::process;
use tokio::task::JoinHandle;

use crate::round::Outcome;

/// How long, in real seconds, the stopped check has to unwind before the commands of others run again.
const UNWIND: Duration = Duration::from_secs(10);

pub async fn end(work: JoinHandle<Outcome>) {
    process::halt(true);
    let _ = tokio::time::timeout(UNWIND, work).await;
    process::halt(false);
}
