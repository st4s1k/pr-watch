pub(crate) mod pr_merge {
    //! What prw does to a PR, part 4 end to end: what a PR needs to merge. `prw` runs as a program with real git on a temp
    //! bare remote, the fake gh and the fake claude. A new PR with nobody asked asks one reviewer once; after a push a
    //! teammate whose comments are answered is asked again, once; a red required check runs again once and then starts the
    //! check session (main red blames nobody); a wait holds the merge until it is cleared; the merged PR's branch goes
    //! when the page asks.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, main_checks, mine, open_prs_with, ticket_session};
    use common::gitworld::{kept, remote, stage, Remote, BRANCH, STACK};
    use common::server::Server;
    use common::World;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    pub(crate) const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;

    pub(crate) fn check(s: &Sandbox) {
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn state(s: &Sandbox, key: &str) -> String {
        kept(s, key)["state"].as_str().unwrap().to_string()
    }

    fn calls(s: &Sandbox, word: &str) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains(word))
            .collect()
    }

    pub(crate) fn asked(s: &Sandbox) -> Vec<String> {
        calls(s, "requested_reviewers")
    }

    /// The merged PRs' reviewers GitHub's search gives: ann and bob review, a bot and you do not count.
    pub(crate) fn search() -> Value {
        let reviewer =
            |login: &str, kind: &str| json!({"author": {"__typename": kind, "login": login}});
        answer(
        &["api", "graphql"],
        &["is:pr is:merged"],
        json!({"data": {"search": {"nodes": [{"author": {"login": "carl"}, "reviews": {"nodes": [
            reviewer("bob", "User"), reviewer("ann", "User"), reviewer("ci[bot]", "Bot"),
            reviewer("me", "User"), reviewer("carl", "User")]}}]}}})
        .to_string(),
    )
    }

    pub(crate) fn post() -> Value {
        answer(
            &["api", "-X", "POST"],
            &["requested_reviewers"],
            "{}".into(),
        )
    }

    pub(crate) fn review(by: &str, state: &str, head: &str) -> Value {
        json!({"author": {"login": by}, "state": state, "commit": {"oid": head}})
    }

    pub(crate) fn thread(id: &str, by: &str, last: &str) -> Value {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": "why?", "url": "u", "createdAt": "t"}]},
        "last": {"nodes": [{"author": {"login": last}}]}})
    }

    #[test]
    fn a_new_pr_with_nobody_asked_asks_one_reviewer_once() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        // PR Watch's sessions worked on both tickets
        ticket_session(&s, "ORD-5");
        ticket_session(&s, "ORD-6");
        let first = mine(167, ("h167", BRANCH, "main"), "clean");
        // GitHub asked ann for this one already (a code owner): nobody more is asked, now or later
        let (_, mut owned) = mine(169, ("h169", "feature/z-169", "main"), "clean");
        owned["reviewRequests"] = json!({"nodes": [{"requestedReviewer": {"login": "ann"}}]});
        let prs = vec![first, (169, owned)];
        open_prs_with(&s, &prs, vec![search(), post()]);
        check(&s);
        let one = asked(&s);
        assert_eq!(one.len(), 1, "{one:?}");
        assert!(
            one[0].contains("pulls/167/") && one[0].contains("reviewers[]=ann"),
            "{one:?}"
        );
        check(&s);
        assert_eq!(asked(&s).len(), 1, "once per PR");

        // a subtask's PR, after its story moved on: the next in turn
        let mut prs = prs;
        prs.push(mine(168, ("h168", STACK, "main"), "clean"));
        open_prs_with(&s, &prs, vec![search(), post()]);
        check(&s);
        let two = asked(&s);
        assert_eq!(two.len(), 2, "{two:?}");
        assert!(
            two[1].contains("pulls/168/") && two[1].contains("reviewers[]=bob"),
            "{two:?}"
        );
        check(&s);
        assert_eq!(asked(&s).len(), 2);
    }

    #[test]
    fn after_a_push_a_teammate_whose_comments_are_answered_is_asked_once() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let github = |head: &str| {
            let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
            node["reviews"] = json!({"nodes": [
            review("ann", "APPROVED", "old"), review("bob", "COMMENTED", "old"),
            review("cat", "COMMENTED", "old"), review("dan", "CHANGES_REQUESTED", "h1"),
            review("me", "COMMENTED", "old")]});
            node["reviewThreads"] =
                json!({"nodes": [thread("t-1", "bob", "bob"), thread("t-2", "cat", "me")]});
            open_prs_with(&s, &[(number, node)], vec![search(), post()]);
        };
        // dan's change request is at the head: it stands. ann's approval and cat's comments (answered) were given at an
        // earlier head; bob's comment still waits for an answer
        github("h1");
        check(&s);
        let sent = asked(&s);
        assert_eq!(sent.len(), 2, "{sent:?}");
        assert!(
            sent.iter().any(|call| call.contains("reviewers[]=ann")),
            "{sent:?}"
        );
        assert!(
            sent.iter().any(|call| call.contains("reviewers[]=cat")),
            "{sent:?}"
        );
        assert!(
            sent.iter().all(|call| !call.contains("reviewers[]=bob")),
            "{sent:?}"
        );
        check(&s);
        assert_eq!(asked(&s).len(), 2, "once per push");

        // another push: asked again, dan too, bob still not
        github("h2");
        check(&s);
        let sent = asked(&s);
        assert_eq!(sent.len(), 5, "{sent:?}");
        assert_eq!(
            sent.iter()
                .filter(|call| call.contains("reviewers[]=dan"))
                .count(),
            1
        );
        assert!(sent.iter().all(|call| !call.contains("reviewers[]=bob")));
    }

    /// GitHub's world for the red check: PR 167 at the remote's head with one required check failing.
    pub(crate) fn red(w: &World, remote: &Remote, more: Vec<Value>) {
        let failed = json!({"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true});
        red_with(w, remote, failed, more);
    }

    /// The same, with `context` as the head's one required check.
    fn red_with(w: &World, remote: &Remote, context: Value, more: Vec<Value>) {
        let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
        node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [context]}}}}]});
        node["reviews"] = json!({"nodes": [review("me", "COMMENTED", &remote.head)]});
        let mut answers = vec![
            answer(&["run", "list"], &[], "555\n".into()),
            answer(&["run", "rerun", "555"], &[], String::new()),
        ];
        answers.extend(more);
        open_prs_with(&w.s, &[(number, node)], answers);
    }

    fn session(w: &World, id: &str) -> Option<Value> {
        w.session(id)
    }

    #[test]
    fn a_red_check_runs_again_once_and_then_the_check_session_starts() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        red(&w, &remote, vec![]);
        let reruns = |w: &World| calls(&w.s, "run rerun");

        // main's own checks are red: the PR is not blamed, nothing runs again, no session starts
        let main_red = main_checks("failure");
        red(&w, &remote, vec![main_red]);
        check(&w.s);
        assert_eq!(state(&w.s, "orders#167"), "waits_for_github");
        assert!(reruns(&w).is_empty(), "{:?}", w.s.gh_calls());
        assert!(session(&w, session_id(Kind::Check, "ORD-5", "orders", "167")).is_none());

        // main is green: the red required check runs again, once
        let main_green = main_checks("success");
        red(&w, &remote, vec![main_green.clone()]);
        check(&w.s);
        assert_eq!(reruns(&w).len(), 1, "{:?}", reruns(&w));
        assert!(reruns(&w)[0].contains("-R acme/orders") && reruns(&w)[0].contains("--failed"));
        assert_eq!(state(&w.s, "orders#167"), "waits_for_github");
        assert!(
            session(&w, session_id(Kind::Check, "ORD-5", "orders", "167")).is_none(),
            "not before it ran again"
        );

        // still red at the next check: the check session starts in the PR's worktree, nothing runs a third time
        check(&w.s);
        assert_eq!(state(&w.s, "orders#167"), "check_failing");
        let started = session(&w, session_id(Kind::Check, "ORD-5", "orders", "167"))
            .expect("the check session");
        assert_eq!(started["pr"], "orders#167");
        assert_eq!(reruns(&w).len(), 1);
        check(&w.s);
        assert_eq!(w.sessions().len(), 1, "one check session, not two");

        // its word: the fix is staged and pushed in the PR's one commit
        stage(&w.s, "fix.txt", "the fix\n");
        let run = w.s.prw(&["check-staged", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "fix.txt"), "the fix");
        assert_eq!(state(&w.s, "orders#167"), "in_review");
        let late = w.s.prw(&["check-staged", "orders", "167"]);
        assert_eq!(
            late.code, 1,
            "a word with nothing running is refused: {}",
            late.out
        );
    }

    #[test]
    fn a_red_stale_main_alone_is_no_failing_check_no_rerun_and_no_session() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let stale = json!({"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE", "isRequired": true,
        "description": "main moved, update this branch", "createdAt": "2026-11-02T08:00:00Z"});
        red_with(&w, &remote, stale, vec![main_checks("success")]);
        check(&w.s);
        check(&w.s);
        assert_ne!(state(&w.s, "orders#167"), "check_failing");
        assert!(calls(&w.s, "run rerun").is_empty(), "{:?}", w.s.gh_calls());
        assert!(session(&w, session_id(Kind::Check, "ORD-5", "orders", "167")).is_none());
        let server = Server::start(&w.s, &[]);
        let card = &server.api("GET", "/api/status", &json!({})).json()["myPrs"][0];
        assert_eq!(card["staleMain"]["state"], "red");
        assert_eq!(card["ci"]["failing"], json!([]));
    }

    #[test]
    fn a_failing_check_can_be_your_call() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        red(&w, &remote, vec![]);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s, "orders#167"), "check_failing");
        let run =
            w.s.prw(&["check-call", "orders", "167", "The test needs a secret."]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        assert_eq!(state(&w.s, "orders#167"), "your_call");
    }

    /// The one required check of PR 167, named `test`, an Actions run.
    fn named_test() -> Value {
        json!({"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE",
        "isRequired": true, "completedAt": "2026-11-13T12:00:00Z",
        "detailsUrl": "https://github.com/acme/orders/actions/runs/555/job/9"})
    }

    fn failing_rows(w: &World, now: &str) -> (Value, Value) {
        let server = Server::start(&w.s, &[("PRW_NOW", now)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        let card = status["myPrs"][0].clone();
        (
            card["ci"]["failing"].clone(),
            card["ready"]["missing"].clone(),
        )
    }

    #[test]
    fn a_check_call_says_on_the_card_what_pr_watch_tried() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        red_with(&w, &remote, named_test(), vec![main_checks("success")]);
        let at = |now: &str, args: &[&str]| {
            let run = w.s.prw_with(&[("PRW_NOW", now)], "", args);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        at("2026-11-13T12:29:00Z", &["check", "--once"]);
        let mut again = named_test();
        again["completedAt"] = json!("2026-11-13T12:40:00Z");
        red_with(&w, &remote, again, vec![main_checks("success")]);
        at("2026-11-13T12:47:00Z", &["check", "--once"]);
        assert_eq!(state(&w.s, "orders#167"), "check_failing");
        let why = "The failure is outside the repo: the runner has no network.";
        at(
            "2026-11-13T12:48:00Z",
            &["check-call", "orders", "167", why],
        );
        assert_eq!(state(&w.s, "orders#167"), "your_call");

        let (rows, missing) = failing_rows(&w, "2026-11-13T12:50:00Z");
        assert_eq!(rows[0]["name"], "test");
        assert_eq!(rows[0]["rerun"]["by"], "app", "{rows}");
        assert_eq!(rows[0]["rerun"]["ok"], true);
        assert_eq!(rows[0]["rerun"]["at"], "2026-11-13T12:29:00Z");
        // The check ended after the rerun: the card says "failed again".
        assert_eq!(rows[0]["at"], "2026-11-13T12:40:00Z");
        assert_eq!(
            rows[0]["session"]["name"],
            session_id(Kind::Check, "ORD-5", "orders", "167")
        );
        assert_eq!(rows[0]["session"]["at"], "2026-11-13T12:47:00Z");
        let point = missing
            .as_array()
            .and_then(|all| all.iter().find(|point| point["kind"] == "sessioncall"))
            .unwrap_or_else(|| panic!("no session call in {missing}"));
        assert_eq!(point["say"], "The check session could not fix test");
        assert_eq!(point["words"], why);
    }

    /// A PR in Your call by its check session's call: two checks, the call at 12:48.
    fn called(w: &World, remote: &Remote) {
        red_with(w, remote, named_test(), vec![main_checks("success")]);
        let at = |now: &str, args: &[&str]| {
            let run = w.s.prw_with(&[("PRW_NOW", now)], "", args);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        at("2026-11-13T12:29:00Z", &["check", "--once"]);
        at("2026-11-13T12:47:00Z", &["check", "--once"]);
        at(
            "2026-11-13T12:48:00Z",
            &["check-call", "orders", "167", "no network"],
        );
        assert_eq!(state(&w.s, "orders#167"), "your_call");
    }

    #[test]
    fn try_the_fix_again_moves_your_call_to_check_failing_and_takes_up_the_same_session() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        called(&w, &remote);
        let id = session_id(Kind::Check, "ORD-5", "orders", "167");
        // a program that ends with no done is started again once, then the session is over
        for round in 0..2 {
            w.s.prw(&["send", id, "quit"]);
            assert!(
                common::wait(|| w.sessions().iter().all(|one| one["id"] != id)),
                "{round}"
            );
            assert_eq!(w.event("end", id, "end", "").code, 0);
        }
        assert_eq!(w.state_of(id), "ended");
        let server = Server::start(&w.s, &[("PRW_NOW", "2026-11-13T12:55:00Z")]);
        let press = |server: &Server| {
            server.api(
                "POST",
                "/api/action",
                &json!({"action": "check-again", "repo": "orders", "pr": 167}),
            )
        };
        let first = press(&server);
        assert_eq!(first.code, 200, "{}", first.body);
        let second = press(&server);
        server.stop();
        assert_eq!(second.code, 400, "{}", second.body);
        assert_eq!(state(&w.s, "orders#167"), "check_failing");
        assert_ne!(w.state_of(id), "ended");
        assert_eq!(w.sessions().len(), 1);
        assert!(w
            .session(&format!(
                "{}-2",
                crate::common::session_id(prw_core::session::Kind::Check, "ORD-5", "orders", "167")
            ))
            .is_none());
    }

    #[test]
    fn a_green_check_takes_the_pr_out_of_the_check_sessions_call() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        called(&w, &remote);
        let mut green = named_test();
        green["conclusion"] = json!("SUCCESS");
        red_with(&w, &remote, green, vec![main_checks("success")]);
        let run = w.s.prw_with(
            &[("PRW_NOW", "2026-11-13T13:10:00Z")],
            "",
            &["check", "--once"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(state(&w.s, "orders#167"), "waits_for_github");
    }

    #[test]
    fn your_rerun_says_re_running_on_the_card() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        red_with(&w, &remote, named_test(), vec![]);
        let run = w.s.prw_with(
            &[("PRW_NOW", "2026-11-13T23:30:00Z")],
            "",
            &["check", "--once"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&w.s, &[("PRW_NOW", "2026-11-13T23:38:00Z")]);
        let press = server.api(
            "POST",
            "/api/action",
            &json!({"action": "check-rerun", "repo": "orders", "pr": 167, "check": "test"}),
        );
        assert_eq!(press.code, 200, "{}", press.body);
        let status = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        let rerun = &status["myPrs"][0]["ci"]["failing"][0]["rerun"];
        assert_eq!(rerun["by"], "you", "{rerun}");
        assert_eq!(rerun["ok"], true);
        assert_eq!(rerun["at"], "2026-11-13T23:38:00Z");
        // The check ended before the press: the card says "re-running · started 23:38".
        assert_eq!(
            status["myPrs"][0]["ci"]["failing"][0]["at"],
            "2026-11-13T12:00:00Z"
        );
    }

    #[test]
    fn a_slow_press_holds_up_no_other_answer() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
        node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [named_test()]}}}}]});
        node["reviews"] = json!({"nodes": [review("me", "COMMENTED", &remote.head)]});
        let mut rerun = answer(&["run", "rerun", "555"], &[], String::new());
        rerun["sleep_ms"] = json!(1500);
        open_prs_with(
            &w.s,
            &[(number, node)],
            vec![answer(&["run", "list"], &[], "555\n".into()), rerun],
        );
        let run = w.s.prw_with(
            &[("PRW_NOW", "2026-11-13T23:30:00Z")],
            "",
            &["check", "--once"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        // one worker: a thread blocked by the press would stall the whole server
        let server = Server::start(
            &w.s,
            &[
                ("PRW_NOW", "2026-11-13T23:38:00Z"),
                ("TOKIO_WORKER_THREADS", "1"),
                ("PRW_TIME_SCALE", "4"),
            ],
        );
        std::thread::scope(|scope| {
            let press = scope.spawn(|| {
                server.api(
                    "POST",
                    "/api/action",
                    &json!({"action": "check-rerun", "repo": "orders", "pr": 167, "check": "test"}),
                )
            });
            std::thread::sleep(std::time::Duration::from_millis(300));
            let begun = std::time::Instant::now();
            // a second press, one that takes no lock
            let second = server.api("POST", "/api/action", &json!({"action": "pause-note-seen"}));
            assert_eq!(second.code, 200, "{}", second.body);
            assert!(
                begun.elapsed() < std::time::Duration::from_millis(700),
                "answered after {:?}",
                begun.elapsed()
            );
            let press = press.join().unwrap();
            assert_eq!(press.code, 200, "{}", press.body);
        });
        server.stop();
        let lines = common::loopworld::log(&w.s, "actions");
        assert!(
            lines
                .iter()
                .any(|line| line.contains("press check-rerun orders#167: ")
                    && line.ends_with(", 200")),
            "{lines:?}"
        );
    }

    #[test]
    fn a_check_without_an_actions_run_gets_no_rerun_line() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let mut outside = named_test();
        outside["detailsUrl"] = json!("https://ci.example.com/build/9");
        red_with(&w, &remote, outside, vec![main_checks("success")]);
        let run = w.s.prw_with(
            &[("PRW_NOW", "2026-11-13T12:29:00Z")],
            "",
            &["check", "--once"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let (rows, _) = failing_rows(&w, "2026-11-13T12:30:00Z");
        assert_eq!(rows[0]["name"], "test");
        assert_eq!(rows[0]["rerun"], json!(null), "{rows}");
    }

    /// Your PR 167 at `head`, reviewed by you, and approved by ann when `approval` says so; all green.
    fn approved(s: &Sandbox, head: &str, approval: bool, more: Vec<Value>) {
        let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
        let mut reviews = vec![review("me", "COMMENTED", head)];
        if approval {
            reviews.push(review("ann", "APPROVED", head));
        }
        node["reviews"] = json!({ "nodes": reviews });
        open_prs_with(s, &[(number, node)], more);
    }

    fn merges(s: &Sandbox) -> Vec<String> {
        calls(s, "pr merge")
    }

    #[test]
    fn a_wait_holds_the_merge_until_it_is_cleared() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let merge = || vec![answer(&["pr", "merge"], &[], String::new())];
        approved(&s, "h167", false, merge());
        check(&s);
        approved(&s, "h167", true, merge());
        // the story waits for someone outside GitHub: the mark holds the PR, the card says who
        let marked = s.prw(&[
            "wait",
            "orders",
            "167",
            "Lena",
            "which markets count as void?",
            "--story",
        ]);
        assert_eq!(marked.code, 0, "{}", marked.err);
        assert_eq!(marked.out.lines().count(), 1, "{}", marked.out);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
        let cards = s.prw(&["cards", "--json"]).json();
        assert_eq!(cards["cards"][0]["merge"]["kind"], "held");
        assert_eq!(cards["cards"][0]["merge"]["text"], "held: waits for Lena");
        assert_eq!(cards["cards"][0]["wait"]["mark"]["who"], "Lena");

        // cleared on the card: the next check merges it, with the head it read
        let server = Server::start(&s, &[]);
        let cleared = server.api(
            "POST",
            "/api/waits/clear",
            &json!({"ticket": "ORD-5", "repo": "orders", "pr": 167}),
        );
        assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
        let again = server.api(
            "POST",
            "/api/waits/clear",
            &json!({"ticket": "ORD-5", "repo": "orders", "pr": 167}),
        );
        assert_eq!(again.json()["ok"], true, "{}", again.body);
        server.stop();
        check(&s);
        let done = merges(&s);
        assert_eq!(done.len(), 1, "{done:?}");
        assert!(
            done[0].contains("167")
                && done[0].contains("--squash")
                && done[0].contains("--match-head-commit h167")
        );
        assert_eq!(state(&s, "orders#167"), "merged");

        // a mark that is set again by the word, and `unwait` takes it back
        let marked = s.prw(&["wait", "orders", "168", "Lena", "a question"]);
        assert_eq!(marked.code, 0, "{}", marked.err);
        let back = s.prw(&["unwait", "orders", "168"]);
        assert_eq!(back.code, 0, "{}", back.err);
        assert_eq!(back.out.lines().count(), 1, "{}", back.out);
    }

    #[test]
    fn a_pr_can_wait_for_another_pr_of_its_ticket() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let (_, mut base_node) = mine(168, ("h168", STACK, "main"), "clean");
        base_node["reviews"] = json!({"nodes": [review("me", "COMMENTED", "h168")]});
        let (number, mut node) = mine(167, ("h167", BRANCH, "main"), "clean");
        node["reviews"] = json!({"nodes": [review("me", "COMMENTED", "h167"), review("ann", "APPROVED", "h167")]});
        let world = |node: &Value| {
            let merge = vec![answer(&["pr", "merge"], &[], String::new())];
            open_prs_with(&s, &[(167, node.clone()), (168, base_node.clone())], merge);
        };
        let _ = number;
        world(&node);
        let marked = s.prw(&["wait", "orders", "167", "--after", "168"]);
        assert_eq!(marked.code, 0, "{}", marked.err);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
        let cards = s.prw(&["cards", "--json"]).json();
        let card = cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["key"] == "orders#167")
            .unwrap()
            .clone();
        assert_eq!(
            card["merge"]["text"],
            "held: waits for orders #168 to merge"
        );
        let server = Server::start(&s, &[]);
        let cleared = server.api(
            "POST",
            "/api/waits/after/clear",
            &json!({"repo": "orders", "pr": 167}),
        );
        assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
        server.stop();
        check(&s);
        assert_eq!(merges(&s).len(), 1, "{:?}", s.gh_calls());
    }

    #[test]
    fn the_page_removes_a_merged_pr_and_deletes_its_branch() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let (number, mut node) = mine(167, ("h167", BRANCH, "main"), "clean");
        let mut other = node.clone();
        other["number"] = json!(168);
        other["headRefName"] = json!("feature/y-168");
        // an open PR is built on 168's branch: GitHub would close it, so that branch stays
        let more = vec![
            answer(&["api", "-X", "DELETE"], &[], String::new()),
            answer(
                &["api"],
                &["state=open&base=feature%2Fy-168"],
                "170\n".into(),
            ),
            answer(&["api"], &["state=open&base="], String::new()),
            answer(&["api"], &["state=open&head="], String::new()),
        ];
        open_prs_with(
            &s,
            &[(number, node.clone()), (168, other.clone())],
            more.clone(),
        );
        check(&s);
        node["merged"] = json!(true);
        other["merged"] = json!(true);
        open_prs_with(&s, &[(number, node), (168, other)], more);
        check(&s);
        let server = Server::start(&s, &[]);
        let listed = |server: &Server| {
            server.api("GET", "/api/status", &json!({})).json()["merged"]["mine"]
                .as_array()
                .unwrap()
                .len()
        };
        assert_eq!(listed(&server), 2);

        // Delete branch: the branch goes on GitHub, once
        let deleted = server.api(
            "POST",
            "/api/merged/branch",
            &json!({"repo": "orders", "pr": 167}),
        );
        assert_eq!(deleted.json()["ok"], true, "{}", deleted.body);
        let sent = calls(&s, "-X DELETE");
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(
            sent[0].contains("repos/acme/orders/git/refs/heads/feature/x-167"),
            "{sent:?}"
        );
        let unknown = server.api(
            "POST",
            "/api/merged/branch",
            &json!({"repo": "orders", "pr": 999}),
        );
        assert_eq!(unknown.code, 404, "{}", unknown.body);
        let wrong = server.api("POST", "/api/merged/branch", &json!({"repo": "orders"}));
        assert_eq!(wrong.code, 400, "{}", wrong.body);

        // × takes one off the page, nothing on GitHub; Clear all takes the rest; Delete merged branches… does each
        let removed = server.api(
            "POST",
            "/api/merged/remove",
            &json!({"repo": "orders", "pr": 167}),
        );
        assert_eq!(removed.json()["ok"], true, "{}", removed.body);
        assert_eq!(listed(&server), 1);
        let many = server.api(
            "POST",
            "/api/merged/branches",
            &json!({"prs": [{"repo": "orders", "pr": 168}]}),
        );
        assert_eq!(many.code, 409, "{}", many.body);
        assert_eq!(many.json()["ok"], false, "{}", many.body);
        assert!(
            many.json()["message"].as_str().unwrap().contains("#170"),
            "{}",
            many.body
        );
        assert_eq!(many.json()["results"].as_array().unwrap().len(), 1);
        assert_eq!(
            calls(&s, "-X DELETE").len(),
            1,
            "a branch with an open PR on it stays"
        );
        let cleared = server.api(
            "POST",
            "/api/merged/clear",
            &json!({"prs": [{"repo": "orders", "pr": 168}]}),
        );
        assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
        assert_eq!(listed(&server), 0);
        server.stop();
    }
}

