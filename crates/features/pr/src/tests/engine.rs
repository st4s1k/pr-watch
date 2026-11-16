use prw_core::door::Call;
use prw_core::store;
use prw_core::uncounted;

use super::*;

const KEY: &str = "acme-orders#171";
const BEGAN: i64 = 1_000_000;
const MINUTE: i64 = 60;

/// The PR In review since `BEGAN` (its limit is 10 minutes), the awake clock at 25 minutes later, and `asleep`
/// minutes of them uncounted. Whether `park_if_overdue` parked it.
fn parked_with(asleep: i64, name: &str) -> bool {
    parked_after(asleep, None, name)
}

/// The same, the owner's last beat noted `beat` minutes after `BEGAN` (none: no session beats).
fn parked_after(asleep: i64, beat: Option<i64>, name: &str) -> bool {
    let path = std::env::temp_dir().join(format!("prw-engine-{}-{name}", std::process::id()));
    let mut conn = store::open(&path.join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    for (event, by) in [("seen_draft", "check"), ("new_head", "app")] {
        let call = Call {
            tbl: PR,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut conn, &reg, BEGAN).unwrap();
    }
    if asleep > 0 {
        uncounted::paused(true, BEGAN + MINUTE);
        uncounted::paused(false, BEGAN + MINUTE + asleep * MINUTE);
    }
    if let Some(beat) = beat {
        keep::note_put(
            &mut conn,
            OWNER_BEAT,
            KEY,
            &(BEGAN + beat * MINUTE).to_string(),
        )
        .unwrap();
    }
    let state_dir = StateDir::new(&path);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now: BEGAN + 25 * MINUTE,
        auto_fix: false,
        auto_push: false,
        auto_merge: false,
    };
    let parked = ctx.park_if_overdue(KEY).unwrap();
    drop(std::fs::remove_dir_all(path));
    parked
}

#[test]
fn twenty_minutes_uncounted_does_not_park() {
    assert!(!parked_with(20, "slept"));
}

#[test]
fn five_minutes_uncounted_parks() {
    assert!(parked_with(5, "short"));
}

#[test]
fn in_review_with_a_beating_owner_never_parks() {
    assert!(!parked_after(0, Some(24), "beats"), "a beat a minute ago");
    assert!(
        !parked_after(0, Some(16), "beats-ten"),
        "a beat nine minutes ago"
    );
}

#[test]
fn silent_10_awake_minutes_parks() {
    assert!(
        parked_after(0, Some(14), "silent"),
        "the last beat 11 minutes ago"
    );
    assert!(parked_after(0, None, "no-owner"), "no beat at all");
}

fn repo(long: &str, name: &str) -> Repo {
    Repo {
        repo: long.into(),
        name: name.into(),
        host: String::new(),
        me: String::new(),
        folder: String::new(),
    }
}

#[test]
fn a_long_name_folds_with_and_without_its_owner() {
    assert_eq!(
        Ctx::old_prefixes(&repo("acme/team-orders", "orders")),
        ["acme/team-orders#", "team-orders#"]
    );
}

#[test]
fn the_short_name_is_never_an_old_row() {
    assert_eq!(
        Ctx::old_prefixes(&repo("acme/orders", "orders")),
        ["acme/orders#"]
    );
}
