use super::*;

const NINE: i64 = 1_793_610_000;

fn kept() -> BuildWait {
    BuildWait {
        since: NINE,
        why: "exit 1".into(),
        reported: None,
    }
}

fn seen(refused: Option<&str>, minutes: i64) -> Seen {
    Seen {
        written: Some(NINE - 3600),
        refused: refused.map(String::from),
        now: NINE + minutes * 60,
    }
}

#[test]
fn a_wait_keeps_its_first_time_and_its_last_reason() {
    let first = BuildWait::after(None, seen(Some("exit 1"), 0));
    assert_eq!(first, kept());
    let retrying = BuildWait::after(Some(first), seen(None, 2));
    assert_eq!(retrying, kept());
    let again = BuildWait::after(Some(retrying), seen(Some("exit 2"), 10));
    assert_eq!((again.since, again.why.as_str()), (NINE, "exit 2"));
}

#[test]
fn a_wait_is_never_older_than_its_plan() {
    let again = Seen {
        written: Some(NINE + 60),
        ..seen(None, 3)
    };
    let wait = BuildWait::after(Some(kept()), again);
    assert_eq!((wait.since, wait.reported), (NINE + 180, None));
}

#[test]
fn a_late_wait_is_reported_once_for_each_reason() {
    assert!(!kept().report_due(600));
    assert!(kept().report_due(601));
    let told = BuildWait {
        reported: Some("exit 1".into()),
        ..kept()
    };
    assert!(!told.report_due(900));
    let other = BuildWait {
        why: "exit 2".into(),
        ..told
    };
    assert!(other.report_due(900));
}

#[test]
fn the_row_says_the_clock_time_then_how_long_in_amber() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let since = clock::parse("2026-11-02T07:04:00Z").unwrap();
    let wait = BuildWait { since, ..kept() };
    assert_eq!(
        wait.row(600),
        RowWords {
            text: "Builds by itself · waiting since 07:04".into(),
            amber: None
        }
    );
    let late = |minutes: i64| wait.row(minutes * 60).amber.unwrap();
    assert_eq!(late(12), "waiting 12 min, longer than usual");
    assert_eq!(late(65), "waiting 1 h, longer than usual");
    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
