use super::*;

const AT: &str = "2026-11-16T15:00:00Z";

#[test]
fn ci_of_keeps_going_jobs_earliest_first() {
    let runs = vec![
        json!({"name": "Stale main", "status": "queued", "conclusion": null,
            "url": "https://ci.test/stale", "sha": "cf2f95c1234", "started": "2026-11-16T14:40:00Z", "completed": null}),
        json!({"name": "dependabot", "status": "in_progress", "conclusion": null,
            "url": "https://ci.test/dep", "sha": "cf2f95c1234", "started": "2026-11-16T14:41:00Z", "completed": null}),
        json!({"name": "lint", "status": "completed", "conclusion": "SUCCESS",
            "url": "https://ci.test/lint", "sha": "cf2f95c1234", "started": "2026-11-16T14:42:00Z", "completed": "2026-11-16T14:43:00Z"}),
        json!({"name": "deploy", "status": "IN_PROGRESS", "conclusion": null,
            "url": "https://ci.test/run/3", "sha": "cf2f95c1234", "started": null, "completed": null}),
        json!({"name": "build", "status": "IN_PROGRESS", "conclusion": null,
            "url": "https://ci.test/run/2", "sha": "cf2f95c1234", "started": "2026-11-16T14:50:00Z", "completed": null}),
        json!({"name": "test", "status": "QUEUED", "conclusion": null,
            "url": "https://ci.test/run/1", "sha": "cf2f95c1234", "started": "2026-11-16T14:47:00Z", "completed": null}),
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
    use prw_core::prreads::MockPrReads;
    use prw_core::GithubError;
    use serde_json::json;

    use super::super::Ci;
    use super::AT;
    use prw_core::settings::Repo;

    fn orders() -> Repo {
        Repo {
            repo: "acme/orders".parse().unwrap(),
            name: "orders".parse().unwrap(),
            host: String::new(),
            me: String::new(),
            folder: String::new(),
        }
    }

    fn answering(answer: impl Fn() -> Result<String, GithubError> + Send + 'static) -> MockPrReads {
        let mut reads = MockPrReads::new();
        reads
            .expect_check_runs()
            .withf(|repo, commit| repo.repo.as_str() == "acme/orders" && commit == "main")
            .returning(move |_, _| answer());
        reads
    }

    #[test]
    fn the_runs_github_gives_are_read_into_their_state() {
        let runs = json!([{"name": "build", "status": "completed", "conclusion": "failure",
            "url": "https://ci.test/run/1", "sha": "abc1234def", "started": AT, "completed": AT}]);
        let reads = answering(move || Ok(runs.to_string()));
        let out = Ci::at(None, AT).read(&reads, &orders(), "main");
        assert_eq!(out["state"], "red");
        assert_eq!(out["sha"], "abc1234");
        assert!(out["error"].is_null(), "{out}");
    }

    #[test]
    fn a_read_github_refuses_keeps_its_words_as_the_error() {
        let reads = answering(|| Err(GithubError::Gh("HTTP 502\n  bad   gateway".into())));
        let out = Ci::at(None, AT).read(&reads, &orders(), "main");
        assert_eq!(out["state"], "unknown");
        assert_eq!(out["error"], "HTTP 502 bad gateway");
        assert_eq!(out["failedAt"], AT);
    }

    #[test]
    fn an_answer_that_is_no_list_says_so() {
        let reads = answering(|| Ok("{}".into()));
        let out = Ci::at(None, AT).read(&reads, &orders(), "main");
        assert_eq!(out["error"], "GitHub's answer was no list of checks");
    }
}
