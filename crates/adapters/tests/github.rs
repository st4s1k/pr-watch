pub(crate) mod github_owner {
    use prw_adapters::github::GithubApi;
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
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}
        ]));
        let github = GithubApi::new();
        let wrote = github.comment(&repo(), prw_types::PrNumber::new(167), "the words");
        assert_eq!(wrote, Wrote::Done("7001".into()));
        assert_eq!(
            s.github_seen(),
            [r#"POST repos/acme/orders/issues/167/comments {"body":"the words"}"#]
        );
    }

    #[test]
    fn a_gh_call_writes_one_span() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}
        ]));
        let github = GithubApi::new();
        let state = prw_types::statedir::StateDir::new(s.state());
        let (wrote, lines) = prw_core::spans::Spans::caught(&state, || {
            github.comment(&repo(), prw_types::PrNumber::new(167), "the words")
        });
        assert_eq!(wrote, Wrote::Done("7001".into()), "{lines:?}");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["span"], "github.call");
        assert_eq!(lines[0]["what"], "POST comments");
        assert_eq!(lines[0]["ok"], true);
    }

    #[test]
    fn a_reply_in_a_thread_is_one_graphql_mutation_with_the_footer() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "body": {}}
        ]));
        let github = GithubApi::new();
        assert!(matches!(
            github.reply(&repo(), prw_types::PrNumber::new(167), "PRRT_1", "agreed"),
            Wrote::Done(_)
        ));
        let call = s.github_seen().remove(0);
        assert!(call.contains("addPullRequestReviewThreadReply"), "{call}");
        assert!(call.contains(r#""thread":"PRRT_1""#), "{call}");
        assert!(call.contains(r#""body":"agreed"#), "{call}");
    }

    #[test]
    fn a_base_change_is_one_pr_edit() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "PATCH repos/acme/orders/pulls/168", "body": {}}
        ]));
        let github = GithubApi::new();
        assert!(matches!(
            github.set_base(&repo(), prw_types::PrNumber::new(168), "main"),
            Wrote::Done(_)
        ));
        assert_eq!(
            s.github_seen(),
            [r#"PATCH repos/acme/orders/pulls/168 {"base":"main"}"#]
        );
    }

    #[test]
    fn an_edit_is_one_pr_edit_with_only_the_flags_named() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "PATCH repos/acme/orders/pulls/168", "body": {}}
        ]));
        let body_file = s.root().join("body.md");
        std::fs::write(&body_file, "from file\n").expect("body file");
        let github = GithubApi::new();
        let edit = Edit {
            title: Some("ORD-5 New".into()),
            body_file: Some(body_file.to_string_lossy().into_owned()),
            ..Edit::default()
        };
        assert!(matches!(
            github.edit(&repo(), prw_types::PrNumber::new(168), &edit),
            Wrote::Done(_)
        ));
        assert_eq!(
            s.github_seen(),
            [r#"PATCH repos/acme/orders/pulls/168 {"body":"from file\n","title":"ORD-5 New"}"#]
        );
    }

    #[test]
    fn a_fold_is_one_graphql_mutation_on_the_node() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "body": {}}
        ]));
        let github = GithubApi::new();
        assert!(matches!(github.minimize(&repo(), "IC_9"), Wrote::Done(_)));
        let call = s.github_seen().remove(0);
        assert!(
            call.contains("minimizeComment") && call.contains(r#""id":"IC_9""#),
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
        let github = GithubApi::new();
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
        let github = GithubApi::new();
        let found = github.merged_under(&repo(), "feature/x", "main");
        assert_eq!(
            found.unwrap(),
            Some((prw_types::PrNumber::new(160), "abcdef0".parse().unwrap()))
        );
        assert_eq!(s.github_seen().len(), 1);
    }

    #[test]
    fn a_merged_pr_of_yours_is_found_when_github_writes_your_login_in_another_case() {
        let nodes = json!([{"number": 160, "state": "MERGED", "baseRefName": "main", "headRefOid": "abcdef0",
        "author": {"login": "Me"}, "isCrossRepository": false}]);
        let _s = testkit::Sandbox::answering(&json!([listed(&nodes, &[])]));
        let github = GithubApi::new();
        assert_eq!(
            github.merged_under(&repo(), "feature/x", "main").unwrap(),
            Some((prw_types::PrNumber::new(160), "abcdef0".parse().unwrap()))
        );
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
        let github = GithubApi::new();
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
            let github = GithubApi::new();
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
        let github = GithubApi::new();
        assert_eq!(
            github.open_pr_on(&repo(), "PRJ-1").unwrap(),
            Some("https://x/pull/9".to_string())
        );
        assert_eq!(github.open_prs(&repo()).expect("the list").len(), 1);
    }

    #[test]
    fn githubs_no_is_a_refusal() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/issues/167/comments", "status": 422, "body": {"message": "Validation Failed"}}
        ]));
        let github = GithubApi::new();
        assert!(matches!(
            github.comment(&repo(), prw_types::PrNumber::new(167), "x"),
            Wrote::Refused(_)
        ));
    }

    #[test]
    fn a_gh_that_is_killed_may_have_landed() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/issues/167/comments", "sleep_ms": 5000}
        ]));
        std::env::set_var("PRW_GITHUB_LIMIT_MS", "300");
        let github = GithubApi::new();
        assert!(matches!(
            github.comment(&repo(), prw_types::PrNumber::new(167), "x"),
            Wrote::Unsure(_)
        ));
    }

    #[test]
    fn a_dropped_write_may_have_landed() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/issues/167/comments", "drop": true}
        ]));
        let github = GithubApi::new();
        assert!(matches!(
            github.comment(&repo(), prw_types::PrNumber::new(167), "x"),
            Wrote::Unsure(_)
        ));
    }

    #[test]
    fn a_refused_connection_never_left_this_mac() {
        let _s = testkit::Sandbox::answering(&json!([]));
        std::env::set_var("PRW_GITHUB_API", "http://127.0.0.1:1");
        let github = GithubApi::new();
        assert!(matches!(
            github.comment(&repo(), prw_types::PrNumber::new(167), "x"),
            Wrote::Unreached(_)
        ));
    }
}

mod github_owner_first {
    use prw_adapters::github::GithubApi;
    use prw_core::githost::GitHost;
    use prw_core::githost::{Why, Wrote};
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
        s.github_seen()
            .iter()
            .filter(|call| {
                call.starts_with("POST repos/")
                    || call.starts_with("PUT repos/")
                    || call.starts_with("PATCH repos/")
                    || call.starts_with("DELETE repos/")
                    || (call.starts_with("POST graphql") && call.contains("mutation"))
            })
            .count()
    }

    #[test]
    fn a_note_on_a_merged_pr_is_not_posted() {
        let s = testkit::Sandbox::answering(&json!([view(
            &json!({"state": "MERGED", "mergeCommit": {"oid": "m167"}})
        )]));
        let github = GithubApi::new();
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
        let github = GithubApi::new();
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
            {"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}
        ]));
        let github = GithubApi::new();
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
            {"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7002}}
        ]));
        let github = GithubApi::new();
        assert!(matches!(
            github.comment_once(&repo(), prw_types::PrNumber::new(167), NOTE),
            Wrote::Done(_)
        ));
        assert_eq!(posts(&s), 1);
    }

    fn asked(fields: &serde_json::Value) -> Wrote {
        let post =
            json!({"call": "POST repos/acme/orders/pulls/167/requested_reviewers", "body": {}});
        let _s = testkit::Sandbox::answering(&json!([view(fields), post]));
        GithubApi::new().request_reviewers(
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
            {"call": "PUT repos/acme/orders/pulls/167/reviews/55/dismissals", "body": {}}
        ]));
        let github = GithubApi::new();
        let wrote = github.dismiss(&repo(), prw_types::PrNumber::new(167), "55", "released");
        (wrote, s.github_seen())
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
            {"call": "PUT repos/acme/orders/pulls/167/reviews/55/dismissals", "body": {}}
        ]));
        let github = GithubApi::new();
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
        assert!(s
            .github_seen()
            .iter()
            .all(|call| !call.contains("dismissals")));
    }

    fn repo_without_a_login() -> prw_types::settings::Repo {
        prw_types::settings::Repo { me: None, ..repo() }
    }

    #[test]
    fn a_note_is_not_posted_while_your_login_is_not_known() {
        let s = testkit::Sandbox::answering(&json!([
            view(&json!({"state": "OPEN"})),
            comments("me", NOTE),
            {"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}
        ]));
        let github = GithubApi::new();
        let wrote =
            github.comment_once(&repo_without_a_login(), prw_types::PrNumber::new(167), NOTE);
        assert_eq!(posts(&s), 0);
        assert_eq!(
            wrote,
            Wrote::Unreached(Why("your login is not known".into()))
        );
    }

    #[test]
    fn an_approval_is_not_sent_while_your_login_is_not_known() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews?per_page=100",
                "body": [{"user": {"login": "me"}, "state": "APPROVED", "commit_id": "abcdef0"}]},
            {"call": "GET repos/acme/orders/pulls/167", "body": facts("open", "abcdef0")},
            {"call": "POST repos/acme/orders/pulls/167/reviews", "body": {"id": 81}}
        ]));
        let github = GithubApi::new();
        let wrote = github.approve(
            &repo_without_a_login(),
            prw_types::PrNumber::new(167),
            &"abcdef0".parse().unwrap(),
        );
        assert_eq!(posts(&s), 0);
        assert_eq!(
            wrote,
            Wrote::Unreached(Why(
                "your reviews on the PR could not be read: your login is not known".into()
            ))
        );
    }

    fn approved(facts: &str, reviews: &serde_json::Value) -> (Wrote, usize) {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews?per_page=100", "body": reviews},
            {"call": "GET repos/acme/orders/pulls/167", "body": facts},
            {"call": "POST repos/acme/orders/pulls/167/reviews", "body": {"id": 81}}
        ]));
        let github = GithubApi::new();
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

    fn approved_when_answered(answers: &serde_json::Value) -> (Wrote, usize) {
        let s = testkit::Sandbox::answering(answers);
        let github = GithubApi::new();
        let head = "abcdef0".parse().unwrap();
        let wrote = github.approve(&repo(), prw_types::PrNumber::new(167), &head);
        (wrote, posts(&s))
    }

    #[test]
    fn an_approval_is_not_sent_when_github_answers_neither_read() {
        let (wrote, posted) = approved_when_answered(&json!([
            {"call": "POST repos/acme/orders/pulls/167/reviews", "body": {"id": 82}}
        ]));
        assert_eq!(posted, 0);
        assert!(matches!(wrote, Wrote::Unreached(_)), "{wrote:?}");
    }

    #[test]
    fn an_approval_is_not_sent_when_your_reviews_are_not_answered() {
        let (wrote, posted) = approved_when_answered(&json!([
            {"call": "GET repos/acme/orders/pulls/167", "body": facts("open", "abcdef0")},
            {"call": "POST repos/acme/orders/pulls/167/reviews", "body": {"id": 82}}
        ]));
        assert_eq!(posted, 0);
        let Wrote::Unreached(why) = wrote else {
            panic!("{wrote:?}");
        };
        assert!(
            why.0
                .starts_with("your reviews on the PR could not be read: "),
            "{why}"
        );
    }

    #[test]
    fn an_approval_is_not_sent_when_your_reviews_answer_is_garbled() {
        let (wrote, posted) = approved(&facts("open", "abcdef0"), &json!([{"state": 7}]));
        assert_eq!(posted, 0);
        assert!(matches!(wrote, Wrote::Refused(_)), "{wrote:?}");
    }

    #[test]
    fn an_approval_is_sent_when_only_the_facts_are_not_answered() {
        let (wrote, posted) = approved_when_answered(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews?per_page=100", "body": []},
            {"call": "POST repos/acme/orders/pulls/167/reviews", "body": {"id": 82}}
        ]));
        assert_eq!(wrote, Wrote::Done("82".into()));
        assert_eq!(posted, 1);
    }
}

