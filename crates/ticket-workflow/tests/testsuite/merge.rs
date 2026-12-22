pub(crate) mod pr_merge {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{
        answer, approved_on_main, base_tip, main_checks, mine, node, open_prs, open_prs_with,
    };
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
        s.github_seen()
            .into_iter()
            .filter(|call| call.contains(word))
            .collect()
    }

    pub(crate) fn asked(s: &Sandbox) -> Vec<String> {
        calls(s, "requested_reviewers")
    }

    pub(crate) fn search() -> Value {
        let reviewer =
            |login: &str, kind: &str| json!({"author": {"__typename": kind, "login": login}});
        answer(
        &["api", "graphql"],
        &["is:pr is:merged"],
        &json!({"data": {"search": {"nodes": [{"author": {"login": "carl"}, "reviews": {"nodes": [
            reviewer("bob", "User"), reviewer("ann", "User"), reviewer("ci[bot]", "Bot"),
            reviewer("me", "User"), reviewer("carl", "User")]}}]}}})
        .to_string(),
    )
    }

    pub(crate) fn post() -> Value {
        json!({"call": "POST ", "has": ["requested_reviewers"], "body": {}})
    }

    pub(crate) fn review(by: &str, state: &str, head: &str) -> Value {
        json!({"author": {"login": by}, "state": state, "commit": {"oid": head}})
    }

    pub(crate) fn red(w: &World, remote: &Remote, more: Vec<Value>) {
        let failed = json!({"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true});
        red_with(w, remote, &failed, more);
    }

    fn red_with(w: &World, remote: &Remote, context: &Value, more: Vec<Value>) {
        let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
        node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [context]}}}}]});
        node["reviews"] = json!({"nodes": [review("me", "COMMENTED", &remote.head)]});
        let mut answers = vec![
            json!({"call": "GET repos/acme/orders/actions/runs", "body": {"workflow_runs": [{"id": 555, "conclusion": "failure"}]}}),
            json!({"call": "POST repos/acme/orders/actions/runs/555/rerun-failed-jobs", "body": {}}),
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
        let reruns = |w: &World| calls(&w.s, "rerun-failed-jobs");

        let main_red = main_checks("failure");
        red(&w, &remote, vec![main_red]);
        check(&w.s);
        assert_eq!(state(&w.s, "orders#167"), "waits_for_approval");
        assert!(reruns(&w).is_empty(), "{:?}", w.s.github_seen());
        assert!(session(&w, session_id(Kind::Check, "ORD-5", "orders", "167")).is_none());

        let main_green = main_checks("success");
        red(&w, &remote, vec![main_green.clone()]);
        check(&w.s);
        assert_eq!(reruns(&w).len(), 1, "{:?}", reruns(&w));
        assert!(reruns(&w)[0].contains("repos/acme/orders/actions/runs/555/rerun-failed-jobs"));
        assert_eq!(state(&w.s, "orders#167"), "waits_for_approval");
        assert!(
            session(&w, session_id(Kind::Check, "ORD-5", "orders", "167")).is_none(),
            "not before it ran again"
        );

        check(&w.s);
        assert_eq!(state(&w.s, "orders#167"), "check_failing");
        let started = session(&w, session_id(Kind::Check, "ORD-5", "orders", "167"))
            .expect("the check session");
        assert_eq!(started["pr"], "orders#167");
        assert_eq!(reruns(&w).len(), 1);
        check(&w.s);
        assert_eq!(w.sessions().len(), 1, "one check session, not two");

        stage(&w.s, "fix.txt", "the fix\n");
        let run = w.s.prw(&["check-staged", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "fix.txt"), "the fix");
        assert_eq!(state(&w.s, "orders#167"), "waits_for_approval");
        let late = w.s.prw(&["check-staged", "orders", "167"]);
        assert_eq!(
            late.code, 1,
            "a word with nothing running is refused: {}",
            late.out
        );
    }

    #[test]
    fn the_check_session_starts_with_its_brief() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        red(&w, &remote, vec![main_checks("success")]);
        check(&w.s);
        check(&w.s);
        let started = session(&w, session_id(Kind::Check, "ORD-5", "orders", "167"))
            .expect("the check session");
        let command = started["command"].to_string();
        assert!(command.contains("check-staged orders 167"), "{command}");
        assert!(command.contains("check-call orders 167"), "{command}");
    }

    #[test]
    fn the_rerun_button_refuses_a_pr_that_is_not_my_open_pr() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let (number, mut pr_node) = mine(167, ("a000167", BRANCH, "main"), "clean");
        pr_node["author"] = json!({"login": "ann"});
        open_prs_with(&s, &[(number, pr_node)], vec![]);
        check(&s);
        let server = Server::start(&s, &[]);
        let reply = server.press_button(prw_action::action::Button::CheckRerun {
            pr: Server::pr("orders", 167),
            check: "test",
        });
        server.stop();
        assert_eq!(reply.json()["ok"], false, "{}", reply.body);
        assert!(
            reply.json()["message"]
                .as_str()
                .unwrap_or("")
                .contains("is not one of your open PRs"),
            "{}",
            reply.body
        );
        assert!(
            calls(&s, "rerun-failed-jobs").is_empty(),
            "{:?}",
            s.github_seen()
        );

        let s2 = Sandbox::new(common::PRW);
        s2.config(CONFIG);
        let (number, pr_node) = mine(167, ("a000167", BRANCH, "main"), "clean");
        open_prs_with(&s2, &[(number, pr_node)], vec![]);
        check(&s2);
        let closed = node(
            167,
            "me",
            "ORD-5 Add the thing",
            &json!({"headRefOid": "a000167", "headRefName": BRANCH, "baseRefName": "main", "closed": true}),
        );
        open_prs_with(&s2, &[(167, closed)], vec![]);
        check(&s2);
        let server2 = Server::start(&s2, &[]);
        let reply2 = server2.press_button(prw_action::action::Button::CheckRerun {
            pr: Server::pr("orders", 167),
            check: "test",
        });
        server2.stop();
        assert_eq!(reply2.json()["ok"], false, "{}", reply2.body);
        assert!(
            reply2.json()["message"]
                .as_str()
                .unwrap_or("")
                .contains("is not one of your open PRs"),
            "{}",
            reply2.body
        );
        assert!(
            calls(&s2, "rerun-failed-jobs").is_empty(),
            "{:?}",
            s2.github_seen()
        );
    }

    #[test]
    fn a_red_stale_main_alone_is_no_failing_check_no_rerun_and_no_session() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let stale = json!({"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE", "isRequired": true,
        "description": "main moved, update this branch", "createdAt": "2026-11-02T08:00:00Z"});
        red_with(&w, &remote, &stale, vec![main_checks("success")]);
        check(&w.s);
        check(&w.s);
        assert_ne!(state(&w.s, "orders#167"), "check_failing");
        assert!(
            calls(&w.s, "rerun-failed-jobs").is_empty(),
            "{:?}",
            w.s.github_seen()
        );
        assert!(session(&w, session_id(Kind::Check, "ORD-5", "orders", "167")).is_none());
        let server = Server::start(&w.s, &[]);
        let card = &server.api("GET", "/api/status", &json!({})).json()["myPrs"][0];
        assert_eq!(card["staleMain"]["state"], "red");
        assert_eq!(card["ci"]["failing"], json!([]));
    }

    #[test]
    fn a_pr_on_a_red_base_branch_is_not_re_run_and_on_a_green_one_it_is() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let failed = json!({"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true});
        let (number, mut pr_node) = mine(167, (&remote.head, BRANCH, "feature-x"), "clean");
        pr_node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [failed]}}}}]});
        pr_node["reviews"] = json!({"nodes": [review("me", "COMMENTED", &remote.head)]});
        let base_answers = |checks: Value| {
            vec![
                common::ghworld::commit_checks("feature-x", &checks),
                json!({"call": "GET repos/acme/orders/actions/runs", "body": {"workflow_runs": [{"id": 555, "conclusion": "failure"}]}}),
                json!({"call": "POST repos/acme/orders/actions/runs/555/rerun-failed-jobs", "body": {}}),
            ]
        };

        open_prs_with(
            &w.s,
            &[(number, pr_node.clone())],
            base_answers(json!([{"name": "ci", "status": "completed", "conclusion": "failure"}])),
        );
        check(&w.s);
        assert!(
            calls(&w.s, "rerun-failed-jobs").is_empty(),
            "{:?}",
            w.s.github_seen()
        );
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        assert_eq!(
            prw_store::keep::Keep::on(&db)
                .note_get(prw_pr::engine::MAIN_RED, "orders:feature-x")
                .unwrap()
                .as_deref(),
            Some("1")
        );

        open_prs_with(&w.s, &[(number, pr_node)], base_answers(json!([])));
        check(&w.s);
        assert_eq!(
            calls(&w.s, "rerun-failed-jobs").len(),
            1,
            "{:?}",
            w.s.github_seen()
        );
    }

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
        red_with(&w, &remote, &named_test(), vec![main_checks("success")]);
        let at = |now: &str, args: &[&str]| {
            let run = w.s.prw_with(&[("PRW_NOW", now)], "", args);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        at("2026-11-13T12:29:00Z", &["check", "--once"]);
        let mut again = named_test();
        again["completedAt"] = json!("2026-11-13T12:40:00Z");
        red_with(&w, &remote, &again, vec![main_checks("success")]);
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

    fn called(w: &World, remote: &Remote) {
        red_with(w, remote, &named_test(), vec![main_checks("success")]);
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
        w.crash_end("end", id);
        let server = Server::start(&w.s, &[("PRW_NOW", "2026-11-13T12:55:00Z")]);
        let press = |server: &Server| {
            server.press_button(prw_action::action::Button::CheckAgain(Server::pr(
                "orders", 167,
            )))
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
        red_with(&w, &remote, &green, vec![main_checks("success")]);
        let run = w.s.prw_with(
            &[("PRW_NOW", "2026-11-13T13:10:00Z")],
            "",
            &["check", "--once"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(state(&w.s, "orders#167"), "waits_for_approval");
    }

    #[test]
    fn a_slow_press_holds_up_no_other_answer() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
        node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [named_test()]}}}}]});
        node["reviews"] = json!({"nodes": [review("me", "COMMENTED", &remote.head)]});
        let mut rerun = json!({"call": "POST repos/acme/orders/actions/runs/555/rerun-failed-jobs", "body": {}});
        rerun["sleep_ms"] = json!(1500);
        open_prs_with(
            &w.s,
            &[(number, node)],
            vec![
                json!({"call": "GET repos/acme/orders/actions/runs", "body": {"workflow_runs": [{"id": 555, "conclusion": "failure"}]}}),
                rerun,
            ],
        );
        let run = w.s.prw_with(
            &[("PRW_NOW", "2026-11-13T23:30:00Z")],
            "",
            &["check", "--once"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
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
                server.press_button(prw_action::action::Button::CheckRerun {
                    pr: Server::pr("orders", 167),
                    check: "test",
                })
            });
            std::thread::sleep(std::time::Duration::from_millis(300));
            let begun = std::time::Instant::now();
            let second = server.press_button_async(prw_action::action::Button::PauseNoteSeen);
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

    fn approved(s: &Sandbox, head: &str, approval: bool, more: Vec<Value>) {
        let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
        let mut reviews = vec![review("me", "COMMENTED", head)];
        if approval {
            reviews.push(review("ann", "APPROVED", head));
            approved_on_main(&mut node);
        }
        node["reviews"] = json!({ "nodes": reviews });
        open_prs_with(s, &[(number, node)], more);
    }

    fn merges(s: &Sandbox) -> Vec<String> {
        calls(s, "/merge ")
    }

    #[test]
    fn a_wait_holds_the_merge_until_it_is_cleared() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let merge =
            || vec![json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"], "body": {}})];
        approved(&s, "a000167", false, merge());
        check(&s);
        approved(&s, "a000167", true, merge());
        let marked = s.prw(&[
            "wait",
            "orders",
            "167",
            "Lena",
            "which orders count as gifts?",
            "--story",
        ]);
        assert_eq!(marked.code, 0, "{}", marked.err);
        assert_eq!(marked.out.lines().count(), 1, "{}", marked.out);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.github_seen());
        let cards = s.prw(&["cards", "--json"]).json();
        assert_eq!(cards["cards"][0]["merge"]["kind"], "held");
        assert_eq!(cards["cards"][0]["merge"]["text"], "held: waits for Lena");
        assert_eq!(cards["cards"][0]["wait"]["mark"]["who"], "Lena");

        let server = Server::start(&s, &[]);
        let pr = Server::pr("orders", 167);
        let cleared = server.wait_clear(&pr, "ORD-5");
        assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
        let again = server.wait_clear(&pr, "ORD-5");
        assert_eq!(again.json()["ok"], true, "{}", again.body);
        server.stop();
        check(&s);
        let done = merges(&s);
        assert_eq!(done.len(), 1, "{done:?}");
        assert!(
            done[0].contains("pulls/167/merge")
                && done[0].contains(r#""merge_method":"squash""#)
                && done[0].contains(r#""sha":"a000167""#)
        );
        assert_eq!(state(&s, "orders#167"), "merged");

        let marked = s.prw(&["wait", "orders", "168", "Lena", "a question"]);
        assert_eq!(marked.code, 0, "{}", marked.err);
        let back = s.prw(&["unwait", "orders", "168"]);
        assert_eq!(back.code, 0, "{}", back.err);
        assert_eq!(back.out.lines().count(), 1, "{}", back.out);
    }

    #[test]
    fn the_wait_press_sets_the_mark_and_an_empty_who_is_refused() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        approved(&s, "a000167", false, vec![]);
        check(&s);
        let server = Server::start(&s, &[]);
        let ok = server.wait_set(&prw_answers::actions::WaitSet {
            pr: Server::pr("orders", 167),
            ticket: String::new(),
            who: "Lena".into(),
            what: "q".into(),
            link: String::new(),
            story: false,
        });
        assert_eq!(ok.code, 200, "{}", ok.body);
        assert_eq!(ok.json()["ok"], true, "{}", ok.body);
        let cards = s.prw(&["cards", "--json"]).json();
        assert_eq!(cards["cards"][0]["wait"]["mark"]["who"], "Lena");

        let bad = server.wait_set(&prw_answers::actions::WaitSet {
            pr: Server::pr("orders", 167),
            ticket: String::new(),
            who: String::new(),
            what: "q".into(),
            link: String::new(),
            story: false,
        });
        assert_eq!(bad.code, 400, "{}", bad.body);
        assert_eq!(bad.json()["ok"], false, "{}", bad.body);
        assert!(
            bad.json()["message"]
                .as_str()
                .unwrap_or("")
                .contains("send {"),
            "{}",
            bad.body
        );
        server.stop();
    }

    #[test]
    fn each_new_wait_is_told_to_the_session_once() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        approved(&s, "a000167", false, vec![]);
        check(&s);
        let ask_count = || -> i64 {
            let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
            db.read(|tx| {
                tx.query_row(
                    "SELECT COUNT(*) FROM chat_messages WHERE kind = 'ask'",
                    [],
                    |row| row.get(0),
                )
            })
            .unwrap()
        };

        assert_eq!(s.prw(&["wait", "orders", "167", "you", "first"]).code, 0);
        assert_eq!(ask_count(), 1);
        assert_eq!(s.prw(&["wait", "orders", "167", "you", "second"]).code, 0);
        assert_eq!(ask_count(), 2);
        assert_eq!(
            s.prw(&["wait", "orders", "167", "you", "second", "--story"])
                .code,
            0
        );
        assert_eq!(ask_count(), 3);
        assert_eq!(
            s.prw(&["wait", "orders", "167", "you", "second", "--story"])
                .code,
            0
        );
        assert_eq!(ask_count(), 3);
    }

    #[test]
    fn a_pr_can_wait_for_another_pr_of_its_ticket() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let (_, mut base_node) = mine(168, ("a000168", STACK, "main"), "clean");
        base_node["reviews"] = json!({"nodes": [review("me", "COMMENTED", "a000168")]});
        let (number, mut node) = mine(167, ("a000167", BRANCH, "main"), "clean");
        node["reviews"] = json!({"nodes": [review("me", "COMMENTED", "a000167"), review("ann", "APPROVED", "a000167")]});
        approved_on_main(&mut node);
        let world = |node: &Value| {
            let merge = vec![
                json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"], "body": {}}),
            ];
            open_prs_with(&s, &[(167, node.clone()), (168, base_node.clone())], merge);
        };
        let _ = number;
        world(&node);
        let marked = s.prw(&["wait", "orders", "167", "--after", "168"]);
        assert_eq!(marked.code, 0, "{}", marked.err);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.github_seen());
        assert_eq!(
            waiting_card(&s)["merge"]["text"],
            "held: waits for orders #168 to merge"
        );
        let server = Server::start(&s, &[]);
        let cleared = server.wait_after_clear(&Server::pr("orders", 167));
        assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
        server.stop();
        check(&s);
        assert_eq!(merges(&s).len(), 1, "{:?}", s.github_seen());
    }

    fn a_week_after_the_first_pr_ended(end: &str) -> (Sandbox, Value) {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let mut first = mine(168, ("a000168", STACK, "main"), "clean");
        let waiting = mine(167, ("a000167", BRANCH, "main"), "clean");
        open_prs(&s, &[waiting.clone(), first.clone()]);
        let marked = s.prw(&["wait", "orders", "167", "--after", "168"]);
        assert_eq!(marked.code, 0, "{}", marked.err);
        check(&s);
        assert_eq!(waiting_card(&s)["wait"]["after"]["pr"], "orders #168");
        first.1[end] = json!(true);
        open_prs(&s, &[waiting.clone(), first]);
        check(&s);
        assert_eq!(state(&s, "orders#168"), end);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "UPDATE states SET since = 1 WHERE tbl = 'pr' AND key = 'orders#168'",
                [],
            )
        })
        .unwrap();
        let daily = s.prw(&["daily"]);
        assert_eq!(daily.code, 0, "{}", daily.err);
        open_prs(&s, &[waiting]);
        check(&s);
        let card = waiting_card(&s);
        (s, card)
    }

    fn waiting_card(s: &Sandbox) -> Value {
        s.prw(&["cards", "--json"]).json()["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["key"] == "orders#167")
            .unwrap()
            .clone()
    }

    fn picture_kept(s: &Sandbox, key: &str) -> bool {
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let picture = prw_store::keep::Keep::on(&db).picture("pr", key).unwrap();
        picture.is_some()
    }

    #[test]
    fn a_pr_stays_free_a_week_after_the_pr_it_waited_for_merged() {
        let (s, card) = a_week_after_the_first_pr_ended("merged");
        assert_eq!(card["wait"]["after"], Value::Null, "{}", card["merge"]);
        assert!(picture_kept(&s, "orders#168"));
    }

    #[test]
    fn a_pr_still_says_a_week_later_that_the_pr_it_waits_for_closed_unmerged() {
        let (s, card) = a_week_after_the_first_pr_ended("closed");
        assert_eq!(card["merge"]["text"], "held: orders #168 closed unmerged");
        let missing = card["ready"]["missing"].as_array().unwrap();
        assert!(
            missing
                .iter()
                .any(|row| row["kind"] == "afterClosed" && row["act"] == "Clear"),
            "{missing:?}"
        );
        assert!(picture_kept(&s, "orders#168"));
    }

    #[test]
    fn clearing_a_wait_set_on_the_ticket_or_story_resumes_the_pr() {
        let setup_behind = |s: &Sandbox| {
            let (number, mut node) = mine(167, ("a000167", BRANCH, "main"), "behind");
            node["reviews"] = json!({"nodes": [review("me", "COMMENTED", "a000167")]});
            open_prs_with(s, &[(number, node)], vec![]);
            check(s);
        };
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        setup_behind(&s);
        assert_eq!(
            s.prw(&["wait", "orders", "167", "Lena", "q", "--story"])
                .code,
            0
        );
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "UPDATE states SET state = 'your_call' WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
            )
        })
        .unwrap();
        let out = s.prw(&["unwait", "orders", "167"]);
        assert_eq!(out.code, 0, "{}", out.err);
        assert!(
            out.out.contains("orders#167 waits for nobody now"),
            "{}",
            out.out
        );
        assert_ne!(state(&s, "orders#167"), "your_call");

        let s2 = Sandbox::new(common::PRW);
        s2.config(CONFIG);
        setup_behind(&s2);
        let db2 = prw_store::store::open(&s2.state().join("pr-watch.db")).unwrap();
        prw_store::claimed::Claims(&db2)
            .keep_read(
                std::sync::Arc::new(json!({"rows": [{"key": "ORD-5", "subtask": true, "parent": {"key": "ORD-1"}}], "family": []})),
            )
            .unwrap();
        assert_eq!(
            s2.prw(&["wait", "orders", "167", "Lena", "q", "--story"])
                .code,
            0
        );
        db2.write(|tx| {
            tx.exec(
                "UPDATE states SET state = 'your_call' WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
            )
        })
        .unwrap();
        let out2 = s2.prw(&["unwait", "orders", "167"]);
        assert_eq!(out2.code, 0, "{}", out2.err);
        assert!(
            out2.out.contains("orders#167 waits for nobody now"),
            "{}",
            out2.out
        );
        assert_ne!(state(&s2, "orders#167"), "your_call");
    }

    #[test]
    fn the_page_removes_a_merged_pr_and_deletes_its_branch() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let (number, mut node) = mine(167, ("a000167", BRANCH, "main"), "clean");
        node["headRef"] = json!({"name": BRANCH, "target": {"oid": "a000167",
            "history": {"nodes": [{"oid": "a000167", "messageHeadline": "A thing"}]}}});
        let mut other = node.clone();
        other["number"] = json!(168);
        other["headRefName"] = json!("feature/y-168");
        let mut third = node.clone();
        third["number"] = json!(169);
        third["headRefName"] = json!("feature/z-169");
        let more = vec![
            json!({"call": "DELETE repos/acme/orders/git/refs/heads/", "body": {}}),
            base_tip("a000167"),
            json!({"call": "GET repos/acme/orders/pulls?state=open&base=feature%2Fy-168", "body": [{"number": 170}]}),
            json!({"call": "GET repos/acme/orders/pulls?state=open&base=", "body": []}),
            json!({"call": "GET repos/acme/orders/pulls?state=open&head=", "body": []}),
        ];
        open_prs_with(
            &s,
            &[
                (number, node.clone()),
                (168, other.clone()),
                (169, third.clone()),
            ],
            more.clone(),
        );
        check(&s);
        node["merged"] = json!(true);
        other["merged"] = json!(true);
        third["merged"] = json!(true);
        open_prs_with(&s, &[(number, node), (168, other), (169, third)], more);
        check(&s);
        let server = Server::start(&s, &[]);
        let listed = |server: &Server| {
            server.api("GET", "/api/status", &json!({})).json()["merged"]["mine"]
                .as_array()
                .unwrap()
                .len()
        };
        assert_eq!(listed(&server), 3);

        let merged_pr = |repo: &str, pr: u64| prw_answers::merged::MergedPr {
            repo: repo.into(),
            pr: prw_types::PrNumber::new(pr),
        };
        let branch = |pr: u64| prw_answers::merged::MergedBranch {
            pr: merged_pr("orders", pr),
            tip: "a000167".parse().ok(),
        };
        let deleted = server.merged_press(&prw_answers::merged::MergedPress::Branch(branch(167)));
        assert_eq!(deleted.json()["ok"], true, "{}", deleted.body);
        let sent = calls(&s, "DELETE ");
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(
            sent[0].contains("repos/acme/orders/git/refs/heads/feature/x-167"),
            "{sent:?}"
        );
        let unknown = server.merged_press(&prw_answers::merged::MergedPress::Branch(branch(999)));
        assert_eq!(unknown.code, 404, "{}", unknown.body);
        let wrong = server.merged_press(&prw_answers::merged::MergedPress::Branch(branch(0)));
        assert_eq!(wrong.code, 400, "{}", wrong.body);

        let removed = server.merged_press(&prw_answers::merged::MergedPress::Remove(merged_pr(
            "orders", 167,
        )));
        assert_eq!(removed.json()["ok"], true, "{}", removed.body);
        assert_eq!(listed(&server), 2);
        let many = server.merged_press(&prw_answers::merged::MergedPress::Branches(vec![
            branch(169),
            branch(168),
        ]));
        assert_eq!(many.json()["ok"], false, "{}", many.body);
        assert_eq!(
            many.json()["message"],
            "Deleted 1 of 2 merged branches on GitHub; Not deleted: #170 is open on feature/y-168; GitHub would close it"
        );
        let refused = many.json()["refused"].as_array().unwrap().clone();
        assert_eq!(refused.len(), 1, "{}", many.body);
        assert_eq!(refused[0]["pr"], 168, "{}", many.body);
        assert_eq!(
            refused[0]["message"],
            "Not deleted: #170 is open on feature/y-168; GitHub would close it"
        );
        let sent = calls(&s, "DELETE ");
        assert_eq!(
            sent.len(),
            2,
            "a branch with an open PR on it stays: {sent:?}"
        );
        assert!(sent[1].contains("feature/z-169"), "{sent:?}");
        let cleared = server.merged_press(&prw_answers::merged::MergedPress::Clear(vec![
            merged_pr("orders", 168),
            merged_pr("orders", 169),
        ]));
        assert_eq!(cleared.json()["ok"], true, "{}", cleared.body);
        assert_eq!(listed(&server), 0);
        server.stop();
    }

    #[test]
    fn a_merged_pr_you_removed_stays_off_the_list_after_a_check_and_a_restart() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let (number, mut node) = mine(167, ("a000167", BRANCH, "main"), "clean");
        let mut other = node.clone();
        other["number"] = json!(168);
        other["headRefName"] = json!("feature/y-168");
        let more = vec![
            json!({"call": "DELETE repos/acme/orders/git/refs/heads/", "body": {}}),
            json!({"call": "GET repos/acme/orders/pulls?state=open&base=feature%2Fy-168", "body": [{"number": 170}]}),
            json!({"call": "GET repos/acme/orders/pulls?state=open&base=", "body": []}),
            json!({"call": "GET repos/acme/orders/pulls?state=open&head=", "body": []}),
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
        let numbers = |server: &Server| -> Vec<u64> {
            let mut listed: Vec<u64> = server.api("GET", "/api/status", &json!({})).json()
                ["merged"]["mine"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["number"].as_u64().unwrap())
                .collect();
            listed.sort_unstable();
            listed
        };
        let server = Server::start(&s, &[]);
        assert_eq!(numbers(&server), [167, 168]);
        let removed = server.merged_press(&prw_answers::merged::MergedPress::Remove(
            prw_answers::merged::MergedPr {
                repo: "orders".into(),
                pr: prw_types::PrNumber::new(167),
            },
        ));
        assert_eq!(removed.json()["ok"], true, "{}", removed.body);
        assert_eq!(numbers(&server).len(), 1);
        server.stop();

        check(&s);
        let server = Server::start(&s, &[]);
        assert_eq!(numbers(&server), [168], "after a check and a restart");
        server.stop();

        check(&s);
        let server = Server::start(&s, &[]);
        assert_eq!(numbers(&server), [168], "after a second check and restart");
        server.stop();
    }

    const HOLD: &str = "Hold until the bootstrap job has run on dev and staging.