mod act_merge {
    //! The act of a merge, on its own: `prw` run as a program with the fake gh logging every call. With a required check
    //! red or a review asking for changes, the fake gh sees no merge call and the card says why; with Auto-merge off it
    //! sees none; approved and green it sees one, with the head read; a merge GitHub refuses shows GitHub's why and the PR
    //! is not marked Merged.
    use crate::common;

    use common::ghworld::{answer, main_checks, mine, open_prs_with};
    use common::gitworld::{kept, remote, BRANCH};
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    pub(crate) const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;
    pub(crate) const OFF: &str =
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn review_at(by: &str, state: &str, head: &str) -> Value {
        json!({"author": {"login": by}, "state": state, "commit": {"oid": head}})
    }

    /// Your PR 167, reviewed by you and approved by ann, as `change` leaves it; `merge` is what the fake gh says of the
    /// merge call: its stderr and exit code.
    pub(crate) fn github(s: &Sandbox, change: fn(&mut Value), merge: (&str, u64)) {
        github_at(s, "h167", change, merge);
    }

    /// `github` with the PR at `head`, approved there.
    fn github_at(s: &Sandbox, head: &str, change: fn(&mut Value), merge: (&str, u64)) {
        let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
        node["reviews"] = json!({"nodes": [review_at("me", "COMMENTED", head), review_at("ann", "APPROVED", head)]});
        change(&mut node);
        let mut said = answer(&["pr", "merge"], &[], String::new());
        said["stderr"] = json!(merge.0);
        said["code"] = json!(merge.1);
        // main's own checks are green
        let main = main_checks("success");
        open_prs_with(s, &[(number, node)], vec![said, main]);
    }