mod github_owner_merge {
    use prw_adapters::github::GithubApi;
    use prw_core::githost::GitHost;
    use prw_core::githost::{MergeMethod, Wrote};
    use serde_json::json;

    use crate::github::github_owner::repo;

    #[test]
    fn a_merge_names_its_method_and_the_head_it_read() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "PUT repos/acme/orders/pulls/167/merge", "body": {}}
        ]));
        let github = GithubApi::new();
        let wrote = github.merge(
            &repo(),
            prw_types::PrNumber::new(167),
            MergeMethod::Squash,
            &"a000167".parse().unwrap(),
        );
        assert_eq!(wrote, Wrote::Done("{}".into()));
        assert_eq!(
            s.github_seen(),
            [r#"PUT repos/acme/orders/pulls/167/merge {"merge_method":"squash","sha":"a000167"}"#]
        );
    }

    #[test]
    fn reviewers_are_asked_in_one_post() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/pulls/167/requested_reviewers", "body": {}}
        ]));
        let github = GithubApi::new();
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
        let posts: Vec<String> = s
            .github_seen()
            .into_iter()
            .filter(|call| call.starts_with("POST repos/"))
            .collect();
        assert_eq!(
            posts,
            [
                r#"POST repos/acme/orders/pulls/167/requested_reviewers {"reviewers":["ann"]}"#,
                r#"POST repos/acme/orders/pulls/167/requested_reviewers {"reviewers":["ann","bob"]}"#
            ]
        );
    }

    #[test]
    fn a_request_github_refuses_is_a_refusal_and_one_it_answers_with_a_server_error_is_unsure() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/pulls/167/requested_reviewers", "status": 422, "body": {"message": "not a collaborator"}}
        ]));
        let github = GithubApi::new();
        assert!(matches!(
            github.request_reviewers(
                &repo(),
                prw_types::PrNumber::new(167),
                &["ann".parse().unwrap()]
            ),
            Wrote::Refused(_)
        ));
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/pulls/167/requested_reviewers", "status": 502, "body": {"message": "Bad Gateway"}}
        ]));
        assert!(matches!(
            github.request_reviewers(
                &repo(),
                prw_types::PrNumber::new(167),
                &["ann".parse().unwrap()]
            ),
            Wrote::Unsure(_)
        ));
    }

    #[test]
    fn remove_reviewers_deletes_the_request() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "DELETE repos/acme/orders/pulls/167/requested_reviewers", "body": {}}
        ]));
        let github = GithubApi::new();
        let logins = ["bob".parse().unwrap()];
        assert!(matches!(
            github.remove_reviewers(&repo(), prw_types::PrNumber::new(167), &logins),
            Wrote::Done(_)
        ));
        assert_eq!(
            s.github_seen(),
            [r#"DELETE repos/acme/orders/pulls/167/requested_reviewers {"reviewers":["bob"]}"#]
        );
    }

    #[test]
    fn remove_reviewers_done_when_github_drops_the_login() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "DELETE repos/acme/orders/pulls/167/requested_reviewers",
             "body": {"requested_reviewers": [{"login": "ann"}]}}
        ]));
        let github = GithubApi::new();
        let logins = ["bob".parse().unwrap()];
        assert!(matches!(
            github.remove_reviewers(&repo(), prw_types::PrNumber::new(167), &logins),
            Wrote::Done(_)
        ));
    }

    #[test]
    fn remove_reviewers_refuses_when_github_keeps_the_login() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "DELETE repos/acme/orders/pulls/167/requested_reviewers",
             "body": {"requested_reviewers": [{"login": "Bob"}]}}
        ]));
        let github = GithubApi::new();
        let logins = ["bob".parse().unwrap()];
        let wrote = github.remove_reviewers(&repo(), prw_types::PrNumber::new(167), &logins);
        let Wrote::Refused(why) = wrote else {
            panic!("expected Refused, got {wrote:?}");
        };
        assert!(why.0.contains("bob"), "{why}");
    }

    #[test]
    fn a_failed_run_is_listed_by_its_head_and_run_again_by_its_id() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/actions/runs?head_sha=a000167&status=completed&per_page=100",
             "body": {"workflow_runs": [
                 {"id": 11, "conclusion": "failure"},
                 {"id": 12, "conclusion": "timed_out"},
                 {"id": 13, "conclusion": "cancelled"}
             ]}},
            {"call": "POST repos/acme/orders/actions/runs/11/rerun-failed-jobs", "body": ""}
        ]));
        let github = GithubApi::new();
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
            [
                "GET repos/acme/orders/actions/runs?head_sha=a000167&status=completed&per_page=100",
                "POST repos/acme/orders/actions/runs/11/rerun-failed-jobs"
            ]
        );
    }

    #[test]
    fn merged_reviews_reads_who_reviewed_each_merged_pr() {
        let by = |login: &str| json!({"author": {"login": login}});
        let found = json!({"data": {"search": {"nodes": [
            {"author": {"login": "carl"}, "reviews": {"nodes": [by("bob"), by("ann")]}}
        ]}}});
        let s = testkit::Sandbox::answering(&json!([{"call": "POST graphql", "body": found}]));
        let github = GithubApi::new();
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
    fn merged_reviews_refuses_an_answer_that_is_no_json() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "body": "<html>Sign in</html>"}
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        assert!(matches!(
            host.merged_reviews(&repo(), "2026-10-01"),
            Err(prw_core::HostError::Garbled { .. })
        ));
    }

    #[test]
    fn merged_reviews_of_a_repo_with_no_merged_pr_is_an_empty_list() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "body": {"data": {"search": {"nodes": []}}}}
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        assert!(host
            .merged_reviews(&repo(), "2026-10-01")
            .unwrap()
            .is_empty());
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
        let github = GithubApi::new();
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
        let github = GithubApi::new();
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
        let github = GithubApi::new();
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
    fn open_prs_on_refuses_a_pr_based_on_the_branch_without_a_number() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls?state=open&base=feature%2Fx&per_page=10",
             "body": [{"title": "x"}]},
            {"call": "GET repos/acme/orders/pulls?state=open&head=acme:feature%2Fx&per_page=10",
             "body": []}
        ]));
        assert!(matches!(
            GithubApi::new().open_prs_on(&repo(), "feature/x"),
            Err(prw_core::HostError::Garbled { .. })
        ));
    }

    #[test]
    fn open_prs_on_refuses_a_pr_opened_from_the_branch_without_a_number() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls?state=open&base=feature%2Fx&per_page=10",
             "body": [{"number": 5}]},
            {"call": "GET repos/acme/orders/pulls?state=open&head=acme:feature%2Fx&per_page=10",
             "body": [{"number": 9}, {"title": "x"}]}
        ]));
        assert!(matches!(
            GithubApi::new().open_prs_on(&repo(), "feature/x"),
            Err(prw_core::HostError::Garbled { .. })
        ));
    }

    #[test]
    fn open_prs_on_refuses_a_number_that_is_text() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls?state=open&base=feature%2Fx&per_page=10",
             "body": [{"number": "5"}]},
            {"call": "GET repos/acme/orders/pulls?state=open&head=acme:feature%2Fx&per_page=10",
             "body": []}
        ]));
        assert!(matches!(
            GithubApi::new().open_prs_on(&repo(), "feature/x"),
            Err(prw_core::HostError::Garbled { .. })
        ));
    }

    #[test]
    fn failed_runs_refuses_an_answer_that_is_no_json() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/actions/runs?head_sha=a000167&status=completed&per_page=100",
             "body": "not json"}
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        assert!(matches!(
            host.failed_runs(&repo(), &"a000167".parse().unwrap()),
            Err(prw_core::HostError::Garbled { .. })
        ));
    }

    #[test]
    fn a_branch_is_deleted_and_one_gone_already_is_already() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "DELETE repos/acme/orders/git/refs/heads/feature/x", "body": ""}
        ]));
        let github = GithubApi::new();
        assert_eq!(
            github.delete_branch(&repo(), "feature/x"),
            Wrote::Done(String::new())
        );
        assert_eq!(
            s.github_seen(),
            ["DELETE repos/acme/orders/git/refs/heads/feature/x"]
        );
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "DELETE repos/acme/orders/git/refs/heads/feature/x", "status": 422, "body": {"message": "Reference does not exist"}}
        ]));
        assert_eq!(github.delete_branch(&repo(), "feature/x"), Wrote::Already);
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "DELETE repos/acme/orders/git/refs/heads/feature/x", "status": 403, "body": {"message": "Forbidden"}}
        ]));
        assert!(matches!(
            github.delete_branch(&repo(), "feature/x"),
            Wrote::Refused(_)
        ));
    }
}