- Bootstrap job ran on dev | gh run list --workflow bootstrap --env dev -L 1
- Bootstrap job ran on staging | https://example.invalid/runs/43
- Fix for the job failure merged | | orders#168
- Columns filled, see orders#169 | select count(*) from cols where filled is null";

    fn held_world(s: &Sandbox, fix: &Value) {
        let (number, node) = mine(167, ("a000167", BRANCH, "main"), "clean");
        open_prs_with(s, &[(number, node), (168, fix.clone())], vec![]);
        check(s);
    }

    fn held_card(s: &Sandbox) -> Value {
        let server = Server::start(s, &[]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == 167)
            .unwrap_or_else(|| panic!("no card 167 in {status:#}"))
            .clone()
    }

    fn statuses(card: &Value) -> Vec<&str> {
        card["wait"]["mark"]["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["status"].as_str().unwrap())
            .collect()
    }

    fn met_kept(s: &Sandbox) -> i64 {
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT count(*) FROM serve WHERE name LIKE 'note:met:%'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn hold(s: &Sandbox) {
        let set = s.prw(&["wait", "orders", "167", "you", HOLD]);
        assert_eq!(set.code, 0, "{}", set.err);
    }

    #[test]
    fn a_hold_counts_its_conditions() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let fix = node(168, "ann", "Fix the job", &json!({}));
        held_world(&s, &fix);
        hold(&s);
        let card = held_card(&s);
        assert_eq!(card["mineState"]["word"], "Your go · 0 of 4 met");
        assert_eq!(
            statuses(&card),
            ["you check", "you check", "not met", "you check"]
        );
        let conditions = &card["wait"]["mark"]["conditions"];
        assert_eq!(
            (
                &conditions[0]["check"]["kind"],
                &conditions[1]["check"]["kind"]
            ),
            (&json!("command"), &json!("link"))
        );
        assert_eq!(conditions[2]["pr"]["state"], "open");
        assert_eq!(
            conditions[2]["pr"]["url"],
            "https://github.com/acme/orders/pull/168"
        );
        assert_eq!(
            (
                &conditions[3]["names"][0]["key"],
                &conditions[3]["names"][0]["state"]
            ),
            (&json!("orders#169"), &json!("")),
            "a PR named only in a text decides nothing"
        );

        let mut closed = fix.clone();
        closed["closed"] = json!(true);
        held_world(&s, &closed);
        let card = held_card(&s);
        let third = &card["wait"]["mark"]["conditions"][2];
        assert_eq!(
            (&third["status"], &third["gone"], &third["pr"]["state"]),
            (&json!("not met"), &json!(true), &json!("closed"))
        );

        let mut merged = fix;
        merged["merged"] = json!(true);
        held_world(&s, &merged);
        let card = held_card(&s);
        assert_eq!(card["mineState"]["word"], "Your go · 1 of 4 met");
        assert_eq!(statuses(&card)[2], "met");
    }

    #[test]
    fn mark_met_stays_until_the_hold_is_set_again() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        held_world(&s, &node(168, "ann", "Fix the job", &json!({})));
        hold(&s);
        let server = Server::start(&s, &[]);
        let met = press_met(&server, 4);
        assert_eq!(met.json()["ok"], true, "{}", met.body);
        let wrong = press_met(&server, 9);
        assert_eq!(wrong.code, 400, "{}", wrong.body);
        assert!(wrong.body.contains("no condition 9"), "{}", wrong.body);
        server.stop();
        let card = held_card(&s);
        let fourth = &card["wait"]["mark"]["conditions"][3];
        assert_eq!(
            (&fourth["status"], &fourth["by"]),
            (&json!("met"), &json!("you"))
        );
        assert!(fourth["at"].as_str().is_some_and(|at| !at.is_empty()));
        assert_eq!(card["mineState"]["word"], "Your go · 1 of 4 met");

        held_world(&s, &node(168, "ann", "Fix the job", &json!({})));
        assert_eq!(
            statuses(&held_card(&s))[3],
            "met",
            "it stays after a new read"
        );
        hold(&s);
        assert_eq!(
            statuses(&held_card(&s))[3],
            "you check",
            "a hold set again starts over"
        );
        assert_eq!(met_kept(&s), 0);

        let server = Server::start(&s, &[]);
        assert_eq!(press_met(&server, 4).json()["ok"], true);
        server.stop();
        assert_eq!(met_kept(&s), 1);
        let cleared = s.prw(&["unwait", "orders", "167"]);
        assert_eq!(cleared.code, 0, "{}", cleared.err);
        assert_eq!(met_kept(&s), 0, "a cleared hold leaves no mark");
    }

    #[test]
    fn a_condition_on_a_pr_it_does_not_follow_is_yours_to_check() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        held_world(&s, &node(168, "ann", "Fix the job", &json!({})));
        let what = "Hold until the upstream fix ships.\n- Upstream fix merged | | other#5";
        let set = s.prw(&["wait", "orders", "167", "you", what]);
        assert_eq!(set.code, 0, "{}", set.err);
        let card = held_card(&s);
        let first = &card["wait"]["mark"]["conditions"][0];
        assert_eq!(
            (&first["status"], &first["pr"]["key"], &first["pr"]["state"]),
            (&json!("you check"), &json!("other#5"), &json!(""))
        );
        let server = Server::start(&s, &[]);
        assert_eq!(press_met(&server, 1).json()["ok"], true);
        server.stop();
        let card = held_card(&s);
        assert_eq!(statuses(&card), ["met"]);
        assert_eq!(card["mineState"]["word"], "Your go \u{b7} 1 of 1 met");
    }

    fn press_met(server: &Server, n: usize) -> common::server::Reply {
        server.wait_met(&Server::pr("orders", 167), n)
    }
}

