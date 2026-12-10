pub(crate) mod github_owner {
    use prw_adapters::github::GhCli;
    use prw_core::githost::GitHost;
    use prw_core::githost::{Edit, Wrote};
    use prw_types::settings::Repo;
    use serde_json::json;

    pub(crate) fn repo() -> Repo {
        Repo {
            repo: "acme/orders".parse().unwrap(),
            name: "orders".parse().unwrap(),
            host: String::new(),
            me: "me".parse().ok(),
            folder: String::new(),
        }
    }

    pub(crate) fn again(node: &serde_json::Value) -> serde_json::Value {
        json!({"call": "POST graphql", "has": ["again: pullRequest"],
            "body": {"data": {"repository": {"again": node}}}})
    }

    pub(crate) fn listed(nodes: &serde_json::Value, has: &[&str]) -> serde_json::Value {
        json!({"call": "POST graphql", "has": has,
            "body": {"data": {"repository": {"pullRequests": {"nodes": nodes}}}}})
    }

    pub(crate) fn facts(state: &str, head: &str) -> String {
        json!({
            "state": state,
            "head": {"sha": head},
            "user": {"login": "ann"},
            "base": {"ref": "main", "repo": {"default_branch": "main"}}
        })
        .to_string()
    }

    #[test]
    fn a_comment_is_one_post_that_answers_its_id() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api"], "stdout": "7001\n"}]));
        let github = GhCli::find().expect("the fake gh");
        let wrote = github.comment(&repo(), prw_types::PrNumber::new(167), "the words");
        assert_eq!(wrote, Wrote::Done("7001".into()));
        assert_eq!(
            s.gh_seen(),
            ["api repos/acme/orders/issues/167/comments --jq .id -f body=the words"]
        );
    }

    #[test]
    fn a_gh_call_writes_one_span() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api"], "stdout": "7001\n"}]));
        let github = GhCli::find().expect("the fake gh");
        let state = prw_types::statedir::StateDir::new(s.state());
        let (wrote, lines) = prw_core::spans::Spans::caught(&state, || {
            github.comment(&repo(), prw_types::PrNumber::new(167), "the words")
        });
        assert_eq!(wrote, Wrote::Done("7001".into()), "{lines:?}");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["span"], "github.call");
        assert_eq!(lines[0]["what"], "api comments");
        assert_eq!(lines[0]["ok"], true);
    }

    #[test]
    fn a_reply_in_a_thread_is_one_graphql_mutation_with_the_footer() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api", "graphql"], "stdout": "{}"}]));
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.reply(&repo(), prw_types::PrNumber::new(167), "PRRT_1", "agreed"),
            Wrote::Done(_)
        ));
        let call = s.gh_seen().remove(0);
        assert!(call.starts_with("api graphql -f query=mutation($thread: ID!, $body: String!)"));
        assert!(call.contains("-f thread=PRRT_1 -f body=agreed"), "{call}");
    }

    #[test]
    fn a_base_change_is_one_pr_edit() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["pr", "edit"], "stdout": ""}]));
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.set_base(&repo(), prw_types::PrNumber::new(168), "main"),
            Wrote::Done(_)
        ));
        assert_eq!(s.gh_seen(), ["pr edit 168 -R acme/orders --base main"]);
    }

    #[test]
    fn an_edit_is_one_pr_edit_with_only_the_flags_named() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["pr", "edit"], "stdout": ""}]));
        let github = GhCli::find().expect("the fake gh");
        let edit = Edit {
            title: Some("ORD-5 New".into()),
            body_file: Some("body.md".into()),
            ..Edit::default()
        };
        assert!(matches!(
            github.edit(&repo(), prw_types::PrNumber::new(168), &edit),
            Wrote::Done(_)
        ));
        assert_eq!(
            s.gh_seen(),
            ["pr edit 168 -R acme/orders --title ORD-5 New --body-file body.md"]
        );
    }

    #[test]
    fn a_fold_is_one_graphql_mutation_on_the_node() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api", "graphql"], "stdout": "{}"}]));
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(github.minimize(&repo(), "IC_9"), Wrote::Done(_)));
        let call = s.gh_seen().remove(0);
        assert!(
            call.contains("minimizeComment") && call.ends_with("-f id=IC_9"),
            "{call}"
        );
    }

    #[test]
    fn the_commits_of_a_pr_are_who_made_them() {
        let listed = json!([{"author": {"login": "ann"}, "commit": {"author": {"email": "a@x"}}},
        {"author": null, "commit": {"author": {"email": "b@x"}}}]);
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/commits?per_page=100", "body": listed}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let commits = host
            .commits(&repo(), prw_types::PrNumber::new(167))
            .expect("the commits");
        assert_eq!(
            commits,
            [
                prw_core::githost::CommitAuthor {
                    login: "ann".parse().ok(),
                    email: "a@x".to_string(),
                },
                prw_core::githost::CommitAuthor {
                    login: None,
                    email: "b@x".to_string(),
                },
            ]
        );
        assert_eq!(
            s.github_seen(),
            ["GET repos/acme/orders/pulls/167/commits?per_page=100"]
        );
    }

    #[test]
    fn the_merged_pr_under_a_branch_is_one_pr_list() {
        let listed_nodes = json!([{"number": 160, "state": "MERGED", "baseRefName": "main", "headRefOid": "abcdef0",
        "author": {"login": "me"}, "isCrossRepository": false}]);
        let s = testkit::Sandbox::answering(&json!([listed(
            &listed_nodes,
            &["head=feature/x", "OPEN, CLOSED, MERGED"]
        )]));
        let github = GhCli::find().expect("the fake gh");
        let found = github.merged_under(&repo(), "feature/x", "main");
        assert_eq!(
            found.unwrap(),
            Some((prw_types::PrNumber::new(160), "abcdef0".parse().unwrap()))
        );
        assert_eq!(s.github_seen().len(), 1);
    }

    #[test]
    fn my_merged_prs_are_one_search() {
        let found = json!({"data": {"search": {"nodes": [
            {"number": 12, "headRefOid": "abcdef0", "isCrossRepository": false},
            {"number": 13, "headRefOid": "abcdef1", "isCrossRepository": true}
        ]}}});
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["author:me base:main"], "body": found}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github.merged_into(&repo(), "main").unwrap(),
            [(prw_types::PrNumber::new(12), "abcdef0".parse().unwrap())]
        );
        assert_eq!(s.github_seen().len(), 1);
    }

    #[test]
    fn a_branch_with_an_open_pr_or_one_someone_else_merged_has_none_under_it() {
        let one = |state: &str, author: &str| {
            json!({"number": 160, "state": state, "baseRefName": "main", "headRefOid": "abcdef0",
            "author": {"login": author}, "isCrossRepository": false})
        };
        for nodes in [json!([one("OPEN", "me")]), json!([one("MERGED", "ann")])] {
            let _s = testkit::Sandbox::answering(&json!([listed(&nodes, &[])]));
            let github = GhCli::find().expect("the fake gh");
            let found = github.merged_under(&repo(), "feature/x", "main");
            assert_eq!(found.unwrap(), None, "{nodes}");
        }
    }

    #[test]
    fn a_pr_from_a_fork_is_listed_and_found_by_its_branch() {
        let fork = json!([{"number": 9, "url": "https://x/pull/9", "title": "t", "headRefName": "PRJ-1",
            "author": {"login": "ann"}, "isCrossRepository": true}]);
        let _s = testkit::Sandbox::answering(&json!([
            listed(&fork, &["head=PRJ-1"]),
            listed(&fork, &[])
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github.open_pr_on(&repo(), "PRJ-1").unwrap(),
            Some("https://x/pull/9".to_string())
        );
        assert_eq!(github.open_prs(&repo()).expect("the list").len(), 1);
    }

    #[test]
    fn githubs_no_is_a_refusal() {
        let _s = testkit::Sandbox::answering(
            &json!([{"args": ["api"], "stderr": "HTTP 422: Validation Failed", "code": 1}]),
        );
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.comment(&repo(), prw_types::PrNumber::new(167), "x"),
            Wrote::Refused(_)
        ));
    }

    #[test]
    fn a_gh_that_is_killed_may_have_landed() {
        let _s = testkit::Sandbox::answering(&json!([{"args": ["api"], "sleep_ms": 5000}]));
        std::env::set_var("PRW_GH_LIMIT_MS", "300");
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.comment(&repo(), prw_types::PrNumber::new(167), "x"),
            Wrote::Unsure(_)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_gh_that_cannot_start_never_left_this_mac() {
        use std::os::unix::fs::PermissionsExt;
        let s = testkit::Sandbox::answering(&json!([]));
        let gh = s.bin().join("gh");
        std::fs::remove_file(&gh).expect("the fake gh's link");
        std::fs::write(&gh, "#!/no/such/interpreter\n").expect("a gh that cannot start");
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).expect("mode");
        let github = GhCli::find().expect("a gh on PATH");
        assert!(matches!(
            github.comment(&repo(), prw_types::PrNumber::new(167), "x"),
            Wrote::Unreached(_)
        ));
    }
}

