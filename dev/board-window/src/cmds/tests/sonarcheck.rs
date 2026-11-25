use super::*;

#[test]
fn a_failed_scan_says_its_error_line() {
    assert_eq!(
        scan_error("INFO start\n  at x.y\n12:00 ERROR no token\nERROR later"),
        "12:00 ERROR no token"
    );
    assert_eq!(
        scan_error("[WARN] slow\nINFO start\nat x.y\nplain words\nmore"),
        "plain words"
    ); // no ERROR: the first plain line
    assert_eq!(scan_error("INFO only\n"), "INFO only");
    assert_eq!(scan_error(""), "");
}

#[test]
fn a_page_is_read_after_the_cli_s_first_line() {
    let page = "logged in as x\n{\"total\":2,\"issues\":[{\"key\":\"k1\",\"rule\":\"ts:S1\",\"component\":\"pr-watch:dev/a.ts\",\"line\":7,\"message\":\"bad\",\"hash\":\"h1\",\"impacts\":[{\"softwareQuality\":\"MAINTAINABILITY\"},{\"softwareQuality\":\"SECURITY\"}]},{\"rule\":\"ts:S2\",\"component\":\"pr-watch:dev/b.ts\"}]}";
    let found = issues_of(&[page.to_string(), "no json".to_string()]);
    assert_eq!(
        found[0],
        Issue {
            key: "k1".into(),
            quality: "SECURITY".into(),
            rule: "ts:S1".into(),
            file: "dev/a.ts".into(),
            line: 7,
            message: "bad".into(),
            hash: "h1".into()
        }
    );
    assert_eq!(
        found[1],
        Issue {
            rule: "ts:S2".into(),
            file: "dev/b.ts".into(),
            ..Issue::default()
        }
    ); // a missing line is 0, no impact no quality
    assert_eq!(found.len(), 2);
}

#[test]
fn a_scan_s_end_is_done_timed_out_or_failed() {
    let ended = |status: i32, timed_out: bool, log: &str| limited::Ended {
        status,
        timed_out,
        stopped: false,
        log: log.into(),
    };
    assert_eq!(scan_of(&ended(0, false, "")), Scan::Done);
    assert_eq!(scan_of(&ended(143, true, "")), Scan::TimedOut); // ended at the limit
    assert_eq!(scan_of(&ended(-15, false, "")), Scan::TimedOut); // a signal ended it
    assert_eq!(
        scan_of(&ended(3, false, "Docker not running\n")),
        Scan::Failed("Docker not running".into())
    );
    assert_eq!(
        scan_of(&ended(1, false, "")),
        Scan::Failed("no word".into())
    );
}

#[test]
fn the_key_s_branch_part_is_cut_at_200() {
    assert_eq!(
        project_key(&"a".repeat(300)).len(),
        "pr-watch-build-".len() + 200
    );
    assert!(
        is_code("dev/a.tsx")
            && is_code("x.html")
            && !is_code("src/a.rs")
            && !is_code("README.md")
            && !is_code("ts")
    );
}