mod act_merge {
    use crate::common;

    use common::ghworld::{approved_on_main, main_checks, mine, open_prs_with};
    use common::gitworld::{kept, remote, BRANCH};
    use common::server::Server;
    use common::PRW;
    use prw_action::action::{Button, LoopButton};
    use prw_store::power::Power;
    use prw_types::statedir::StateDir;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    pub(crate) const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;
    pub(crate) const MANUAL: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}, "check_interval": 0}"#;
    pub(crate) const OFF: &str =
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn review_at(by: &str, state: &str, head: &str) -> Value {
        json!({"author": {"login": by}, "state": state, "commit": {"oid": head}})
    }

    pub(crate) fn github(s: &Sandbox, change: fn(&mut Value), merge: (&str, u64)) {
        github_at(s, "a000167", change, merge);
    }

    fn github_at(s: &Sandbox, head: &str, change: fn(&mut Value), merge: (&str, u64)) {
        let said = if merge.1 == 0 {
            json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"], "body": {}})
        } else {
            let body = if merge.0.is_empty() {
                Value::Null
            } else {
                json!({"message": merge.0})
            };
            json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"], "status": 422, "body": body})
        };
        github_with(s, head, change, said);
    }

    fn github_with(s: &Sandbox, head: &str, change: fn(&mut Value), said: Value) {
        let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
        node["reviews"] = json!({"nodes": [review_at("me", "COMMENTED", head), review_at("ann", "APPROVED", head)]});
        approved_on_main(&mut node);
        change(&mut node);
        let main = main_checks("success");
        open_prs_with(s, &[(number, node)], vec![said, main]);
    }

    pub(crate) fn quiet(_: &mut Value) {}

    pub(crate) fn check(s: &Sandbox) {
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    pub(crate) fn merges(s: &Sandbox) -> Vec<String> {
        s.github_seen()
            .into_iter()
            .filter(|call| call.contains("/merge "))
            .collect()
    }

    pub(crate) fn state(s: &Sandbox) -> String {
        kept(s, "orders#167")["state"].as_str().unwrap().to_string()
    }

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
        assert!(merges(&s).is_empty(), "{:?}", s.github_seen());
        assert_eq!(line(&s)["text"], "waits: a check failed");

        let s = start(ON);
        github(
            &s,
            |node| {
                node["reviews"]["nodes"].as_array_mut().unwrap().push(json!({"author": {"login": "bob"}, "state": "CHANGES_REQUESTED", "commit": {"oid": "a000167"}}));
            },
            ("", 0),
        );
        check(&s);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.github_seen());
        assert_eq!(line(&s)["text"], "waits: changes requested");
        assert_ne!(state(&s), "merged");
    }

    #[test]
    fn merge_off_merges_nothing_and_the_card_says_merge_on_github() {
        let s = start(OFF);
        github(&s, quiet, ("", 0));
        check(&s);
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.github_seen());
        assert_eq!(state(&s), "ready_to_merge");
        let yours = |s: &Sandbox| {
            let url = s.prw(&["cards", "--json"]).json()["cards"][0]["url"].clone();
            json!({"kind": "merge-you", "text": "Merge on GitHub ↗", "url": url})
        };
        assert_eq!(line(&s), yours(&s), "Merge off: yours to merge");

        let s = start(ON);
        github(&s, quiet, ("", 0));
        assert_eq!(
            s.prw(&["switch", "orders#167", "auto_merge", "off"]).code,
            0
        );
        check(&s);
        assert!(merges(&s).is_empty(), "{:?}", s.github_seen());
        assert_eq!(line(&s), yours(&s), "the card's switch is off: the same");
    }

    #[test]
    fn a_switch_given_by_the_full_repo_turns_off_the_cards_own_switch() {
        let s = start(ON);
        github(&s, quiet, ("", 0));
        let said = s.prw(&["switch", "acme/orders#167", "auto_merge", "off"]);
        assert_eq!(said.code, 0, "{}", said.out);
        check(&s);
        assert!(
            merges(&s).is_empty(),
            "said {:?}, yet merged: {:?}",
            said.out,
            s.github_seen()
        );
    }

    #[test]
    fn a_switch_for_an_unknown_repo_is_refused_and_stores_nothing() {
        let s = start(ON);
        let said = s.prw(&["switch", "other/unknown#167", "auto_merge", "off"]);
        assert_ne!(said.code, 0, "{}", said.out);
        assert!(said.err.contains("not a repo prw watches"), "{}", said.err);
        let conn = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        assert_eq!(
            prw_store::keep::Keep::on(&conn)
                .switch("other/unknown#167", "auto_merge")
                .unwrap(),
            None
        );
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
            "Not merged: Pull request is not mergeable: the base branch policy prohibits the merge. (HTTP 422) \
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

    pub(crate) fn press_merge_again(server: &Server, number: u32) -> Value {
        let pr = Server::pr("orders", u64::from(number));
        let reply = server.press_button(Button::MergeAgain(pr));
        assert_eq!(reply.code, 200, "{}", reply.body);
        reply.json()
    }

    fn merged_soon(s: &Sandbox) {
        for _ in 0..200 {
            if state(s) == "merged" {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("still {}: {:?}", state(s), s.github_seen());
    }

    #[test]
    fn try_the_merge_again_merges_with_no_other_press_in_manual() {
        let s = start(MANUAL);
        refused_twice(&s, "a000167");
        github(&s, quiet, ("", 0));
        let server = Server::start(&s, &[]);

        let said = press_merge_again(&server, 167);

        assert_eq!(said["message"], "orders #167: tries the merge again now");
        merged_soon(&s);
        server.stop();
        assert_eq!(merges(&s).len(), 3, "one merge for one press");
    }

    #[test]
    fn try_the_merge_again_while_shut_down_merges_after_power_on() {
        let s = start(ON);
        refused_twice(&s, "a000167");
        github(&s, quiet, ("", 0));
        Power::of(&StateDir::new(s.state())).set(false).unwrap();
        let server = Server::start(&s, &[]);

        let said = press_merge_again(&server, 167);

        assert_eq!(
            said["message"],
            "orders #167: tries the merge again after Power on"
        );
        assert_eq!(state(&s), "merging");
        assert_eq!(merges(&s).len(), 2, "no check runs while shut down");
        let on = server.press_button_async(Button::Loop(LoopButton::PowerOn));
        assert_eq!(on.code, 200, "{}", on.body);
        merged_soon(&s);
        server.stop();
        assert_eq!(merges(&s).len(), 3);
    }

    #[test]
    fn a_twice_refused_pr_whose_base_moved_goes_back_to_behind_main() {
        let s = start(ON);
        refused_twice(&s, "a000167");
        check(&s);
        assert_eq!(state(&s), "merge_refused", "main unchanged: it stays");
        assert_eq!(moves(&s, "main_moved"), 0);
        github_at(&s, "a000167", behind, POLICY);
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
        refused_twice(&s, "a000167");
        github_at(&s, "a000167", clash, POLICY);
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
        let got = server.press_button(prw_action::action::Button::RebaseNow {
            keys: vec!["orders#167"],
            ask: false,
        });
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
        github_at(&s, "a000168", quiet, POLICY);
        check(&s);
        assert_eq!(merges(&s).len(), 3, "a new head starts the count again");
        assert_eq!(merge_row(&s)["owner"], "GitHub");
    }

    #[test]
    fn a_pr_merging_past_its_limit_that_nobody_moves_goes_to_your_call() {
        let s = start(ON);
        github_with(
            &s,
            "a000167",
            quiet,
            json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"], "drop": true}),
        );
        check(&s);
        assert_eq!(state(&s), "merging");
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
            "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:watchlooks:orders#167', ?1)",
            [json!([1_893_423_200i64, 1_893_433_200i64, 1_893_443_200i64]).to_string()],
        )
        })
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
        assert_eq!(merge_row(&s)["say"], "Merge refused:  (HTTP 422) · you");
    }
}