mod github_owner_first {
    use prw_adapters::github::GhCli;
    use prw_core::githost::GitHost;
    use prw_core::githost::Wrote;
    use serde_json::json;

    use crate::github::github_owner::{again, facts, repo};

    const NOTE: &str = "<!-- pr-watch:rebase -->\nRebased on main";

    fn view(fields: &serde_json::Value) -> serde_json::Value {
        again(fields)
    }

    fn comments(author: &str, body: &str) -> serde_json::Value {
        let nodes = json!({"data": {"repository": {"pullRequest": {
            "reviews": {"nodes": []},
            "comments": {"nodes": [{"author": {"login": author}, "body": body}]}
        }}}});
        json!({"call": "POST graphql", "body": nodes})
    }

    fn posts(s: &testkit::Sandbox) -> usize {
        s.gh_seen()
            .iter()
            .filter(|call| {
                call.contains("-f body=")
                    || call.contains("-X POST")
                    || call.contains("event=DISMISS")
                    || call.contains("--input -")
            })
            .count()
    }

    #[test]
    fn a_note_on_a_merged_pr_is_not_posted() {
        let s = testkit::Sandbox::answering(&json!([view(
            &json!({"state": "MERGED", "mergeCommit": {"oid": "m167"}})
        )]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github.comment_once(&repo(), prw_types::PrNumber::new(167), NOTE),
            Wrote::Already
        );
        assert_eq!(posts(&s), 0);
    }

    #[test]
    fn a_note_whose_words_are_there_is_not_posted_twice() {
        let s = testkit::Sandbox::answering(&json!([
            view(&json!({"state": "OPEN"})),
            comments("me", NOTE)
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github.comment_once(&repo(), prw_types::PrNumber::new(167), NOTE),
            Wrote::Already
        );
        assert_eq!(posts(&s), 0);
    }

    #[test]
    fn a_note_goes_up_when_the_pr_is_open_and_the_words_are_not_there() {
        let s = testkit::Sandbox::answering(&json!([
            view(&json!({"state": "OPEN"})),
            comments("me", "<!-- pr-watch:rebase -->\nRebased on main, earlier"),
            {"args": ["api", "repos/acme/orders/issues/167/comments"], "stdout": "7001\n"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github.comment_once(&repo(), prw_types::PrNumber::new(167), NOTE),
            Wrote::Done("7001".into())
        );
        assert_eq!(posts(&s), 1);
    }

    #[test]
    fn a_note_of_someone_else_with_the_same_words_does_not_count() {
        let s = testkit::Sandbox::answering(&json!([
            view(&json!({"state": "OPEN"})),
            comments("ann", NOTE),
            {"args": ["api", "repos/acme/orders/issues/167/comments"], "stdout": "7002\n"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.comment_once(&repo(), prw_types::PrNumber::new(167), NOTE),
            Wrote::Done(_)
        ));
        assert_eq!(posts(&s), 1);
    }

    fn asked(fields: &serde_json::Value) -> Wrote {
        let post = json!({"args": ["api", "-X", "POST"], "stdout": "{}"});
        let _s = testkit::Sandbox::answering(&json!([view(fields), post]));
        GhCli::find().expect("the fake gh").request_reviewers(
            &repo(),
            prw_types::PrNumber::new(167),
            &["ann".parse().unwrap()],
        )
    }

    fn asked_of(login: &str) -> serde_json::Value {
        json!({"nodes": [{"requestedReviewer": {"login": login}}]})
    }

    #[test]
    fn no_reviewer_is_asked_on_a_merged_or_closed_pr() {
        assert_eq!(
            asked(&json!({"state": "MERGED", "mergeCommit": {"oid": "m167"}})),
            Wrote::Already
        );
        assert_eq!(asked(&json!({"state": "CLOSED"})), Wrote::Already);
    }

    #[test]
    fn a_reviewer_already_asked_is_not_asked_again() {
        let wrote = asked(&json!({"state": "OPEN", "reviewRequests": asked_of("Ann")}));
        assert_eq!(wrote, Wrote::Already);
    }

    #[test]
    fn a_reviewer_is_asked_on_an_open_pr_where_someone_else_is_asked() {
        let wrote = asked(&json!({"state": "OPEN", "reviewRequests": asked_of("bob")}));
        assert!(matches!(wrote, Wrote::Done(_)));
    }

    fn dismissed(standing: &str, pr: &str) -> (Wrote, Vec<String>) {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "body": {"state": standing}},
            {"call": "GET repos/acme/orders/pulls/167", "body": pr},
            {"args": ["api", "repos/acme/orders/pulls/167/reviews/55/dismissals"], "stdout": "{}"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let wrote = github.dismiss(&repo(), prw_types::PrNumber::new(167), "55", "released");
        (wrote, s.gh_seen())
    }

    #[test]
    fn a_review_dismissed_by_hand_is_not_dismissed_again() {
        let (wrote, calls) = dismissed("DISMISSED", &facts("open", "abcdef0"));
        assert_eq!(wrote, Wrote::Already);
        assert!(calls.iter().all(|call| !call.contains("dismissals")));
    }

    #[test]
    fn a_review_on_a_closed_pr_is_not_dismissed() {
        let (wrote, calls) = dismissed("CHANGES_REQUESTED", &facts("closed", "abcdef0"));
        assert_eq!(wrote, Wrote::Already);
        assert!(calls.iter().all(|call| !call.contains("dismissals")));
    }

    #[test]
    fn an_active_review_on_an_open_pr_is_dismissed_once() {
        let (wrote, calls) = dismissed("CHANGES_REQUESTED", &facts("open", "abcdef0"));
        assert!(matches!(wrote, Wrote::Done(_)));
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.contains("dismissals"))
                .count(),
            1
        );
    }

    #[test]
    fn a_review_that_is_gone_is_off_and_not_dismissed() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "status": 404, "body": {"message": "Not Found"}},
            {"call": "GET repos/acme/orders/pulls/167", "body": facts("open", "abcdef0")},
            {"args": ["api", "repos/acme/orders/pulls/167/reviews/55/dismissals"], "stdout": "{}"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert!(prw_core::githost::GitHost::review_off(
            &github,
            &repo(),
            prw_types::PrNumber::new(167),
            "55"
        ));
        assert_eq!(
            github.dismiss(&repo(), prw_types::PrNumber::new(167), "55", "released"),
            Wrote::Already
        );
        assert!(s.gh_seen().iter().all(|call| !call.contains("dismissals")));
    }

    fn approved(facts: &str, reviews: &serde_json::Value) -> (Wrote, usize) {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews?per_page=100", "body": reviews},
            {"call": "GET repos/acme/orders/pulls/167", "body": facts},
            {"args": ["api", "repos/acme/orders/pulls/167/reviews", "--jq", ".id"], "stdout": "81\n"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let head = "abcdef0".parse().unwrap();
        let wrote = github.approve(&repo(), prw_types::PrNumber::new(167), &head);
        (wrote, posts(&s))
    }

    #[test]
    fn an_approval_at_the_head_is_not_given_twice() {
        let reviews =
            json!([{"user": {"login": "me"}, "state": "APPROVED", "commit_id": "abcdef0"}]);
        assert_eq!(
            approved(&facts("open", "abcdef0"), &reviews),
            (Wrote::Already, 0)
        );
    }

    #[test]
    fn an_approval_is_not_given_on_a_head_that_moved_or_a_pr_that_ended() {
        let none = json!([]);
        let (moved, posted) = approved(&facts("open", "def0123"), &none);
        assert!(matches!(moved, Wrote::Refused(_)) && posted == 0);
        let (ended, posted) = approved(&facts("closed", "abcdef0"), &none);
        assert!(matches!(ended, Wrote::Refused(_)) && posted == 0);
    }

    #[test]
    fn an_approval_is_not_given_when_the_facts_answer_is_cut() {
        let whole = facts("open", "abcdef0");
        let (wrote, posted) = approved(&whole[..whole.len() - 1], &json!([]));
        assert!(matches!(wrote, Wrote::Refused(_)) && posted == 0);
    }

    #[test]
    fn an_approval_is_given_at_the_head_when_none_of_yours_is_there() {
        let reviews = json!([
            {"user": {"login": "me"}, "state": "APPROVED", "commit_id": "0123456"},
            {"user": {"login": "ann"}, "state": "APPROVED", "commit_id": "abcdef0"}
        ]);
        let (wrote, posted) = approved(&facts("open", "abcdef0"), &reviews);
        assert_eq!(wrote, Wrote::Done("81".into()));
        assert_eq!(posted, 1);
    }

    #[test]
    fn an_approval_goes_up_when_github_does_not_answer_the_reads() {
        let s = testkit::Sandbox::answering(&json!([
            {"args": ["api", "repos/acme/orders/pulls/167/reviews", "--jq", ".id"], "stdout": "82\n"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github.approve(
                &repo(),
                prw_types::PrNumber::new(167),
                &"abcdef0".parse().unwrap()
            ),
            Wrote::Done("82".into())
        );
        assert_eq!(posts(&s), 1);
    }
}

mod github_owner_merge {
    use prw_adapters::github::GhCli;
    use prw_core::githost::GitHost;
    use prw_core::githost::{MergeMethod, Wrote};
    use serde_json::json;

    use crate::github::github_owner::repo;

    #[test]
    fn a_merge_names_its_method_and_the_head_it_read() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["pr", "merge"], "stdout": ""}]));
        let github = GhCli::find().expect("the fake gh");
        let wrote = github.merge(
            &repo(),
            prw_types::PrNumber::new(167),
            MergeMethod::Squash,
            &"a000167".parse().unwrap(),
        );
        assert_eq!(wrote, Wrote::Done(String::new()));
        assert_eq!(
            s.gh_seen(),
            ["pr merge 167 -R acme/orders --squash --match-head-commit a000167"]
        );
    }

    #[test]
    fn reviewers_are_asked_in_one_post() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api"], "stdout": "{}"}]));
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.request_reviewers(
                &repo(),
                prw_types::PrNumber::new(167),
                &["ann".parse().unwrap()]
            ),
            Wrote::Done(_)
        ));
        assert!(matches!(
            github.request_reviewers(
                &repo(),
                prw_types::PrNumber::new(167),
                &["ann".parse().unwrap(), "bob".parse().unwrap()]
            ),
            Wrote::Done(_)
        ));
        assert_eq!(
        s.gh_seen(),
        [
            "api -X POST repos/acme/orders/pulls/167/requested_reviewers -f reviewers[]=ann",
            "api -X POST repos/acme/orders/pulls/167/requested_reviewers -f reviewers[]=ann -f reviewers[]=bob"
        ]
    );
        assert_eq!(s.github_seen().len(), 2);
    }

    #[test]
    fn a_request_github_refuses_is_a_refusal_and_one_never_sent_is_not() {
        let _s = testkit::Sandbox::answering(
            &json!([{"args": ["api"], "stderr": "HTTP 422: not a collaborator", "code": 1}]),
        );
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.request_reviewers(
                &repo(),
                prw_types::PrNumber::new(167),
                &["ann".parse().unwrap()]
            ),
            Wrote::Refused(_)
        ));
        let _s = testkit::Sandbox::answering(
            &json!([{"args": ["api"], "stderr": "HTTP 502: Bad Gateway", "code": 1}]),
        );
        assert!(matches!(
            github.request_reviewers(
                &repo(),
                prw_types::PrNumber::new(167),
                &["ann".parse().unwrap()]
            ),
            Wrote::Unreached(_)
        ));
    }

    #[test]
    fn remove_reviewers_deletes_the_request() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api"], "stdout": "{}"}]));
        let github = GhCli::find().expect("the fake gh");
        let logins = ["bob".parse().unwrap()];
        assert!(matches!(
            github.remove_reviewers(&repo(), prw_types::PrNumber::new(167), &logins),
            Wrote::Done(_)
        ));
        assert_eq!(
            s.gh_seen(),
            ["api -X DELETE repos/acme/orders/pulls/167/requested_reviewers -f reviewers[]=bob"]
        );
    }

    #[test]
    fn a_failed_run_is_listed_by_its_head_and_run_again_by_its_id() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/actions/runs?head_sha=a000167&status=failure&per_page=100",
             "body": {"workflow_runs": [{"id": 11}, {"id": 12}]}},
            {"args": ["run", "rerun"], "stdout": ""}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        assert_eq!(
            host.failed_runs(&repo(), &"a000167".parse().unwrap())
                .unwrap(),
            vec!["11".to_string(), "12".to_string()]
        );
        assert_eq!(
            github.rerun_failed(&repo(), "11"),
            Wrote::Done(String::new())
        );
        assert_eq!(
            s.github_seen(),
            ["GET repos/acme/orders/actions/runs?head_sha=a000167&status=failure&per_page=100"]
        );
        assert_eq!(s.gh_seen(), ["run rerun 11 -R acme/orders --failed"]);
    }

    #[test]
    fn merged_reviews_reads_who_reviewed_each_merged_pr() {
        let by = |login: &str| json!({"author": {"login": login}});
        let found = json!({"data": {"search": {"nodes": [
            {"author": {"login": "carl"}, "reviews": {"nodes": [by("bob"), by("ann")]}}
        ]}}});
        let s = testkit::Sandbox::answering(&json!([{"call": "POST graphql", "body": found}]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let merged = host.merged_reviews(&repo(), "2026-10-01").unwrap();
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].author, "carl".parse().ok());
        assert_eq!(
            merged[0].reviewers,
            ["bob".parse().unwrap(), "ann".parse().unwrap()]
        );
        let sent = s.github_seen().join(" ");
        assert!(
            sent.contains(r#""q":"repo:acme/orders is:pr is:merged merged:>=2026-10-01""#),
            "{sent}"
        );
    }

    #[test]
    fn failed_checks_counts_the_failed_runs_of_a_commit() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/commits/release/1.0/check-runs?per_page=100",
             "body": {"check_runs": [
                 {"conclusion": "failure"},
                 {"conclusion": "timed_out"},
                 {"conclusion": "success"}
             ]}}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        assert_eq!(host.failed_checks(&repo(), "release/1.0").unwrap(), 2);
        assert_eq!(
            s.github_seen(),
            ["GET repos/acme/orders/commits/release/1.0/check-runs?per_page=100"]
        );
    }

    #[test]
    fn the_open_prs_on_a_branch_are_those_based_on_it_and_those_opened_from_it() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls?state=open&base=feature%2Fx%20y&per_page=10",
             "body": [{"number": 5}]},
            {"call": "GET repos/acme/orders/pulls?state=open&head=acme:feature%2Fx%20y&per_page=10",
             "body": [{"number": 5}, {"number": 9}]}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github.open_prs_on(&repo(), "feature/x y").unwrap(),
            vec!["5".to_string(), "9".to_string()]
        );
        assert_eq!(
            s.github_seen(),
            [
                "GET repos/acme/orders/pulls?state=open&base=feature%2Fx%20y&per_page=10",
                "GET repos/acme/orders/pulls?state=open&head=acme:feature%2Fx%20y&per_page=10"
            ]
        );
    }

    #[test]
    fn open_prs_on_refuses_garbled_or_non_array_json() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls?state=open&base=feature%2Fx&per_page=10",
             "body": {"message": "unexpected object"}}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.open_prs_on(&repo(), "feature/x"),
            Err(prw_core::HostError::Garbled { .. })
        ));

        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls?state=open&base=feature%2Fx&per_page=10",
             "body": "not json"}
        ]));
        assert!(matches!(
            github.open_prs_on(&repo(), "feature/x"),
            Err(prw_core::HostError::Garbled { .. })
        ));
    }

    #[test]
    fn a_branch_is_deleted_and_one_gone_already_is_already() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api"], "stdout": ""}]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github.delete_branch(&repo(), "feature/x"),
            Wrote::Done(String::new())
        );
        assert_eq!(
            s.gh_seen(),
            ["api -X DELETE repos/acme/orders/git/refs/heads/feature/x"]
        );
        let _s = testkit::Sandbox::answering(
            &json!([{"args": ["api"], "stderr": "HTTP 422: Reference does not exist", "code": 1}]),
        );
        assert_eq!(github.delete_branch(&repo(), "feature/x"), Wrote::Already);
        let _s = testkit::Sandbox::answering(
            &json!([{"args": ["api"], "stderr": "HTTP 403: Forbidden", "code": 1}]),
        );
        assert!(matches!(
            github.delete_branch(&repo(), "feature/x"),
            Wrote::Refused(_)
        ));
    }
}

