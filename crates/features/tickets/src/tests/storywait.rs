use super::*;

#[test]
fn running_wait_formats_queued_running_and_missing_started() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let now = clock::parse("2026-11-16T15:02:00Z").unwrap();
    let job = |name: &str, status: &str, url: &str, started: &str| Wait::Running {
        sha: "cf2f95c".into(),
        name: name.into(),
        status: status.into(),
        url: url.into(),
        started: started.into(),
    };

    assert_eq!(
        job(
            "test",
            "queued",
            "https://ci.test/run/1",
            "2026-11-16T14:47:00Z"
        )
        .said(now),
        (
            "Waits for main's run of cf2f95c · its test job queued since 14:47".into(),
            "https://ci.test/run/1".into(),
        )
    );
    assert_eq!(
        job(
            "test",
            "in_progress",
            "https://ci.test/run/2",
            "2026-11-15T23:50:00Z"
        )
        .said(now),
        (
            "Waits for main's run of cf2f95c · its test job running since yesterday 23:50".into(),
            "https://ci.test/run/2".into(),
        )
    );
    assert_eq!(
        job("build", "in_progress", "https://ci.test/run/3", "").said(now),
        (
            "Waits for main's run of cf2f95c · its build job running".into(),
            "https://ci.test/run/3".into(),
        )
    );
    assert_eq!(
        job("", "queued", "", "").said(now),
        ("Waits for main's run of cf2f95c.".into(), String::new())
    );

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}
