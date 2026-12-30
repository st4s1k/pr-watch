pub(crate) mod pr_fix {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;
    use prw_types::footer::Footer;

    use common::ghworld::{answer, before_a_push, node, thread_quiet, world_for};
    use common::gitworld::{git, kept, remote, Remote, BRANCH, TITLE};
    use common::server::Server;
    use common::{tag_env, wait, World};
    use serde_json::{json, Value};
    use testkit::{FakeJira, Run};

    pub(crate) const T0: &str = "2026-11-02T10:00:00Z";
    pub(crate) const T1: &str = "2026-11-02T10:01:00Z";
    pub(crate) const T9: &str = "2026-11-02T10:09:00Z";
    pub(crate) const T10: &str = "2026-11-02T10:10:00Z";
    pub(crate) const T20: &str = "2026-11-02T10:20:00Z";
    pub(crate) const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
    const NO_REVIEW: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"mine": {"on": false}, "models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
    pub(crate) fn fix_id() -> &'static str {
        session_id(Kind::Fix, "ORD-5", "orders", "167")
    }

    fn thread(id: &str, by: &str, line: u32, body: &str) -> Value {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": line,
        "comments": {"nodes": [{"author": {"login": by, "name": by.to_uppercase()}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
    }

    pub(crate) fn github(w: &World, remote: &Remote, extra: &Value) {
        let answers = github_answers(remote, extra);
        w.s.world(&json!({ "answers": answers }).to_string());
    }

    fn github_answers(remote: &Remote, extra: &Value) -> Vec<Value> {
        let mut fields = json!({"headRefOid": remote.head, "headRefName": BRANCH, "reviewThreads": {"nodes": [
        thread("PRRT_me", "me", 1, "rename it"), thread("t-1", "ann", 1, "why?"), thread("t-2", "bob", 2, "and this?")]}});
        for (name, value) in extra.as_object().expect("extra") {
            fields[name] = value.clone();
        }
        let open: &[u32] = if fields["merged"] == true {
            &[]
        } else {
            &[167]
        };
        let mut answers = before_a_push(&[167]);
        answers.extend([
            thread_quiet(),
            answer(
                &["api", "graphql"],
                &["addPullRequestReviewThreadReply"],
                "{}",
            ),
            common::ghworld::open_list("acme/orders", open),
            answer(
                &["api", "graphql"],
                &["name=orders"],
                &world_for(&[(167, node(167, "me", TITLE, &fields))]).to_string(),
            ),
        ]);
        answers
    }

    pub(crate) fn prw(w: &World, now: &str, words: &[&str]) -> Run {
        *w.now.borrow_mut() = now.into();
        let (args, log) = (w.log("fix-args"), w.log("fix"));
        w.run(&tag_env(&args, &log), "", words)
    }

    fn one_line(run: &Run) {
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
    }

    pub(crate) fn refused(run: &Run) {
        assert_eq!(
            (run.code, run.err.lines().count()),
            (1, 1),
            "{} {}",
            run.out,
            run.err
        );
    }

    fn items(w: &World) -> Vec<(String, String)> {
        let list = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                (
                    i["item"].as_str().unwrap().into(),
                    i["state"].as_str().unwrap().into(),
                )
            })
            .collect()
    }

    fn state_of(w: &World, item: &str) -> String {
        items(w)
            .into_iter()
            .find(|(id, _)| id == item)
            .unwrap_or_else(|| panic!("no item {item}"))
            .1
    }

    fn posts(w: &World) -> Vec<String> {
        w.s.github_seen()
            .into_iter()
            .filter(|call| call.contains("addPullRequestReviewThreadReply"))
            .collect()
    }

    fn session_log(w: &World, tag: &str) -> String {
        std::fs::read_to_string(w.log(tag)).unwrap_or_default()
    }

    fn checkout(w: &World) -> String {
        w.s.state()
            .join("checkouts")
            .join("orders-167")
            .display()
            .to_string()
    }

    fn auto_world() -> (World, Remote) {
        let w = World::new(CONFIG);
        common::auto_on(&w.s, "orders#167");
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        (w, remote)
    }

    #[test]
    fn the_check_that_reads_a_comment_starts_the_fix_session_with_no_session_of_yours() {
        let (w, _) = auto_world();
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert!(w.session(fix_id()).is_some(), "{:?}", w.sessions());
    }

    #[test]
    fn open_ack_and_waiting_read_the_same_rows_with_the_full_repo_name() {
        let (w, _) = auto_world();
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let short_open = prw(&w, T1, &["open", "orders", "167"]);
        let full_open = prw(&w, T1, &["open", "acme/orders", "167"]);
        assert_eq!(short_open.code, 0, "{}", short_open.err);
        assert_eq!(full_open.code, 0, "{}", full_open.err);
        assert_eq!(full_open.out, short_open.out);
        assert!(full_open.out.contains("t-1"), "{}", full_open.out);
        let short_waiting = prw(&w, T1, &["waiting", "orders", "167"]);
        let full_waiting = prw(&w, T1, &["waiting", "acme/orders", "167"]);
        assert_eq!(short_waiting.code, 0, "{}", short_waiting.err);
        assert_eq!(full_waiting.code, 0, "{}", full_waiting.err);
        assert_eq!(full_waiting.out, short_waiting.out);
        let ack = prw(&w, T1, &["ack", "acme/orders", "167", "t-1"]);
        assert_eq!(ack.code, 0, "{}", ack.err);
        assert!(ack.out.contains("t-1"), "{}", ack.out);
    }

    #[test]
    fn the_fix_session_answers_to_the_plan_session_of_the_story() {
        let (w, _) = auto_world();
        let plan = common::session_id(Kind::Plan, "ORD-5", "orders", "");
        let plan_id: prw_types::SessionId = plan.parse().unwrap();
        let mut conn = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let record = prw_sessions::record::Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse("ORD-5"),
            host: Some(plan_id.clone()),
            since: prw_types::clock::parse(T0).unwrap(),
            ..prw_sessions::record::Record::new(plan_id)
        };
        prw_sessions::record::Record::claim(&mut conn, &record, false).unwrap();
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let prompt = w.launched("fix")["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .to_string();
        assert!(
            prompt.contains(&format!("You answer to {plan}")),
            "{prompt}"
        );
    }

    #[test]
    fn a_claim_on_the_ticket_made_before_the_check_stops_the_start() {
        let (w, _) = auto_world();
        let run = w.s.prw(&["claim-ticket", "ORD-5"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    }

    #[test]
    fn two_checks_in_a_row_start_one_session() {
        let (w, _) = auto_world();
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert_eq!(prw(&w, T1, &["check", "--once"]).code, 0);
        assert_eq!(w.sessions().len(), 1, "{:?}", w.sessions());
    }

    fn actions_log(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    #[test]
    fn a_fixing_pr_with_only_your_call_work_and_no_session_moves_to_your_call_once() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        github(
            &w,
            &remote,
            &json!({"reviewThreads": {"nodes": [thread("t-1", "ann", 1, "why?")]}}),
        );
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let kept_before = kept(&w.s, "orders#167");
        assert_eq!(kept_before["state"], "fixing");
        let job = kept_before["job"].as_str().unwrap().to_string();

        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                ["note:said:orders#167/t-1", "your call: which name?"],
            )
        })
        .unwrap();
        drop(db);
        assert_eq!(
            prw(
                &w,
                T0,
                &[
                    "state",
                    "item",
                    "orders#167",
                    "f1",
                    "found",
                    "--by",
                    "app",
                    "--job",
                    &job,
                    "--kind",
                    "finding",
                ],
            )
            .code,
            0
        );
        assert_eq!(
            prw(
                &w,
                T0,
                &[
                    "state",
                    "item",
                    "orders#167",
                    "f1",
                    "your_call",
                    "--by",
                    "you",
                    "--job",
                    &job,
                ],
            )
            .code,
            0
        );
        assert_eq!(
            prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]).code,
            0
        );
        let log_before = actions_log(&w);
        assert_eq!(prw(&w, T1, &["check", "--once"]).code, 0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
        let added = actions_log(&w)[log_before.len()..].to_string();
        let reasons: Vec<_> = added
            .lines()
            .filter(|line| line.contains("orders#167: the open work waits for your call"))
            .collect();
        assert_eq!(reasons.len(), 1, "{added}");

        assert_eq!(prw(&w, T9, &["check", "--once"]).code, 0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
        assert_eq!(
            actions_log(&w)
                .lines()
                .filter(|line| line.contains("orders#167: the open work waits for your call"))
                .count(),
            1
        );
    }

    #[test]
    fn a_fixing_pr_with_a_stale_session_record_or_stale_claim_clears_it_and_starts_fixing() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        github(
            &w,
            &remote,
            &json!({"reviewThreads": {"nodes": [thread("t-1", "ann", 1, "why?")]}}),
        );
        assert_eq!(
            prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]).code,
            0
        );
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES ('dead-claimer', 'plan', 'ORD-5', '', '', '', '', 1, 'ended', 1)",
                [],
            )
        })
        .unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES ('note:claim:orders#167', 'dead-claimer')",
                [],
            )
        })
        .unwrap();
        db.write(|tx| tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began, restarted)
             VALUES ('stale-fix', 'fix', 'ORD-5', 'orders#167', '', 'dead-host', '', 1, 'working', 1, 1)",
            [],
        ))
        .unwrap();
        drop(db);

        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let log = actions_log(&w);
        assert!(log.contains("cleared stale claim"), "{log}");
        assert!(
            log.contains("cleared stale session record stale-fix"),
            "{log}"
        );
        assert!(
            w.sessions()
                .iter()
                .any(|one| one["pr"] == "orders#167" && one["kind"] == "fix"),
            "{:?} {log}",
            w.sessions()
        );
    }

    #[test]
    fn a_fixing_pr_with_live_claim_logs_why_once() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        github(
            &w,
            &remote,
            &json!({"reviewThreads": {"nodes": [thread("t-1", "ann", 1, "why?")]}}),
        );
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert_eq!(prw(&w, T0, &["claim", "orders", "167"]).code, 0);
        assert_eq!(
            prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]).code,
            0
        );
        assert_eq!(prw(&w, T1, &["check", "--once"]).code, 0);
        assert_eq!(w.sessions(), Vec::<Value>::new());
        assert_eq!(prw(&w, T9, &["check", "--once"]).code, 0);
        let log = actions_log(&w);
        assert_eq!(
            log.lines()
                .filter(|line| line.contains("orders#167: claimed by a terminal"))
                .count(),
            1,
            "{log}"
        );
    }

    #[test]
    fn what_prw_does_to_a_pr_part_two() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };

        check(T0);
        let at = kept(&w.s, "orders#167");
        assert_eq!(at["state"], "fixing");
        let job = at["job"].as_str().unwrap().to_string();
        for id in ["f1", "f2", "f3"] {
            let run = prw(
                &w,
                T0,
                &[
                    "state",
                    "item",
                    "orders#167",
                    id,
                    "found",
                    "--by",
                    "app",
                    "--job",
                    &job,
                    "--kind",
                    "finding",
                ],
            );
            assert_eq!(run.code, 0, "{}", run.err);
        }
        one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
        one_line(&prw(&w, T0, &["claim", "orders", "167"]));
        check(T0);
        assert!(w.sessions().is_empty(), "a session claimed the PR");
        one_line(&prw(&w, T0, &["unclaim", "orders", "167"]));
        one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "off"]));
        check(T0);
        assert!(w.sessions().is_empty(), "Auto-fix is off for this PR");
        one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
        check(T0);
        let session = w.session(fix_id()).expect("one fix session");
        assert_eq!(session["pr"], "orders#167");
        let prompt = w.launched("fix");
        let prompt = prompt["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap();
        for told in ["f1", "f2", "t-1", "why?", "t-2", "and this?", &checkout(&w)] {
            assert!(prompt.contains(told), "{told}: {prompt}");
        }
        for absent in ["The story's decisions", "You answer to"] {
            assert!(!prompt.contains(absent), "{absent}: {prompt}");
        }
        check(T20);
        assert_eq!(w.sessions().len(), 1, "one fix session, not one per check");

        let open = prw(&w, T20, &["open", "orders", "167"]);
        assert_eq!(open.code, 0, "{}", open.err);
        for told in ["f1", "f2", "t-1", "t-2"] {
            assert!(open.out.contains(told), "{}", open.out);
        }
        one_line(&prw(&w, T20, &["ack", "orders", "167", "f1"]));
        let folder = checkout(&w);
        let stage = |name: &str| {
            std::fs::write(std::path::Path::new(&folder).join(name), "the fix\n").unwrap();
            git(&w.s, std::path::Path::new(&folder), &["add", name]);
        };
        one_line(&prw(
            &w,
            T20,
            &[
                "settled",
                "orders",
                "167",
                "f1",
                "no-change",
                "Is it needed?",
            ],
        ));
        assert_eq!(state_of(&w, "f1"), "debating");
        refused(&prw(
            &w,
            T20,
            &[
                "settled", "orders", "167", "f1", "fixed", "Fixed.", "--folder", "/nowhere",
            ],
        ));
        let nothing = prw(
            &w,
            T20,
            &[
                "settled", "orders", "167", "f1", "fixed", "Fixed.", "--folder", &folder,
            ],
        );
        refused(&nothing);
        assert!(nothing.err.contains("nothing is staged"), "{}", nothing.err);
        assert_eq!(state_of(&w, "f1"), "debating", "the mark was refused");
        stage("fix.txt");
        one_line(&prw(
            &w,
            T20,
            &[
                "settled",
                "orders",
                "167",
                "f1",
                "fixed",
                "Fixed: renamed.",
                "--folder",
                &folder,
            ],
        ));
        assert_eq!(state_of(&w, "f1"), "fixed_locally");
        one_line(&prw(
            &w,
            T20,
            &[
                "settled",
                "orders",
                "167",
                "f2",
                "not-mine",
                "another ticket's",
            ],
        ));
        assert_eq!(state_of(&w, "f2"), "not_relevant");
        refused(&prw(
            &w,
            T20,
            &["settled", "orders", "167", "t-1", "fixed", "renamed"],
        ));
        refused(&prw(
            &w,
            T20,
            &[
                "settled", "orders", "167", "t-1", "sorted", "x", "--folder", &folder,
            ],
        ));
        one_line(&prw(
            &w,
            T20,
            &[
                "settled",
                "orders",
                "167",
                "t-1",
                "fixed",
                "renamed",
                "--reply",
                "Fixed: renamed it.",
                "--folder",
                &folder,
            ],
        ));
        one_line(&prw(
            &w,
            T20,
            &[
                "settled",
                "orders",
                "167",
                "t-2",
                "no-change",
                "outside the ticket",
                "--reply",
                "Not in this PR.",
            ],
        ));
        one_line(&prw(
            &w,
            T20,
            &["change", "orders", "167", "use the new name"],
        ));
        assert_eq!(state_of(&w, "h1"), "open");
        for (finding, said) in [
            ("f9", "no open finding f9; its open findings: f1, f3"),
            ("f2", "no open finding f2; its open findings: f1, f3"),
        ] {
            let run = prw(
                &w,
                T20,
                &["change", "orders", "167", "x", "--finding", finding],
            );
            refused(&run);
            assert!(
                run.err.contains(&format!("orders #167: {said}")),
                "{}",
                run.err
            );
        }
        assert!(
            !items(&w).iter().any(|(id, _)| id == "h2"),
            "refused: no change kept"
        );
        let before = state_of(&w, "f3");
        let handed = prw(
            &w,
            T20,
            &[
                "change",
                "orders",
                "167",
                "rename it too",
                "--why",
                "a link",
                "--finding",
                "f3",
            ],
        );
        one_line(&handed);
        assert!(
            handed.out.contains("h2") && handed.out.contains("with f3"),
            "{}",
            handed.out
        );
        assert_eq!(state_of(&w, "h2"), "open");
        assert!(
            wait(|| session_log(&w, "fix").contains("(a link)")),
            "--why reaches the session: {}",
            session_log(&w, "fix")
        );
        assert_eq!(
            state_of(&w, "f3"),
            before,
            "the finding waits for its change"
        );
        one_line(&prw(
            &w,
            T20,
            &[
                "settled",
                "orders",
                "167",
                "h2",
                "fixed",
                "renamed it too",
                "--folder",
                &folder,
            ],
        ));
        assert_eq!(state_of(&w, "h2"), "fixed_locally");
        assert_eq!(
            state_of(&w, "f3"),
            "fixed_locally",
            "the finding is done when its change is"
        );
        refused(&prw(
            &w,
            T20,
            &[
                "settled", "orders", "167", "h9", "fixed", "x", "--folder", &folder,
            ],
        ));
        one_line(&prw(
            &w,
            T20,
            &[
                "settled", "orders", "167", "h1", "fixed", "renamed", "--folder", &folder,
            ],
        ));
        assert_eq!(state_of(&w, "h1"), "fixed_locally");
        one_line(&prw(
            &w,
            T20,
            &["change", "orders", "167", "redraft the reply"],
        ));
        refused(&prw(
            &w,
            T20,
            &["settled", "orders", "167", "h3", "fixed", "redrafted"],
        ));
        assert_eq!(
            state_of(&w, "h3"),
            "open",
            "nothing staged, no --no-code: refused"
        );
        one_line(&prw(
            &w,
            T20,
            &["settled", "orders", "167", "h3", "no-code", "redrafted"],
        ));
        assert_eq!(
            state_of(&w, "h3"),
            "done",
            "a change closed with --no-code has nothing to push"
        );
        let now = w.run(
            &[("PR_WATCH_BACKGROUND", fix_id())],
            "",
            &[
                "now",
                "orders",
                "167",
                "waiting for CI",
                "--waits",
                "CI",
                "--on",
                "GitHub",
            ],
        );
        one_line(&now);
        let line = w.session(fix_id()).unwrap();
        assert_eq!(
            (&line["doing"], &line["waits"], &line["on"]),
            (&json!("waiting for CI"), &json!("CI"), &json!("GitHub"))
        );
        one_line(&prw(
            &w,
            T20,
            &["net-failed", "orders", "167", "replies", "timeout"],
        ));
        one_line(&prw(&w, T20, &["post-replies", "orders", "167"]));
        assert!(posts(&w).is_empty(), "nothing is posted before the push");

        let limits = json!({"kind": "fix", "folders": [folder], "jira_keys": []}).to_string();
        let hook = |command: &str| {
            let call =
                json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
            w.s.prw_with(&[], &call.to_string(), &["guard", &limits])
        };
        for word in [
            "change orders 167 x",
            "change orders 167 x --finding f1",
            "settled orders 167 h1 fixed x",
            "claim orders 167",
            "now orders 167 x",
        ] {
            assert_eq!(hook(&format!("ticket-workflow {word}")).code, 0, "{word}");
        }
        assert_eq!(hook("ticket-workflow merge orders 167").code, 2);

        let server = Server::start(&w.s, &[("PRW_NOW", T20)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let handed = status["myPrs"][0]["handed"].as_array().unwrap().clone();
        let row = |id: &str| {
            handed
                .iter()
                .find(|h| h["id"] == id)
                .cloned()
                .unwrap_or(Value::Null)
        };
        assert_eq!(
            (&row("h2")["what"], &row("h2")["why"], &row("h2")["finding"]),
            (&json!("rename it too"), &json!("a link"), &json!("f3")),
            "{handed:?}"
        );
        assert!(
            row("h2")["by"].as_str().is_some_and(|by| !by.is_empty()),
            "{handed:?}"
        );
        assert_eq!(row("h1")["why"], "", "{handed:?}");
        let pr = Server::pr("orders", 167);
        let post = server.team_post(&pr, "t-2");
        assert_eq!(
            (post.code, post.json()["ok"].clone()),
            (200, json!(true)),
            "{}",
            post.body
        );
        let twice = server.team_post(&pr, "t-2");
        assert_eq!(twice.json()["ok"], false, "the draft is taken once");
        let mark = server.team_mark(&pr, "t-1", "later");
        assert_eq!(mark.json()["ok"], true, "{}", mark.body);
        assert_eq!(posts(&w).len(), 1);
        one_line(&prw(&w, T20, &["switch", "orders#167", "auto_push", "on"]));
        stage("fix.txt");
        let pushed = prw(&w, T20, &["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(pushed.code, 0, "{}", pushed.err);
        assert_eq!(pushed.json()["outcome"], "pushed");
        assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
        let posted = posts(&w);
        assert_eq!(posted.len(), 2, "{posted:?}");
        assert!(
            posted[0].contains("t-2") && posted[1].contains("t-1"),
            "{posted:?}"
        );
        assert_eq!(state_of(&w, "f1"), "pushed");
        assert_eq!(state_of(&w, "h3"), "done", "the push leaves it done");
        assert_eq!(kept(&w.s, "orders#167")["state"], "waits_for_approval");

        let plan = w.start(
            "plan5",
            "plan",
            &["--repo", "orders", "--ticket", "ORD-5", "--folder", &folder],
        );
        assert_eq!(plan["result"], "started");
        let before = session_log(&w, "fix").len();
        let sent = server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::Send {
                    pr: pr.clone(),
                    ids: vec![],
                },
            ))
            .json();
        assert_eq!(sent["ok"], true, "{sent}");
        assert!(
            wait(|| session_log(&w, "fix")[before..].contains("t-1")),
            "{}",
            session_log(&w, "fix")
        );
        assert!(
            !session_log(&w, "plan5").contains("t-1"),
            "{}",
            session_log(&w, "plan5")
        );
        let nobody = server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::Send {
                    pr: Server::pr("orders", 999),
                    ids: vec![],
                },
            ))
            .json();
        assert_eq!(nobody["ok"], false);
        let off = server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::AutoFix {
                    pr: pr.clone(),
                    on: false,
                },
            ))
            .json();
        assert_eq!(off["ok"], true, "{off}");
        let card = |server: &Server| {
            let status = server.api("GET", "/api/status", &json!({})).json();
            status["myPrs"][0]["autoFix"]["on"].clone()
        };
        assert_eq!(card(&server), false, "the card shows its switch");
        let on = server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::AutoFix {
                    pr: pr.clone(),
                    on: true,
                },
            ))
            .json();
        assert_eq!(on["ok"], true, "{on}");
        assert_eq!(card(&server), true);
        let unknown = server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::Tell {
                    pr,
                    how: prw_action::action::Tell::Session(Err(prw_types::failure::refused(
                        "orders #167: sideways is not a way to tell",
                    ))),
                },
            ))
            .json();
        assert_eq!(unknown["ok"], false);
        server.stop();

        github(
            &w,
            &remote,
            &json!({"merged": true, "reviewThreads": {"nodes": [thread("t-3", "carl", 3, "too late?")]}}),
        );
        check(T20);
        assert_eq!(kept(&w.s, "orders#167")["state"], "merged");
        assert!(
            wait(|| session_log(&w, "fix").contains("too late?")),
            "{}",
            session_log(&w, "fix")
        );
        let told = session_log(&w, "fix");
        let line = told
            .lines()
            .find(|line| line.contains("too late?"))
            .unwrap();
        assert!(
            line.contains("merged") && line.contains("orders#167"),
            "{line}"
        );
        check(T20);
        assert_eq!(session_log(&w, "fix").matches("too late?").count(), 1);
        assert!(!session_log(&w, "plan5").contains("too late?"));
    }

    #[test]
    fn a_chat_edits_a_pr_with_undo_and_activity_names_it() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        let view = |has: &str, found: Value| {
            json!({"call": "POST graphql", "has": ["again: pullRequest", has],
                "body": {"data": {"repository": {"again": found}}}})
        };
        let comments = "repos/acme/orders/issues/167/comments?per_page=100";
        let mut answers = vec![
            view(
                "mergeCommit { oid } reviewRequests",
                json!({"state": "OPEN", "mergeCommit": null, "reviewRequests": {"nodes": []}}),
            ),
            json!({"call": "PATCH repos/acme/orders/pulls/167", "body": {}}),
            json!({"call": "POST repos/acme/orders/pulls/167/requested_reviewers", "body": {}}),
            json!({"call": "DELETE repos/acme/orders/pulls/167/requested_reviewers", "body": {}}),
            json!({"call": "PATCH repos/acme/orders/issues/comments/7002", "body": {}}),
        ];
        answers.extend(github_answers(&remote, &json!({})));
        let ours = |words: &str| Footer::Short.add(words);
        let now = |base: &str, requested: Value, words: &str| {
            let mut all = vec![
                view(
                    "baseRefName body",
                    json!({"state": "OPEN", "author": {"login": "me"}, "baseRefName": base, "body": "", "reviewRequests": requested}),
                ),
                common::ghworld::api(
                    &format!("GET {comments}"),
                    &[],
                    &json!([
                        {"id": 7001, "body": "written by hand", "user": {"login": "me"}},
                        {"id": 7002, "body": ours(words), "user": {"login": "me"}},
                    ])
                    .to_string(),
                ),
            ];
            all.extend(answers.clone());
            w.s.world(&json!({ "answers": all }).to_string());
        };
        now("main", json!({"nodes": []}), "old words");
        let run = prw(&w, T0, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);

        let server = common::chatworld::serve_at(&w, "chat", T0);
        let chat = common::chatworld::open_started(&server, "Chat", &json!({"pr": "orders#167"}));
        let session = session_id(Kind::Chat, "", "orders", "167");
        assert!(wait(|| w.session(session).is_some()), "its own session");
        let say = |words: &[&str]| common::ticketworld::say(&w, (session, "chat"), words);
        let edits = || common::chatworld::of_kind(&server, &chat, "edited");
        let activity = || server.api("GET", "/api/activity", &json!({})).body;
        let sent = |needle: &str| {
            w.s.github_seen()
                .into_iter()
                .filter(|call| call.contains(needle))
                .count()
        };

        let edited = say(&[
            "pr-edit",
            "orders#167",
            "--base",
            "release",
            "--add-reviewer",
            "alice",
        ]);
        assert_eq!(edited.code, 0, "{}", edited.err);
        let lines = edits();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines.iter().all(|line| line["fields"]["undo"].is_string()),
            "{lines:?}"
        );
        let said = "Base of orders#167: main → release (you via chat)";
        assert!(activity().contains(said), "{}", activity());
        assert_eq!(sent(r#""reviewers":["alice"]"#), 1);

        let undo = |line: &Value| {
            let pressed = server.chat_press(&prw_answers::chat::ChatPress::Undo {
                id: chat.clone(),
                n: line["n"].as_i64().unwrap(),
            });
            assert_eq!(pressed.json()["ok"], true, "{}", pressed.body);
        };
        now(
            "release",
            json!({"nodes": [{"requestedReviewer": {"login": "alice"}}]}),
            "old words",
        );
        undo(&lines[0]);
        assert_eq!(sent(r#""base":"main""#), 1);
        undo(&lines[1]);
        assert_eq!(
            sent("DELETE repos/acme/orders/pulls/167/requested_reviewers"),
            1
        );
        let unasked = "Reviewers of orders#167: − alice (you)";
        assert!(activity().contains(unasked), "{}", activity());
        let back = "Base of orders#167: release → main (you)";
        assert!(activity().contains(back), "{}", activity());

        let body = w.s.root().join("comment.md");
        std::fs::write(&body, "new words\n").unwrap();
        let file = body.to_string_lossy();
        let theirs = say(&["pr-comment", "orders#167", "7001", "--body-file", &file]);
        assert_ne!(theirs.code, 0, "{}", theirs.out);
        assert!(theirs.err.contains("not PR Watch's"), "{}", theirs.err);
        assert_eq!(sent("PATCH repos/acme/orders/issues/comments/7002"), 0);

        let ours_edited = say(&["pr-comment", "orders#167", "7002", "--body-file", &file]);
        assert_eq!(ours_edited.code, 0, "{}", ours_edited.err);
        let line = edits().pop().expect("the comment's line");
        now("main", json!({"nodes": []}), "new words\n");
        undo(&line);
        let back = json!({"body": ours("old words")}).to_string();
        assert_eq!(sent(&back), 1);
        assert_eq!(sent("PATCH repos/acme/orders/issues/comments/7002"), 2);
    }

    #[test]
    fn a_chat_flips_auto_fix_with_undo_and_activity_names_it() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        check(T0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));

        let server = common::chatworld::serve_at(&w, "chat", T0);
        let chat = common::chatworld::open_started(&server, "Chat", &json!({"pr": "orders#167"}));
        let session = session_id(Kind::Chat, "", "orders", "167");
        assert!(wait(|| w.session(session).is_some()), "its own session");
        let press = |way: &str| {
            let words = ["press", "thread-autofix", "orders", "167", way];
            common::ticketworld::say(&w, (session, "chat"), &words)
        };
        let auto_fix = || {
            let status = server.api("GET", "/api/status", &json!({})).json();
            status["myPrs"][0]["autoFix"]["on"].clone()
        };
        let changes = || common::chatworld::of_kind(&server, &chat, "switched");
        let activity = || {
            let sheet = server.api("GET", "/api/activity", &json!({})).json();
            sheet["items"]
                .as_array()
                .expect("items")
                .iter()
                .map(|item| format!("{} {}", item["kind"], item["text"]))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let undo = |n: &Value| {
            server.chat_press(&prw_answers::chat::ChatPress::Undo {
                id: chat.clone(),
                n: n.as_i64().unwrap(),
            })
        };

        let say = |words: &[&str]| common::ticketworld::say(&w, (session, "chat"), words);
        let drafted = say(&["ticket-draft", &chat, "set", "summary=Void an order"]);
        assert_eq!(drafted.code, 0, "{}", drafted.err);
        let draft_change = || {
            let at = format!("/api/newticket/draft?chat={chat}");
            server.api("GET", &at, &json!({})).json()["change"].clone()
        };
        let own_change = draft_change();
        assert!(own_change["undo"].is_string(), "{own_change}");

        let same = press("on");
        assert_eq!(same.code, 0, "{}", same.err);
        assert!(changes().is_empty(), "nothing flipped: {:?}", changes());
        let unchanged = "Auto-fix on for orders#167 (you via chat)";
        assert!(!activity().contains(unchanged), "{}", activity());

        let off = press("off");
        assert_eq!(off.code, 0, "{}", off.err);
        assert_eq!(auto_fix(), false);
        let lines = changes();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0]["text"], "Auto-fix for orders#167");
        assert_eq!(lines[0]["fields"]["old"], "on");
        assert_eq!(lines[0]["fields"]["new"], "off");
        assert_eq!(
            lines[0]["fields"]["undo"],
            "press thread-autofix orders 167 on"
        );
        let said = "\"config\" \"Auto-fix off for orders#167 (you via chat)\"";
        assert!(activity().contains(said), "{}", activity());
        assert_eq!(draft_change(), own_change, "the draft keeps its own change");

        let undone = undo(&lines[0]["n"]);
        assert_eq!(undone.json()["ok"], true, "{}", undone.body);
        assert_eq!(auto_fix(), true);
        assert!(
            activity().contains("Auto-fix on for orders#167 (you)"),
            "{}",
            activity()
        );

        assert_eq!(press("off").code, 0);
        let second = changes()[1]["n"].clone();
        one_line(&prw(
            &w,
            T0,
            &["press", "thread-autofix", "orders", "167", "on"],
        ));
        assert_eq!(auto_fix(), true);
        assert_eq!(changes().len(), 2, "a terminal adds no line");

        let worded = say(&["switch", "orders#167", "auto_fix", "off"]);
        assert_eq!(worded.code, 0, "{}", worded.err);
        assert_eq!(auto_fix(), false);
        assert_eq!(changes().len(), 3, "{:?}", changes());
        let opposite = "press thread-autofix orders 167 on";
        assert_eq!(changes()[2]["fields"]["undo"], opposite);
        assert_eq!(undo(&changes()[2]["n"]).json()["ok"], true);
        assert_eq!(auto_fix(), true);
        let unknown = say(&["switch", "orders#999", "auto_fix", "on"]);
        assert_eq!(unknown.code, 0, "{}", unknown.err);
        assert_eq!(changes().len(), 3, "no card, no line");

        github(&w, &remote, &json!({"merged": true}));
        check(T20);
        let before = activity();
        let late = press("off");
        let late_word = say(&["switch", "orders#167", "auto_fix", "off"]);
        assert_ne!(late_word.code, 0, "{}", late_word.out);
        assert_ne!(late.code, 0, "{}", late.out);
        assert!(
            late.err.contains("is not one of your open PRs"),
            "{}",
            late.err
        );
        assert_eq!(changes().len(), 3);
        assert_eq!(activity(), before);
        let refused = undo(&second);
        assert_eq!(refused.code, 409, "{}", refused.body);
        assert!(
            refused.body.contains("is not one of your open PRs"),
            "{}",
            refused.body
        );
        assert_ne!(changes()[1]["fields"]["undone"], true);
        server.stop();
    }

    const REBASING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true},
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;

    #[test]
    fn a_pr_in_fixing_is_rebased_once_its_fix_session_has_ended() {
        let w = World::new(REBASING);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        check(T0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
        check(T10);
        let session = w.session(fix_id()).expect("one fix session");

        remote.main_moves(&w.s, "c.txt", "from main\n");
        github(
            &w,
            &remote,
            &json!({"baseRefName": "main", "mergeable": "MERGEABLE", "mergeStateStatus": "BEHIND"}),
        );
        check(T20);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        assert_eq!(remote.branch_head(&w.s), remote.head);

        w.crash_end("fix", session["id"].as_str().unwrap());
        check(T20);
        assert_ne!(remote.branch_head(&w.s), remote.head);
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "c.txt"), "from main");
    }

    #[test]
    fn a_pr_in_fixing_with_nothing_open_is_freed_once_its_fix_session_is_idle_or_gone() {
        for ends in ["idle", "quit"] {
            let w = World::new(CONFIG);
            let remote = remote(&w.s);
            github(&w, &remote, &json!({}));
            let check = |now| {
                let run = prw(&w, now, &["check", "--once"]);
                assert_eq!(run.code, 0, "{}", run.err);
            };
            check(T0);
            assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
            one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
            check(T10);
            let session = w.session(fix_id()).expect("one fix session");
            let id = session["id"].as_str().unwrap();

            github(&w, &remote, &json!({"reviewThreads": {"nodes": []}}));
            check(T20);
            assert_eq!(kept(&w.s, "orders#167")["state"], "fixing", "{ends}");

            if ends == "idle" {
                let run = w.s.prw(&["event", id, "idle"]);
                assert_eq!(run.code, 0, "{}", run.err);
            } else {
                w.crash_end("fix", id);
            }
            check(T20);
            assert_ne!(kept(&w.s, "orders#167")["state"], "fixing", "{ends}");
        }
    }

    #[test]
    fn a_pr_of_yours_in_fixing_with_auto_fix_off_leaves_fixing_once_nothing_is_open() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        check(T0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");

        github(&w, &remote, &json!({"reviewThreads": {"nodes": []}}));
        check(T20);
        assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
        assert!(
            w.session(fix_id()).is_none(),
            "Auto-fix is off: no fix session"
        );
        let log = std::fs::read_to_string(w.s.state().join("logs").join("actions.log"))
            .unwrap_or_default();
        assert!(log.contains("nothing to fix"), "{log}");
    }

    #[test]
    fn fixing_with_auto_fix_off_logs_its_skip_once() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        for now in [T0, T20, "2026-11-02T10:30:00Z"] {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        assert!(
            w.session(fix_id()).is_none(),
            "Auto-fix is off: no fix session"
        );
        let log = std::fs::read_to_string(w.s.state().join("logs").join("actions.log"))
            .unwrap_or_default();
        assert_eq!(
            log.matches("Auto-fix is off for this PR").count(),
            1,
            "{log}"
        );
    }

    #[test]
    fn a_pr_met_for_the_first_time_starts_with_auto_fix_and_auto_push_off() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        check(T0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        check(T20);
        assert!(w.sessions().is_empty(), "Auto-fix is off for a new PR");
        let server = Server::start(&w.s, &[("PRW_NOW", T20)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        assert_eq!(status["myPrs"][0]["autoFix"]["on"], false);
        assert_eq!(status["myPrs"][0]["fixPush"]["on"], false);
        drop(server);

        one_line(&prw(&w, T20, &["switch", "orders#167", "auto_fix", "on"]));
        check(T20);
        assert!(
            w.session(fix_id()).is_some(),
            "turned on by hand, the fix session starts"
        );
    }

    #[test]
    fn a_change_closed_with_no_code_goes_agreed_then_done_never_fixed() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        check(T0);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
        let found = prw(
            &w,
            T0,
            &[
                "state",
                "item",
                "orders#167",
                "f1",
                "found",
                "--by",
                "app",
                "--job",
                &job,
                "--kind",
                "finding",
            ],
        );
        assert_eq!(found.code, 0, "{}", found.err);
        check(T10);
        one_line(&prw(
            &w,
            T20,
            &[
                "change",
                "orders",
                "167",
                "redraft the reply",
                "--finding",
                "f1",
            ],
        ));
        one_line(&prw(
            &w,
            T20,
            &["settled", "orders", "167", "h1", "no-code", "redrafted"],
        ));
        assert_eq!(state_of(&w, "h1"), "done");
        assert_eq!(state_of(&w, "f1"), "done", "the rider is done with it");
        let log = std::fs::read_to_string(w.s.state().join("logs/state-machine.log")).unwrap();
        for id in ["h1", "f1"] {
            let moves: Vec<&str> = log
                .lines()
                .filter(|l| l.contains(&format!("/{id}:")))
                .collect();
            for word in ["(agree)", "(edited)"] {
                assert!(moves.iter().any(|l| l.contains(word)), "{id} {word}: {log}");
            }
            for word in ["(fixed)", "(applied)", "Fixed locally"] {
                assert!(
                    !moves.iter().any(|l| l.contains(word)),
                    "{id} {word}: {log}"
                );
            }
        }
        let folder = checkout(&w);
        std::fs::write(std::path::Path::new(&folder).join("fix.txt"), "the fix\n").unwrap();
        git(&w.s, std::path::Path::new(&folder), &["add", "fix.txt"]);
        one_line(&prw(&w, T20, &["switch", "orders#167", "auto_push", "on"]));
        let staged = prw(&w, T20, &["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(staged.code, 0, "{}", staged.err);
        assert_eq!(state_of(&w, "h1"), "done");
    }

    #[test]
    fn settled_whose_words_cannot_be_kept_says_what_is_settled_and_how_to_give_only_the_words() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let jira = FakeJira::start(&[]);
        let mut config: Value = serde_json::from_str(CONFIG).unwrap();
        config["jira_site"] = json!(jira.url);
        w.s.config(&config.to_string());
        w.s.jira_login();
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES ('note:story-lines:ORD-5 words', x'00')",
                [],
            )
        })
        .unwrap();
        let file = w.s.home().join("words.md");
        std::fs::write(&file, "#### Summary\nTwo columns.\n").unwrap();

        let run = prw(
            &w,
            T10,
            &[
                "settled",
                "orders",
                "167",
                "t-1,t-2",
                "no-change",
                "out of scope",
                "--words",
                file.to_str().unwrap(),
            ],
        );

        assert_ne!(run.code, 0, "{}", run.out);
        let settled = "orders#167: t-1 not changed, no reply drafted\n\
                       orders#167: t-2 not changed, no reply drafted\n";
        assert!(run.err.contains(settled), "{}", run.err);
        assert!(run.err.contains("pr-watch.db"), "{}", run.err);
        assert!(
            run.err.trim_end().ends_with(
                "The ids are settled: give only the words again: \
                 `ticket-workflow jira transition ORD-5 --words <file>`"
            ),
            "{}",
            run.err
        );
    }
}

