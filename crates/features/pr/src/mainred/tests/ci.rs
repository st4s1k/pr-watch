use super::*;

const AT: &str = "2026-11-16T15:00:00Z";

fn going(name: &str, status: &str, url: &str, started: &str) -> CheckRun {
    CheckRun {
        name: Some(name.into()),
        url: Some(url.into()),
        status: status.into(),
        sha: "cf2f95c1234".into(),
        started: started.into(),
        ..CheckRun::default()
    }
}

#[test]
fn ci_of_keeps_going_jobs_earliest_first() {
    let runs = vec![
        going(
            "Stale main",
            "queued",
            "https://ci.test/stale",
            "2026-11-16T14:40:00Z",
        ),
        going(
            "dependabot",
            "in_progress",
            "https://ci.test/dep",
            "2026-11-16T14:41:00Z",
        ),
        CheckRun {
            completed: "2026-11-16T14:43:00Z".into(),
            conclusion: "SUCCESS".into(),
            ..going(
                "lint",
                "completed",
                "https://ci.test/lint",
                "2026-11-16T14:42:00Z",
            )
        },
        going("deploy", "IN_PROGRESS", "https://ci.test/run/3", ""),
        going(
            "build",
            "IN_PROGRESS",
            "https://ci.test/run/2",
            "2026-11-16T14:50:00Z",
        ),
        going(
            "test",
            "QUEUED",
            "https://ci.test/run/1",
            "2026-11-16T14:47:00Z",
        ),
    ];
    let out = Ci::at(None, AT).of(&runs);
    assert_eq!(out["state"], "running");
    assert_eq!(out["running"], 3);
    assert_eq!(
        out["going"],
        json!([
            {"name": "test", "status": "queued", "url": "https://ci.test/run/1", "started": "2026-11-16T14:47:00Z"},
            {"name": "build", "status": "in_progress", "url": "https://ci.test/run/2", "started": "2026-11-16T14:50:00Z"},
            {"name": "deploy", "status": "in_progress", "url": "https://ci.test/run/3", "started": ""},
        ])
    );
    assert_eq!(Ci::at(None, AT).failed("HTTP 502")["going"], json!([]));
}

mod read {
    use prw_core::githost::CheckRun;
    use prw_core::githost::MockGitHost;
    use prw_core::HostError;

    use super::super::Ci;
    use super::AT;
    use prw_types::settings::Repo;

    fn orders() -> Repo {
        Repo {
            repo: "acme/orders".parse().unwrap(),
            name: "orders".parse().unwrap(),
            host: String::new(),
            me: None,
            folder: String::new(),
        }
    }

    fn answering(
        answer: impl Fn() -> Result<Vec<CheckRun>, HostError> + Send + 'static,
    ) -> MockGitHost {
        let mut reads = MockGitHost::new();
        reads
            .expect_check_runs()
            .withf(|repo, commit| repo.repo.as_str() == "acme/orders" && commit == "main")
            .returning(move |_, _| answer());
        reads
    }

    #[test]
    fn the_runs_github_gives_are_read_into_their_state() {
        let runs = vec![CheckRun {
            name: Some("build".into()),
            url: Some("https://ci.test/run/1".into()),
            status: "completed".into(),
            conclusion: "failure".into(),
            sha: "abc1234def".into(),
            started: AT.into(),
            completed: AT.into(),
        }];
        let reads = answering(move || Ok(runs.clone()));
        let out = Ci::at(None, AT).read(&reads, &orders(), "main");
        assert_eq!(out["state"], "red");
        assert_eq!(out["sha"], "abc1234");
        assert!(out["error"].is_null(), "{out}");
    }

    #[test]
    fn a_read_github_refuses_keeps_its_words_as_the_error() {
        let reads = answering(|| Err(HostError::Said("HTTP 502\n  bad   gateway".into())));
        let out = Ci::at(None, AT).read(&reads, &orders(), "main");
        assert_eq!(out["state"], "unknown");
        assert_eq!(out["error"], "HTTP 502 bad gateway");
        assert_eq!(out["failedAt"], AT);
    }

    #[test]
    fn an_answer_that_is_no_list_says_so() {
        let reads = answering(|| {
            Err(HostError::Garbled {
                what: "GitHub's checks".into(),
                why: serde_json::from_str::<Vec<String>>("{}").unwrap_err(),
            })
        });
        let out = Ci::at(None, AT).read(&reads, &orders(), "main");
        assert_eq!(out["error"], "GitHub's answer was no list of checks");
    }
}
