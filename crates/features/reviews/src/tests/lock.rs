use super::*;
use serde_json::json;

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
struct LockOfV1_456_0 {
    id: String,
    session: String,
    head: String,
    step: u32,
    detail: String,
    waiting: String,
    skips: Vec<(usize, String)>,
    began: i64,
    at: i64,
    stop: Option<StopCause>,
    again: bool,
}

fn kept_as(stop: Stop) -> serde_json::Value {
    let mut lock = Lock {
        id: "9001".into(),
        ..Lock::default()
    };
    lock.keep_stop(stop);
    serde_json::to_value(lock).unwrap()
}

#[test]
fn a_kept_stop_is_read_by_the_version_before_it_said_what_comes_next() {
    let cases = [
        (Next::TriesAgain, true),
        (Next::AfterAPush, false),
        (Next::WhenPrIsReady, false),
    ];
    for (next, again) in cases {
        let cause = StopCause::Unknown;
        let old: LockOfV1_456_0 = serde_json::from_value(kept_as(Stop { cause, next })).unwrap();
        let expected = LockOfV1_456_0 {
            id: "9001".into(),
            stop: Some(cause),
            again,
            ..LockOfV1_456_0::default()
        };
        assert_eq!(old, expected, "{next:?}");
    }
}

#[test]
fn a_lock_kept_by_the_version_before_reads_as_it_did() {
    for (again, next) in [(true, Next::TriesAgain), (false, Next::AfterAPush)] {
        let old = json!({"id": "9001", "stop": "NoAnswer", "again": again});
        let lock: Lock = serde_json::from_value(old).unwrap();
        assert_eq!(lock.kept_next(), next);
    }
}