mod github_owner_repo {
    use prw_adapters::github::GithubApi;
    use prw_core::githost::GitHost;
    use prw_core::githost::{VisibleRepo, Wrote};
    use prw_core::reach::Reach;
    use serde_json::json;

    use crate::github::github_owner::repo;

    #[test]
    fn a_pr_is_created_as_a_draft_and_answers_its_address() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/pulls", "body": {"html_url": "https://x/pull/9"}}
        ]));
        let body_file = s.root().join("body.md");
        std::fs::write(&body_file, "pr body").expect("body file");
        let github = GithubApi::new();
        let wrote = github.create_pr(&repo(), "PRJ-1", "main", "PRJ-1: title", &body_file, true);
        assert_eq!(wrote, Wrote::Done("https://x/pull/9".into()));
        let ready = github.create_pr(&repo(), "PRJ-1", "main", "PRJ-1: title", &body_file, false);
        assert_eq!(ready, Wrote::Done("https://x/pull/9".into()));
        assert_eq!(
            s.github_seen(),
            [
                r#"POST repos/acme/orders/pulls {"base":"main","body":"pr body","draft":true,"head":"PRJ-1","title":"PRJ-1: title"}"#,
                r#"POST repos/acme/orders/pulls {"base":"main","body":"pr body","draft":false,"head":"PRJ-1","title":"PRJ-1: title"}"#,
            ]
        );
    }

    #[test]
    fn a_ticket_branch_is_found_in_a_repo_of_any_size() {
        let found = json!({"data": {"repository": {
            "k0": {"nodes": [{"name": "zz/PRJ-1"}]}, "k1": {"nodes": []}}}});
        let crowd = json!({"data": {"repository": {"refs": {
            "pageInfo": {"hasNextPage": true, "endCursor": "C1"}, "nodes": [{"name": "aa"}]}}}});
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["k0=PRJ-1"], "body": found},
            {"call": "POST graphql", "body": crowd}
        ]));
        let github = GithubApi::new();
        let keys = ["PRJ-1".parse().unwrap(), "PRJ-2".parse().unwrap()];
        assert_eq!(
            github.branches(&repo(), &keys).unwrap(),
            vec!["zz/PRJ-1".to_string()]
        );
        assert_eq!(s.github_seen().len(), 1);
        let named = json!({"data": {"repository": {"refs": {"nodes": [{"name": "PRJ-1-x"}]}}}});
        let _s = testkit::Sandbox::answering(&json!([{"call": "POST graphql", "body": named}]));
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
        };
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["after=C1"], "body": page(false, 2, "PRJ-2-b")},
            {"call": "POST graphql", "body": page(true, 1, "PRJ-1-a")}
        ]));
        let github = GithubApi::new();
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
        let s = testkit::Sandbox::answering(&json!([{"call": "POST graphql", "body": page}]));
        let github = GithubApi::new();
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
        std::env::set_var("PRW_TIME_SCALE", "1000");
        let github = GithubApi::new();
        assert_eq!(github.login("git.x.com"), Ok("me".parse().unwrap()));
        let refused = github
            .unreadable("git.x.com", &"acme/orders".parse().unwrap())
            .expect("a no");
        assert_eq!(refused.why, "Not Found (HTTP 404)");
        assert_eq!(refused.reach, Reach::Answered);
        let away = github
            .unreadable("git.x.com", &"acme/away".parse().unwrap())
            .expect("no answer");
        assert_eq!(away.reach, Reach::Lost);
        assert_eq!(
            github.visible("git.x.com").unwrap(),
            [VisibleRepo {
                repo: "acme/orders".into(),
                private: true,
            }]
        );
        assert_eq!(s.github_seen()[0], "GET user");
        assert_eq!(
            s.github_seen()
                .iter()
                .filter(|line| *line == "GET repos/acme/away")
                .count(),
            4
        );
    }

    #[test]
    fn a_note_is_a_comment_with_the_footer_on_it() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}
        ]));
        let github = GithubApi::new();
        let wrote = github.note(&repo(), prw_types::PrNumber::new(167), "the words");
        assert_eq!(wrote, Wrote::Done("7001".into()));
        let call = s.github_seen().remove(0);
        assert!(
            call.starts_with(r#"POST repos/acme/orders/issues/167/comments {"body":"the words"#),
            "{call}"
        );
        assert!(call.contains("🤖 Written by AI."), "{call}");
    }

    #[test]
    fn an_inline_edit_is_one_patch_with_the_footer_on_it_once() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "PATCH repos/acme/orders/pulls/comments/17375", "body": {}}
        ]));
        let github = GithubApi::new();
        let wrote = github.edit_inline(&repo(), "17375", "Rename this.");
        assert!(matches!(wrote, Wrote::Done(_)));
        let calls = s.github_seen();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert!(
            calls[0].starts_with(
                r#"PATCH repos/acme/orders/pulls/comments/17375 {"body":"Rename this."#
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
        let github = GithubApi::new();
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
        let s = testkit::Sandbox::answering(&json!([{"call": "POST graphql", "body": nodes}]));
        let github = GithubApi::new();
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
            {"call": "DELETE repos/acme/orders/issues/comments/9", "status": 403, "body": {"message": "forbidden"}}
        ]));
        let github = GithubApi::new();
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

    use prw_adapters::github::GithubApi;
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
        let github = GithubApi::new();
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
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/pulls/167/reviews", "body": {"id": 55}}
        ]));
        let github = GithubApi::new();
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
        let call = s.github_seen().remove(0);
        assert!(
            call.starts_with("POST repos/acme/orders/pulls/167/reviews "),
            "{call}"
        );
        for part in [
            r#""event":"REQUEST_CHANGES""#,
            r#""commit_id":"abcdef0""#,
            r#""path":"a.rs""#,
        ] {
            assert!(call.contains(part), "{part} in {call}");
        }
    }

    #[test]
    fn a_review_of_ours_is_edited_and_stands_as_github_shows_it() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "body": {"state": "DISMISSED"}},
            {"call": "GET repos/acme/orders/pulls/167/reviews/56", "status": 404, "body": {"message": "Not Found"}},
            {"call": "PUT repos/acme/orders/pulls/167/reviews/57", "body": {}}
        ]));
        let github = GithubApi::new();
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
        let seen = s.github_seen();
        assert!(
            seen[0].starts_with(r#"PUT repos/acme/orders/pulls/167/reviews/57 {"body":"new"#),
            "{}",
            seen[0]
        );
        assert_eq!(seen[1], "GET repos/acme/orders/pulls/167/reviews/55");
    }

    #[test]
    fn a_dismissal_of_a_dismissed_review_is_already() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "status": 422, "body": {"message": "Can not dismiss a dismissed pull request review"}},
            {"call": "GET repos/acme/orders/pulls/167", "status": 422, "body": {"message": "err"}},
            {"call": "PUT repos/acme/orders/pulls/167/reviews/55/dismissals", "status": 422, "body": {"message": "Can not dismiss a dismissed pull request review"}}
        ]));
        let github = GithubApi::new();
        let wrote = github.dismiss(&repo(), prw_types::PrNumber::new(167), "55", "released");
        assert_eq!(wrote, Wrote::Already);
        assert_eq!(
            s.github_seen(),
            [
                "GET repos/acme/orders/pulls/167/reviews/55",
                "GET repos/acme/orders/pulls/167",
                r#"PUT repos/acme/orders/pulls/167/reviews/55/dismissals {"event":"DISMISS","message":"released"}"#
            ]
        );
    }

    #[test]
    fn a_comment_gone_already_is_already_deleted() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "DELETE repos/acme/orders/issues/comments/9", "status": 404, "body": {"message": "Not Found"}}
        ]));
        let github = GithubApi::new();
        assert_eq!(github.delete_comment(&repo(), "9"), Wrote::Already);
        assert_eq!(
            s.github_seen(),
            ["DELETE repos/acme/orders/issues/comments/9"]
        );
    }

    #[test]
    fn a_refused_delete_naming_404_is_not_done() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "DELETE repos/acme/orders/issues/comments/9", "status": 403, "body": {"message": "Resource acme/orders#404 is locked"}}
        ]));
        let github = GithubApi::new();
        assert_eq!(
            github.delete_comment(&repo(), "9"),
            Wrote::Refused(prw_core::githost::Why(
                "Resource acme/orders#404 is locked (HTTP 403)".into()
            ))
        );
    }

    #[test]
    fn a_summary_asks_its_fields_and_a_detail_more() {
        let s = testkit::Sandbox::answering(&json!([again(
            &json!({"state": "OPEN", "commits": {"nodes": []}})
        )]));
        let github = GithubApi::new();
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
        assert!(!seen[0].contains("headRefName"), "{}", seen[0]);
        assert!(
            seen[1].contains("title headRefName") && seen[1].contains("files("),
            "{}",
            seen[1]
        );
    }

    #[test]
    fn a_detail_asks_the_newest_comments_and_reviews() {
        let s = testkit::Sandbox::answering(&json!([again(
            &json!({"state": "OPEN", "commits": {"nodes": []}})
        )]));
        let github = GithubApi::new();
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
        let github = GithubApi::new();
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
    fn a_threads_talk_asks_when_each_comment_was_published() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["nodes { createdAt publishedAt body"],
             "body": {"data": {"node": {"isResolved": false, "comments": {"nodes": [
                {"createdAt": "1970-01-01T00:01:00Z", "publishedAt": "1970-01-01T00:03:00Z",
                 "body": "why?", "author": {"login": "ann"}}]}}}}}
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;

        let talk = host.thread_talk(&repo(), "T1").expect("the talk");

        assert_eq!(talk.expect("a thread").said, [("ann".to_string(), 180)]);
    }

    #[test]
    fn the_threads_are_one_graphql_read_and_a_thread_resolves_by_its_node() {
        let nodes = threads(vec![json!(
        {"id": "T1", "isResolved": true, "isOutdated": false, "path": "a.rs", "line": 3,
         "resolvedBy": {"login": "ann"},
         "comments": {"nodes": [{"author": {"login": "bob"}, "body": "first\nsecond"}]}})]);
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["resolveReviewThread"], "body": {}},
            {"call": "POST graphql", "body": nodes}
        ]));
        let github = GithubApi::new();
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
        let seen = s.github_seen();
        assert!(seen[0].contains(r#""number":167"#), "{}", seen[0]);
        assert!(
            seen[1].contains("resolveReviewThread") && seen[1].contains(r#""id":"T1""#),
            "{}",
            seen[1]
        );
    }

    #[test]
    fn a_review_is_folded_by_its_node_id() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/pulls/167/reviews/55", "body": {"node_id": "PRR_1"}},
            {"call": "POST graphql", "has": ["minimizeComment"], "body": {}}
        ]));
        let github = GithubApi::new();
        github
            .hide_review(&repo(), prw_types::PrNumber::new(167), "55")
            .landed()
            .unwrap();
        let seen = s.github_seen();
        assert_eq!(seen[0], "GET repos/acme/orders/pulls/167/reviews/55");
        assert!(
            seen[1].contains("minimizeComment") && seen[1].contains(r#""id":"PRR_1""#),
            "{}",
            seen[1]
        );
    }

    #[test]
    fn a_draft_pr_is_marked_ready_once() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["markPullRequestReadyForReview"], "body": {}},
            again(&json!({"id": "PR_167", "state": "OPEN", "isDraft": true}))
        ]));
        let github = GithubApi::new();
        assert!(matches!(
            github.ready(&repo(), prw_types::PrNumber::new(167)),
            Wrote::Done(_)
        ));
        let seen = s.github_seen();
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(
            seen[1].contains("markPullRequestReadyForReview"),
            "{}",
            seen[1]
        );
        assert!(seen[1].contains(r#""id":"PR_167""#), "{}", seen[1]);

        let _s = testkit::Sandbox::answering(&json!([again(
            &json!({"id": "PR_167", "state": "OPEN", "isDraft": false})
        )]));
        assert_eq!(
            github.ready(&repo(), prw_types::PrNumber::new(167)),
            Wrote::Already
        );

        let _s = testkit::Sandbox::answering(&json!([again(
            &json!({"id": "PR_167", "state": "MERGED", "mergeCommit": {"oid": "a1"}})
        )]));
        assert!(matches!(
            github.ready(&repo(), prw_types::PrNumber::new(167)),
            Wrote::Refused(_)
        ));
    }

    #[test]
    fn a_prs_state_is_parsed_once() {
        let merged = json!({"state": "MERGED", "mergeCommit": {"oid": "1a2b3c4d"}});
        let s = testkit::Sandbox::answering(&json!([again(&merged)]));
        let github = GithubApi::new();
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
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        assert_eq!(
            host.state(&repo(), prw_types::PrNumber::new(167)),
            PrState::Unknown
        );
    }

    #[test]
    fn a_prs_fields_diff_files_and_inline_comments_are_reads() {
        let s = testkit::Sandbox::answering(&json!([
            again(&json!({"title": "T", "commits": {"nodes": []}})),
            {"call": "GET repos/acme/orders/pulls/167/files", "body": [{"filename": "a.rs"}, {"filename": "README.md"}]},
            {"call": "GET repos/acme/orders/pulls/167/comments", "body": [{"path": "a.rs"}]},
            {"call": "GET repos/acme/orders/pulls/167", "has": ["accept: application/vnd.github.v3.diff"], "body": "+a\n"}
        ]));
        let github = GithubApi::new();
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
        assert_eq!(
            seen[2],
            "GET repos/acme/orders/pulls/167/files?per_page=100"
        );
        assert_eq!(
            seen[3],
            "GET repos/acme/orders/pulls/167/comments?per_page=100"
        );
    }

    #[test]
    fn the_prs_of_a_repo_are_listed_and_searched_by_branch_and_by_code() {
        let s = testkit::Sandbox::answering(&json!([
            listed(&json!([{"number": 6, "url": "https://x/pull/6"}]), &["head=PRJ-1"]),
            listed(&json!([{"number": 5}]), &[]),
            {"call": "GET search/code?q=Name%20repo%3Aacme%2Forders&per_page=1", "body": {"total_count": 1}}
        ]));
        let github = GithubApi::new();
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
    fn code_holds_refuses_an_answer_that_is_no_json() {
        let _s = testkit::Sandbox::answering(&json!([
            {"call": "GET search/code?q=Name%20repo%3Aacme%2Forders&per_page=1",
             "body": "<html>Sign in</html>"}
        ]));
        let github = GithubApi::new();
        assert!(matches!(
            github.code_holds(&repo(), "Name"),
            Err(prw_core::HostError::Garbled { .. })
        ));
    }

    #[test]
    fn a_jobs_log_is_read_with_its_colour_codes_allowed_and_kept() {
        let log = "one\n\x1b[31mtwo\x1b[0m\n";
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/actions/jobs/671598/logs", "status": 302, "headers": {"Location": "/logs/671598"}, "body": ""},
            {"call": "GET logs/671598", "body": log}
        ]));
        let github = GithubApi::new();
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
    fn a_jobs_log_above_sixteen_megabytes_is_read() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let size = 16 * 1024 * 1024 + 64;
        let log_server = TcpListener::bind("127.0.0.1:0").unwrap();
        let location = format!("http://{}/logs/749455", log_server.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = log_server.accept() {
                let mut req = [0; 2048];
                let n = stream.read(&mut req).unwrap_or(0);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(head.as_bytes());
                let chunk = vec![b'a'; 64 * 1024];
                let mut left = size;
                while left > 0 {
                    let take = left.min(chunk.len());
                    if stream.write_all(&chunk[..take]).is_err() {
                        break;
                    }
                    left -= take;
                }
                return String::from_utf8_lossy(&req[..n]).into_owned();
            }
            String::new()
        });
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/actions/jobs/749455/logs", "status": 302, "headers": {"Location": location}, "body": ""}
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let log = host.job_log(&repo(), "749455").expect("the large log");
        let forwarded = handle.join().unwrap();
        assert_eq!(log.len(), size);
        assert!(
            !forwarded.to_ascii_lowercase().contains("authorization:"),
            "token leaked on redirect: {forwarded}"
        );
        assert_eq!(
            s.github_seen(),
            ["GET repos/acme/orders/actions/jobs/749455/logs"]
        );
    }

    #[test]
    fn the_open_prs_a_batch_a_base_tip_and_a_compare_are_one_read_each() {
        let tip = json!({"data": {"repository": {"b0": {"target": {"oid": "aaaa1111234"}}}}});
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["b0: ref(qualifiedName"], "body": tip},
            {"call": "POST graphql", "body": prs(&[("pr7", pr(7))])},
            {"call": "GET repos/acme/orders/compare/t1...h1?per_page=1", "body": {"behind_by": 3, "merge_base_commit": {"sha": "abcdef1234"}}}
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let left = Duration::from_secs(30);
        host.prs(&repo(), &[PrNumber::new(7)], left)
            .expect("the batch");
        host.branch_tips(&repo(), &["main".into()], left)
            .expect("the tip");
        host.behind(&repo(), "t1", "h1", left).expect("the compare");
        let asked = s.github_seen();
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert!(
            asked[0].contains("pr7: pullRequest(number: 7)")
                && asked[0].contains(r#""name":"orders""#),
            "{}",
            asked[0]
        );
        assert!(
            asked[1].contains("b0: ref(qualifiedName: $b0)")
                && asked[1].contains(r#""b0":"refs/heads/main""#),
            "{}",
            asked[1]
        );
        assert_eq!(asked[2], "GET repos/acme/orders/compare/t1...h1?per_page=1");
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
            {"call": "POST graphql", "body": prs(&[])},
        ]));
        let github = GithubApi::new();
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
            {"call": "POST graphql", "body": answer},
        ]));
        let github = GithubApi::new();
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
            {"call": "POST graphql", "body": answer},
        ]));
        let github = GithubApi::new();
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
        let github = GithubApi::new();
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

    const RUNS: &str = "GET repos/acme/orders/commits/main/check-runs?per_page=100";

    fn runs_page(call: &str, next: Option<&str>, runs: &[Value]) -> Value {
        let headers = next.map_or(json!({}), |next| {
            let address = next.trim_start_matches("GET ");
            json!({"Link": format!("</{address}>; rel=\"next\"")})
        });
        json!({"call": call, "headers": headers, "body": {"check_runs": runs}})
    }

    fn green_runs(count: usize) -> Vec<Value> {
        (0..count)
            .map(|at| json!({"name": format!("green {at}"), "status": "completed", "conclusion": "success"}))
            .collect()
    }

    #[test]
    fn a_red_check_past_the_100th_of_a_commit_is_read() {
        let second = format!("{RUNS}&page=2");
        let mut rest = green_runs(30);
        rest[19] = json!({"name": "red", "status": "completed", "conclusion": "failure"});
        let s = testkit::Sandbox::answering(&json!([
            runs_page(&second, None, &rest),
            runs_page(RUNS, Some(&second), &green_runs(100)),
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;

        assert_eq!(host.failed_checks(&repo(), "main").expect("the count"), 1);
        assert_eq!(s.github_seen(), [RUNS, second.as_str()]);

        let runs = host.check_runs(&repo(), "main").expect("the runs");
        assert_eq!(runs.len(), 130);
        assert_eq!(runs[0].name.as_deref(), Some("green 0"));
        assert_eq!(runs[99].name.as_deref(), Some("green 99"));
        assert_eq!(runs[119].name.as_deref(), Some("red"));
        assert_eq!(runs[119].conclusion, "failure");
        assert_eq!(s.github_seen().len(), 4);
    }

    #[test]
    fn an_answer_that_is_no_list_of_checks_is_an_error() {
        let _s = testkit::Sandbox::answering(&json!([{"call": RUNS, "body": {}}]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let failed = host.failed_checks(&repo(), "main");
        assert!(
            matches!(failed, Err(HostError::Garbled { .. })),
            "{failed:?}"
        );
        let runs = host.check_runs(&repo(), "main");
        assert!(matches!(runs, Err(HostError::Garbled { .. })), "{runs:?}");
    }

    #[test]
    fn a_second_page_of_checks_that_fails_is_an_error() {
        let second = format!("{RUNS}&page=2");
        let _s = testkit::Sandbox::answering(&json!([
            {"call": second, "status": 500, "body": {"message": "Server Error"}},
            runs_page(RUNS, Some(&second), &green_runs(100)),
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let failed = host.failed_checks(&repo(), "main");
        assert!(
            matches!(failed, Err(HostError::Unreached { .. })),
            "{failed:?}"
        );
        let runs = host.check_runs(&repo(), "main");
        assert!(matches!(runs, Err(HostError::Unreached { .. })), "{runs:?}");
    }

    #[test]
    fn a_commit_past_twenty_pages_of_checks_is_an_error() {
        let s = testkit::Sandbox::answering(&json!([runs_page(RUNS, Some(RUNS), &green_runs(1))]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let why = host
            .check_runs(&repo(), "main")
            .expect_err("more checks than are read");
        assert_eq!(why.to_string(), "main has more checks than are read");
        assert_eq!(s.github_seen().len(), 20);
    }

    #[test]
    fn the_quick_login_and_repo_read_ask_the_api() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET user", "body": {"login": "me"}},
            {"call": "GET repos/acme/orders", "body": {"full_name": "acme/orders"}}
        ]));
        let github = GithubApi::new();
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
    }

    #[test]
    fn the_releases_of_a_repo_are_one_page_and_its_latest_one_read() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "GET repos/acme/orders/releases?per_page=30", "body": "[]"},
            {"call": "GET repos/acme/orders/releases/latest", "body": "{}"}
        ]));
        let github = GithubApi::new();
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
        let github = GithubApi::new();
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
        let github = GithubApi::new();
        let feed: &dyn ReleaseFeed = &github;
        assert!(matches!(
            feed.list_since("github.com", &"acme/orders".parse().unwrap(), None),
            Err(prw_core::HostError::NotModified(_))
        ));
    }

    #[test]
    fn a_download_from_another_host_names_it_in_the_repo_and_has_no_hostname_flag() {
        let s = testkit::Sandbox::answering(&json!([]));
        let asset_file = s.root().join("release.zip");
        std::fs::write(&asset_file, [0x50u8, 0x4b, 0x03, 0x04]).expect("asset");
        let work = s.root().join("work");
        std::fs::create_dir_all(&work).expect("work");
        std::fs::write(work.join("PR-Watch-v1.1.0.zip"), b"old").expect("old");
        s.world(
            &json!({"answers": [
                {
                    "call": "GET repos/acme/pr-watch/releases/tags/v1.1.0",
                    "body": {"assets": [{"name": "PR-Watch-v1.1.0.zip", "url": "repos/acme/pr-watch/releases/assets/99"}]}
                },
                {
                    "call": "GET repos/acme/pr-watch/releases/assets/99",
                    "has": ["accept: application/octet-stream"],
                    "file": asset_file.to_string_lossy()
                }
            ]})
            .to_string(),
        );
        let github = GithubApi::new();
        let feed: &dyn ReleaseFeed = &github;
        feed.download(
            "git.example.com",
            &"acme/pr-watch".parse().unwrap(),
            "v1.1.0",
            "PR-Watch-v1.1.0.zip",
            &work,
        )
        .expect("the download");
        assert_eq!(
            std::fs::read(work.join("PR-Watch-v1.1.0.zip")).expect("read"),
            [0x50u8, 0x4b, 0x03, 0x04]
        );
        assert_eq!(
            s.github_seen(),
            [
                "GET repos/acme/pr-watch/releases/tags/v1.1.0",
                "GET repos/acme/pr-watch/releases/assets/99"
            ]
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
        let github = GithubApi::new();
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

    #[test]
    fn workflow_runs_and_run_jobs_filter_by_branch_head_workflow_and_attempt() {
        let s = testkit::Sandbox::answering(&json!([
            {
                "call": "GET repos/acme/orders/actions/runs?per_page=50&branch=main&head_sha=aaa111",
                "body": {"workflow_runs": [
                    {"id": 10, "name": "CI", "path": ".github/workflows/ci.yml", "status": "completed", "conclusion": "failure", "run_attempt": 2, "head_sha": "aaa111", "pull_requests": [{"base": {"sha": "bbb222"}}], "event": "pull_request"},
                    {"id": 11, "name": "Lint", "path": ".github/workflows/lint.yml", "status": "completed", "conclusion": "success", "run_attempt": 1, "head_sha": "aaa111", "pull_requests": [], "event": "push"}
                ]}
            },
            {
                "call": "GET repos/acme/orders/actions/runs/10/attempts/2/jobs?per_page=100",
                "body": {"jobs": [
                    {"id": 701, "name": "test", "status": "completed", "conclusion": "failure", "run_attempt": 2}
                ]}
            }
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let runs = host
            .workflow_runs(
                &repo(),
                &prw_core::githost::RunFilter {
                    branch: Some("main".into()),
                    workflow: Some("ci".into()),
                    head: Some("aaa111".into()),
                },
            )
            .expect("the runs");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].id, "10");
        assert_eq!(runs[0].attempt, 2);
        assert_eq!(runs[0].base_sha, "bbb222");
        let jobs = host.run_jobs(&repo(), "10", Some(2)).expect("the jobs");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].id, "701");
        assert_eq!(jobs[0].conclusion, "failure");
        assert_eq!(s.github_seen().len(), 2);
    }

    #[test]
    fn search_prs_and_repo_comments_call_graphql_and_rest() {
        let _s = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["repo:acme/orders is:pr is:merged PRJ-9"],
                "body": {"data": {"search": {"nodes": [
                    {"number": 42, "title": "Fix bug", "state": "MERGED", "headRefName": "PRJ-9", "baseRefName": "main", "author": {"login": "ann"}}
                ]}}}
            },
            {
                "call": "GET repos/acme/orders/pulls/comments?per_page=30&sort=created&direction=desc&page=2",
                "body": [{"path": "a.rs", "line": 4, "user": {"login": "bob"}, "body": "Rename it"}]
            }
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let prs = host
            .search_prs(&repo(), "merged", Some("PRJ-9".into()))
            .expect("the prs");
        assert_eq!(prs.len(), 1);
        assert_eq!(prs[0].number, PrNumber::new(42));
        assert_eq!(prs[0].state, "MERGED");
        let comments = host.repo_comments(&repo(), 2).expect("the comments");
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0].path, "a.rs");
        assert_eq!(comments[0].by, "bob");
    }

    #[test]
    fn detail_reads_required_checks() {
        let _s = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["isRequired(pullRequestNumber: 7)"],
                "body": {"data": {"repository": {"again": {
                    "title": "PR", "state": "OPEN", "author": {"login": "ann"},
                    "headRefName": "b", "baseRefName": "main", "body": "",
                    "headRefOid": "deadbeef", "isDraft": false, "url": "https://gh/7", "mergeStateStatus": "CLEAN",
                    "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"totalCount": 2, "nodes": [
                        {"__typename": "CheckRun", "name": "req", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://ci/1", "startedAt": null, "completedAt": null, "isRequired": true},
                        {"__typename": "CheckRun", "name": "opt", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://ci/2", "startedAt": null, "completedAt": null, "isRequired": false}
                    ]}}}}]}
                }}}}
            }
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let detail = host.detail(&repo(), PrNumber::new(7)).expect("the detail");
        assert_eq!(detail.head_oid, "deadbeef");
        assert!(detail.checks[0].required);
        assert!(!detail.checks[1].required);
    }

    #[test]
    fn prs_keeps_main_sha_across_chunks_without_overwriting_with_none() {
        let mut chunk1 = serde_json::Map::new();
        chunk1.insert(
            "defaultBranchRef".into(),
            json!({"name": "main", "target": {"oid": "aaaa111122223333444455556666777788889999"}}),
        );
        for n in 1..=10 {
            chunk1.insert(format!("pr{n}"), pr(n));
        }
        let mut chunk2 = serde_json::Map::new();
        chunk2.insert("defaultBranchRef".into(), Value::Null);
        chunk2.insert("pr11".into(), pr(11));

        let _s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["pr11:"], "body": {"data": {"repository": chunk2}}},
            {"call": "POST graphql", "has": ["pr10:"], "body": {"data": {"repository": chunk1}}}
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let numbers: Vec<PrNumber> = (1..=11).map(PrNumber::new).collect();
        let batch = host
            .prs(&repo(), &numbers, Duration::from_secs(30))
            .expect("the batch");
        assert_eq!(batch.main, "main");
        assert_eq!(
            batch.main_sha.as_ref().map(prw_types::CommitSha::as_str),
            Some("aaaa111122223333444455556666777788889999")
        );
        assert_eq!(batch.prs.len(), 11);
    }

    #[test]
    fn open_numbers_uses_graphql_pagination_and_repo_document_combines_fields() {
        let page1_nodes: Vec<Value> = (1..=100).map(|n| json!({"number": n})).collect();
        let page2_nodes: Vec<Value> = (101..=150).map(|n| json!({"number": n})).collect();
        let s = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["after=c1"],
                "body": {"data": {"repository": {"pullRequests": {
                    "pageInfo": {"hasNextPage": false, "endCursor": null},
                    "nodes": page2_nodes
                }}}}
            },
            {
                "call": "POST graphql",
                "has": ["pullRequests(states: [OPEN]"],
                "body": {"data": {"repository": {
                    "defaultBranchRef": {"name": "main", "target": {"oid": "bbbb111122223333444455556666777788889999"}},
                    "pullRequests": {
                        "pageInfo": {"hasNextPage": true, "endCursor": "c1"},
                        "nodes": page1_nodes
                    }
                }}}
            }
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let open = host
            .repo_probe(&repo(), &[], &[], Duration::from_secs(30))
            .expect("repo probe")
            .open;
        assert_eq!(open.len(), 150);
        assert_eq!(open[0], PrNumber::new(1));
        assert_eq!(open[149], PrNumber::new(150));
        let seen = s.github_seen();
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(seen.iter().all(|line| line.starts_with("POST graphql ")));

        let mut doc_repo = serde_json::Map::new();
        doc_repo.insert(
            "defaultBranchRef".into(),
            json!({"name": "main", "target": {"oid": "bbbb111122223333444455556666777788889999"}}),
        );
        doc_repo.insert(
            "pullRequests".into(),
            json!({
                "pageInfo": {"hasNextPage": false, "endCursor": null},
                "nodes": [{"number": 7}, {"number": 8}]
            }),
        );
        doc_repo.insert("pr7".into(), pr(7));
        doc_repo.insert("k0".into(), json!({"nodes": [{"name": "feat/PRJ-1"}]}));
        let s_doc = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["pullRequests(states: [OPEN]", "pr7:", "k0: refs("],
                "body": {"data": {"repository": doc_repo}}
            }
        ]));
        let github_doc = GithubApi::new();
        let host_doc: &dyn prw_core::githost::GitHost = &github_doc;
        let key: prw_types::TicketKey = "PRJ-1".parse().unwrap();
        let doc = host_doc
            .repo_document(
                &repo(),
                &[PrNumber::new(7)],
                &[key],
                Duration::from_secs(30),
            )
            .expect("repo document");
        assert_eq!(doc.open, [PrNumber::new(7), PrNumber::new(8)]);
        assert_eq!(doc.batch.main, "main");
        assert_eq!(
            doc.batch
                .main_sha
                .as_ref()
                .map(prw_types::CommitSha::as_str),
            Some("bbbb111122223333444455556666777788889999")
        );
        assert_eq!(doc.batch.prs.len(), 1);
        assert_eq!(doc.branches, ["feat/PRJ-1"]);
        assert_eq!(s_doc.github_seen().len(), 1);
    }

    fn threaded(number: u64, total: u64, nodes: usize) -> Value {
        let mut node = pr(number);
        let first = node["reviewThreads"]["nodes"][0].clone();
        node["reviewThreads"]["totalCount"] = json!(total);
        node["reviewThreads"]["nodes"] = json!(vec![first; nodes]);
        node
    }

    fn thread_count(batch: &prw_core::githost::PrBatch, number: u64) -> usize {
        let one = batch
            .prs
            .iter()
            .find(|one| one.key == PrNumber::new(number))
            .expect("the PR");
        one.result
            .as_ref()
            .expect("read")
            .as_ref()
            .expect("a PR")
            .review_threads
            .nodes
            .len()
    }

    fn graphql_calls(s: &testkit::Sandbox) -> Vec<String> {
        s.github_seen()
            .into_iter()
            .filter(|line| line.starts_with("POST graphql"))
            .collect()
    }

    #[test]
    fn a_pr_over_twenty_threads_is_read_again_with_a_hundred_and_one_under_is_not() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["reviewThreads(first: 100)"],
             "body": prs(&[("pr7", threaded(7, 25, 25))])},
            {"call": "POST graphql", "has": ["reviewThreads(first: 20)"],
             "body": prs(&[("pr7", threaded(7, 25, 20)), ("pr8", threaded(8, 7, 7))])},
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let numbers = [PrNumber::new(7), PrNumber::new(8)];
        let batch = host
            .prs(&repo(), &numbers, Duration::from_secs(30))
            .expect("the batch");
        assert_eq!(thread_count(&batch, 7), 25);
        assert_eq!(thread_count(&batch, 8), 7);
        let seen = graphql_calls(&s);
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(
            seen[1].contains("pr7:") && !seen[1].contains("pr8:"),
            "{}",
            seen[1]
        );

        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "body": prs(&[("pr8", threaded(8, 7, 7))])},
        ]));
        let batch = host
            .prs(&repo(), &[PrNumber::new(8)], Duration::from_secs(30))
            .expect("the batch");
        assert_eq!(thread_count(&batch, 8), 7);
        assert_eq!(graphql_calls(&s).len(), 1);
    }

    #[test]
    fn three_prs_over_twenty_threads_of_ten_share_one_more_call() {
        let long = |number| threaded(number, 25, 20);
        let full = |number| threaded(number, 25, 25);
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["reviewThreads(first: 100)"],
             "body": prs(&[("pr1", full(1)), ("pr2", full(2)), ("pr3", full(3))])},
            {"call": "POST graphql", "has": ["reviewThreads(first: 20)"],
             "body": prs(&[("pr1", long(1)), ("pr2", long(2)), ("pr3", long(3))])},
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let numbers: Vec<PrNumber> = (1..=3).map(PrNumber::new).collect();
        let batch = host
            .prs(&repo(), &numbers, Duration::from_secs(30))
            .expect("the batch");
        assert!((1..=3).all(|number| thread_count(&batch, number) == 25));
        assert_eq!(graphql_calls(&s).len(), 2);
    }

    #[test]
    fn the_repo_document_reads_a_long_pr_again_and_keeps_the_rest_of_its_answer() {
        let mut doc_repo = serde_json::Map::new();
        doc_repo.insert(
            "defaultBranchRef".into(),
            json!({"name": "main", "target": {"oid": "bbbb111122223333444455556666777788889999"}}),
        );
        doc_repo.insert(
            "pullRequests".into(),
            json!({
                "pageInfo": {"hasNextPage": false, "endCursor": null},
                "nodes": [{"number": 7}, {"number": 8}]
            }),
        );
        doc_repo.insert("pr7".into(), threaded(7, 25, 20));
        doc_repo.insert("k0".into(), json!({"nodes": [{"name": "feat/PRJ-1"}]}));
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["reviewThreads(first: 100)"],
             "body": prs(&[("pr7", threaded(7, 25, 25))])},
            {"call": "POST graphql", "has": ["pullRequests(states: [OPEN]"],
             "body": {"data": {"repository": doc_repo}}},
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let key: prw_types::TicketKey = "PRJ-1".parse().unwrap();
        let doc = host
            .repo_document(
                &repo(),
                &[PrNumber::new(7)],
                &[key],
                Duration::from_secs(30),
            )
            .expect("repo document");
        assert_eq!(thread_count(&doc.batch, 7), 25);
        assert_eq!(doc.open, [PrNumber::new(7), PrNumber::new(8)]);
        assert_eq!(doc.branches, ["feat/PRJ-1"]);
        assert_eq!(graphql_calls(&s).len(), 2);
    }

    #[test]
    fn a_failed_read_again_fails_the_call_and_never_gives_a_cut_pr() {
        std::env::set_var("PRW_TIME_SCALE", "1000");
        for failure in [
            json!({"status": 403, "body": {"message": "API rate limit exceeded"}}),
            json!({"drop": true}),
        ] {
            let mut again = json!({"call": "POST graphql", "has": ["reviewThreads(first: 100)"]});
            again
                .as_object_mut()
                .expect("an entry")
                .extend(failure.as_object().expect("a failure").clone());
            let _s = testkit::Sandbox::answering(&json!([
                again,
                {"call": "POST graphql", "has": ["reviewThreads(first: 20)"],
                 "body": prs(&[("pr7", threaded(7, 25, 20))])},
            ]));
            let github = GithubApi::new();
            let host: &dyn prw_core::githost::GitHost = &github;
            let out = host.prs(&repo(), &[PrNumber::new(7)], Duration::from_secs(30));
            assert!(out.is_err(), "{failure}");
        }
    }

    #[test]
    fn a_batch_that_used_up_its_time_is_not_read_again_and_times_out() {
        std::env::set_var("PRW_GITHUB_LIMIT_MS", "5000");
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["reviewThreads(first: 100)"],
             "body": prs(&[("pr7", threaded(7, 25, 25))])},
            {"call": "POST graphql", "has": ["reviewThreads(first: 20)"], "sleep_ms": 400,
             "body": prs(&[("pr7", threaded(7, 25, 20))])},
        ]));
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let out = host.prs(&repo(), &[PrNumber::new(7)], Duration::from_millis(200));
        assert!(
            matches!(out, Err(prw_core::HostError::TimedOut)),
            "{:?}",
            out.map(|batch| batch.prs.len())
        );
        let seen = graphql_calls(&s);
        assert_eq!(seen.len(), 1, "{seen:?}");
    }

    #[test]
    fn pr_list_reads_follow_next_page_links() {
        let s = testkit::Sandbox::answering(&json!([
            {
                "call": "GET repos/acme/orders/pulls/167/comments?per_page=100&page=2",
                "body": [{"id": 2, "path": "b.rs", "line": 20, "user": {"login": "bob"}, "body": "second"}]
            },
            {
                "call": "GET repos/acme/orders/pulls/167/comments?per_page=100",
                "headers": {"Link": "</repos/acme/orders/pulls/167/comments?per_page=100&page=2>; rel=\"next\""},
                "body": [{"id": 1, "path": "a.rs", "line": 10, "user": {"login": "ann"}, "body": "first"}]
            },
            {
                "call": "GET repos/acme/orders/pulls/167/files?per_page=100&page=2",
                "body": [{"filename": "b.rs"}]
            },
            {
                "call": "GET repos/acme/orders/pulls/167/files?per_page=100",
                "headers": {"Link": "</repos/acme/orders/pulls/167/files?per_page=100&page=2>; rel=\"next\""},
                "body": [{"filename": "a.rs"}]
            },
            {
                "call": "GET repos/acme/orders/pulls/167/commits?per_page=100&page=2",
                "body": [{"author": {"login": "bob"}, "commit": {"author": {"email": "bob@example"}}}]
            },
            {
                "call": "GET repos/acme/orders/pulls/167/commits?per_page=100",
                "headers": {"Link": "</repos/acme/orders/pulls/167/commits?per_page=100&page=2>; rel=\"next\""},
                "body": [{"author": {"login": "ann"}, "commit": {"author": {"email": "ann@example"}}}]
            },
            {
                "call": "GET repos/acme/orders/pulls/167/reviews?per_page=100&page=2",
                "body": [{"id": 11, "user": {"login": "bob"}, "state": "APPROVED", "commit_id": "bbb", "submitted_at": "2026-12-01T01:00:00Z", "body": "two"}]
            },
            {
                "call": "GET repos/acme/orders/pulls/167/reviews?per_page=100",
                "headers": {"Link": "</repos/acme/orders/pulls/167/reviews?per_page=100&page=2>; rel=\"next\""},
                "body": [{"id": 10, "user": {"login": "ann"}, "state": "COMMENTED", "commit_id": "aaa", "submitted_at": "2026-12-01T00:00:00Z", "body": "one"}]
            },
            {
                "call": "GET repos/acme/orders/issues/167/comments?per_page=100&page=2",
                "body": [{"id": 21, "user": {"login": "bob"}, "body": "bye"}]
            },
            {
                "call": "GET repos/acme/orders/issues/167/comments?per_page=100",
                "headers": {"Link": "</repos/acme/orders/issues/167/comments?per_page=100&page=2>; rel=\"next\""},
                "body": [{"id": 20, "user": {"login": "ann"}, "body": "hi"}]
            }
        ]));
        let github = GithubApi::new();
        let n = PrNumber::new(167);
        let comments = github.line_comments(&repo(), n).expect("line comments");
        assert_eq!(comments.len(), 2);
        assert_eq!(comments[0].path, "a.rs");
        assert_eq!(comments[1].path, "b.rs");

        let files = github.files(&repo(), n).expect("files");
        assert_eq!(files, ["a.rs", "b.rs"]);

        let commits = github.commits(&repo(), n).expect("commits");
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[1].email, "bob@example");

        let reviews = github.reviews(&repo(), n).expect("reviews");
        assert_eq!(reviews.len(), 2);
        assert_eq!(reviews[1].state, "APPROVED");

        let conversation = github.conversation(&repo(), n).expect("conversation");
        assert_eq!(conversation.len(), 2);
        assert_eq!(conversation[1].body, "bye");
        assert_eq!(s.github_seen().len(), 10);
    }

    #[test]
    fn comment_once_does_not_post_when_precheck_reads_fail() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "status": 502, "body": {"message": "Bad Gateway"}},
            {"call": "POST repos/acme/orders/issues/167/comments", "status": 201, "body": {"id": 99}}
        ]));
        let github = GithubApi::new();
        let n = PrNumber::new(167);
        assert!(matches!(
            github.comment_once(&repo(), n, "the note"),
            prw_core::githost::Wrote::Unreached(_)
        ));
        assert!(
            s.github_seen()
                .iter()
                .all(|call| !call.starts_with("POST repos/")),
            "{:?}",
            s.github_seen()
        );

        let s2 = testkit::Sandbox::answering(&json!([
            {"call": "POST graphql", "has": ["mergeCommit"], "body": {"data": {"repository": {"pullRequest": {"state": "OPEN", "mergeCommit": null}}}}},
            {"call": "POST graphql", "has": ["comments(last: 100)"], "status": 502, "body": {"message": "Bad Gateway"}},
            {"call": "POST repos/acme/orders/issues/167/comments", "status": 201, "body": {"id": 100}}
        ]));
        assert!(matches!(
            github.comment_once(&repo(), n, "the note"),
            prw_core::githost::Wrote::Unreached(_)
        ));
        assert!(
            s2.github_seen()
                .iter()
                .all(|call| !call.starts_with("POST repos/")),
            "{:?}",
            s2.github_seen()
        );
    }

    fn probe_pr_json(number: u64) -> Value {
        json!({
            "number": number,
            "updatedAt": format!("2026-12-24T00:{number:02}:00Z"),
            "headRefOid": format!("head{number:036}"),
            "baseRefName": "main",
            "baseRefOid": "base111122223333444455556666777788889999",
            "isDraft": false,
            "closed": false,
            "merged": false,
            "mergeable": "MERGEABLE",
            "mergeStateStatus": "CLEAN",
            "reviewDecision": "APPROVED",
            "reviewRequests": {"totalCount": 0},
            "timelineItems": {"totalCount": 0},
            "reviewThreads": {"totalCount": 0, "nodes": []},
            "comments": {"totalCount": 0, "nodes": []},
            "reviews": {"totalCount": 0, "nodes": []},
            "commits": {"nodes": [{"commit": {"oid": format!("head{number:036}"), "statusCheckRollup": null}}]}
        })
    }

    fn probe_first_body(open: &[u64], prs: &[u64], merged: &[u64]) -> Value {
        let mut repo_map = serde_json::Map::new();
        repo_map.insert(
            "defaultBranchRef".into(),
            json!({"name": "main", "target": {"oid": "aaaa111122223333444455556666777788889999"}}),
        );
        repo_map.insert("pushedAt".into(), json!("2026-12-24T01:00:00Z"));
        repo_map.insert(
            "pullRequests".into(),
            json!({
                "pageInfo": {"hasNextPage": false, "endCursor": null},
                "nodes": open.iter().map(|n| json!({"number": n})).collect::<Vec<_>>()
            }),
        );
        repo_map.insert(
            "mainRuns".into(),
            json!({"target": {"oid": "aaaa111122223333444455556666777788889999", "statusCheckRollup": null}}),
        );
        for &n in prs {
            repo_map.insert(format!("pr{n}"), probe_pr_json(n));
        }
        for &n in merged {
            repo_map.insert(
                format!("m{n}"),
                json!({"headRef": {"target": {"oid": "cccc111122223333444455556666777788889999"}}}),
            );
        }
        json!({"data": {"repository": repo_map}})
    }

    fn probe_chunk_body(prs: &[u64]) -> Value {
        let mut repo_map = serde_json::Map::new();
        for &n in prs {
            repo_map.insert(format!("pr{n}"), probe_pr_json(n));
        }
        json!({"data": {"repository": repo_map}})
    }

    #[test]
    fn repo_probe_chunks_open_prs_to_eight_per_call() {
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;

        let s0 = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["pullRequests(states: [OPEN]"],
                "body": probe_first_body(&[], &[], &[])
            }
        ]));
        let p0 = host
            .repo_probe(&repo(), &[], &[], Duration::from_secs(30))
            .expect("0 PRs");
        assert!(p0.prs.is_empty());
        assert_eq!(s0.github_seen().len(), 1);

        let eight: Vec<PrNumber> = (1..=8).map(PrNumber::new).collect();
        let s8 = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["pullRequests(states: [OPEN]", "pr1:", "pr8:"],
                "body": probe_first_body(&(1..=8).collect::<Vec<_>>(), &(1..=8).collect::<Vec<_>>(), &[])
            }
        ]));
        let p8 = host
            .repo_probe(&repo(), &eight, &[], Duration::from_secs(30))
            .expect("8 PRs");
        assert_eq!(p8.prs.len(), 8);
        assert_eq!(s8.github_seen().len(), 1);

        let twenty: Vec<PrNumber> = (1..=20).map(PrNumber::new).collect();
        let merged = [PrNumber::new(99)];
        let s20 = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["pr17:", "pr20:"],
                "body": probe_chunk_body(&(17..=20).collect::<Vec<_>>())
            },
            {
                "call": "POST graphql",
                "has": ["pr9:", "pr16:"],
                "body": probe_chunk_body(&(9..=16).collect::<Vec<_>>())
            },
            {
                "call": "POST graphql",
                "has": ["pullRequests(states: [OPEN]", "pr1:", "pr8:", "m99:"],
                "body": probe_first_body(&(1..=20).collect::<Vec<_>>(), &(1..=8).collect::<Vec<_>>(), &[99])
            }
        ]));
        let p20 = host
            .repo_probe(&repo(), &twenty, &merged, Duration::from_secs(30))
            .expect("20 PRs");
        assert_eq!(p20.prs.len(), 20);
        for n in 1..=20 {
            assert!(p20.prs.contains_key(&PrNumber::new(n)), "missing PR {n}");
        }
        assert!(p20.merged_tips.contains_key(&PrNumber::new(99)));
        let seen = s20.github_seen();
        assert_eq!(seen.len(), 3, "{seen:?}");
        assert!(seen[0].contains("defaultBranchRef"));
        assert!(seen[0].contains("m99:"));
        assert!(!seen[0].contains("pr9:"));
        for followup in &seen[1..] {
            assert!(!followup.contains("defaultBranchRef"), "{followup}");
            assert!(!followup.contains("pushedAt"), "{followup}");
            assert!(!followup.contains("pullRequests"), "{followup}");
            assert!(!followup.contains("mainRuns"), "{followup}");
            assert!(!followup.contains("m99:"), "{followup}");
        }
    }

    #[test]
    fn repo_probe_fails_when_a_followup_chunk_fails_or_times_out() {
        let github = GithubApi::new();
        let host: &dyn prw_core::githost::GitHost = &github;
        let twenty: Vec<PrNumber> = (1..=20).map(PrNumber::new).collect();

        let _s_err = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["pr9:", "pr16:"],
                "status": 502,
                "body": {"message": "Bad Gateway"}
            },
            {
                "call": "POST graphql",
                "has": ["pullRequests(states: [OPEN]", "pr1:", "pr8:"],
                "body": probe_first_body(&(1..=20).collect::<Vec<_>>(), &(1..=8).collect::<Vec<_>>(), &[])
            }
        ]));
        assert!(host
            .repo_probe(&repo(), &twenty, &[], Duration::from_secs(30))
            .is_err());

        let _s_slow = testkit::Sandbox::answering(&json!([
            {
                "call": "POST graphql",
                "has": ["pr9:", "pr16:"],
                "sleep_ms": 250,
                "body": probe_chunk_body(&(9..=16).collect::<Vec<_>>())
            },
            {
                "call": "POST graphql",
                "has": ["pullRequests(states: [OPEN]", "pr1:", "pr8:"],
                "body": probe_first_body(&(1..=20).collect::<Vec<_>>(), &(1..=8).collect::<Vec<_>>(), &[])
            }
        ]));
        let err = host
            .repo_probe(&repo(), &twenty, &[], Duration::from_millis(80))
            .expect_err("chunk 2 timeout must fail");
        assert!(matches!(err, prw_core::HostError::TimedOut), "{err:?}");
    }

    #[test]
    fn github_writes_refuse_tool_and_ai_mentions_without_sending_requests() {
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 1}},
            {"call": "PATCH repos/acme/orders/issues/comments/1", "body": {}},
            {"call": "PATCH repos/acme/orders/pulls/comments/1", "body": {}},
            {"call": "PATCH repos/acme/orders/pulls/167", "body": {}},
            {"call": "POST repos/acme/orders/pulls", "body": {"html_url": "https://example/1"}},
            {"call": "POST repos/acme/orders/pulls/167/reviews", "body": {"id": 1}},
            {"call": "PUT repos/acme/orders/pulls/167/reviews/1", "body": {}},
            {"call": "PUT repos/acme/orders/pulls/167/reviews/1/dismissals", "body": {}},
            {"call": "POST graphql", "body": {}}
        ]));
        let github = GithubApi::new();
        let target = repo();
        let pr = prw_types::PrNumber::new(167);
        let head: prw_types::CommitSha = "abcdef0".parse().unwrap();

        for (text, phrase) in [
            ("Approved on PR Watch.", "PR Watch"),
            ("Synced via ticket-workflow.", "ticket-workflow"),
            ("Written by Claude.", "Claude"),
            ("Fixed with Claude Code.", "Claude Code"),
            ("Drafted in Antigravity.", "Antigravity"),
            ("Co-Authored-By: Dev <dev@example.test>", "Co-Authored-By"),
            ("Checked in pr-watch.", "pr-watch"),
        ] {
            let body_file = s.root().join("bad-body.md");
            std::fs::write(&body_file, text).expect("body file");
            let clean_file = s.root().join("clean-body.md");
            std::fs::write(&clean_file, "Fixed retry timeout.").expect("clean file");
            let inline = [prw_core::githost::Inline {
                path: "src/lib.rs".into(),
                line: 10,
                body: text.into(),
            }];

            let check = |result: Wrote| match result {
                Wrote::Refused(why) => {
                    assert!(why.0.contains(phrase), "expected {phrase} in {}", why.0);
                }
                other => panic!("expected Refused for {phrase}, got {other:?}"),
            };
            check(github.comment(&target, pr, text));
            check(github.note(&target, pr, text));
            check(github.reply(&target, pr, "PRRT_1", text));
            check(github.edit_comment(&target, "1", text));
            check(github.edit_inline(&target, "1", text));
            check(github.edit(
                &target,
                pr,
                &prw_core::githost::Edit {
                    title: Some(text.into()),
                    ..prw_core::githost::Edit::default()
                },
            ));
            check(github.edit(
                &target,
                pr,
                &prw_core::githost::Edit {
                    body_file: Some(body_file.to_string_lossy().into_owned()),
                    ..prw_core::githost::Edit::default()
                },
            ));
            check(github.create_pr(&target, "feature/x", "main", text, &clean_file, false));
            check(github.create_pr(
                &target,
                "feature/x",
                "main",
                "Fix timeout",
                &body_file,
                false,
            ));
            check(github.review(
                &target,
                pr,
                prw_core::githost::ReviewEvent::Comment,
                &head,
                text,
                &[],
            ));
            check(github.review(
                &target,
                pr,
                prw_core::githost::ReviewEvent::Comment,
                &head,
                "",
                &inline,
            ));
            check(github.edit_review(&target, pr, "1", text));
            check(github.dismiss(&target, pr, "1", text));
        }
        assert!(s.github_seen().is_empty(), "{:?}", s.github_seen());
    }

    #[test]
    fn github_writes_allow_normal_text_markers_and_pr_watch_repos() {
        let prw_repo = prw_types::settings::Repo {
            repo: "acme/pr-watch-dev".parse().unwrap(),
            name: "pr-watch-dev".parse().unwrap(),
            host: String::new(),
            me: "me".parse().ok(),
            folder: String::new(),
        };
        let s = testkit::Sandbox::answering(&json!([
            {"call": "POST repos/acme/orders/issues/167/comments", "has": ["push-note"], "body": {"id": 2}},
            {"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 1}},
            {"call": "POST repos/acme/pr-watch-dev/issues/9/comments", "body": {"id": 3}},
            {"call": "POST repos/acme/pr-watch-dev/pulls", "body": {"html_url": "https://example/9"}}
        ]));
        let github = GithubApi::new();
        let pr = prw_types::PrNumber::new(167);

        assert_eq!(
            github.comment(&repo(), pr, "Fixed retry timeout on order checks."),
            Wrote::Done("1".into())
        );
        assert_eq!(
            github.comment(
                &repo(),
                pr,
                "<!-- pr-watch:push-note -->\nFixed retry timeout on order checks."
            ),
            Wrote::Done("2".into())
        );
        assert_eq!(
            github.comment(
                &prw_repo,
                prw_types::PrNumber::new(9),
                "Updated pr-watch guard for PR Watch."
            ),
            Wrote::Done("3".into())
        );
        let body_file = s.root().join("prw-body.md");
        std::fs::write(&body_file, "Updated pr-watch and ticket-workflow.").expect("body");
        assert_eq!(
            github.create_pr(
                &prw_repo,
                "fix/guard",
                "main",
                "Update pr-watch guard",
                &body_file,
                false
            ),
            Wrote::Done("https://example/9".into())
        );
        assert_eq!(s.github_seen().len(), 4);
    }
}
