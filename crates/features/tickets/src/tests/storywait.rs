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

#[test]
fn wait_of_reads_main_runs_through_prreads_and_reports_missing_gh_as_unread() {
    use prw_core::prreads::MockPrReads;
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;
    use prw_store::keep;
    use prw_store::store;
    use serde_json::json;

    let root = std::env::temp_dir().join(format!("prw-storywait-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let dir = StateDir::new(&root);
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let conn = store::open(&dir.db()).unwrap();
    let pic = Picture {
        key: "orders#10".into(),
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        merged: true,
        closed: true,
        merged_at: "2026-11-16T14:00:00Z".into(),
        merge_commit: "cf2f95c0123456".parse().ok(),
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(
            PR,
            "orders#10",
            1_000_000,
            &serde_json::to_string(&pic).unwrap(),
        )
        .unwrap();
    let read = json!({"rows": [{"key": "PRJ-1"}]});

    let unread = Wait::of(&dir, &conn, None, &read, "PRJ-1", 1_000_000).unwrap();
    assert!(matches!(unread, Wait::Unread(_)));

    let mut reads = MockPrReads::new();
    reads.expect_check_runs().times(1).returning(|_, _| {
        Ok(vec![prw_core::githost::CheckRun {
            name: Some("build".into()),
            status: "completed".into(),
            conclusion: "failure".into(),
            ..prw_core::githost::CheckRun::default()
        }])
    });
    let red = Wait::of(&dir, &conn, Some(&reads), &read, "PRJ-1", 1_000_000).unwrap();
    assert!(matches!(
        red,
        Wait::Red { ref name, ref sha, .. } if name == "build" && sha == "cf2f95c"
    ));

    drop(conn);
    let _ = std::fs::remove_dir_all(root);
}