mod pr_fix_description {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use crate::tickets::claimed_ticket::{story_read, yours};
    use common::ghworld::{answer, node, world_for};
    use common::gitworld::{kept, remote, BRANCH, TITLE};
    use common::server::Server;
    use common::{tag_env, World};
    use serde_json::{json, Value};
    use testkit::Run;

    const T0: &str = "2026-11-02T10:00:00Z";
    const T2: &str = "2026-11-02T10:02:00Z";
    const T11: &str = "2026-11-02T10:11:00Z";
    const T12: &str = "2026-11-02T10:12:00Z";
    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;
    fn review_id() -> &'static str {
        session_id(Kind::Review, "ORD-5", "orders", "167")
    }
    fn fix_id() -> &'static str {
        session_id(Kind::Fix, "ORD-5", "orders", "167")
    }
    const F1: &str = "orders-167-f1";
    const F2: &str = "orders-167-f2";

    fn github(w: &World, head: &str) {
        let fields = json!({"headRefOid": head, "headRefName": BRANCH});
        w.s.world(
        &json!({"answers": [
            common::ghworld::user("me"),
            common::ghworld::open_list("acme/orders", &[167]),
            json!({"call": "PATCH repos/acme/orders/pulls/167", "body": {}}),
            answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, node(167, "me", TITLE, &fields))]).to_string()),
        ]})
        .to_string(),
    );
    }

    fn prw(w: &World, tag: &str, now: &str, words: &[&str]) -> Run {
        *w.now.borrow_mut() = now.into();
        let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
        w.run(&env, "", words)
    }

    fn ok(run: &Run) {
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn refused(run: &Run) -> String {
        assert_eq!(
            (run.code, run.err.lines().count()),
            (1, 1),
            "{} {}",
            run.out,
            run.err
        );
        run.err.trim().to_string()
    }

    fn state_of(w: &World, item: &str) -> String {
        let list = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["item"] == item)
            .map_or_else(String::new, |i| i["state"].as_str().unwrap().into())
    }

    fn log_of(w: &World, tag: &str) -> String {
        std::fs::read_to_string(w.log(tag)).unwrap_or_default()
    }

    fn hook(w: &World, folder: &str, command: &str) -> Run {
        let limits = json!({"kind": "fix", "folders": [folder], "jira_keys": []}).to_string();
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        w.s.prw_with(&[], &call.to_string(), &["guard", &limits])
    }

    fn reviewed(w: &World, head: &str, found: &Value) {
        *w.now.borrow_mut() = T2.into();
        let server = Server::start(&w.s, &[("PRW_NOW", T2), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let press = server.review_now(Server::pr("orders", 167), false).json();
        assert_eq!(press["ok"], true, "{press}");
        server.stop();
        let session = |words: &[&str]| w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", words);
        let start = session(&["review", "self-start", "orders", "167"]);
        ok(&start);
        let file = start
            .out
            .lines()
            .find_map(|l| l.strip_prefix("findings file: "))
            .expect("a findings file");
        std::fs::write(
            file,
            json!({"head": head, "summary": "two", "findings": found, "fixed": []}).to_string(),
        )
        .unwrap();
        ok(&session(&[
            "review", "self-end", "orders", "167", "--file", file,
        ]));
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    }

    #[test]
    fn findings_about_the_description_go_to_the_fix_session_which_edits_it() {
        let w = World::new(CONFIG);
        common::auto_on(&w.s, "orders#167");
        let remote = remote(&w.s);
        github(&w, &remote.head);
        ok(&prw(&w, "rev", T0, &["check", "--once"]));

        let found = json!([
            {"where": "description", "title": "Say what changes", "problem": "The description names no change.",
             "fix": "Add one line of what changes for the user.", "severity": "minor"},
            {"where": "title", "title": "Name the ticket", "problem": "The title has no ticket key.",
             "fix": "Start the title with ORD-5.", "severity": "minor"},
        ]);
        reviewed(&w, &remote.head, &found);

        ok(&prw(&w, "fix", T11, &["check", "--once"]));
        assert!(w.session(fix_id()).is_some(), "{:?}", w.sessions());
        assert!(
            w.session(review_id()).is_some(),
            "the finished review session lives"
        );
        assert!(
            !log_of(&w, "rev").contains("has work for you"),
            "{}",
            log_of(&w, "rev")
        );
        let prompt = w.launched("fix")["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .to_string();
        for told in [
            "The description names no change.",
            "Add one line of what changes",
            "The title has no ticket key.",
        ] {
            assert!(prompt.contains(told), "{told}: {prompt}");
        }
        let open = prw(&w, "fix", T12, &["open", "orders", "167"]);
        ok(&open);
        for told in [
            F1,
            F2,
            "Say what changes",
            "The description names no change.",
            "Start the title with ORD-5.",
        ] {
            assert!(open.out.contains(told), "{told}: {}", open.out);
        }

        let say = |id: &str| {
            prw(
                &w,
                "fix",
                T12,
                &["settled", "orders", "167", id, "no-code", "Edited."],
            )
        };
        assert!(refused(&say(F1)).contains("ticket-workflow pr-edit"));
        let folder =
            w.s.state()
                .join("checkouts")
                .join("orders-167")
                .display()
                .to_string();
        assert_eq!(
            hook(&w, &folder, "gh pr edit 167 --body-file body.md").code,
            2
        );
        assert_eq!(hook(&w, &folder, "gh pr edit 167 --title ORD-5:x").code, 2);
        for banned in [
            "gh pr edit 167 --base main",
            "gh pr edit 167 -B main",
            "gh pr merge 167",
            "gh pr review 167",
        ] {
            assert_eq!(hook(&w, &folder, banned).code, 2, "{banned}");
        }

        std::fs::write(w.s.home().join("body.md"), "new\n").unwrap();
        let body = w.s.home().join("body.md").display().to_string();
        ok(&w.run(
            &[("PR_WATCH_BACKGROUND", fix_id())],
            "",
            &["pr-edit", "orders#167", "--body-file", &body],
        ));
        ok(&say(&format!("{F1},{F2}")));
        assert_eq!(state_of(&w, F1), "done");
        assert_eq!(state_of(&w, F2), "done");
        assert_eq!(remote.branch_head(&w.s), remote.head);
    }

    const BOARD: &str = "UPL-752-orders";

    fn one_description_finding() -> World {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        ok(&prw(&w, "rev", T0, &["check", "--once"]));
        let found = json!([
            {"where": "description", "title": "Tests section is out of date", "problem": "It names a test that is gone.",
             "fix": "Name the tests of this PR.", "severity": "minor"},
        ]);
        reviewed(&w, &remote.head, &found);
        story_read(&w);
        w
    }

    fn your_edit(w: &World, flags: &[&str]) -> Run {
        let mut words = vec!["pr-edit", "orders#167"];
        words.extend_from_slice(flags);
        prw(w, "yours", T2, &words)
    }

    fn body_file(w: &World) -> String {
        let file = w.s.home().join("body.md");
        std::fs::write(&file, "new\n").unwrap();
        file.display().to_string()
    }

    fn edits(w: &World) -> Vec<String> {
        w.s.github_seen()
            .into_iter()
            .filter(|call| call.starts_with("PATCH repos/acme/orders/pulls/"))
            .collect()
    }

    #[test]
    fn a_session_of_yours_that_holds_the_pr_edits_the_description_and_closes_the_finding() {
        let w = one_description_finding();
        yours(&w, BOARD, &w.folder("elsewhere"));
        let body = body_file(&w);
        ok(&your_edit(&w, &["--body-file", &body]));
        assert_eq!(
            edits(&w),
            [r#"PATCH repos/acme/orders/pulls/167 {"body":"new\n"}"#]
        );
        let said = prw(
            &w,
            "yours",
            T2,
            &["settled", "orders", "167", F1, "no-code"],
        );
        ok(&said);
        assert_eq!(said.out.trim(), format!("orders#167: {F1} done"));
        assert_eq!(state_of(&w, F1), "done");
    }

    #[test]
    fn with_no_session_of_yours_on_the_pr_the_edit_is_refused_by_the_pr_s_name() {
        let w = one_description_finding();
        let body = body_file(&w);
        let said = refused(&your_edit(&w, &["--body-file", &body]));
        assert_eq!(
            said,
            "ticket-workflow: orders#167: no session of yours holds it"
        );
        assert_eq!(edits(&w), Vec::<String>::new());
    }

    #[test]
    fn a_session_of_yours_is_refused_the_base() {
        let w = one_description_finding();
        yours(&w, BOARD, &w.folder("elsewhere"));
        let said = refused(&your_edit(&w, &["--base", "main"]));
        assert_eq!(
            said,
            "ticket-workflow: only PR Watch's build session sets the base"
        );
        assert_eq!(edits(&w), Vec::<String>::new());
    }
}

mod fix_beside_ticket {
    use crate::common;

    use crate::fix::fix_start_fails::{check, dirty, FIXING};
    use crate::fix::pr_fix::{fix_id, github, prw, refused, CONFIG, T0, T10, T20};
    use crate::tickets::claimed_ticket::{clone_on, story_read, yours};
    use common::gitworld::{git, kept, remote};
    use common::server::Server;
    use common::{wait, World};
    use serde_json::{json, Value};

    const SOON: &str = "2026-11-02T10:11:00Z";
    const LATER: &str = "2026-12-01T10:00:00Z";
    const HELD: &str = "ORD-5 void flag";

    fn press(server: &Server, what: &str) -> Value {
        let how = match what {
            "keep" => prw_action::action::Tell::Keep,
            "throw" => prw_action::action::Tell::Throw,
            "start" => prw_action::action::Tell::Session(Ok(prw_action::action::Told::Start)),
            other => prw_action::action::Tell::Session(Err(prw_types::failure::refused(format!(
                "orders #167: {other} is not a way to tell"
            )))),
        };
        server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::Tell {
                    pr: Server::pr("orders", 167),
                    how,
                },
            ))
            .json()
    }

    fn then_check(w: &World, now: &str) {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn thread(id: &str, body: &str) -> Value {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 3,
        "comments": {"nodes": [{"author": {"login": "cy", "name": "CY"}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
    }

    fn behind() -> World {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        then_check(&w, T0);
        let at = kept(&w.s, "orders#167");
        assert_eq!(at["state"], "fixing");
        let job = at["job"].as_str().unwrap().to_string();
        let found = prw(
            &w,
            T0,
            &[
                "state",
                "item",
                "orders#167",
                "f1",
                "found",
                "--by",
                "app",
                "--job",
                &job,
                "--kind",
                "finding",
            ],
        );
        assert_eq!(found.code, 0, "{}", found.err);
        let ended = prw(
            &w,
            T10,
            &[
                "state",
                "done",
                "orders#167",
                "nothing_to_fix",
                "--job",
                &job,
            ],
        );
        assert_eq!(ended.code, 0, "{}", ended.err);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        github(&w, &remote, &json!({"mergeStateStatus": "BEHIND"}));
        then_check(&w, T20);
        then_check(&w, T20);
        assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
        w
    }

    #[test]
    fn settled_on_a_pr_your_session_holds_names_the_session_not_behind_main() {
        let w = behind();
        yours(&w, HELD, &w.folder("elsewhere"));
        let run = prw(
            &w,
            T10,
            &["settled", "orders", "167", "f1", "fixed", "Fixed."],
        );
        refused(&run);
        assert!(run.err.contains(HELD), "{}", run.err);
        assert!(run.err.contains("nothing to settle"), "{}", run.err);
        assert!(!run.err.contains("Behind main"), "{}", run.err);
    }

    #[test]
    fn settled_on_a_pr_nobody_holds_still_says_it_is_behind_main() {
        let w = behind();
        let run = prw(
            &w,
            T10,
            &["settled", "orders", "167", "f1", "fixed", "Fixed."],
        );
        refused(&run);
        assert!(
            run.err.contains("no fix job runs on orders#167"),
            "{}",
            run.err
        );
        assert!(run.err.contains("it is Behind main"), "{}", run.err);
    }

    #[test]
    fn fixes_staged_on_a_pr_your_session_holds_names_the_session() {
        let w = behind();
        yours(&w, HELD, &w.folder("elsewhere"));
        let run = prw(&w, T10, &["fixes-staged", "orders", "167"]);
        refused(&run);
        assert!(run.err.contains(HELD), "{}", run.err);
        assert!(run.err.contains("nothing to stage"), "{}", run.err);
    }

    #[test]
    fn throw_away_under_your_session_cleans_and_moves_on_and_starts_the_fix_session_once_it_ends() {
        let (w, _, folder) = dirty();
        for _ in 0..3 {
            check(&w);
        }
        assert_eq!(kept(&w.s, FIXING)["state"], "your_call");
        let held = yours(&w, HELD, &w.folder("elsewhere"));
        let server = Server::start(&w.s, &[("PRW_NOW", T10)]);
        let said = press(&server, "throw");
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert!(said["message"].as_str().unwrap().contains(HELD), "{said}");
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing", "moved on");
        assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        then_check(&w, SOON);
        then_check(&w, LATER);
        assert!(
            w.sessions().is_empty(),
            "the hold stands: {:?}",
            w.sessions()
        );
        std::fs::remove_file(held).unwrap();
        then_check(&w, LATER);
        assert!(
            w.session(fix_id()).is_some(),
            "it starts once the hold is gone"
        );
    }

    #[test]
    fn keep_under_your_session_keeps_the_changes_and_starts_the_fix_session_once_it_ends() {
        let (w, _, folder) = dirty();
        let held = yours(&w, HELD, &w.folder("elsewhere"));
        check(&w);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        let server = Server::start(&w.s, &[]);
        let said = press(&server, "keep");
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert!(said["message"].as_str().unwrap().contains(HELD), "{said}");
        assert_eq!(
            git(&w.s, &folder, &["diff", "--cached", "--name-only"]),
            "b.txt"
        );
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        std::fs::remove_file(held).unwrap();
        check(&w);
        assert!(
            w.session(fix_id()).is_some(),
            "it starts once the hold is gone"
        );
    }

    #[test]
    fn the_start_word_starts_a_fix_session_under_your_session_all_the_same() {
        let (w, _, _) = dirty();
        yours(&w, HELD, &w.folder("elsewhere"));
        let run = w.s.prw(&["checkout-throw", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&w.s, &[]);
        let said = press(&server, "start");
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert!(w.session(fix_id()).is_some(), "{:?}", w.sessions());
    }

    #[test]
    fn a_fix_session_that_runs_hears_no_new_comment_while_your_session_holds_the_ticket() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        then_check(&w, T0);
        let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        then_check(&w, T10);
        assert!(
            wait(|| w.session(fix_id()).is_some()),
            "the fix session runs"
        );
        let held = yours(&w, HELD, &w.folder("elsewhere"));
        let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?"), thread("t-3", "new one?")]});
        github(&w, &remote, &json!({"reviewThreads": threads}));
        then_check(&w, LATER);
        std::thread::sleep(std::time::Duration::from_millis(700));
        let log = std::fs::read_to_string(w.log("fix")).unwrap_or_default();
        assert!(!log.contains("new one?"), "told under the hold: {log}");
        std::fs::remove_file(held).unwrap();
        then_check(&w, LATER);
        assert!(
            wait(|| std::fs::read_to_string(w.log("fix")).is_ok_and(|log| log.contains("new one?"))),
            "told once the hold is gone"
        );
    }

    #[test]
    fn not_mine_hands_a_comment_back_by_its_id_with_no_public_reply() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        then_check(&w, T0);
        let run = prw(
            &w,
            T10,
            &[
                "settled",
                "orders",
                "167",
                "t-1",
                "not-mine",
                "the ticket's session has it",
            ],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains("t-1"), "{}", run.out);
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let said: String = db
            .rx()
            .query_row(
                "SELECT value FROM serve WHERE name = 'note:said:orders#167/t-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(said, "not changed: the ticket's session has it");
        let replies: i64 = db
            .rx()
            .query_row("SELECT count(*) FROM replies", [], |row| row.get(0))
            .unwrap();
        assert_eq!(replies, 0, "nothing drafted for GitHub");
        let none = prw(
            &w,
            T10,
            &["settled", "orders", "167", "t-9", "not-mine", "why"],
        );
        assert_ne!(none.code, 0);
    }

    #[test]
    fn a_session_the_board_named_for_the_story_keeps_the_hold_when_it_changes_branch() {
        let (w, _, _) = dirty();
        for _ in 0..3 {
            check(&w);
        }
        story_read(&w);
        let clone = clone_on(&w, "feature/PRJ-9");
        let held = yours(&w, "UPL-752-orders", &clone);
        let server = Server::start(&w.s, &[("PRW_NOW", T10)]);
        let said = press(&server, "throw");
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        git(&w.s, &clone, &["checkout", "-q", "-b", "feature/PRJ-10"]);
        then_check(&w, SOON);
        then_check(&w, LATER);
        assert!(
            w.sessions().is_empty(),
            "held on the other branch: {:?}",
            w.sessions()
        );
        std::fs::remove_file(held).unwrap();
        then_check(&w, LATER);
        assert!(
            w.session(fix_id()).is_some(),
            "it starts once the session is gone"
        );
    }

    #[test]
    fn a_comment_the_session_gave_a_word_is_not_told_again_with_the_next_item() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        then_check(&w, T0);
        let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        then_check(&w, T10);
        assert!(
            wait(|| w.session(fix_id()).is_some()),
            "the fix session runs"
        );
        let why = "the ticket's session has it";
        let words: [&[&str]; 2] = [
            &["settled", "orders", "167", "t-1", "no-change", why],
            &["your-call", "orders", "167", "t-2", why],
        ];
        for words in words {
            let said = prw(&w, T10, words);
            assert_eq!(said.code, 0, "{}", said.err);
        }
        let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?"), thread("t-3", "new one?")]});
        github(&w, &remote, &json!({"reviewThreads": threads}));
        then_check(&w, LATER);
        assert!(
            wait(|| std::fs::read_to_string(w.log("fix")).is_ok_and(|log| log.contains("new one?"))),
            "the new comment is told"
        );
        let log = std::fs::read_to_string(w.log("fix")).unwrap_or_default();
        assert!(
            !log.contains("why?") && !log.contains("and this?"),
            "told again: {log}"
        );
    }

    #[test]
    fn a_fix_session_does_not_start_again_for_comments_it_handed_over() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?")]});
        github(&w, &remote, &json!({"reviewThreads": threads}));
        then_check(&w, T0);
        let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        then_check(&w, T10);
        let session = w.session(fix_id()).expect("the fix session runs");
        let why = "the ticket's session has it";
        for id in ["t-1", "t-2"] {
            let said = prw(&w, T10, &["your-call", "orders", "167", id, why]);
            assert_eq!(said.code, 0, "{}", said.err);
        }
        w.crash_end("fix", session["id"].as_str().unwrap());
        then_check(&w, T20);
        assert!(
            w.session(fix_id()).is_none(),
            "a new fix session started for comments handed over: {:?}",
            w.sessions()
        );
    }

    fn card(server: &Server) -> Value {
        let said = server.api("GET", "/api/status", &json!({}));
        assert_eq!(said.code, 200, "{}", said.body);
        said.json()["myPrs"]
            .as_array()
            .and_then(|cards| cards.iter().find(|one| one["number"] == 167).cloned())
            .unwrap_or_else(|| panic!("no PR 167 in {}", said.body))
    }

    #[test]
    fn the_cards_comment_lines_name_your_session_while_it_holds_the_ticket_not_the_idle_fix_session(
    ) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        then_check(&w, T0);
        let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        then_check(&w, T10);
        assert!(
            wait(|| w.session(fix_id()).is_some()),
            "the fix session runs"
        );
        let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?")]});
        github(&w, &remote, &json!({"reviewThreads": threads}));
        then_check(&w, LATER);
        let server = Server::start(&w.s, &[("PRW_NOW", LATER)]);
        let before = card(&server);
        assert_eq!(
            before["thread"]["owners"]["c1"]["who"],
            fix_id(),
            "{before}"
        );

        let held = yours(&w, HELD, &w.folder("elsewhere"));
        let after = card(&server);
        for label in ["c1", "c2"] {
            let owner = &after["thread"]["owners"][label];
            assert_eq!(owner["who"], HELD, "{label}: {after}");
            assert_eq!(owner["kind"], "holds", "{label}: {owner}");
            assert_eq!(owner["comment"], true, "{label}: {owner}");
        }
        std::fs::remove_file(held).unwrap();
        let gone = card(&server);
        server.stop();
        assert_eq!(gone["thread"]["owners"]["c1"]["who"], fix_id(), "{gone}");
    }
}

pub(crate) mod fix_start_fails {
    use crate::common;

    use crate::fix::pr_fix::{github, prw, CONFIG, T0, T10};
    use common::gitworld::{git, kept, remote, Remote};
    use common::server::Server;
    use common::{wait, World};
    use serde_json::json;
    use std::path::PathBuf;

    pub(crate) fn dirty() -> (World, Remote, PathBuf) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
        assert_eq!(prw(&w, T0, &["switch", FIXING, "auto_fix", "on"]).code, 0);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = PathBuf::from(run.out.trim());
        std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
        let theirs = remote.teammate_pushes(&w.s);
        github(&w, &remote, &json!({"headRefOid": theirs}));
        (w, remote, folder)
    }

    pub(crate) const FIXING: &str = "orders#167";

    pub(crate) fn check(w: &World) {
        let run = prw(w, T10, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn throw_away_on_that_your_call_starts_the_fix_session_at_the_head_on_a_clean_copy() {
        let (w, _, folder) = dirty();
        for _ in 0..3 {
            check(&w);
        }
        assert_eq!(kept(&w.s, FIXING)["state"], "your_call");
        let stale = git(&w.s, &folder, &["rev-parse", "HEAD"]);
        let server = Server::start(&w.s, &[("PRW_NOW", T10)]);
        let said = server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::Tell {
                    pr: Server::pr("orders", 167),
                    how: prw_action::action::Tell::Throw,
                },
            ))
            .json();
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert_ne!(git(&w.s, &folder, &["rev-parse", "HEAD"]), stale);
        assert_eq!(
            std::fs::read_to_string(folder.join("b.txt")).unwrap(),
            "the thing\n"
        );
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
        let here = folder.to_string_lossy().into_owned();
        assert!(
            wait(|| w
                .sessions()
                .iter()
                .any(|one| one["kind"] == "fix" && one["folder"] == here.as_str())),
            "a fix session runs in the folder: {:?}",
            w.sessions()
        );
    }

    #[test]
    fn a_branch_origin_moved_on_is_refused_not_pushed_over() {
        let w = World::new(CONFIG);
        let rem = remote(&w.s);
        github(&w, &rem, &json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        common::gitworld::keep_auto_push(&w.s, true);
        let out = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(out.code, 0, "{}", out.err);
        let folder = PathBuf::from(out.out.trim());
        let theirs = rem.teammate_pushes(&w.s);
        github(&w, &rem, &json!({"headRefOid": theirs}));
        check(&w);
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
        std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
        git(&w.s, &folder, &["add", "b.txt"]);
        let run = prw(
            &w,
            T10,
            &[
                "fixes-staged",
                "orders",
                "167",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        crate::fix::pr_fix::refused(&run);
        assert!(
            run.err.contains("your branch and origin have diverged"),
            "{}",
            run.err
        );
        check(&w);
        assert_eq!(rem.branch_head(&w.s), theirs);

        let w2 = World::new(CONFIG);
        let remote2 = remote(&w2.s);
        github(&w2, &remote2, &json!({}));
        assert_eq!(prw(&w2, T0, &["check", "--once"]).code, 0);
        common::gitworld::keep_auto_push(&w2.s, true);
        let out2 = w2.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(out2.code, 0, "{}", out2.err);
        let folder2 = PathBuf::from(out2.out.trim());
        git(
            &w2.s,
            &remote2.teammate,
            &["checkout", "-q", common::gitworld::BRANCH],
        );
        git(
            &w2.s,
            &remote2.teammate,
            &["commit", "-q", "--amend", "-m", "reworded"],
        );
        git(
            &w2.s,
            &remote2.teammate,
            &["push", "-q", "--force", "origin", common::gitworld::BRANCH],
        );
        let reworded = remote2.branch_head(&w2.s);
        github(&w2, &remote2, &json!({"headRefOid": reworded}));
        check(&w2);
        assert_eq!(kept(&w2.s, FIXING)["state"], "fixing");
        std::fs::write(folder2.join("b.txt"), "my fix\n").unwrap();
        git(&w2.s, &folder2, &["add", "b.txt"]);
        let run2 = prw(
            &w2,
            T10,
            &[
                "fixes-staged",
                "orders",
                "167",
                "--folder",
                folder2.to_str().unwrap(),
            ],
        );
        crate::fix::pr_fix::refused(&run2);
        assert!(
            run2.err.contains("your branch and origin have diverged"),
            "{}",
            run2.err
        );
        check(&w2);
        assert_eq!(remote2.branch_head(&w2.s), reworded);
    }
}

mod fix_start_stopped_rebase {
    use crate::common;
    use crate::fix::fix_start_fails::{check, dirty, FIXING};
    use crate::fix::pr_fix::{fix_id, github, prw, CONFIG, T0};
    use crate::rebase::pr_rebase::{clashing_and_behind, rebasing, state, stop_a_rebase, OFF, ON};
    use crate::rebase::rebase_own_session::session_of_yours_in;

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{git, kept, remote, Remote, BRANCH};
    use common::World;
    use serde_json::json;
    use std::path::{Path, PathBuf};

    const UNSAVED: &str = "Unsaved changes";

    fn stop_a_rebase_in(w: &World, folder: &Path) {
        let head = git(&w.s, folder, &["rev-parse", "HEAD"]);
        git(&w.s, folder, &["checkout", "-q", "--detach", "HEAD~1"]);
        std::fs::write(folder.join("b.txt"), "another thing\n").unwrap();
        git(&w.s, folder, &["add", "b.txt"]);
        git(&w.s, folder, &["commit", "-q", "-m", "clashes"]);
        let other = git(&w.s, folder, &["rev-parse", "HEAD"]);
        git(&w.s, folder, &["checkout", "-q", "--detach", &head]);
        let stopped = std::process::Command::new("git")
            .args(["rebase", "-q", &other])
            .current_dir(folder)
            .env("HOME", w.s.home())
            .env_remove("PR_WATCH_DEV_HOME")
            .output()
            .unwrap();
        assert!(!stopped.status.success(), "the rebase stops on b.txt");
        assert!(rebasing(&w.s));
    }

    fn stopped_from_an_older_head() -> (World, Remote, PathBuf, String) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
        assert_eq!(prw(&w, T0, &["switch", FIXING, "auto_fix", "on"]).code, 0);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = PathBuf::from(run.out.trim());
        stop_a_rebase_in(&w, &folder);
        let pushed = remote.teammate_pushes(&w.s);
        github(&w, &remote, &json!({"headRefOid": pushed}));
        (w, remote, folder, pushed)
    }

    fn at_the_head_and_clean(w: &World, folder: &Path, head: &str) {
        assert!(!rebasing(&w.s), "the stopped rebase is given up");
        assert_eq!(git(&w.s, folder, &["rev-parse", "HEAD"]), head);
        assert_eq!(git(&w.s, folder, &["status", "--porcelain"]), "");
    }

    #[test]
    fn the_fix_start_gives_a_stopped_rebase_of_an_older_head_up_and_starts_at_the_pushed_head() {
        let (w, _, folder, pushed) = stopped_from_an_older_head();
        check(&w);
        assert!(w.session(fix_id()).is_some(), "the fix session started");
        at_the_head_and_clean(&w, &folder, &pushed);
        let pr = kept(&w.s, FIXING);
        assert_eq!(pr["state"], "fixing");
        assert!(!pr["why"].as_str().unwrap_or_default().contains(UNSAVED));
    }

    #[test]
    fn the_watch_gives_up_a_stopped_rebase_of_an_older_head() {
        let (w, _, _, _) = stopped_from_an_older_head();
        let given = w.s.prw(&["watch", "give-up-rebase", FIXING]);
        assert_eq!(given.code, 0, "{}", given.err);
        assert!(given.out.contains("given up"), "{}", given.out);
        assert!(!rebasing(&w.s), "the stopped rebase is given up");
        let again = w.s.prw(&["watch", "give-up-rebase", FIXING]);
        assert!(
            again.out.contains("no rebase is stopped there"),
            "{}",
            again.out
        );
    }

    #[test]
    fn the_watch_keeps_a_stopped_rebase_a_session_of_yours_works_in() {
        let (w, _, folder, _) = stopped_from_an_older_head();
        session_of_yours_in(&w, &folder);
        let kept_run = w.s.prw(&["watch", "give-up-rebase", FIXING]);
        assert!(kept_run.out.contains("kept: "), "{}", kept_run.out);
        assert!(rebasing(&w.s), "the rebase is left as it is");
    }

    #[test]
    fn a_close_on_a_prs_session_writes_no_park_and_sends_your_call() {
        let (w, _, _, _) = stopped_from_an_older_head();
        check(&w);
        assert!(w.session(fix_id()).is_some(), "the fix session started");
        let closed = w.s.prw(&["watch", "close", fix_id(), "it", "loops"]);
        assert_eq!(closed.code, 0, "{}", closed.err);
        let pr = kept(&w.s, FIXING);
        assert_eq!(pr["state"], "your_call", "{pr}");
        assert_eq!(pr["parked"], false, "{pr}");
        let why = pr["why"].as_str().unwrap_or_default();
        assert!(why.contains("closed by the watch: it loops"), "{why}");
        assert!(why.contains("the read found"), "{why}");
    }

    #[test]
    fn the_checkout_every_start_asks_for_gives_a_stopped_rebase_up() {
        let (w, _, folder, pushed) = stopped_from_an_older_head();
        assert_eq!(prw(&w, T0, &["switch", FIXING, "auto_fix", "off"]).code, 0);
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert!(w.session(fix_id()).is_none());
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(PathBuf::from(run.out.trim()), folder);
        at_the_head_and_clean(&w, &folder, &pushed);
    }

    #[test]
    fn a_session_of_yours_in_the_folder_keeps_the_stopped_rebase_at_the_fix_start() {
        let (w, _, folder, _) = stopped_from_an_older_head();
        session_of_yours_in(&w, &folder);
        check(&w);
        assert!(rebasing(&w.s), "the stopped rebase is left as it is");
        assert!(w.session(fix_id()).is_none(), "no fix session started");
    }

    #[test]
    fn a_pushed_head_that_clashes_with_its_base_is_conflicts_with_main_never_your_call() {
        let (w, remote) = clashing_and_behind(OFF);
        stop_a_rebase(&w);
        let pushed = remote.teammate_pushes(&w.s);
        open_prs(&w.s, &[mine(167, (&pushed, BRANCH, "main"), "conflict")]);
        w.s.config(ON);
        for _ in 0..2 {
            assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
            assert_eq!(state(&w.s), "conflicts_with_main");
        }
        let why = kept(&w.s, FIXING)["why"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert!(!why.contains(UNSAVED), "{why}");
    }

    fn in_your_call() -> (World, PathBuf) {
        let (w, _, folder) = dirty();
        for _ in 0..3 {
            check(&w);
        }
        let pr = kept(&w.s, FIXING);
        assert_eq!(pr["state"], "your_call");
        assert!(pr["why"].as_str().unwrap().contains(UNSAVED), "{pr}");
        (w, folder)
    }

    #[test]
    fn a_your_call_over_a_stopped_rebase_leaves_once_the_watch_gives_the_rebase_up() {
        let (w, folder) = in_your_call();
        git(&w.s, &folder, &["checkout", "--", "b.txt"]);
        stop_a_rebase_in(&w, &folder);
        let given = w.s.prw(&["watch", "give-up-rebase", FIXING]);
        assert!(given.out.contains("given up"), "{}", given.out);
        assert!(!rebasing(&w.s), "the rebase is given up");
        check(&w);
        let pr = kept(&w.s, FIXING);
        assert_eq!(pr["state"], "fixing", "the card leaves Your call: {pr}");
    }
}

mod fix_threads {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::answer;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn thread(id: &str, resolved_by: Option<&str>, line: u32, body: &str) -> serde_json::Value {
        json!({"id": id, "isResolved": resolved_by.is_some(), "isOutdated": false, "path": "b.txt", "line": line,
        "resolvedBy": resolved_by.map(|login| json!({"login": login})),
        "comments": {"nodes": [{"author": {"login": "ann"}, "body": body}]}})
    }

    #[test]
    fn a_fix_session_lists_the_threads_and_resolves_the_fixed_one() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let threads = common::ghworld::threads(vec![
            thread("PRRT_1", None, 1, "why?\nand more"),
            thread("PRRT_2", Some("me"), 2, "rename it"),
        ]);
        s.world(
            &json!({"answers": [
                answer(&["api", "graphql"], &["reviewThreads(first: 100)"], &threads),
                json!({"call": "POST graphql", "has": ["resolveReviewThread"], "body": {"data": {}}}),
            ]})
            .to_string(),
        );

        let list = s.prw_with(
            &[(
                "PR_WATCH_BACKGROUND",
                session_id(Kind::Fix, "ORD-5", "orders", "167"),
            )],
            "",
            &["threads", "orders", "167"],
        );
        assert_eq!(list.code, 0, "{}", list.err);
        assert_eq!(
            list.out.lines().collect::<Vec<_>>(),
            [
                "PRRT_1 open b.txt:1 ann: why?",
                "PRRT_2 resolved by me b.txt:2 ann: rename it"
            ]
        );

        let done = s.prw_with(
            &[(
                "PR_WATCH_BACKGROUND",
                session_id(Kind::Fix, "ORD-5", "orders", "167"),
            )],
            "",
            &["resolve", "orders", "PRRT_1"],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(done.out.trim(), "PRRT_1: resolved");
        let resolves: Vec<String> = s
            .github_seen()
            .into_iter()
            .filter(|call| call.contains("resolveReviewThread"))
            .collect();
        assert_eq!(resolves.len(), 1, "{resolves:?}");
        assert!(resolves[0].contains(r#""id":"PRRT_1""#), "{resolves:?}");

        let unknown = s.prw(&["threads", "nowhere", "167"]);
        assert_eq!(unknown.code, 1, "{}", unknown.out);
    }

    #[test]
    fn a_resolved_thread_leaves_prw_open_at_once() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [json!({"call": "POST graphql", "has": ["resolveReviewThread"], "body": {"data": {}}})]})
                .to_string(),
        );
        let open_thread =
            |id: &str| json!({"id": id, "by": "ann", "path": "b.txt", "line": 1, "body": "why?"});
        let picture = json!({"pictures": [{
            "key": "orders#167", "mine": true, "head": "a000001", "base": "main", "main": "main",
            "teammate_comments": 2, "threads": [open_thread("PRRT_1"), open_thread("PRRT_3")],
        }]});
        let seen = s.prw_with(&[], &picture.to_string(), &["state", "pictures", "--json"]);
        assert_eq!(seen.code, 0, "{}", seen.err);

        let done = s.prw(&["resolve", "orders", "PRRT_1"]);
        assert_eq!(done.code, 0, "{}", done.err);

        let open = s.prw(&["open", "orders", "167"]);
        assert_eq!(open.code, 0, "{}", open.err);
        assert!(!open.out.contains("PRRT_1"), "{}", open.out);
        assert!(open.out.contains("PRRT_3 comment by ann"), "{}", open.out);

        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let kept: String = db
            .rx()
            .query_row(
                "SELECT facts FROM pictures WHERE key = 'orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let kept: serde_json::Value = serde_json::from_str(&kept).unwrap();
        assert_eq!(kept["teammate_comments"], 1, "{kept}");
        assert_eq!(kept["resolved_threads"][0]["id"], "PRRT_1", "{kept}");
    }
}

mod fixing_yours {
    use crate::common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const T0: &str = "2026-11-08T09:00:00Z";
    const T71: &str = "2026-11-08T10:11:00Z";

    fn sandbox() -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "check_interval": 120, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    );
        s
    }

    fn picture(s: &Sandbox, at: &str) {
        let picture = json!({
            "key": "orders#182", "mine": true, "head": "a000001", "base": "main", "main": "main", "findings": 1,
            "reviews": [{"by": "me", "state": "COMMENTED", "head": "a000001", "mine": true}],
        });
        let body = json!({"pictures": [picture]}).to_string();
        let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn parked(s: &Sandbox) -> Value {
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let (state, parked): (String, i64) = db
            .rx()
            .query_row(
                "SELECT state, parked FROM states WHERE tbl = 'pr' AND key = 'orders#182'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        json!({"state": state, "parked": parked == 1})
    }

    #[test]
    fn fixing_with_auto_fix_off_never_parks() {
        let s = sandbox();
        picture(&s, T0);
        picture(&s, T71);
        assert_eq!(parked(&s), json!({"state": "fixing", "parked": false}));
    }

    #[test]
    fn fixing_with_auto_fix_on_is_not_parked_after_70_minutes() {
        let s = sandbox();
        picture(&s, T0);
        let on = s.prw(&["switch", "orders#182", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        picture(&s, T71);
        assert_eq!(parked(&s), json!({"state": "fixing", "parked": false}));
    }
}

mod settled {
    use crate::common::fixworld::{at, item_state, told, B, FIXING};
    use crate::common::ghworld::{answer, node, open_list, user, world_for};
    use crate::common::World;
    use serde_json::{json, Value};

    fn run(w: &World, words: &[&str]) -> testkit::Run {
        at(w, B, words)
    }

    fn hand(w: &World, what: &str) {
        assert_eq!(run(w, &["change", "orders", "167", what]).code, 0);
    }

    fn said(w: &World, id: &str) -> String {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT value FROM serve WHERE name = ?1",
                [format!("note:said:orders#167/{id}")],
                |row| row.get(0),
            )
            .unwrap_or_default()
    }

    #[test]
    fn settled_fixed_on_a_finding_with_staged_code_is_fixed_locally() {
        let w = told();
        let diff = w.folder("diffs").join("f1.diff");
        std::fs::create_dir_all(diff.parent().unwrap()).unwrap();
        std::fs::write(&diff, "the fix\n").unwrap();
        let diff = diff.to_str().unwrap();
        let done = run(
            &w,
            &[
                "settled", "orders", "167", "f1", "fixed", "renamed", "--diff", diff,
            ],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(item_state(&w, "f1"), "fixed_locally");
    }

    const WORDS: &str = "#### Differs from the ticket\nTwo columns.\n";
    const LOCKED: &str = "the keychain is locked";

    fn jira_config(w: &World, site: &str, finishes: bool) {
        let mut config: Value = serde_json::from_str(FIXING).unwrap();
        config["jira_site"] = json!(site);
        config["tickets"] = json!({"finish_in_jira": finishes});
        w.s.config(&config.to_string());
    }

    fn settled_with_words(w: &World, env: &[(&str, &str)]) -> testkit::Run {
        let diff = w.folder("diffs").join("f1.diff");
        std::fs::write(&diff, "the fix\n").unwrap();
        let words = w.folder("words").join("words.md");
        std::fs::write(&words, WORDS).unwrap();
        let run = w.run(
            env,
            "",
            &[
                "settled",
                "orders",
                "167",
                "f1",
                "fixed",
                "renamed",
                "--diff",
                diff.to_str().unwrap(),
                "--words",
                words.to_str().unwrap(),
            ],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(item_state(w, "f1"), "fixed_locally");
        run
    }

    fn drop_the_ticket(w: &World) {
        let bare = node(167, "me", "Add the thing", &json!({}));
        w.s.world(
            &json!({"answers": [
                user("me"),
                open_list("acme/orders", &[167]),
                answer(
                    &["api", "graphql"],
                    &["name=orders"],
                    &world_for(&[(167, bare)]).to_string(),
                ),
            ]})
            .to_string(),
        );
        let checked = run(w, &["check", "--once"]);
        assert_eq!(checked.code, 0, "{}", checked.err);
    }

    #[test]
    fn words_not_written_say_the_one_reason_that_is_true() {
        let w = told();
        let answers = |w: &World, env: &[(&str, &str)], reason: &str| {
            let out = settled_with_words(w, env).out;
            let said = out.lines().last().unwrap_or_default().to_string();
            assert_eq!(said, format!("the words were not written: {reason}"));
        };

        jira_config(&w, "https://acme.example.com", true);
        answers(&w, &[], "no Jira login");

        jira_config(&w, "https://acme.example.com", false);
        let locked = [("FAKE_SECURITY_FAIL", LOCKED)];
        answers(&w, &locked, "Finish in Jira is off");

        jira_config(&w, "https://acme.example.com", true);
        drop_the_ticket(&w);
        answers(&w, &locked, "the PR has no ticket");
    }

    #[test]
    fn words_a_locked_keychain_held_back_go_up_when_the_same_command_runs_again() {
        let w = told();
        let jira = testkit::FakeJira::start(&[
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
            (
                "GET /rest/api/3/issue/ORD-5/comment?startAt=0&maxResults=100&orderBy=-created",
                r#"{"comments": [], "total": 0}"#,
            ),
        ]);
        jira_config(&w, &jira.url, true);
        w.s.jira_login();
        let asks = |w: &World| {
            w.s.security_calls()
                .iter()
                .filter(|call| call.iter().any(|word| word == "pr-watch-jira"))
                .count()
        };

        let before = asks(&w);
        let locked = settled_with_words(&w, &[("FAKE_SECURITY_FAIL", LOCKED)]).out;
        assert_eq!(asks(&w) - before, 1, "one ask for one command");
        for told in [
            "the words were not written",
            "the keychain did not give the Jira login: the keychain is locked",
            "Run the same command again later",
        ] {
            assert!(locked.contains(told), "{told}: {locked}");
        }
        assert!(!locked.contains("not signed in"), "{locked}");
        assert!(!locked.contains("me@example.test"), "{locked}");

        let again = settled_with_words(&w, &[]).out;
        assert!(again.contains("the words wait"), "{again}");
    }

    #[test]
    fn each_old_word_is_refused_with_the_new_word_and_changes_nothing() {
        let w = told();
        hand(&w, "rename it");
        let old: [&[&str]; 6] = [
            &["change-done", "orders", "167", "h1", "did it", "--no-code"],
            &["not-mine", "orders", "167", "why", "f1"],
            &["comment", "orders", "167", "t-1", "your call", "x"],
            &[
                "reply", "orders", "167", "f1", "Fixed.", "--folder", "/nowhere",
            ],
            &["reply", "orders", "167", "h1", "Edited.", "--description"],
            &["reply", "orders", "167", "f1", "Is it needed?"],
        ];
        for words in old {
            let run = run(&w, words);
            assert_ne!(run.code, 0, "{words:?}");
            assert!(
                run.err.contains("use ticket-workflow settled"),
                "{words:?}: {}",
                run.err
            );
        }
        assert_eq!(item_state(&w, "f1"), "open");
        assert_eq!(item_state(&w, "h1"), "open");
        assert_eq!(said(&w, "t-1"), "");
    }

    #[test]
    fn the_guard_lists_settled_and_your_call_for_a_fix_session_and_not_the_old_words() {
        let w = World::new(crate::common::fixworld::FIXING);
        let words: Value = w.s.prw(&["guard", "words", "fix", "--json"]).json();
        let names: Vec<String> = words.to_string().split('"').map(str::to_string).collect();
        for gone in ["not-mine", "comment", "change-done"] {
            assert!(!names.iter().any(|name| name == gone), "{gone}: {words}");
        }
        for here in ["settled", "your-call"] {
            assert!(names.iter().any(|name| name == here), "{here}: {words}");
        }
    }
}

mod handed_closed {
    use crate::common;
    use crate::common::fixworld::{at, my_card, thread, told_on, B};

    use common::ghworld::{answer, node, world_for};
    use common::World;
    use serde_json::{json, Value};

    const HEAD: &str = "abc1234def5678";
    const T2: &str = "2026-11-02T10:02:00Z";

    fn github(w: &World) {
        let fields = json!({"headRefOid": HEAD, "reviewThreads": {"nodes": [thread("PRRT_me", "me", "rename it")]}});
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", &fields))];
        w.s.world(
            &json!({"answers": [
                common::ghworld::user("me"),
                common::ghworld::open_list("acme/orders", &[167]),
                answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
            ]})
            .to_string(),
        );
    }

    fn hand(w: &World, what: &str) {
        let run = at(w, B, &["change", "orders", "167", what]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn closed(card: &Value, id: &str) -> Value {
        card["handed"]
            .as_array()
            .and_then(|list| list.iter().find(|one| one["id"] == id))
            .unwrap_or_else(|| panic!("no {id} in {}", card["handed"]))["closed"]
            .clone()
    }

    #[test]
    fn a_newer_change_replaces_an_older_move_and_the_head_that_is_the_move_settles_it() {
        let w = told_on(github);
        hand(&w, "move the branch onto 1111111");
        hand(&w, "move the branch onto 2222222");
        hand(&w, "rename it too");
        hand(&w, "move the branch onto abc1234");
        let card = my_card(&w, B);
        assert_eq!(closed(&card, "h1"), "replaced by h2", "{}", card["handed"]);
        assert_eq!(closed(&card, "h2"), "replaced by h3", "{}", card["handed"]);
        assert_eq!(
            closed(&card, "h3"),
            Value::Null,
            "a plain change is never replaced"
        );
        assert_eq!(
            closed(&card, "h4"),
            Value::Null,
            "the head is not there yet"
        );

        at(&w, T2, &["check", "--once"]);
        let card = my_card(&w, T2);
        assert_eq!(closed(&card, "h4"), "done in abc1234", "{}", card["handed"]);
        assert_eq!(
            closed(&card, "h1"),
            "replaced by h2",
            "a closed one keeps its words"
        );
    }
}

mod late_fix_lines {
    use std::collections::{HashMap, HashSet};
    use std::path::PathBuf;

    use crate::common::PRW;
    use prw_health::{Health, Problem};
    use prw_store::registry::Registry;
    use prw_types::statedir::StateDir;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const OLD_LINE: &str = "Open the card that stays in this state.";
    const MANUAL: &str = "Checks are Manual: press Check now in the header.";
    const DEBATING: &str = "The check read it again at its limit, once. The review has not read your session's answer. Open the card.";
    const FIXING: &str = "The check read it again at its limit, once. If your own session holds the ticket, answer on the card, or wait for that session.";

    struct LateFixture {
        dir: PathBuf,
        state_dir: StateDir,
        db: prw_store::store::Db,
        registry: Registry,
    }

    impl LateFixture {
        fn new(name: &str, interval: u32) -> Self {
            let dir = std::env::temp_dir().join(format!("prw-late-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let state_dir = StateDir::new(&dir);
            std::fs::write(
                state_dir.config(),
                format!(
                    r#"{{"me": "me", "check_interval": {interval}, "auto_fix": {{"on": true}}, "repos": [{{"repo": "acme/orders", "name": "orders"}}]}}"#
                ),
            )
            .unwrap();
            let db = prw_store::store::open(&state_dir.db()).unwrap();
            let mut registry = Registry::default();
            prw_pr::register(&mut registry);
            prw_tickets::register(&mut registry);
            prw_sessions::register(&mut registry);
            prw_reviews::register(&mut registry);
            Self {
                dir,
                state_dir,
                db,
                registry,
            }
        }

        fn insert_state(
            &self,
            tbl: &str,
            key: &str,
            state: &str,
            since: &str,
            parked_at: Option<&str>,
        ) {
            let since = prw_types::clock::parse(since).unwrap();
            let parked = i64::from(parked_at.is_some());
            let parked_at = parked_at.map_or(0, |at| prw_types::clock::parse(at).unwrap());
            self.db
                .write(|tx| {
                    tx.exec(
                        "INSERT INTO states (tbl, key, state, version, since, \"by\", why, parked, parked_at) \
                         VALUES (?1, ?2, ?3, 1, ?4, 'app', 'x', ?5, ?6)",
                        prw_store::store::params![tbl, key, state, since, parked, parked_at],
                    )
                })
                .unwrap();
        }

        fn enable_auto_fix(&self, key: &str) {
            self.db
                .write(|tx| {
                    tx.exec(
                        "INSERT INTO switches (key, name, value) VALUES (?1, 'auto_fix', 1)",
                        [key],
                    )
                })
                .unwrap();
        }

        fn late_all(&self, now: &str) -> Vec<Problem> {
            std::env::set_var("PRW_NOW", now);
            prw_types::uncounted::reset();
            Health::late(&self.state_dir, &self.registry).unwrap()
        }

        fn late(&self, now: &str, key: &str) -> Problem {
            let id = format!("late:{key}");
            self.late_all(now)
                .into_iter()
                .find(|one| one.id == id)
                .unwrap_or_else(|| panic!("no Late row {id}"))
        }
    }

    impl Drop for LateFixture {
        fn drop(&mut self) {
            std::env::remove_var("PRW_NOW");
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn sandbox(interval: u32) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(&format!(
        r#"{{"me": "me", "check_interval": {interval}, "repos": [{{"repo": "acme/orders", "name": "orders"}}]}}"#
    ));
        s
    }

    fn mv(s: &Sandbox, at: &str, args: &[&str]) {
        let mut all = vec!["state", "move"];
        all.extend(args);
        let run = s.prw_at(at, &all);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn debating(s: &Sandbox, at: &str) {
        mv(
            s,
            at,
            &["item", "refunds-146-f1", "found", "--by", "session"],
        );
        mv(
            s,
            at,
            &["item", "refunds-146-f1", "debate", "--by", "session"],
        );
    }

    fn late(s: &Sandbox, now: &str, key: &str) -> Value {
        let found = s.prw_at(now, &["health", "--json"]).json();
        let id = format!("late:{key}");
        found["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["id"] == id.as_str())
            .cloned()
            .unwrap_or_else(|| panic!("no Late row {id} in {found}"))
    }

    fn auto_fix_on(s: &Sandbox, key: &str) {
        let on = s.prw(&["switch", key, "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
    }

    fn fixing_pr(s: &Sandbox, at: &str) {
        let picture = json!({
            "key": "orders#182", "mine": true, "head": "a000001", "base": "main", "main": "main", "findings": 1,
            "reviews": [{"by": "me", "state": "COMMENTED", "head": "a000001", "mine": true}],
        });
        let body = json!({"pictures": [picture]}).to_string();
        let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn while_checks_are_manual_every_late_row_says_so() {
        let f = LateFixture::new("manual", 0);
        f.insert_state(
            "item",
            "refunds-146-f1",
            "debating",
            "2026-11-08T09:00:00Z",
            None,
        );
        let row = f.late("2026-11-08T09:31:00Z", "item:refunds-146-f1");
        assert_eq!(row.fix.as_deref(), Some(MANUAL));
    }

    #[test]
    fn with_checks_on_a_late_row_names_its_states_own_action() {
        let s = sandbox(120);
        debating(&s, "2026-11-08T09:00:00Z");
        let row = late(&s, "2026-11-08T09:31:00Z", "item:refunds-146-f1");
        assert_eq!(row["fix"], DEBATING);
        assert_ne!(row["fix"], MANUAL);
        assert_ne!(row["fix"], OLD_LINE);
    }

    #[test]
    fn a_fixing_pr_gets_the_fixing_line_not_the_debating_one() {
        let f = LateFixture::new("fixing", 120);
        f.insert_state("pr", "orders#182", "fixing", "2026-11-08T09:00:00Z", None);
        f.enable_auto_fix("orders#182");
        let row = f.late("2026-11-08T10:11:00Z", "pr:orders#182");
        assert_eq!(row.fix.as_deref(), Some(FIXING));
    }

    #[test]
    fn a_your_call_of_26_hours_gives_a_late_row_owner_you() {
        let f = LateFixture::new("your-call", 120);
        f.insert_state(
            "pr",
            "orders#301",
            "your_call",
            "2026-11-08T00:00:00Z",
            None,
        );
        let row = f.late("2026-11-09T02:00:00Z", "pr:orders#301");
        let text = row.line();
        assert!(text.contains("1 d, owner you"), "{text}");
        assert_ne!(row.fix.as_deref(), Some(OLD_LINE));
        assert!(row.fix.is_some());
    }

    #[test]
    fn every_state_with_a_limit_has_a_line_of_its_own() {
        let f = LateFixture::new("every-limit", 120);
        let mut rows = Vec::new();
        for table in f.registry.tables() {
            for state in table
                .states
                .iter()
                .filter(|state| matches!(state.limit, Some(prw_core::table::Limit::After { .. })))
            {
                let key = format!("{}-{}", table.name, state.id);
                f.insert_state(table.name, &key, state.id, "2026-11-08T01:00:00Z", None);
                rows.push(format!("{}:{key}", table.name));
            }
        }
        assert!(rows.len() >= 19, "{rows:?}");
        f.enable_auto_fix("pr-fixing");
        let problems: HashMap<String, Problem> = f
            .late_all("2026-11-08T08:00:00Z")
            .into_iter()
            .map(|problem| (problem.id.clone(), problem))
            .collect();
        let mut seen = HashSet::new();
        for id in rows {
            let problem = problems
                .get(&format!("late:{id}"))
                .unwrap_or_else(|| panic!("no Late row late:{id}"));
            let fix = problem
                .fix
                .as_deref()
                .unwrap_or_else(|| panic!("no fix for {id}"));
            assert!(
                !fix.is_empty() && fix != OLD_LINE && fix != MANUAL,
                "{id}: {fix}"
            );
            assert!(seen.insert(fix.to_string()), "{id} shares its line: {fix}");
        }
    }

    fn refused_park(s: &Sandbox, at: &str) {
        let run = s.prw_at(
            at,
            &[
                "state",
                "move",
                "pr",
                "orders#182",
                "rebased",
                "--by",
                "app",
            ],
        );
        assert_ne!(run.code, 0, "the door refuses it");
    }

    #[test]
    fn a_parked_pr_says_parked_and_when() {
        let f = LateFixture::new("parked", 120);
        f.insert_state(
            "pr",
            "orders#182",
            "fixing",
            "2026-11-08T09:00:00Z",
            Some("2026-11-08T10:15:00Z"),
        );
        f.enable_auto_fix("orders#182");
        let row = f.late("2026-11-08T10:30:00Z", "pr:orders#182");
        let text = row.line();
        assert!(
            text.ends_with("owner fix session, parked 10:15 UTC · app · late"),
            "{text}"
        );

        let other = LateFixture::new("unparked", 120);
        other.insert_state("pr", "orders#182", "fixing", "2026-11-08T09:00:00Z", None);
        other.enable_auto_fix("orders#182");
        let row = other.late("2026-11-08T10:30:00Z", "pr:orders#182");
        assert!(!row.line().contains("parked"), "{}", row.line());
    }

    #[test]
    fn a_move_out_of_the_state_clears_the_park_time_with_the_flag() {
        let s = sandbox(120);
        fixing_pr(&s, "2026-11-08T09:00:00Z");
        auto_fix_on(&s, "orders#182");
        refused_park(&s, "2026-11-08T10:15:00Z");
        let read = || {
            let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
            db.rx()
                .query_row(
                    "SELECT parked, parked_at FROM states WHERE tbl = 'pr' AND key = 'orders#182'",
                    [],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
                )
                .unwrap()
        };
        let (parked, at) = read();
        assert_eq!((parked, at > 0), (1, true));
        mv(
            &s,
            "2026-11-08T10:20:00Z",
            &["pr", "orders#182", "your_call", "--by", "app"],
        );
        assert_eq!(read(), (0, 0));
    }
}

mod leftovers_pull {
    use crate::common::World;
    use crate::sessions::session_page::{clone_of, git, hook, picture, CONFIG, T0};
    use serde_json::json;

    const SHA: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

    fn note(w: &World, name: &str, value: &str) {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO serve (name, value) VALUES (?1, ?2)",
                [name, value],
            )
        })
        .unwrap();
    }

    fn pushed(w: &World, sha: &str, own: &str) {
        let value = json!({"sha": sha, "ids": ["f1"], "own": own}).to_string();
        note(w, "note:pushed:orders#13", &value);
    }

    fn prompt(w: &World, session: &str, folder: &str) -> String {
        hook(w, "UserPromptSubmit", session, folder, &[])
    }

    #[test]
    fn a_session_of_yours_behind_prw_s_push_is_told_once_to_pull() {
        let w = World::new(CONFIG);
        *w.now.borrow_mut() = T0.into();
        let mine = clone_of(&w, "orders", "feat-x");
        let facts = |head: &str| json!({"mine": true, "branch": "feat-x", "title": "Rename it", "head": head});
        picture(&w, "orders#13", &facts(SHA));

        assert_eq!(prompt(&w, "s1", &mine), "");
        pushed(&w, SHA, "fix-orders#13-1");
        let told = prompt(&w, "s1", &mine);
        assert!(
            told.contains(&format!(
                "PR Watch pushed a1b2c3d on {}: pull before you work",
                prw_types::outside::Outside::wrap("PR branch", None, "feat-x")
            )) && told.contains("orders #13"),
            "{told}"
        );
        assert_eq!(prompt(&w, "s1", &mine), "", "once to this session");
        assert!(
            prompt(&w, "s2", &mine).contains("pull before you work"),
            "another session hears it"
        );

        assert_eq!(prompt(&w, "fix-orders#13-1", &mine), "");
        note(&w, "note:tellstopped:orders#13", "s3");
        assert_eq!(prompt(&w, "s3", &mine), "");

        picture(
            &w,
            "orders#13",
            &facts("0000000000000000000000000000000000000002"),
        );
        assert_eq!(prompt(&w, "s4", &mine), "");

        let folder = std::path::Path::new(&mine);
        git(
            folder,
            &[
                "-c",
                "user.name=a",
                "-c",
                "user.email=a@b.c",
                "commit",
                "--allow-empty",
                "-qm",
                "x",
            ],
        );
        let head = std::process::Command::new("git")
            .args(["-C", &mine, "rev-parse", "HEAD"])
            .output()
            .unwrap();
        let head = String::from_utf8(head.stdout).unwrap().trim().to_string();
        pushed(&w, &head, "fix-orders#13-1");
        picture(&w, "orders#13", &facts(&head));
        assert_eq!(prompt(&w, "s5", &mine), "", "the checkout has the push");
    }
}