mod act_merge_guards {
    use crate::common;

    use common::ghworld::{approved_on_main, main_checks, mine, open_prs_with};
    use std::time::Duration;

    use common::gitworld::{kept, BRANCH};
    use common::server::Server;
    use prw_action::action::{Button, LoopButton};
    use prw_store::power::Power;
    use prw_types::statedir::StateDir;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    use super::act_merge::{check, line, merges, press_merge_again, start, state, MANUAL, ON};

    const MERGED: &str = "pulls/16";
    const HOURS: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_merge": {"on": true},
    "working_hours": {"on": true, "from": "08:00", "to": "19:00"}}"#;

    fn merge_answers() -> Vec<Value> {
        let said = json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"], "body": {}});
        let main = main_checks("success");
        vec![said, main]
    }

    fn approved(number: u32, base: &str) -> (u32, Value) {
        let branch = if number == 167 {
            BRANCH
        } else {
            "feature/y-168"
        };
        let (number, mut node) = mine(number, (&format!("a{number:06}"), branch, base), "clean");
        let at = |by: &str, state: &str| json!({"author": {"login": by}, "state": state, "commit": {"oid": format!("a{number:06}")}});
        node["reviews"] = json!({"nodes": [at("me", "COMMENTED"), at("ann", "APPROVED")]});
        approved_on_main(&mut node);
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
        assert_eq!(merged(&s), 0, "{:?}", s.github_seen());
        let said = line(&s);
        assert_eq!(said["kind"], "base", "{said}");
        assert_eq!(said["text"], "not merged: its base is release/1.0");
    }

    #[test]
    fn a_pr_one_approval_short_is_not_tried_and_merges_once_at_the_second_approval() {
        let s = start(ON);
        let (number, mut node) = approved(167, "main");
        node["reviewDecision"] = json!("REVIEW_REQUIRED");
        node["mergeStateStatus"] = json!("BLOCKED");
        world(&s, &[(number, node.clone())], vec![]);
        check(&s);
        check(&s);
        assert_eq!(merged(&s), 0, "{:?}", s.github_seen());
        assert_eq!(state(&s), "waits_for_approval");
        assert_eq!(line(&s)["text"], "waits for an approval");

        let second = json!({"author": {"login": "bob"}, "authorAssociation": "MEMBER", "id": "",
            "url": "", "body": "", "createdAt": "", "submittedAt": null, "state": "APPROVED",
            "commit": {"oid": "a000167"}});
        node["reviews"]["nodes"]
            .as_array_mut()
            .expect("reviews")
            .push(second);
        node["reviewDecision"] = json!("APPROVED");
        node["mergeStateStatus"] = json!("CLEAN");
        world(&s, &[(number, node)], vec![]);
        check(&s);
        assert_eq!(merged(&s), 1, "{:?}", s.github_seen());
        assert_eq!(state(&s), "merged");
    }

    #[test]
    fn one_check_merges_one_pr_per_repo() {
        let s = start(ON);
        world(&s, &[approved(167, "main"), approved(168, "main")], vec![]);
        check(&s);
        assert_eq!(merges(&s).len(), 1, "{:?}", s.github_seen());
        check(&s);
        assert_eq!(merges(&s).len(), 2, "{:?}", s.github_seen());
    }

    const PAIR: [u32; 2] = [167, 168];

    fn pair_refused_twice_in_manual() -> Sandbox {
        let s = start(MANUAL);
        let prs = PAIR.map(|number| approved(number, "main"));
        let refused = json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"],
            "status": 422, "body": {"message": "not mergeable"}});
        world(&s, &prs, vec![refused]);
        check(&s);
        check(&s);
        assert_eq!(states(&s, &PAIR), ["merge_refused"; 2]);
        assert_eq!(merges(&s).len(), 4);
        world(&s, &prs, vec![]);
        s
    }

    fn checks(server: &Server) -> u64 {
        server.runtime.watcher.status()["checks"].as_u64().unwrap()
    }

    fn soon(what: &str, done: impl Fn() -> bool) {
        for _ in 0..200 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("never came: {what}");
    }

    fn assert_ends_after(server: &Server, count: u64) {
        soon("the last check", || checks(server) >= count);
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(checks(server), count);
    }

    fn check_that_waits_in_its_read(s: &Sandbox) -> Server {
        let mut main = main_checks("success");
        main["until"] = json!("go.mark");
        let prs = PAIR.map(|number| approved(number, "main"));
        let mut answers = merge_answers();
        answers.insert(0, main);
        open_prs_with(s, &prs, answers);
        let seen = s.github_seen().len();
        let server = Server::start(s, &[]);
        server.runtime.watcher.ask_check();
        soon("the read", || s.github_seen().len() > seen);
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(checks(&server), 0);
        server
    }

    fn let_go(s: &Sandbox) {
        std::fs::write(s.root().join("go.mark"), "").unwrap();
    }

    #[test]
    fn two_prs_pressed_inside_the_read_of_a_check_merge_at_the_two_checks_after_it() {
        let s = pair_refused_twice_in_manual();
        let server = check_that_waits_in_its_read(&s);

        for number in PAIR {
            assert_eq!(
                press_merge_again(&server, number)["message"],
                format!("orders #{number}: tries the merge again now")
            );
        }
        let_go(&s);
        assert_ends_after(&server, 3);

        server.stop();
        assert_eq!(states(&s, &PAIR), ["merged"; 2]);
        assert_eq!(merges(&s).len(), 6, "one merge for each press");
    }

    #[test]
    fn a_change_request_that_came_before_the_press_stops_a_merge_on_an_older_read() {
        let s = pair_refused_twice_in_manual();
        let server = check_that_waits_in_its_read(&s);
        let (number, mut node) = approved(167, "main");
        node["reviews"]["nodes"].as_array_mut().unwrap().push(json!(
            {"author": {"login": "bob"}, "state": "CHANGES_REQUESTED", "commit": {"oid": "a000167"}}
        ));
        node["reviewDecision"] = json!("CHANGES_REQUESTED");
        world(&s, &[(number, node), approved(168, "main")], vec![]);

        press_merge_again(&server, 167);
        let_go(&s);
        soon("the check of the press", || checks(&server) >= 2);

        server.stop();
        assert_eq!(merges(&s).len(), 4, "{:?}", s.github_seen());
        assert_ne!(states(&s, &[167]), ["merged"]);
    }

    #[test]
    fn two_prs_pressed_while_shut_down_in_manual_both_merge_after_one_check_now() {
        let s = pair_refused_twice_in_manual();
        Power::of(&StateDir::new(s.state())).set(false).unwrap();
        let server = Server::start(&s, &[]);

        for number in PAIR {
            assert_eq!(
                press_merge_again(&server, number)["message"],
                format!(
                    "orders #{number}: tries the merge again at your next Check now, after Power on"
                )
            );
        }
        server.press_button_async(Button::Loop(LoopButton::PowerOn));
        assert_ends_after(&server, 0);
        assert_eq!(states(&s, &PAIR), ["merging"; 2]);

        server.press_button_async(Button::Loop(LoopButton::Run));
        assert_ends_after(&server, 2);

        server.stop();
        assert_eq!(states(&s, &PAIR), ["merged"; 2]);
        assert_eq!(merges(&s).len(), 6, "one merge for each press");
    }

    fn cut((number, mut node): (u32, Value), at: &str) -> (u32, Value) {
        node["updatedAt"] = json!(at);
        node["additions"] = json!("many");
        (number, node)
    }

    fn check_on(s: &Sandbox, prs: &[(u32, Value)], now: &str) {
        world(s, prs, vec![]);
        let run = s.prw_with(&[("PRW_NOW", now)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn row(s: &Sandbox, number: u32) -> Value {
        kept(s, &format!("orders#{number}"))
    }

    fn states(s: &Sandbox, numbers: &[u32]) -> Vec<String> {
        numbers
            .iter()
            .map(|number| row(s, *number)["state"].as_str().unwrap().to_string())
            .collect()
    }

    fn merge_line(s: &Sandbox, number: u32) -> Value {
        let cards = s.prw(&["cards", "--json"]).json();
        cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == number)
            .unwrap()["merge"]
            .clone()
    }

    const MERGING_AT: &str = "2030-01-01T10:00:00Z";
    const INSIDE_LIMIT: &str = "2030-01-01T10:05:00Z";
    const PAST_LIMIT: &str = "2030-01-01T10:12:00Z";

    fn merging(numbers: &[u32]) -> Sandbox {
        let s = start(ON);
        let prs: Vec<(u32, Value)> = numbers.iter().map(|n| approved(*n, "main")).collect();
        let lost = json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"], "drop": true});
        world(&s, &prs, vec![lost]);
        let run = s.prw_with(&[("PRW_NOW", MERGING_AT)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(states(&s, numbers), vec!["merging"; numbers.len()]);
        s
    }

    #[test]
    fn a_merging_pr_never_read_whole_goes_to_your_call_and_the_next_prs_of_its_repo_merge() {
        let numbers = [167, 168, 169];
        let s = merging(&numbers);
        let tried = merges(&s).len();
        let [first, second, third] = numbers.map(|number| approved(number, "main"));
        let prs = |at: &str| [cut(first.clone(), at), second.clone(), third.clone()];

        check_on(&s, &prs(INSIDE_LIMIT), INSIDE_LIMIT);
        assert_eq!(states(&s, &numbers), ["merging"; 3]);
        assert_eq!(merges(&s).len(), tried, "{:?}", s.github_seen());
        let line = merge_line(&s, 167);
        assert_eq!(line["kind"], "waits", "{line}");
        let said = line["text"].as_str().unwrap();
        let why = said
            .strip_prefix("waits: GitHub's answer was not whole: ")
            .unwrap_or_else(|| panic!("{said}"));
        assert!(why.contains("\"many\""), "{why}");

        check_on(&s, &prs(PAST_LIMIT), PAST_LIMIT);
        assert_eq!(states(&s, &numbers), ["your_call", "merging", "merging"]);
        assert_eq!(
            row(&s, 167)["why"],
            format!("GitHub's answer on this PR is never whole: {why}")
        );
        assert_eq!(merges(&s).len(), tried, "{:?}", s.github_seen());

        check_on(&s, &prs("2030-01-01T10:17:00Z"), "2030-01-01T10:17:00Z");
        assert_eq!(states(&s, &numbers), ["your_call", "merged", "merging"]);
        check_on(
            &s,
            &[cut(first.clone(), "2030-01-01T10:22:00Z"), third.clone()],
            "2030-01-01T10:22:00Z",
        );
        assert_eq!(states(&s, &numbers), ["your_call", "merged", "merged"]);

        check_on(&s, &[first], "2030-01-01T10:27:00Z");
        assert_eq!(states(&s, &numbers), ["merged"; 3]);
    }

    #[test]
    fn a_merging_pr_cut_at_one_check_merges_at_the_next() {
        let s = merging(&[167]);
        let tried = merges(&s).len();
        let pr = approved(167, "main");

        check_on(&s, &[cut(pr.clone(), INSIDE_LIMIT)], INSIDE_LIMIT);
        assert_eq!(states(&s, &[167]), ["merging"]);
        assert_eq!(merges(&s).len(), tried, "{:?}", s.github_seen());

        check_on(&s, &[pr], "2030-01-01T10:09:00Z");
        assert_eq!(states(&s, &[167]), ["merged"]);
    }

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
        assert_eq!(count, 0, "{:?}", s.github_seen());
        assert_eq!(
            line(&s)["text"],
            "merges when approved and green",
            "Merge is on: nothing changes"
        );
    }

    #[test]
    fn nothing_is_merged_while_gh_is_logged_in_as_someone_else() {
        let s = start(
            r#"{"repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}], "auto_merge": {"on": true}}"#,
        );
        let other = common::ghworld::user("mallory");
        world(&s, &[approved(167, "main")], vec![other]);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(merged(&s), 0, "{:?}", s.github_seen());
        let errors = s.prw(&["errors", "--json"]).json()["errors"].to_string();
        assert!(
            errors.contains("mallory"),
            "Errors says who gh is: {errors}"
        );
    }
}

mod merged_list {
    use crate::common;

    use common::ghworld::{answer, base_tip, node, world_for};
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

    fn pr(
        number: u32,
        who: &str,
        merged: Option<&str>,
        (branch, fork): (bool, bool),
    ) -> (u32, Value) {
        let name = format!("feature/x-{number}");
        let head = if branch {
            branch_at(&name, &[(&format!("a{number:06}"), "A thing")])
        } else {
            Value::Null
        };
        let extra = json!({"merged": merged.is_some(), "closed": merged.is_some(), "headRef": head,
        "mergedBy": merged.map(|login| json!({"login": login})), "isCrossRepository": fork});
        (
            number,
            node(number, who, &format!("ORD-{number} A thing"), &extra),
        )
    }

    fn branch_at(name: &str, history: &[(&str, &str)]) -> Value {
        let nodes: Vec<Value> = history
            .iter()
            .map(|(oid, title)| json!({"oid": oid, "messageHeadline": title}))
            .collect();
        json!({"name": name, "target": {"oid": history[0].0, "history": {"nodes": nodes}}})
    }

    fn check(s: &Sandbox, now: &str) {
        let run = s.prw_with(&[("PRW_NOW", now)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn github(s: &Sandbox, prs: &[(u32, Value)]) {
        let open: Vec<u32> = prs
            .iter()
            .filter(|(_, node)| node["merged"] != true)
            .map(|(number, _)| *number)
            .collect();
        s.world(
            &json!({"answers": [
                common::ghworld::user("me"),
                common::ghworld::open_list("acme/orders", &open),
                answer(&["api", "graphql"], &["name=orders"], &repo_answer(prs, &open).to_string()),
            ]})
            .to_string(),
        );
    }

    fn repo_answer(prs: &[(u32, Value)], open: &[u32]) -> Value {
        let mut whole = world_for(prs);
        let repo = &mut whole["data"]["repository"];
        let numbers: Vec<Value> = open
            .iter()
            .map(|number| json!({"number": number}))
            .collect();
        repo["pushedAt"] = json!(T0);
        repo["pullRequests"] =
            json!({"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": numbers});
        for (number, node) in prs {
            repo[format!("m{number}")] = json!({"headRef": node["headRef"]});
        }
        whole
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
        assert_eq!(
            row["meta"], "#240 \u{b7} by Name of lena \u{b7} merged by sam \u{b7} 10:00",
            "{merged}"
        );
        assert_eq!(merged["prs"]["heading"], "Merged today", "{merged}");
        assert!(merged["mine"].is_null(), "{merged}");
        let none = server.page("/api/merged?repo=api").json();
        assert!(none["prs"].is_null(), "another repo has none: {none}");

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
        github(&s, &[pr(210, "vic", None, (true, false))]);
        check(&s, T0);
        github(&s, &[pr(210, "vic", Some("vic"), (true, false))]);
        check(&s, T0);
        assert_eq!(line(&merged(&s, T0), "prs", 210)["branchState"], "there");
        github(&s, &[pr(210, "vic", Some("vic"), (false, false))]);
        check(&s, HOUR_LATER);
        let list = merged(&s, HOUR_LATER);
        let one = line(&list, "prs", 210);
        assert_eq!(one["branchState"], "deleted", "{one}");
        assert_eq!(one["mergedBy"], "vic");
        assert_eq!(one["byYou"], false);
    }

    #[test]
    fn a_push_after_the_merge_is_named_at_the_next_check_and_costs_no_call() {
        let s = Sandbox::new(common::PRW);
        s.config(&config(None));
        github(&s, &[pr(250, "lena", None, (true, false))]);
        check(&s, T0);
        let mut lena = pr(250, "lena", Some("sam"), (true, false));
        github(&s, &[lena.clone()]);
        check(&s, T0);
        assert_eq!(line(&merged(&s, T0), "prs", 250)["newCommits"], json!([]));
        let queries_of_a_check = || {
            let queries = || {
                let seen = s.github_seen();
                seen.iter()
                    .filter(|call| call.starts_with("POST graphql"))
                    .count()
            };
            let before = queries();
            check(&s, HOUR_LATER);
            queries() - before
        };
        let quiet = queries_of_a_check();

        lena.1["headRef"] = branch_at(
            "feature/x-250",
            &[
                ("b2c3d4e5", "Add a test"),
                ("a1b2c3d4", "Fix the typo"),
                ("a000250", "A thing"),
            ],
        );
        github(&s, &[lena]);
        assert_eq!(queries_of_a_check(), quiet);
        let list = merged(&s, HOUR_LATER);
        let one = line(&list, "prs", 250);
        assert_eq!(
            one["newCommits"],
            json!([
                {"sha": "b2c3d4e", "title": "Add a test"},
                {"sha": "a1b2c3d", "title": "Fix the typo"},
            ]),
            "{one}"
        );
        assert_eq!(one["moreCommits"], false);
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
            let reply = server.merged_press(&prw_answers::merged::MergedPress::Branch(
                prw_answers::merged::MergedBranch {
                    pr: prw_answers::merged::MergedPr {
                        repo: "orders".into(),
                        pr: prw_types::PrNumber::new(number),
                    },
                    tip: format!("a{number:06}").parse().ok(),
                },
            ));
            let list = server.api("GET", "/api/status", &json!({})).json()["merged"].clone();
            server.stop();
            (reply, list)
        };
        let (reply, _) = delete(230);
        assert_eq!(reply.code, 409, "{}", reply.body);
        assert!(
            s.github_seen()
                .iter()
                .all(|call| !call.starts_with("DELETE ")),
            "a fork's branch is never deleted from here: {:?}",
            s.github_seen()
        );
        let world = |delete: Value| {
            s.world(
                &json!({"answers": [
                    json!({"call": "GET repos/acme/orders/pulls?state=open", "body": []}),
                    base_tip("a000231"),
                    delete,
                ]})
                .to_string(),
            );
        };
        world(
            json!({"call": "DELETE repos/acme/orders/git/refs/heads/", "status": 422, "body": {"message": "Resource not accessible by integration"}}),
        );
        let (reply, list) = delete(231);
        assert_eq!(reply.code, 502, "{}", reply.body);
        let one = line(&list, "prs", 231);
        assert_eq!(one["branchState"], "there", "{one}");
        assert!(
            one["refused"].as_str().unwrap().contains("not accessible"),
            "{one}"
        );
        world(json!({"call": "DELETE repos/acme/orders/git/refs/heads/", "body": {}}));
        let (reply, list) = delete(231);
        assert_eq!(reply.code, 200, "{}", reply.body);
        let one = line(&list, "prs", 231);
        assert_eq!(one["branchState"], "deleted", "{one}");
        assert_eq!(one["refused"], Value::Null);
    }
}

mod merge_after {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{check, github, jira_with, ticket, world};
    use common::World;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Run};

    const READ: &str = "GET /rest/api/3/issue/PRJ-9?fields=status";

    fn status(name: &str, category: &str) -> String {
        json!({"key": "PRJ-9", "fields": {"status": {"name": name, "statusCategory": {"key": category}}}})
            .to_string()
    }

    fn world_reading(answers: &[String]) -> (World, FakeJira) {
        let more: Vec<(&str, &str)> = answers.iter().map(|one| (READ, one.as_str())).collect();
        let jira = jira_with(
            &[ticket("PRJ-2", "Do the thing"), ticket("PRJ-3", "Do more")],
            &more,
        );
        let w = world(&jira);
        github(&w, &[(219, "PRJ-2", "open"), (220, "PRJ-3", "open")]);
        check(&w, "2026-11-02T09:01:00Z");
        (w, jira)
    }

    fn say(w: &World, env: &[(&str, &str)], words: &[&str]) -> Run {
        let mut all = vec!["merge-after"];
        all.extend(words);
        w.run(env, "", &all)
    }

    fn line(w: &World) -> Value {
        let cards = w.run(&[], "", &["cards", "--json"]).json();
        cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["key"] == "orders#219")
            .map_or(Value::Null, |card| card["mergeAfter"].clone())
    }

    fn kept(w: &World) -> i64 {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT count(*) FROM serve WHERE name LIKE 'note:merge-after:%'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn reads(jira: &FakeJira) -> usize {
        jira.seen()
            .iter()
            .filter(|one| one.path.starts_with("/rest/api/3/issue/PRJ-9"))
            .count()
    }

    #[test]
    fn a_merge_after_ticket_shows_on_the_card_until_it_is_deployed() {
        let (w, jira) = world_reading(&[
            status("Testing", "indeterminate"),
            status("Deployed on DEV", "indeterminate"),
            status("Closed", "done"),
        ]);
        let set = say(&w, &[], &["orders", "219", "PRJ-9"]);
        assert_eq!(set.code, 0, "{}", set.err);
        check(&w, "2026-11-02T09:02:00Z");
        let shown = line(&w);
        assert_eq!(shown["text"], "Merge after PRJ-9 · Testing", "{shown}");
        assert!(
            shown["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/browse/PRJ-9")),
            "{shown}"
        );
        check(&w, "2026-11-02T09:03:00Z");
        assert_eq!(line(&w), Value::Null, "deployed: the line goes by itself");
        assert_eq!(kept(&w), 0, "and the kept key with it");
        assert_eq!(reads(&jira), 2, "read once per check while kept");

        let again = say(&w, &[], &["orders", "219", "PRJ-9"]);
        assert_eq!(again.code, 0, "{}", again.err);
        check(&w, "2026-11-02T09:04:00Z");
        assert_eq!(line(&w), Value::Null, "a Done blocker leaves too");
        assert_eq!(kept(&w), 0);
    }

    #[test]
    fn a_failed_read_keeps_the_merge_after_line() {
        let (w, _jira) = world_reading(&[r#"500 {"errorMessages": ["Jira is down"]}"#.to_string()]);
        let set = say(&w, &[], &["orders", "219", "PRJ-9"]);
        assert_eq!(set.code, 0, "{}", set.err);
        check(&w, "2026-11-02T09:02:00Z");
        assert_eq!(line(&w)["text"], "Merge after PRJ-9 · status unknown");
        assert_eq!(kept(&w), 1);
    }

    #[test]
    fn a_merge_after_pr_shows_on_the_card_and_never_reads_jira() {
        let (w, jira) = world_reading(&[]);
        let set = say(&w, &[], &["orders", "219", "orders#220"]);
        assert_eq!(set.code, 0, "{}", set.err);
        check(&w, "2026-11-02T09:02:00Z");
        assert_eq!(line(&w)["text"], "Merge after orders #220 · open");
        assert_eq!(kept(&w), 1);
        assert_eq!(reads(&jira), 0);
        let itself = say(&w, &[], &["orders", "219", "orders#219"]);
        assert_ne!(itself.code, 0, "{}", itself.out);
        let unknown = say(&w, &[], &["orders", "219", "orders#999"]);
        assert_ne!(unknown.code, 0, "{}", unknown.out);
    }

    #[test]
    fn merge_after_none_clears_and_a_bad_key_is_refused() {
        let (w, _jira) = world_reading(&[]);
        assert_eq!(say(&w, &[], &["orders", "219", "PRJ-9"]).code, 0);
        assert_eq!(line(&w)["text"], "Merge after PRJ-9 · status unknown");
        let off = say(&w, &[], &["orders", "219", "none"]);
        assert_eq!(off.code, 0, "{}", off.err);
        assert_eq!(line(&w), Value::Null);
        for words in [["orders", "219", "nine"], ["orders", "999", "PRJ-9"]] {
            let refused = say(&w, &[], &words);
            assert_ne!(refused.code, 0, "{words:?}: {}", refused.out);
            assert_eq!(refused.err.trim().lines().count(), 1, "{}", refused.err);
        }
        assert_eq!(kept(&w), 0);
    }

    #[test]
    fn a_session_cannot_set_it_on_another_pr() {
        let (w, _jira) = world_reading(&[]);
        let review = session_id(Kind::Review, "PRJ-3", "orders", "220");
        let build = session_id(Kind::Build, "PRJ-2", "orders", "");
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        for (id, kind, key, pr) in [
            (review, "review", "PRJ-3", "orders#220"),
            (build, "build", "PRJ-2", ""),
        ] {
            db.write(|tx| {
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
             VALUES (?1, ?2, ?3, ?4, '', '', '', 1, 'running')",
                    [id, kind, key, pr],
                )
            })
            .unwrap();
        }
        let as_session = |id: &str, number: &str| {
            say(
                &w,
                &[("PR_WATCH_BACKGROUND", id)],
                &["orders", number, "PRJ-9"],
            )
        };
        let other = as_session(review, "219");
        assert_ne!(other.code, 0, "{}", other.out);
        assert!(
            other.err.contains("holds orders#220, not orders#219"),
            "{}",
            other.err
        );
        assert_eq!(as_session(review, "220").code, 0);
        assert_eq!(as_session(build, "219").code, 0, "its ticket's PR");
        assert_ne!(as_session(build, "220").code, 0, "another ticket's PR");
    }
}