    pub(crate) fn quiet(_: &mut Value) {}

    pub(crate) fn check(s: &Sandbox) {
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    pub(crate) fn merges(s: &Sandbox) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("pr merge"))
            .collect()
    }

    pub(crate) fn state(s: &Sandbox) -> String {
        kept(s, "orders#167")["state"].as_str().unwrap().to_string()
    }

    /// Merge's own row of the card's ready check: the one of kind `merge`.
    fn merge_row(s: &Sandbox) -> Value {
        let cards = s.prw(&["cards", "--json"]).json();
        cards["cards"][0]["ready"]["missing"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["kind"] == "merge"))
            .cloned()
            .unwrap_or(Value::Null)
    }

    const POLICY: (&str, u64) = (
        "Pull request is not mergeable: the base branch policy prohibits the merge.",
        1,
    );

    pub(crate) fn line(s: &Sandbox) -> Value {
        s.prw(&["cards", "--json"]).json()["cards"][0]["merge"].clone()
    }

    pub(crate) fn start(config: &str) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(config);
        s
    }

    #[test]
    fn a_red_required_check_or_a_change_request_is_never_merged() {
        let s = start(ON);
        github(
            &s,
            |node| {
                node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
                {"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true}]}}}}]});
            },
            ("", 0),
        );
        check(&s);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
        assert_eq!(line(&s)["text"], "waits: a check failed");

        let s = start(ON);
        github(
            &s,
            |node| {
                node["reviews"]["nodes"].as_array_mut().unwrap().push(json!({"author": {"login": "bob"}, "state": "CHANGES_REQUESTED", "commit": {"oid": "h167"}}))
            },
            ("", 0),
        );
        check(&s);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
        assert_eq!(line(&s)["text"], "waits: changes requested");
        assert_ne!(state(&s), "merged");
    }

    #[test]
    fn merge_off_merges_nothing_and_the_card_says_merge_on_github() {
        let s = start(OFF);
        github(&s, quiet, ("", 0));
        check(&s);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
        assert_eq!(state(&s), "waits_for_github");
        let yours = |s: &Sandbox| {
            let url = s.prw(&["cards", "--json"]).json()["cards"][0]["url"].clone();
            json!({"kind": "merge-you", "text": "Merge on GitHub ↗", "url": url})
        };
        assert_eq!(line(&s), yours(&s), "Merge off: yours to merge");

        // on globally, but this card's switch is off
        let s = start(ON);
        github(&s, quiet, ("", 0));
        assert_eq!(
            s.prw(&["switch", "orders#167", "auto_merge", "off"]).code,
            0
        );
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.gh_calls());
        assert_eq!(line(&s), yours(&s), "the card's switch is off: the same");
    }

    #[test]
    fn approved_and_green_is_merged_once_with_the_head_it_read() {
        let s = start(ON);
        github(&s, quiet, ("", 0));
        check(&s);
        let done = merges(&s);
        assert_eq!(done.len(), 1, "{done:?}");
        assert!(
            done[0].contains("pr merge 167 -R acme/orders --squash --match-head-commit h167"),
            "{done:?}"
        );
        assert_eq!(state(&s), "merged");
        check(&s);
        assert_eq!(merges(&s).len(), 1, "a merged PR is not merged again");
    }

    #[test]
    fn a_refused_merge_is_tried_again_once_then_waits_for_you() {
        let s = start(ON);
        github(&s, quiet, POLICY);
        check(&s);
        assert_eq!(merges(&s).len(), 1);
        assert_eq!(state(&s), "merge_refused");
        let said = line(&s);
        assert_eq!(said["kind"], "refused");
        assert_eq!(said["yours"], false, "{said}");
        let first = merge_row(&s);
        assert_eq!(first["owner"], "GitHub", "{first}");
        assert_eq!(
            first["say"],
            "Not merged: Pull request is not mergeable: the base branch policy prohibits the merge. \
             · tried again at the next check",
            "{first}"
        );
        assert!(first["act"].is_null(), "{first}");
        check(&s);
        assert_eq!(merges(&s).len(), 2, "the next ready check tries it again");
        assert_eq!(state(&s), "merge_refused");
        let second = merge_row(&s);
        assert_eq!(second["owner"], "you", "{second}");
        assert_eq!(second["act"], "Try the merge again", "{second}");
        assert_eq!(second["again"]["do"], "merge-again", "{second}");
        assert!(
            second["say"]
                .as_str()
                .unwrap()
                .starts_with("Merge refused: Pull request is not mergeable"),
            "{second}"
        );
        check(&s);
        assert_eq!(merges(&s).len(), 2, "a second refusal at one head is yours");
        assert_eq!(state(&s), "merge_refused");
    }

    fn behind(node: &mut Value) {
        node["mergeStateStatus"] = json!("BEHIND");
    }

    fn clash(node: &mut Value) {
        node["mergeable"] = json!("CONFLICTING");
        node["mergeStateStatus"] = json!("DIRTY");
    }

    /// orders#167 refused twice at its head, so the card is the maintainer's.
    fn refused_twice(s: &Sandbox, head: &str) {
        github_at(s, head, quiet, POLICY);
        check(s);
        check(s);
        assert_eq!(state(s), "merge_refused");
        assert_eq!(merges(s).len(), 2);
    }

    fn moves(s: &Sandbox, event: &str) -> usize {
        let run = s.prw(&["state", "moves", "--json"]);
        run.out.matches(&format!("\"{event}\"")).count()
    }

    #[test]
    fn a_twice_refused_pr_whose_base_moved_goes_back_to_behind_main() {
        let s = start(ON);
        refused_twice(&s, "h167");
        check(&s);
        assert_eq!(state(&s), "merge_refused", "main unchanged: it stays");
        assert_eq!(moves(&s, "main_moved"), 0);
        github_at(&s, "h167", behind, POLICY);
        check(&s);
        check(&s);
        assert_eq!(state(&s), "behind_main");
        assert_eq!(moves(&s, "main_moved"), 1);
        assert_eq!(
            merges(&s).len(),
            2,
            "no third merge: the rebase comes first"
        );
    }

    #[test]
    fn a_twice_refused_pr_whose_base_clashed_goes_to_conflicts_with_main() {
        let s = start(ON);
        refused_twice(&s, "h167");
        github_at(&s, "h167", clash, POLICY);
        check(&s);
        check(&s);
        assert_eq!(state(&s), "conflicts_with_main");
        assert_eq!(moves(&s, "conflicts"), 1);
    }

    #[test]
    fn rebase_now_on_a_refused_pr_behind_main_rebases_it_with_no_refusal() {
        let s = start(ON);
        let remote = remote(&s);
        refused_twice(&s, &remote.head);
        remote.main_moves(&s, "c.txt", "from main\n");
        github_at(&s, &remote.head, behind, POLICY);
        check(&s);
        check(&s);
        assert_eq!(state(&s), "behind_main");
        let server = Server::start(&s, &[]);
        let got = server.api(
            "POST",
            "/api/action",
            &json!({"action": "rebase-now", "prs": ["orders#167"], "ask": false}),
        );
        server.stop();
        assert_eq!(got.code, 200, "{}", got.body);
        assert!(!got.body.contains("no rebase can start"), "{}", got.body);
        assert_ne!(remote.branch_head(&s), remote.head, "rebased and pushed");
    }

    #[test]
    fn a_refusal_at_a_new_head_is_tried_again() {
        let s = start(ON);
        github(&s, quiet, POLICY);
        check(&s);
        check(&s);
        assert_eq!(merges(&s).len(), 2);
        github_at(&s, "h168", quiet, POLICY);
        check(&s);
        assert_eq!(merges(&s).len(), 3, "a new head starts the count again");
        assert_eq!(merge_row(&s)["owner"], "GitHub");
    }

    #[test]
    fn a_merge_github_did_not_answer_counts_no_try() {
        let s = start(ON);
        github(
            &s,
            quiet,
            ("gh was stopped: its check ran past its limit", 1),
        );
        check(&s);
        assert_eq!(state(&s), "merging");
        github(&s, quiet, POLICY);
        check(&s);
        assert_eq!(state(&s), "merge_refused");
        assert_eq!(merge_row(&s)["owner"], "GitHub", "one refusal is not yours");
        check(&s);
        assert_eq!(merges(&s).len(), 3, "the refusal is tried again");
    }

    #[test]
    fn a_pr_merging_past_its_limit_that_nobody_moves_goes_to_your_call() {
        let s = start(ON);
        github(
            &s,
            quiet,
            ("gh was stopped: its check ran past its limit", 1),
        );
        check(&s);
        assert_eq!(state(&s), "merging");
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:watchlooks:orders#167', ?1)",
            [json!([1_893_423_200i64, 1_893_433_200i64, 1_893_443_200i64]).to_string()],
        )
        .unwrap();
        drop(db);
        let late = s.prw_with(
            &[("PRW_NOW", "2030-01-01T00:00:00Z")],
            "",
            &["check", "--once"],
        );
        assert_eq!(late.code, 0, "{}", late.err);
        assert_eq!(state(&s), "your_call", "{}", late.out);
    }

    #[test]
    fn a_refused_merge_with_no_words_says_gh_failed_as_its_reason() {
        let s = start(ON);
        github(&s, quiet, ("", 1));
        check(&s);
        check(&s);
        assert_eq!(state(&s), "merge_refused");
        assert_eq!(merge_row(&s)["say"], "Merge refused: gh failed · you");
    }

    #[test]
    fn try_the_merge_again_moves_a_twice_refused_pr_to_merging() {
        let s = start(ON);
        github(&s, quiet, POLICY);
        check(&s);
        check(&s);
        assert_eq!(state(&s), "merge_refused");
        let server = Server::start(&s, &[]);
        let press = |server: &Server| {
            server.api(
                "POST",
                "/api/action",
                &json!({"action": "merge-again", "repo": "orders", "pr": 167}),
            )
        };
        let first = press(&server);
        assert_eq!(first.code, 200, "{}", first.body);
        let second = press(&server);
        server.stop();
        assert_eq!(second.code, 400, "{}", second.body);
        assert_eq!(state(&s), "merging");
    }

    #[test]
    fn a_merge_stopped_with_its_check_is_no_refusal_and_waits_for_the_next_check() {
        let s = start(ON);
        github(
            &s,
            quiet,
            ("gh was stopped: its check ran past its limit", 1),
        );
        check(&s);
        assert_eq!(merges(&s).len(), 1);
        assert_eq!(
            state(&s),
            "merging",
            "it may have landed: the next check reads it, it is not kept as refused"
        );
        check(&s);
        assert_eq!(merges(&s).len(), 2, "the next check tries it again");
    }
}