mod github_owner_repo {
    use prw_adapters::github::GhCli;
    use prw_core::githost::GitHost;
    use prw_core::githost::{VisibleRepo, Wrote};
    use prw_core::reach::Reach;
    use serde_json::json;

    use crate::github::github_owner::repo;

    #[test]
    fn a_pr_is_created_as_a_draft_and_answers_its_address() {
        let s = testkit::Sandbox::answering(
            &json!([{"args": ["pr", "create"], "stdout": "warning\nhttps://x/pull/9\n"}]),
        );
        let github = GhCli::find().expect("the fake gh");
        let wrote = github.create_pr(
            &repo(),
            "PRJ-1",
            "main",
            "PRJ-1: title",
            std::path::Path::new("body.md"),
        );
        assert_eq!(wrote, Wrote::Done("https://x/pull/9".into()));
        assert_eq!(
        s.gh_seen(),
        ["pr create --repo acme/orders --base main --head PRJ-1 --title PRJ-1: title --body-file body.md --draft"]
    );
    }

    #[test]
    fn a_ticket_branch_is_found_in_a_repo_of_any_size() {
        let found = json!({"data": {"repository": {
            "k0": {"nodes": [{"name": "zz/PRJ-1"}]}, "k1": {"nodes": []}}}});
        let crowd = json!({"data": {"repository": {"refs": {
            "pageInfo": {"hasNextPage": true, "endCursor": "C1"}, "nodes": [{"name": "aa"}]}}}});
        let s = testkit::Sandbox::answering(&json!([
            {"args": ["api", "graphql"], "has": ["k0=PRJ-1"], "stdout": found.to_string()},
            {"args": ["api", "graphql"], "stdout": crowd.to_string()}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let keys = ["PRJ-1".parse().unwrap(), "PRJ-2".parse().unwrap()];
        assert_eq!(
            github.branches(&repo(), &keys).unwrap(),
            vec!["zz/PRJ-1".to_string()]
        );
        assert_eq!(s.github_seen().len(), 1);
        let named = json!({"data": {"repository": {"refs": {"nodes": [{"name": "PRJ-1-x"}]}}}});
        let _s = testkit::Sandbox::answering(
            &json!([{"args": ["api", "graphql"], "stdout": named.to_string()}]),
        );
        assert_eq!(
            github
                .branches_named(&repo(), &"PRJ-1".parse().unwrap())
                .unwrap(),
            vec!["PRJ-1-x".to_string()]
        );
    }

    #[test]
    fn ended_prs_are_paged_by_one_graphql_search() {
        let page = |next: bool, number: u64, branch: &str| {
            json!({"data": {"search": {
                "pageInfo": {"hasNextPage": next, "endCursor": "C1"},
                "nodes": [{"number": number, "headRefName": branch,
                    "repository": {"nameWithOwner": "acme/orders"}}]}}})
            .to_string()
        };
        let s = testkit::Sandbox::answering(&json!([
            {"args": ["api", "graphql"], "has": ["after=C1"], "stdout": page(false, 2, "PRJ-2-b")},
            {"args": ["api", "graphql"], "stdout": page(true, 1, "PRJ-1-a")}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let ended = github.my_ended("git.x.com", None).unwrap();
        let heads: Vec<&str> = ended.iter().map(|pr| pr.head.as_str()).collect();
        assert_eq!(heads, vec!["PRJ-1-a", "PRJ-2-b"]);
        let seen = s.github_seen();
        assert_eq!(seen.len(), 2);
        assert!(seen[0].contains(r#""q":"is:pr author:@me is:closed""#));
    }

    #[test]
    fn a_since_narrows_the_search_of_ended_prs() {
        let page = json!({"data": {"search": {"pageInfo": {"hasNextPage": false}, "nodes": []}}});
        let s = testkit::Sandbox::answering(
            &json!([{"args": ["api", "graphql"], "stdout": page.to_string()}]),
        );
        let github = GhCli::find().expect("the fake gh");
        github
            .my_ended("git.x.com", Some("2026-11-15T12:00:00Z".into()))
            .unwrap();
        let seen = s.github_seen();
        assert!(
            seen[0].contains(r#""q":"is:pr author:@me is:closed closed:>=2026-11-15T12:00:00Z""#),
            "{seen:?}"
        );
    }

    #[test]
    fn an_account_is_asked_by_host() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET user/repos", "body": [{"full_name": "acme/orders", "private": true, "archived": false}]},
            {"call": "GET user", "body": {"login": "me"}},
            {"call": "GET repos/acme/orders", "status": 404, "body": {"message": "Not Found"}},
            {"call": "GET repos/acme/away", "drop": true}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(github.login("git.x.com"), Ok("me".parse().unwrap()));
        let refused = github
            .unreadable("git.x.com", &"acme/orders".parse().unwrap())
            .expect("a no");
        assert_eq!(refused.why, "Not Found (HTTP 404)");
        assert_eq!(refused.reach, Reach::Answered);
        let away = github
            .unreadable("git.x.com", &"acme/away".parse().unwrap())
            .expect("no answer");
        assert_eq!(away.reach, Reach::Offline);
        assert_eq!(
            github.visible("git.x.com").unwrap(),
            [VisibleRepo {
                repo: "acme/orders".into(),
                private: true,
            }]
        );
        assert_eq!(s.github_seen()[0], "GET user");
    }

    #[test]
    fn a_note_is_a_comment_with_the_footer_on_it() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api"], "stdout": "7001\n"}]));
        let github = GhCli::find().expect("the fake gh");
        let wrote = github.note(&repo(), prw_types::PrNumber::new(167), "the words");
        assert_eq!(wrote, Wrote::Done("7001".into()));
        let call = s.gh_seen().remove(0);
        assert!(
            call.starts_with(
                "api repos/acme/orders/issues/167/comments --jq .id -f body=the words"
            ),
            "{call}"
        );
        assert!(
            call.len()
                > "api repos/acme/orders/issues/167/comments --jq .id -f body=the words".len()
        );
    }

    #[test]
    fn an_inline_edit_is_one_patch_with_the_footer_on_it_once() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api"], "stdout": "{}"}]));
        let github = GhCli::find().expect("the fake gh");
        let wrote = github.edit_inline(&repo(), "17375", "Rename this.");
        assert!(matches!(wrote, Wrote::Done(_)));
        let calls = s.gh_seen();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert!(
            calls[0].starts_with(
                "api repos/acme/orders/pulls/comments/17375 -X PATCH -f body=Rename this."
            ),
            "{}",
            calls[0]
        );
        assert_eq!(
            calls[0].matches("🤖 Written by AI.").count(),
            1,
            "{}",
            calls[0]
        );
    }

    #[test]
    fn your_teams_are_read_over_every_page() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET user/teams?per_page=100&page=2", "body": [{"slug": "ops"}]},
            {
                "call": "GET user/teams?per_page=100",
                "headers": {"Link": "</user/teams?per_page=100&page=2>; rel=\"next\""},
                "body": [{"slug": "core"}]
            }
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let teams = host.my_teams(&repo()).expect("the teams");
        assert_eq!(teams, ["core", "ops"]);
        assert_eq!(
            s.github_seen(),
            [
                "GET user/teams?per_page=100",
                "GET user/teams?per_page=100&page=2"
            ]
        );
    }

    #[test]
    fn the_reviews_and_comments_of_a_pr_are_one_graphql_read() {
        let nodes = json!({"data": {"repository": {"pullRequest": {
        "reviews": {"nodes": [{"id": "R1"}]}, "comments": {"nodes": []}}}}});
        let s = testkit::Sandbox::answering(
            &json!([{"args": ["api", "graphql"], "stdout": nodes.to_string()}]),
        );
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let found = host
            .posted(&repo(), prw_types::PrNumber::new(167))
            .expect("the nodes");
        assert_eq!(found.reviews[0].node, "R1");
        assert!(s.github_seen()[0].contains(r#""number":167"#));
    }

    #[test]
    fn a_refusal_that_is_not_already_stays_a_refusal() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "status": 403, "body": {"message": "forbidden"}},
            {"call": "GET repos/acme/orders/pulls/167", "status": 403, "body": {"message": "forbidden"}},
            {"args": ["api"], "stderr": "HTTP 403: forbidden", "code": 1}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert!(matches!(
            github.dismiss(&repo(), prw_types::PrNumber::new(167), "55", "released"),
            Wrote::Refused(_)
        ));
        assert!(matches!(
            github.delete_comment(&repo(), "9"),
            Wrote::Refused(_)
        ));
    }
}

mod github_owner_reviews {
    use std::time::Duration;

    use prw_adapters::github::GhCli;
    use prw_core::githost::GitHost;
    use prw_core::githost::{Inline, PrState, ReviewEvent, Standing, Wrote};
    use prw_core::releasefeed::ReleaseFeed;
    use prw_core::HostError;
    use prw_types::prkey::PrNumber;
    use serde_json::{json, Value};

    use crate::github::github_owner::{again, facts, listed, repo};

    fn threads(mut nodes: Vec<Value>) -> String {
        for node in &mut nodes {
            let fields = node.as_object_mut().expect("a thread");
            for name in ["resolvedBy", "line"] {
                fields.entry(name).or_insert(Value::Null);
            }
            let comments = node["comments"]["nodes"].as_array_mut().expect("comments");
            for comment in comments.iter_mut() {
                let fields = comment.as_object_mut().expect("a comment");
                fields.entry("url").or_insert_with(|| "".into());
            }
            let count = comments.len();
            node["comments"]["totalCount"] = count.into();
        }
        json!({"data": {"repository": {"pullRequest": {"reviewThreads":
            {"totalCount": nodes.len(), "nodes": nodes}}}}})
        .to_string()
    }

    #[test]
    fn the_facts_of_a_pr_are_one_rest_read() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167", "body": facts("open", "abcdef0")}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let facts = host
            .facts(&repo(), prw_types::PrNumber::new(167))
            .expect("the facts");
        assert!(facts.open);
        assert_eq!(
            (
                facts.head.as_str(),
                facts.author.as_str(),
                facts.base.as_str()
            ),
            ("abcdef0", "ann", "main")
        );
        assert_eq!(s.github_seen(), ["GET repos/acme/orders/pulls/167"]);
    }

    #[test]
    fn a_review_is_one_post_of_json_on_stdin_that_answers_its_id() {
        let s = testkit::Sandbox::answering(&json!([{"args": ["api"], "stdout": "55\n"}]));
        let github = GhCli::find().expect("the fake gh");
        let inline = [Inline {
            path: "a.rs".into(),
            line: 4,
            body: "why".into(),
        }];
        let wrote = github.review(
            &repo(),
            prw_types::PrNumber::new(167),
            ReviewEvent::RequestChanges,
            &"abcdef0".parse().unwrap(),
            "words",
            &inline,
        );
        assert_eq!(wrote, Wrote::Done("55".into()));
        let call = s.gh_seen().remove(0);
        assert!(
            call.starts_with("api repos/acme/orders/pulls/167/reviews --jq .id --input -"),
            "{call}"
        );
        for part in [
            "event=REQUEST_CHANGES",
            "commit_id=abcdef0",
            "comments[0][path]=a.rs",
        ] {
            assert!(call.contains(part), "{part} in {call}");
        }
    }

    #[test]
    fn a_review_of_ours_is_edited_and_stands_as_github_shows_it() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "body": {"state": "DISMISSED"}},
            {"call": "GET repos/acme/orders/pulls/167/reviews/56", "status": 404, "body": {"message": "Not Found"}},
            {"args": ["api"], "stdout": "{}"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let repo = repo();
        assert!(matches!(
            github.edit_review(&repo, prw_types::PrNumber::new(167), "57", "new"),
            Wrote::Done(_)
        ));
        assert_eq!(
            host.standing(&repo, prw_types::PrNumber::new(167), "55")
                .unwrap(),
            Standing::Dismissed
        );
        assert_eq!(
            host.standing(&repo, prw_types::PrNumber::new(167), "56")
                .unwrap(),
            Standing::Gone
        );
        let calls = s.gh_seen();
        assert!(
            calls[0].starts_with("api repos/acme/orders/pulls/167/reviews/57 -X PUT -f body=new"),
            "{}",
            calls[0]
        );
        assert_eq!(
            s.github_seen()[0],
            "GET repos/acme/orders/pulls/167/reviews/55"
        );
    }

    #[test]
    fn a_dismissal_of_a_dismissed_review_is_already() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "status": 422, "body": {"message": "Can not dismiss a dismissed pull request review"}},
            {"call": "GET repos/acme/orders/pulls/167", "status": 422, "body": {"message": "err"}},
            {"args": ["api"], "stderr": "Can not dismiss a dismissed pull request review", "code": 1}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let wrote = github.dismiss(&repo(), prw_types::PrNumber::new(167), "55", "released");
        assert_eq!(wrote, Wrote::Already);
        assert_eq!(
            s.github_seen(),
            [
                "GET repos/acme/orders/pulls/167/reviews/55",
                "GET repos/acme/orders/pulls/167"
            ]
        );
        assert_eq!(
            s.gh_seen(),
            ["api repos/acme/orders/pulls/167/reviews/55/dismissals -X PUT -f event=DISMISS -f message=released"]
        );
    }

    #[test]
    fn a_comment_gone_already_is_already_deleted() {
        let s = testkit::Sandbox::answering(&json!([
            {"args": ["api"], "stderr": "HTTP 404: Not Found", "code": 1}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(github.delete_comment(&repo(), "9"), Wrote::Already);
        assert_eq!(
            s.gh_seen(),
            ["api repos/acme/orders/issues/comments/9 -X DELETE"]
        );
    }

    #[test]
    fn a_summary_asks_its_fields_and_a_detail_more() {
        let s = testkit::Sandbox::answering(&json!([again(&json!({"state": "OPEN"}))]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let number = PrNumber::new(167);
        assert_eq!(
            host.summary(&repo(), number).expect("the summary").state,
            "OPEN"
        );
        assert_eq!(
            host.detail(&repo(), number)
                .expect("the detail")
                .summary
                .state,
            "OPEN"
        );
        let seen = s.github_seen();
        assert_eq!(seen.len(), 2);
        assert!(!seen[0].contains("headRefName files("), "{}", seen[0]);
        assert!(seen[1].contains("title headRefName files("), "{}", seen[1]);
    }

    #[test]
    fn a_detail_asks_the_newest_comments_and_reviews() {
        let s = testkit::Sandbox::answering(&json!([again(&json!({"state": "OPEN"}))]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        host.detail(&repo(), PrNumber::new(167))
            .expect("the detail");
        let seen = s.github_seen();
        assert!(seen[0].contains("comments(last: 100)"), "{}", seen[0]);
        assert!(seen[0].contains("reviews(last: 100)"), "{}", seen[0]);
    }

    #[test]
    fn the_reviews_and_how_two_heads_stand_are_rest_reads() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/compare/aaaaaaa...bbbbbbb?per_page=1", "body": {"status": "ahead"}},
            {"call": "GET repos/acme/orders/pulls/167/reviews?per_page=100", "body": [{"id": 1}]}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let repo = repo();
        assert_eq!(
            host.compare(
                &repo,
                prw_types::PrNumber::new(167),
                &"aaaaaaa".parse().unwrap(),
                &"bbbbbbb".parse().unwrap(),
            )
            .unwrap(),
            "ahead"
        );
        assert_eq!(
            host.reviews(&repo, prw_types::PrNumber::new(167))
                .expect("the reviews"),
            [prw_core::githost::HostReview {
                id: 1,
                ..prw_core::githost::HostReview::default()
            }]
        );
        assert_eq!(
            s.github_seen(),
            [
                "GET repos/acme/orders/compare/aaaaaaa...bbbbbbb?per_page=1",
                "GET repos/acme/orders/pulls/167/reviews?per_page=100"
            ]
        );
    }

    #[test]
    fn the_threads_are_one_graphql_read_and_a_thread_resolves_by_its_node() {
        let nodes = threads(vec![json!(
        {"id": "T1", "isResolved": true, "isOutdated": false, "path": "a.rs", "line": 3,
         "resolvedBy": {"login": "ann"},
         "comments": {"nodes": [{"author": {"login": "bob"}, "body": "first\nsecond"}]}})]);
        let s = testkit::Sandbox::answering(&json!([
            {"args": ["api", "graphql", "-f", "query=mutation"], "stdout": "{}"},
            {"args": ["api", "graphql"], "stdout": nodes}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let threads = host
            .threads(&repo(), prw_types::PrNumber::new(167))
            .expect("the threads");
        assert_eq!(
            threads[0]
                .resolved_by
                .as_ref()
                .map(prw_types::GitLogin::as_str),
            Some("ann")
        );
        assert_eq!(threads[0].place, "a.rs:3");
        assert_eq!(
            threads[0].comments,
            [("bob".to_string(), "first".to_string())]
        );
        assert!(matches!(github.resolve(&repo(), "T1"), Wrote::Done(_)));
        let read = s.github_seen();
        assert!(read[0].contains(r#""number":167"#), "{}", read[0]);
        let calls = s.gh_seen();
        assert!(calls[0].contains("resolveReviewThread") && calls[0].ends_with("-f id=T1"));
    }

    #[test]
    fn a_review_is_folded_by_its_node_id() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "body": {"node_id": "PRR_1"}},
            {"args": ["api", "graphql"], "stdout": "{}"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        github
            .hide_review(&repo(), prw_types::PrNumber::new(167), "55")
            .landed()
            .unwrap();
        assert_eq!(
            s.github_seen(),
            ["GET repos/acme/orders/pulls/167/reviews/55"]
        );
        let calls = s.gh_seen();
        assert!(calls[0].contains("minimizeComment") && calls[0].ends_with("-f id=PRR_1"));
    }

    #[test]
    fn a_prs_state_is_parsed_once() {
        let merged = json!({"state": "MERGED", "mergeCommit": {"oid": "1a2b3c4d"}});
        let s = testkit::Sandbox::answering(&json!([again(&merged)]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        assert_eq!(
            host.state(&repo(), prw_types::PrNumber::new(167)),
            PrState::Merged {
                sha: "1a2b3c4d".into()
            }
        );
        let seen = s.github_seen();
        assert_eq!(seen.len(), 1);
        assert!(seen[0].contains("state mergeCommit { oid }"), "{}", seen[0]);
    }

    #[test]
    fn a_prs_state_is_unknown_when_github_does_not_answer() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "status": 502, "body": {"message": "boom"}}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        assert_eq!(
            host.state(&repo(), prw_types::PrNumber::new(167)),
            PrState::Unknown
        );
    }

    #[test]
    fn a_prs_fields_diff_files_and_inline_comments_are_reads() {
        let s = testkit::Sandbox::answering(&json!([
            again(&json!({"title": "T"})),
            {"call": "GET repos/acme/orders/pulls/167/files", "body": [{"filename": "a.rs"}, {"filename": "README.md"}]},
            {"call": "GET repos/acme/orders/pulls/167/comments", "body": [{"path": "a.rs"}]},
            {"call": "GET repos/acme/orders/pulls/167", "has": ["accept: application/vnd.github.v3.diff"], "body": "+a\n"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let repo = repo();
        assert_eq!(
            host.detail(&repo, prw_types::PrNumber::new(167))
                .expect("the fields")
                .title,
            "T"
        );
        assert_eq!(
            host.diff(&repo, prw_types::PrNumber::new(167)).unwrap(),
            "+a\n"
        );
        assert_eq!(
            host.files(&repo, prw_types::PrNumber::new(167)).unwrap(),
            vec!["a.rs".to_string(), "README.md".to_string()]
        );
        assert_eq!(
            host.line_comments(&repo, prw_types::PrNumber::new(167))
                .expect("the comments"),
            [prw_core::githost::LineComment {
                path: "a.rs".into(),
                ..prw_core::githost::LineComment::default()
            }]
        );
        let seen = s.github_seen();
        assert_eq!(seen.len(), 4);
        assert_eq!(seen[1], "GET repos/acme/orders/pulls/167");
        assert_eq!(seen[2], "GET repos/acme/orders/pulls/167/files");
        assert_eq!(seen[3], "GET repos/acme/orders/pulls/167/comments");
        assert_eq!(s.gh_seen(), Vec::<String>::new());
    }

    #[test]
    fn the_prs_of_a_repo_are_listed_and_searched_by_branch_and_by_code() {
        let s = testkit::Sandbox::answering(&json!([
            listed(&json!([{"number": 6, "url": "https://x/pull/6"}]), &["head=PRJ-1"]),
            listed(&json!([{"number": 5}]), &[]),
            {"call": "GET search/code?q=Name%20repo%3Aacme%2Forders&per_page=1", "body": {"total_count": 1}}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(github.open_prs(&repo()).expect("the list").len(), 1);
        assert_eq!(
            github.open_pr_on(&repo(), "PRJ-1").unwrap(),
            Some("https://x/pull/6".to_string())
        );
        assert!(github.code_holds(&repo(), "Name").unwrap());
        let lists = s.github_seen();
        assert!(lists[0].contains("first: 100"), "{}", lists[0]);
        assert!(lists[1].contains("first: 1,"), "{}", lists[1]);
        assert!(lists[2].starts_with("GET search/code?q="), "{}", lists[2]);
    }

    #[test]
    fn a_jobs_log_is_read_with_its_colour_codes_allowed_and_kept() {
        let log = "one\n\x1b[31mtwo\x1b[0m\n";
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/actions/jobs/671598/logs", "status": 302, "headers": {"Location": "/logs/671598"}, "body": ""},
            {"call": "GET logs/671598", "body": log}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        assert_eq!(host.job_log(&repo(), "671598").expect("the log"), log);
        assert_eq!(
            s.github_seen(),
            [
                "GET repos/acme/orders/actions/jobs/671598/logs",
                "GET logs/671598"
            ]
        );
    }

    #[test]
    fn the_open_prs_a_batch_a_base_tip_and_a_compare_are_one_read_each() {
        let tip = json!({"data": {"repository": {"b0": {"target": {"oid": "aaaa1111234"}}}}});
        let s = testkit::Sandbox::answering(&json!([
            {"args": ["api", "graphql"], "has": ["ref(qualifiedName"], "stdout": tip.to_string()},
            {"args": ["api", "graphql"], "stdout": prs(&[("pr7", pr(7))]).to_string()},
            {"call": "GET repos/acme/orders/compare/t1...h1?per_page=1", "body": {"behind_by": 3, "merge_base_commit": {"sha": "abcdef1234"}}},
            {"call": "GET repos/acme/orders/pulls?state=open&per_page=100", "body": [{"number": 7}]}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let left = Duration::from_secs(30);
        assert_eq!(
            host.open_numbers(&repo(), left).expect("the numbers"),
            [PrNumber::new(7)]
        );
        host.prs(&repo(), &[PrNumber::new(7)], left)
            .expect("the batch");
        host.branch_tips(&repo(), &["main".into()], left)
            .expect("the tip");
        host.behind(&repo(), "t1", "h1", left).expect("the compare");
        assert_eq!(s.gh_seen(), Vec::<String>::new());
        let asked = s.github_seen();
        assert_eq!(asked.len(), 4, "{asked:?}");
        assert_eq!(
            asked[0],
            "GET repos/acme/orders/pulls?state=open&per_page=100"
        );
        assert!(
            asked[1].contains("pr7: pullRequest(number: 7)")
                && asked[1].contains(r#""name":"orders""#),
            "{}",
            asked[1]
        );
        assert!(
            asked[2].contains("b0: ref(qualifiedName: $b0)")
                && asked[2].contains(r#""b0":"refs/heads/main""#),
            "{}",
            asked[2]
        );
        assert_eq!(asked[3], "GET repos/acme/orders/compare/t1...h1?per_page=1");
    }

    fn pr(number: u64) -> Value {
        let mut node = testkit::Whole::pr();
        node["number"] = json!(number);
        node
    }

    fn prs(nodes: &[(&str, Value)]) -> Value {
        let mut repository = serde_json::Map::new();
        repository.insert("defaultBranchRef".into(), json!({"name": "main"}));
        for (alias, node) in nodes {
            repository.insert((*alias).into(), node.clone());
        }
        json!({"data": {"repository": repository}})
    }

    #[test]
    fn twenty_five_prs_take_three_calls() {
        let s = testkit::Sandbox::answering(&json!([
            {"args": ["api", "graphql"], "stdout": prs(&[]).to_string()},
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let numbers: Vec<PrNumber> = (1..=25).map(PrNumber::new).collect();
        let batch = host
            .prs(&repo(), &numbers, Duration::from_secs(30))
            .expect("the batch");
        assert_eq!(batch.prs.len(), 25);
        let seen = s.github_seen();
        assert_eq!(seen.len(), 3, "{seen:?}");
        assert!(
            seen[0].contains("pr1:") && seen[0].contains("pr10:") && !seen[0].contains("pr11:"),
            "{}",
            seen[0]
        );
    }

    #[test]
    fn the_tips_of_twelve_branches_take_one_call() {
        let names: Vec<String> = (0..12).map(|at| format!("release/{at}")).collect();
        let shas: Vec<String> = (0..12).map(|at| format!("aaaa111{at:04}")).collect();
        let refs: serde_json::Map<String, Value> = shas
            .iter()
            .enumerate()
            .map(|(at, sha)| (format!("b{at}"), json!({"target": {"oid": sha}})))
            .collect();
        let answer = json!({"data": {"repository": refs}});
        let s = testkit::Sandbox::answering(&json!([
            {"args": ["api", "graphql"], "stdout": answer.to_string()},
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let tips = host
            .branch_tips(&repo(), &names, Duration::from_secs(30))
            .expect("the tips");
        let read: Vec<(String, String)> = tips
            .into_iter()
            .map(|tip| {
                let sha = tip.result.expect("a tip").expect("a sha");
                (tip.key, sha.to_string())
            })
            .collect();
        let wanted: Vec<(String, String)> = names.into_iter().zip(shas).collect();
        assert_eq!(read, wanted);
        assert_eq!(s.github_seen().len(), 1);
    }

    #[test]
    fn an_unknown_pr_is_none_and_one_failed_pr_keeps_the_others() {
        let mut headless = pr(9);
        headless
            .as_object_mut()
            .expect("a node")
            .remove("headRefOid");
        let answer = prs(&[("pr7", pr(7)), ("pr8", Value::Null), ("pr9", headless)]);
        let _s = testkit::Sandbox::answering(&json!([
            {"args": ["api", "graphql"], "stdout": answer.to_string()},
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        let numbers = [PrNumber::new(7), PrNumber::new(8), PrNumber::new(9)];
        let batch = host
            .prs(&repo(), &numbers, Duration::from_secs(30))
            .expect("the batch");
        let read: Vec<&str> = batch
            .prs
            .iter()
            .map(|pr| match &pr.result {
                Ok(Some(_)) => "whole",
                Ok(None) => "none",
                Err(HostError::Garbled { .. }) => "cut",
                Err(_) => "failed",
            })
            .collect();
        assert_eq!(read, ["whole", "none", "cut"]);
    }

    #[test]
    fn the_check_runs_of_a_commit_are_one_read_of_its_runs() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/commits/main/check-runs?per_page=100", "body": {"check_runs": []}}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let host: &dyn prw_core::githost::GitHost = &github;
        assert_eq!(
            host.check_runs(&repo(), "main").expect("the runs"),
            Vec::<prw_core::githost::CheckRun>::new()
        );
        assert_eq!(
            s.github_seen(),
            ["GET repos/acme/orders/commits/main/check-runs?per_page=100"]
        );
    }

    #[test]
    fn the_quick_login_and_repo_read_ask_the_api() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET user", "body": {"login": "me"}},
            {"call": "GET repos/acme/orders", "body": {"full_name": "acme/orders"}}
        ]));
        let github = GhCli::find().expect("the fake gh");
        assert_eq!(
            github
                .quick_login("github.com")
                .expect("the login")
                .as_ref()
                .map(prw_types::GitLogin::as_str),
            Some("me")
        );
        github
            .quick_repo("github.com", &"acme/orders".parse().unwrap())
            .expect("the repo");
        assert_eq!(s.github_seen(), ["GET user", "GET repos/acme/orders"]);
        assert_eq!(s.gh_seen(), Vec::<String>::new());
    }

    #[test]
    fn the_releases_of_a_repo_are_one_page_and_its_latest_one_read() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/releases?per_page=30", "body": "[]"},
            {"call": "GET repos/acme/orders/releases/latest", "body": "{}"}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let feed: &dyn ReleaseFeed = &github;
        assert_eq!(
            feed.list("github.com", &"acme/orders".parse().unwrap())
                .expect("the list"),
            "[]"
        );
        feed.latest("github.com", &"acme/orders".parse().unwrap())
            .expect("the latest");
        assert_eq!(
            s.github_seen(),
            [
                "GET repos/acme/orders/releases?per_page=30",
                "GET repos/acme/orders/releases/latest"
            ]
        );
    }

    #[test]
    fn a_conditional_read_of_the_releases_gives_the_etag_and_the_body() {
        let s = testkit::Sandbox::answering(&json!([{
            "call": "GET repos/acme/orders/releases?per_page=30",
            "has": ["if-none-match: W/\"v1\""],
            "headers": {"Etag": "W/\"v2\""},
            "body": "[]"
        }]));
        let github = GhCli::find().expect("the fake gh");
        let feed: &dyn ReleaseFeed = &github;
        let (etag, body) = feed
            .list_since(
                "github.com",
                &"acme/orders".parse().unwrap(),
                Some("W/\"v1\"".into()),
            )
            .expect("the list");
        assert_eq!((etag.as_deref(), body.as_str()), (Some("W/\"v2\""), "[]"));
        assert_eq!(
            s.github_seen(),
            ["GET repos/acme/orders/releases?per_page=30"]
        );
    }

    #[test]
    fn a_release_list_that_did_not_change_is_not_modified() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/releases?per_page=30", "status": 304, "body": ""}
        ]));
        let github = GhCli::find().expect("the fake gh");
        let feed: &dyn ReleaseFeed = &github;
        assert!(matches!(
            feed.list_since("github.com", &"acme/orders".parse().unwrap(), None),
            Err(prw_core::HostError::NotModified(_))
        ));
    }

    #[test]
    fn a_download_from_another_host_names_it_in_the_repo_and_has_no_hostname_flag() {
        let s =
            testkit::Sandbox::answering(&json!([{"args": ["release", "download"], "stdout": ""}]));
        let github = GhCli::find().expect("the fake gh");
        let feed: &dyn ReleaseFeed = &github;
        feed.download(
            "git.example.com",
            &"acme/pr-watch".parse().unwrap(),
            "v1.1.0",
            "PR-Watch-v1.1.0.zip",
            std::path::Path::new("work"),
        )
        .expect("the download");
        assert_eq!(
            s.gh_seen(),
            ["release download v1.1.0 -R git.example.com/acme/pr-watch -p PR-Watch-v1.1.0.zip -D work --clobber"]
        );
    }

    #[test]
    fn a_conditional_read_of_a_file_asks_for_its_raw_text_and_sends_the_etag_kept() {
        let s = testkit::Sandbox::answering(&json!([{
            "call": "GET repos/acme/deploys/contents/shop/dev.yaml",
            "has": ["accept: application/vnd.github.raw", "if-none-match: \"f1\""],
            "headers": {"Etag": "\"f2\""},
            "body": "tag: v7\n"
        }]));
        let github = GhCli::find().expect("the fake gh");
        let (etag, body) = github
            .file_since(
                "github.com",
                &"acme/deploys".parse().unwrap(),
                "shop/dev.yaml",
                Some("\"f1\"".into()),
            )
            .expect("the file");
        assert_eq!(
            (etag.as_deref(), body.as_str()),
            (Some("\"f2\""), "tag: v7\n")
        );
        assert_eq!(
            s.github_seen(),
            ["GET repos/acme/deploys/contents/shop/dev.yaml"]
        );
    }
}
