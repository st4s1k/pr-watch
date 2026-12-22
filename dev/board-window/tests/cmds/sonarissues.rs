use prw_dev::cmds::sonarissues::{issues_of, scan_error, Issue};

#[test]
fn a_failed_scan_says_its_error_line() {
    assert_eq!(
        scan_error("INFO start\n  at x.y\n12:00 ERROR no token\nERROR later"),
        "12:00 ERROR no token"
    );
    assert_eq!(
        scan_error("[WARN] slow\nINFO start\nat x.y\nplain words\nmore"),
        "plain words"
    );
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
    );
    assert_eq!(found.len(), 2);
}