mod act_merge_guards {
    //! The guards the old app put round a merge, run against `prw` with the fake gh logging every call: a PR into another
    //! branch than main, a second PR in the repo at the same check, a check outside the working hours, and gh logged in as
    //! someone else. Parity check of 2026-11-03 (dev/specs/rust-parity.md).
    use crate::common;

    use common::ghworld::{answer, main_checks, mine, open_prs_with};
    use common::gitworld::BRANCH;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    use super::act_merge::{line, merges, start, ON};

    const MERGED: &str = "pr merge 16";
    const HOURS: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_merge": {"on": true},
    "working_hours": {"on": true, "from": "08:00", "to": "19:00"}}"#;

    /// The merge answer of the fake gh and main's green checks, the answers every merge test needs.
    fn merge_answers() -> Vec<Value> {
        let mut said = answer(&["pr", "merge"], &[], String::new());
        said["code"] = json!(0);
        let main = main_checks("success");
        vec![said, main]
    }

    /// Your approved, green PR `number` into `base`.
    fn approved(number: u32, base: &str) -> (u32, Value) {
        let branch = if number == 167 {
            BRANCH
        } else {
            "feature/y-168"
        };
        let (number, mut node) = mine(number, (&format!("h{number}"), branch, base), "clean");
        let at = |by: &str, state: &str| json!({"author": {"login": by}, "state": state, "commit": {"oid": format!("h{number}")}});
        node["reviews"] = json!({"nodes": [at("me", "COMMENTED"), at("ann", "APPROVED")]});
        (number, node)
    }

    fn world(s: &Sandbox, prs: &[(u32, Value)], more: Vec<Value>) {
        let mut answers = more;
        answers.extend(merge_answers());
        open_prs_with(s, prs, answers);
    }

    fn merged(s: &Sandbox) -> usize {
        merges(s)
            .iter()
            .filter(|call| call.contains(MERGED))
            .count()
    }

    #[test]
    fn a_pr_into_another_branch_than_main_is_never_merged() {
        let s = start(ON);
        world(&s, &[approved(167, "release/1.0")], vec![]);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(merged(&s), 0, "{:?}", s.gh_calls());
        let said = line(&s);
        assert_eq!(said["kind"], "base", "{said}");
        assert_eq!(said["text"], "not merged: its base is release/1.0");
    }

    #[test]
    fn one_merge_per_repo_at_a_check_the_others_wait_for_the_next() {
        let s = start(ON);
        world(&s, &[approved(167, "main"), approved(168, "main")], vec![]);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(merged(&s), 1, "{:?}", merges(&s));
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            merged(&s),
            2,
            "the next check merges the other: {:?}",
            merges(&s)
        );
    }

    #[test]
    fn a_repo_that_could_not_be_read_at_this_check_merges_nothing() {
        let s = start(ON);
        world(&s, &[approved(167, "main"), approved(168, "main")], vec![]);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(merged(&s), 1, "{:?}", merges(&s));
        // GitHub answers the merge but not the read of the repo: the PR left in Merging waits
        s.world(&json!({ "answers": merge_answers() }).to_string());
        s.prw(&["check", "--once"]);
        assert_eq!(merged(&s), 1, "{:?}", merges(&s));
    }

    /// `check --once` of a world with one approved PR into main, with the clock at `now`.
    fn check_at(now: &str) -> (Sandbox, usize) {
        let s = start(HOURS);
        world(&s, &[approved(167, "main")], vec![]);
        let run = s.prw_with(
            &[("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")],
            "",
            &["check", "--once"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let count = merged(&s);
        (s, count)
    }

    #[test]
    fn nothing_is_merged_outside_the_working_hours() {
        let (s, count) = check_at("2026-11-02T22:00:00Z");
        assert_eq!(count, 0, "{:?}", s.gh_calls());
        assert_eq!(
            line(&s)["text"],
            "merges when approved and green",
            "Merge is on: nothing changes"
        );
    }

    #[test]
    fn inside_the_working_hours_it_is_merged() {
        let (s, count) = check_at("2026-11-02T10:00:00Z");
        assert_eq!(count, 1, "{:?}", s.gh_calls());
    }

    #[test]
    fn nothing_is_merged_while_gh_is_logged_in_as_someone_else() {
        let s = start(ON);
        let other = answer(&["api", "user"], &[], "mallory\n".into());
        world(&s, &[approved(167, "main")], vec![other]);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(merged(&s), 0, "{:?}", s.gh_calls());
        let errors = s.prw(&["errors", "--json"]).json()["errors"].to_string();
        assert!(
            errors.contains("mallory"),
            "Errors says who gh is: {errors}"
        );
    }
}

mod merged_list {
    //! The Merged lists, end to end: `prw check` reads merged PRs by their number, `prw serve` lists them with who merged,
    //! what their branch allows and the open PRs built on it; "Merged PRs stay for" (`merged_keep`) says how long.
    use crate::common;

    use common::ghworld::{answer, node, world_for};
    use common::server::Server;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const T0: &str = "2026-11-02T10:00:00Z";
    const HOUR_LATER: &str = "2026-11-02T11:00:00Z";
    const DAY_LATER: &str = "2026-11-03T12:00:00Z";

    fn config(keep: Option<u64>) -> String {
        let keep = keep.map_or(String::new(), |secs| format!(r#", "merged_keep": {secs}"#));
        format!(r#"{{"me": "me", "repos": [{{"repo": "acme/orders", "name": "orders"}}]{keep}}}"#)
    }

    /// A PR as GitHub reads it: `mine` says by whom, `merged` is the merger (None: still open), `branch` is whether its
    /// head branch is still there, `fork` whether it lives in another repo.
    fn pr(
        number: u32,
        who: &str,
        merged: Option<&str>,
        (branch, fork): (bool, bool),
    ) -> (u32, Value) {
        let name = format!("feature/x-{number}");
        let head = if branch {
            json!({"name": name})
        } else {
            Value::Null
        };
        let extra = json!({"merged": merged.is_some(), "closed": merged.is_some(), "headRef": head,
        "mergedBy": merged.map(|login| json!({"login": login})), "isCrossRepository": fork});
        (
            number,
            node(number, who, &format!("ORD-{number} A thing"), extra),
        )
    }

    fn check(s: &Sandbox, now: &str) {
        let run = s.prw_with(&[("PRW_NOW", now)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    /// GitHub's world for the next check: these PRs as they stand; only the open ones are listed as open.
    fn github(s: &Sandbox, prs: &[(u32, Value)]) {
        let open: String = prs
            .iter()
            .filter(|(_, node)| node["merged"] != true)
            .map(|(number, _)| format!("{number}\n"))
            .collect();
        s.world(
            &json!({"answers": [
                answer(&["api", "user"], &[], "me\n".into()),
                answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], open),
                answer(&["api", "graphql"], &["name=orders"], world_for(prs).to_string()),
            ]})
            .to_string(),
        );
    }

    fn merged(s: &Sandbox, now: &str) -> Value {
        let server = Server::start(s, &[("PRW_NOW", now)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        status["merged"].clone()
    }

    fn line<'a>(list: &'a Value, which: &str, number: u64) -> &'a Value {
        list[which]
            .as_array()
            .and_then(|lines| lines.iter().find(|one| one["number"] == number))
            .unwrap_or_else(|| panic!("#{number} is not in {which}: {list}"))
    }

    #[test]
    fn a_merged_line_says_who_merged_it_and_what_its_branch_allows() {
        let s = Sandbox::new(common::PRW);
        s.config(&config(None));
        let open = |merger: Option<&str>| {
            vec![
                pr(201, "lena", merger.map(|_| "sam"), (true, false)),
                pr(202, "me", merger.map(|_| "me"), (false, false)),
                pr(203, "lena", merger.map(|_| "sam"), (true, true)),
                pr(204, "me", merger.map(|_| "sam"), (true, false)),
            ]
        };
        // an open PR is built on 204's branch: GitHub would close it, so 204's line says "used"
        let mut before = open(None);
        let mut built = pr(205, "me", None, (true, false));
        built.1["baseRefName"] = json!("feature/x-204");
        before.push(built.clone());
        github(&s, &before);
        check(&s, T0);
        let mut after = open(Some("x"));
        after.push(built);
        github(&s, &after);
        check(&s, T0);

        let list = merged(&s, T0);
        let there = line(&list, "prs", 201);
        assert_eq!(there["mergedBy"], "sam", "{there}");
        assert_eq!(there["byYou"], false);
        assert_eq!(there["branchState"], "there");
        assert_eq!(there["usedBy"], json!([]));
        let gone = line(&list, "mine", 202);
        assert_eq!(gone["mergedBy"], "me", "{gone}");
        assert_eq!(gone["byYou"], true);
        assert_eq!(
            gone["branchState"], "deleted",
            "a line whose branch is gone"
        );
        assert_eq!(line(&list, "prs", 203)["branchState"], "fork");
        let used = line(&list, "mine", 204);
        assert_eq!(used["branchState"], "used", "{used}");
        assert_eq!(used["usedBy"], json!([205]));
    }

    #[test]
    fn the_window_reads_the_merged_lists_and_recent_from_prw_serve() {
        let s = Sandbox::new(common::PRW);
        s.config(&config(None));
        github(&s, &[pr(240, "lena", None, (true, false))]);
        check(&s, T0);
        github(&s, &[pr(240, "lena", Some("sam"), (true, false))]);
        check(&s, T0);
        let server = Server::start(
            &s,
            &[("PRW_NOW", HOUR_LATER), ("PRW_ZONE_OFFSET_MINUTES", "0")],
        );
        let merged = server.page("/api/merged");
        assert_eq!(merged.code, 200, "{}", merged.body);
        let merged = merged.json();
        let row = &merged["prs"]["rows"][0];
        assert_eq!(row["meta"], "#240 \u{b7} sam \u{b7} 10:00", "{merged}");
        assert_eq!(merged["prs"]["heading"], "Merged today", "{merged}");
        assert!(merged["mine"].is_null(), "{merged}");
        let none = server.page("/api/merged?repo=api").json();
        assert!(none["prs"].is_null(), "another repo has none: {none}");

        // the app's own moves (a session starting or ending) come and go with timing, so the first sight is
        // looked for on every page: it is the oldest line, and its page depends on how many lines came after it
        let first = server.page("/api/recent?page=1");
        assert_eq!(first.code, 200, "{}", first.body);
        let first = first.json();
        let mut items: Vec<Value> = first["items"].as_array().unwrap().clone();
        for page in 2..=first["pages"].as_u64().unwrap() {
            let more = server.page(&format!("/api/recent?page={page}")).json();
            items.extend(more["items"].as_array().unwrap().iter().cloned());
        }
        let recent = json!({"items": items});
        let kinds: Vec<&str> = items
            .iter()
            .map(|item| item["kind"].as_str().unwrap())
            .collect();
        assert!(
            kinds.contains(&"new"),
            "the first sight is a new PR: {recent}"
        );
        let new = recent["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["kind"] == "new")
            .unwrap();
        assert_eq!(
            new["url"], "https://github.com/acme/orders/pull/240",
            "{new}"
        );
        let none = server.page("/api/recent?repo=api").json();
        assert!(none["items"].as_array().unwrap().is_empty(), "{none}");
        server.stop();
    }

    #[test]
    fn a_branch_deleted_by_hand_after_the_merge_is_seen_at_the_next_check() {
        let s = Sandbox::new(common::PRW);
        s.config(&config(None));
        github(&s, &[pr(210, "iurii", None, (true, false))]);
        check(&s, T0);
        // merged by its author with the branch still there
        github(&s, &[pr(210, "iurii", Some("iurii"), (true, false))]);
        check(&s, T0);
        assert_eq!(line(&merged(&s, T0), "prs", 210)["branchState"], "there");
        // someone deletes the branch on GitHub; the merged PR is read again
        github(&s, &[pr(210, "iurii", Some("iurii"), (false, false))]);
        check(&s, HOUR_LATER);
        let list = merged(&s, HOUR_LATER);
        let one = line(&list, "prs", 210);
        assert_eq!(one["branchState"], "deleted", "{one}");
        assert_eq!(one["mergedBy"], "iurii");
        assert_eq!(one["byYou"], false);
    }

    #[test]
    fn merged_prs_stay_for_the_time_the_setting_says_and_none_at_zero() {
        for (keep, at, shown) in [
            (None, DAY_LATER, 0),
            (None, HOUR_LATER, 1),
            (Some(7200), HOUR_LATER, 1),
            (Some(1800), HOUR_LATER, 0),
            (Some(0), T0, 0),
        ] {
            let s = Sandbox::new(common::PRW);
            s.config(&config(keep));
            github(&s, &[pr(220, "lena", None, (true, false))]);
            check(&s, T0);
            github(&s, &[pr(220, "lena", Some("sam"), (true, false))]);
            check(&s, T0);
            let list = merged(&s, at);
            let count = list["prs"].as_array().unwrap().len();
            assert_eq!(count, shown, "merged_keep {keep:?} at {at}: {list}");
        }
    }

    #[test]
    fn delete_branch_leaves_a_fork_alone_and_a_refusal_shows_on_its_line() {
        let s = Sandbox::new(common::PRW);
        s.config(&config(None));
        let both = |merger: Option<&str>| {
            vec![
                pr(230, "lena", merger, (true, true)),
                pr(231, "lena", merger, (true, false)),
            ]
        };
        github(&s, &both(None));
        check(&s, T0);
        github(&s, &both(Some("sam")));
        check(&s, T0);
        let delete = |number: u64| {
            let server = Server::start(&s, &[("PRW_NOW", T0)]);
            let reply = server.api(
                "POST",
                "/api/merged/branch",
                &json!({"repo": "orders", "pr": number}),
            );
            let list = server.api("GET", "/api/status", &json!({})).json()["merged"].clone();
            server.stop();
            (reply, list)
        };
        let (reply, _) = delete(230);
        assert_eq!(reply.code, 409, "{}", reply.body);
        assert!(
            s.gh_calls()
                .iter()
                .all(|call| !call.join(" ").contains("-X DELETE")),
            "a fork's branch is never deleted from here: {:?}",
            s.gh_calls()
        );
        // GitHub refuses the other one (no right to delete there): its line says why
        let world = |delete: Value| {
            s.world(
                &json!({"answers": [answer(&["api"], &["state=open"], String::new()), delete]})
                    .to_string(),
            );
        };
        world(
            json!({"args": ["api", "-X", "DELETE"], "stderr": "Resource not accessible by integration", "code": 1}),
        );
        let (reply, list) = delete(231);
        assert_eq!(reply.code, 502, "{}", reply.body);
        let one = line(&list, "prs", 231);
        assert_eq!(one["branchState"], "there", "{one}");
        assert!(
            one["refused"].as_str().unwrap().contains("not accessible"),
            "{one}"
        );
        // allowed later: it goes, and the refusal with it
        world(answer(&["api", "-X", "DELETE"], &[], String::new()));
        let (reply, list) = delete(231);
        assert_eq!(reply.code, 200, "{}", reply.body);
        let one = line(&list, "prs", 231);
        assert_eq!(one["branchState"], "deleted", "{one}");
        assert_eq!(one["refused"], Value::Null);
    }
}

mod merge_error_words {
    #[test]
    fn the_merge_errors_keep_their_words() {
        use prw_core::wire::refused;
        use prw_merge::Error;
        assert_eq!(Error::NoAnswer("no answer".into()).to_string(), "no answer");
        assert_eq!(
            Error::Sessions(prw_sessions::Error::NotKept("s1".into())).to_string(),
            "s1 is not kept"
        );
        let stored = Error::from(refused("the checkout said no"));
        assert_eq!(stored.to_string(), "the checkout said no");
        let bad = "nonsense".parse::<prw_core::prkey::PrKey>().unwrap_err();
        let said = bad.to_string();
        assert_eq!(Error::from(bad).to_string(), said);
    }
}
