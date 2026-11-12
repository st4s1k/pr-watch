//! A queued pass that nothing holds and whose session fails to start: once it has been queued `WAIT`, one record in Errors
//! (once per pass, never at each turn). A hold is no fault: only a real failure of `begin` comes here. No timer: the
//! pass row's stamp is the clock.

use prw_core::statedir::StateDir;
use prw_core::{door, keep};
use prw_errors::Report;
use prw_pr::engine::{Ctx, PASS};

const KIND: &str = "pass start fault";
const WAIT: i64 = 600;

/// Whether a pass queued since `since` has waited `WAIT` at `now` and is not reported yet (`reported`: the `since` of
/// the pass that was).
fn due(since: i64, now: i64, reported: Option<i64>) -> bool {
    now - since >= WAIT && reported != Some(since)
}

/// The turn's failure `why` to start the pass of `key`: the one record in Errors once the pass has waited long enough.
pub fn note(ctx: &mut Ctx, state_dir: &StateDir, key: &str, why: &str) {
    let Some(since) = door::read(ctx.conn, PASS, key)
        .ok()
        .flatten()
        .map(|kept| kept.since)
    else {
        return;
    };
    let reported = keep::note_get(ctx.conn, KIND, key)
        .ok()
        .flatten()
        .and_then(|text| text.parse().ok());
    if !due(since, ctx.now, reported) {
        return;
    }
    let mut error = Report::new(
        &format!("review-start:{key}"),
        "error",
        &format!("{key}: the review has not started for 10 minutes"),
    );
    error.detail = Some(why.to_string());
    prw_errors::report(state_dir, &error);
    let _ = keep::note_put(ctx.conn, KIND, key, &since.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_is_reported_after_ten_minutes_once() {
        assert!(!due(0, WAIT - 60, None), "9 minutes");
        assert!(due(0, WAIT + 60, None), "11 minutes");
        assert!(!due(0, WAIT + 180, Some(0)), "reported already");
        assert!(due(1000, 1000 + WAIT + 60, Some(0)), "a newer pass");
    }
}
