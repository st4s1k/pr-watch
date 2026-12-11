use super::*;

const NOON: i64 = 1_800_000_000;

fn record() -> Record {
    Record {
        id: "e1".into(),
        key: "loop|token".into(),
        source: "loop".into(),
        severity: "error".into(),
        message: "A check failed".into(),
        detail: None,
        fix_hint: None,
        link: None,
        repo: None,
        pr: None,
        reporter: "loop".into(),
        count: 1,
        first_seen: NOON,
        last_seen: NOON,
        recovered_at: None,
        acknowledged_at: None,
        back: false,
        notice: None,
        notice_at: None,
        failing_since: None,
        version: None,
        came_back_at: None,
    }
}

fn when(at: i64) -> String {
    clock::when(at, NOON)
}

#[test]
fn json_says_whether_a_record_is_resolved() {
    let open = record();
    let acknowledged = Record {
        acknowledged_at: Some(NOON),
        ..record()
    };
    let recovered = Record {
        recovered_at: Some(NOON),
        ..record()
    };
    assert_eq!(open.json()["resolved"], false);
    assert_eq!(acknowledged.json()["resolved"], true, "acknowledged");
    assert_eq!(recovered.json()["resolved"], true, "works again");
}

#[test]
fn times_say_once_or_how_often_and_when() {
    assert_eq!(record().times(NOON), format!("once · {}", when(NOON)));
    let often = Record {
        count: 3,
        first_seen: NOON - 3 * 86_400,
        ..record()
    };
    assert_eq!(
        often.times(NOON),
        format!(
            "3 times · first {} · last {}",
            when(NOON - 3 * 86_400),
            when(NOON)
        )
    );
}

#[test]
fn times_add_when_it_works_again_and_when_it_was_acknowledged() {
    let both = Record {
        recovered_at: Some(NOON + 60),
        acknowledged_at: Some(NOON + 120),
        ..record()
    };
    assert_eq!(
        both.times(NOON),
        format!(
            "once · {} · works again since {} · acknowledged {}",
            when(NOON),
            when(NOON + 60),
            when(NOON + 120)
        )
    );
}

#[test]
fn json_carries_the_times_line_as_of_now() {
    let said = record().json()["times"].as_str().map(str::to_string);
    assert_eq!(said, Some(record().times(clock::now())));
}

#[test]
fn a_repo_that_works_again_closes_only_its_own_record() {
    let dir =
        StateDir::new(std::env::temp_dir().join(format!("prw-recover-{}", std::process::id())));
    for repo in ["docs", "web"] {
        let mut report = crate::Report::new("watcher", "error", &format!("{repo} failing"));
        report.repo = Some(repo.into());
        report.quiet = true;
        report.send(&dir);
    }
    Record::recovered_repo(&dir, "watcher", "docs");
    let all = Record::list_in(&store::open(&dir.db()).unwrap(), true).unwrap();
    let open = |repo: &str| {
        all.iter()
            .find(|record| record.repo.as_deref() == Some(repo))
            .unwrap()
            .recovered_at
            .is_none()
    };
    assert!(!open("docs"));
    assert!(open("web"));
    let _ = std::fs::remove_dir_all(dir.db().parent().unwrap());
}

#[test]
fn summary_excludes_info_records() {
    let info = Record {
        id: "e-info".into(),
        severity: "info".into(),
        ..record()
    };
    let warning = Record {
        id: "e-warn".into(),
        severity: "warning".into(),
        ..record()
    };
    let resolved_error = Record {
        id: "e-done".into(),
        severity: "error".into(),
        acknowledged_at: Some(NOON),
        ..record()
    };
    assert_eq!(Record::summary(std::slice::from_ref(&info)), (0, None));
    assert_eq!(
        Record::summary(&[info, warning, resolved_error]),
        (1, Some("warning"))
    );
}
