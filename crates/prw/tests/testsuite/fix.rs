pub(crate) mod pr_fix {
    //! What prw does to a PR, part 2 end to end: Auto-fix and the fix session's words. `prw` runs as a program with real
    //! git on a temp bare remote, the fake gh and the fake claude. One scenario: findings and teammates' comments on a PR
    //! with Auto-fix on start one fix session at once (a claim holds it back), the session's words move its
    //! items and end its job, the replies it drafts are posted after the push (or by the card's Post, once), the card's
    //! presses reach your session, and a comment after the merge reaches it marked as merged.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, before_a_push, node, thread_quiet, world_for};
    use common::gitworld::{git, kept, remote, Remote, BRANCH, TITLE};
    use common::server::Server;
    use common::{tag_env, wait, World};
    use serde_json::{json, Value};
    use testkit::Run;

    pub(crate) const T0: &str = "2026-11-02T10:00:00Z";
    pub(crate) const T1: &str = "2026-11-02T10:01:00Z";
    pub(crate) const T9: &str = "2026-11-02T10:09:00Z";
    pub(crate) const T10: &str = "2026-11-02T10:10:00Z";
    pub(crate) const T20: &str = "2026-11-02T10:20:00Z";
    pub(crate) const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
    /// Private review is off: the push of this world's fixes does not wait for a review to read them.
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

    /// GitHub's world: PR 167 with a finding of yours and two comments of teammates, as `extra` changes it.
    pub(crate) fn github(w: &World, remote: &Remote, extra: Value) {
        let mut fields = json!({"headRefOid": remote.head, "headRefName": BRANCH, "reviewThreads": {"nodes": [
        thread("PRRT_me", "me", 1, "rename it"), thread("t-1", "ann", 1, "why?"), thread("t-2", "bob", 2, "and this?")]}});
        for (name, value) in extra.as_object().expect("extra") {
            fields[name] = value.clone();
        }
        let open = if fields["merged"] == true {
            ""
        } else {
            "167\n"
        };
        let mut answers = before_a_push(&[167]);
        answers.extend([
            thread_quiet(),
            answer(
                &["api", "graphql"],
                &["addPullRequestReviewThreadReply"],
                "{}".into(),
            ),
            answer(
                &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
                &[],
                open.into(),
            ),
            answer(
                &["api", "graphql"],
                &["name=orders"],
                world_for(&[(167, node(167, "me", TITLE, fields))]).to_string(),
            ),
        ]);
        w.s.world(&json!({ "answers": answers }).to_string());
    }

    /// `prw <words>` at `now`, with the session files of the tag `fix` on.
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
        w.s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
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

    /// A world with Auto-fix on for PR 167, which has a teammate's comment open and no session of yours.
    fn auto_world() -> (World, Remote) {
        let w = World::new(CONFIG);
        common::auto_on(&w.s, "orders#167");
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        (w, remote)
    }

    #[test]
    fn the_check_that_reads_a_comment_starts_the_fix_session_with_no_session_of_yours() {
        let (w, _) = auto_world();
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert!(w.session(fix_id()).is_some(), "{:?}", w.sessions());
    }

    #[test]
    fn the_fix_session_answers_to_the_plan_session_of_the_story() {
        let (w, _) = auto_world();
        let plan = common::session_id(Kind::Plan, "ORD-5", "orders", "");
        let mut conn = prw_core::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let record = prw_sessions::record::Record {
            id: plan.into(),
            kind: Kind::Plan,
            key: "ORD-5".into(),
            host: plan.into(),
            since: prw_core::clock::parse(T0).unwrap(),
            ..Default::default()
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

    #[test]
    fn what_prw_does_to_a_pr_part_two() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };

        // findings and comments make Fixing; Auto-fix starts the fix session at once, and a claim holds it back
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
            .to_string();
        for told in ["f1", "f2", "t-1", "why?", "t-2", "and this?", &checkout(&w)] {
            assert!(prompt.contains(told), "{told}: {prompt}");
        }
        for absent in ["The story's decisions", "You answer to"] {
            assert!(!prompt.contains(absent), "{absent}: {prompt}");
        }
        check(T20);
        assert_eq!(w.sessions().len(), 1, "one fix session, not one per check");

        // its words: open lists, ack reads, reply and comment answer, change and change-done, not-mine closes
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
        // --finding names an open finding, else refused with the old words; it says the change is that finding's fix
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

        // a word outside the fix table is refused by the guard; the words of the table pass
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
            assert_eq!(hook(&format!("prw {word}")).code, 0, "{word}");
        }
        assert_eq!(hook("prw merge orders 167").code, 2);

        // the card's Post posts a draft once; the push then posts the rest, and not that one twice
        let server = Server::start(&w.s, &[("PRW_NOW", T20)]);
        // the card lists the handed changes: h2 keeps its why (a link), its finding and who handed it; h1 has no why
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
        let post = server.api(
            "POST",
            "/api/teamcomments/post",
            &json!({"repo": "orders", "pr": 167, "id": "t-2"}),
        );
        assert_eq!(
            (post.code, post.json()["ok"].clone()),
            (200, json!(true)),
            "{}",
            post.body
        );
        let twice = server.api(
            "POST",
            "/api/teamcomments/post",
            &json!({"repo": "orders", "pr": 167, "id": "t-2"}),
        );
        assert_eq!(twice.json()["ok"], false, "the draft is taken once");
        let mark = server.api(
            "POST",
            "/api/teamcomments/mark",
            &json!({"repo": "orders", "pr": 167, "id": "t-1", "mark": "later"}),
        );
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
        assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");

        // the card's presses: Send reaches the fix session that holds the PR (never the ticket's), Auto-fix is the PR's switch
        let plan = w.start(
            "plan5",
            "plan",
            &["--repo", "orders", "--ticket", "ORD-5", "--folder", &folder],
        );
        assert_eq!(plan["result"], "started");
        let before = session_log(&w, "fix").len();
        let sent = server.api(
            "POST",
            "/api/action",
            &json!({"action": "thread-send", "repo": "orders", "pr": 167}),
        );
        assert_eq!(sent.json()["ok"], true, "{}", sent.body);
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
        let nobody = server.api(
            "POST",
            "/api/action",
            &json!({"action": "thread-send", "repo": "orders", "pr": 999}),
        );
        assert_eq!(nobody.json()["ok"], false);
        let off = server.api(
            "POST",
            "/api/action",
            &json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": false}),
        );
        assert_eq!(off.json()["ok"], true, "{}", off.body);
        let card = |server: &Server| {
            let status = server.api("GET", "/api/status", &json!({})).json();
            status["myPrs"][0]["autoFix"]["on"].clone()
        };
        assert_eq!(card(&server), false, "the card shows its switch");
        let on = server.api(
            "POST",
            "/api/action",
            &json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": true}),
        );
        assert_eq!(on.json()["ok"], true, "{}", on.body);
        assert_eq!(card(&server), true);
        let unknown = server.api(
            "POST",
            "/api/action",
            &json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "sideways"}),
        );
        assert_eq!(unknown.json()["ok"], false);
        server.stop();

        // a comment after the merge, the session that holds the PR is told, marked as merged, once; the ticket's session never
        github(
            &w,
            &remote,
            json!({"merged": true, "reviewThreads": {"nodes": [thread("t-3", "carl", 3, "too late?")]}}),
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

    const REBASING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true},
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;

    /// A PR in Fixing that is behind main is rebased once its fix session has ended, never under one that runs.
    #[test]
    fn a_pr_in_fixing_is_rebased_once_its_fix_session_has_ended() {
        let w = World::new(REBASING);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        check(T0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
        check(T10);
        let session = w.session(fix_id()).expect("one fix session");

        // main moves while the session runs: the PR is behind, and nothing is rebased under the session
        remote.main_moves(&w.s, "c.txt", "from main\n");
        github(
            &w,
            &remote,
            json!({"baseRefName": "main", "mergeable": "MERGEABLE", "mergeStateStatus": "BEHIND"}),
        );
        check(T20);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        assert_eq!(remote.branch_head(&w.s), remote.head);

        // the session ends: the next check rebases the PR, one commit over the new main
        let quit = w.s.prw(&["send", session["id"].as_str().unwrap(), "quit"]);
        assert_eq!(quit.code, 0, "{}", quit.err);
        assert!(wait(|| w.session(fix_id()).is_none()), "the session ended");
        check(T20);
        assert_ne!(remote.branch_head(&w.s), remote.head);
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "c.txt"), "from main");
    }

    /// A PR in Fixing with no item open and nothing staged ends its fix job as "nothing to fix" once its fix session is
    /// idle or gone, never under one that works.
    #[test]
    fn a_pr_in_fixing_with_nothing_open_is_freed_once_its_fix_session_is_idle_or_gone() {
        for ends in ["idle", "quit"] {
            let w = World::new(CONFIG);
            let remote = remote(&w.s);
            github(&w, &remote, json!({}));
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

            // the comments are answered on GitHub, nothing is open: the session still works, the PR stays in Fixing
            github(&w, &remote, json!({"reviewThreads": {"nodes": []}}));
            check(T20);
            assert_eq!(kept(&w.s, "orders#167")["state"], "fixing", "{ends}");

            // the session goes idle or quits: the job ends and the PR leaves Fixing
            let run = if ends == "idle" {
                w.s.prw(&["event", id, "idle"])
            } else {
                w.s.prw(&["send", id, "quit"])
            };
            assert_eq!(run.code, 0, "{}", run.err);
            if ends == "quit" {
                assert!(wait(|| w.session(fix_id()).is_none()), "the session ended");
            }
            check(T20);
            assert_ne!(kept(&w.s, "orders#167")["state"], "fixing", "{ends}");
        }
    }

    /// With Auto-fix off (global on, the PR's own switch never set), a PR of yours in Fixing whose findings are all
    /// answered leaves Fixing at the next check, and no fix session starts.
    #[test]
    fn a_pr_of_yours_in_fixing_with_auto_fix_off_leaves_fixing_once_nothing_is_open() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        check(T0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");

        github(&w, &remote, json!({"reviewThreads": {"nodes": []}}));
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

    /// A skip because Auto-fix is off leaves one line in actions.log, not one at each check.
    #[test]
    fn fixing_with_auto_fix_off_logs_its_skip_once() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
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

    /// A PR of yours met for the first time has Auto-fix and Auto-push off: no fix session starts, however long it waits,
    /// and its card shows both off. Turned on by hand, the fix session starts.
    #[test]
    fn a_pr_met_for_the_first_time_starts_with_auto_fix_and_auto_push_off() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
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

    /// A change closed with `--no-code` goes Agreed then Done by the `edited` move, so the log never reads as a fix.
    #[test]
    fn a_change_closed_with_no_code_goes_agreed_then_done_never_fixed() {
        let w = World::new(NO_REVIEW);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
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
        // other staged code is pushed without the change asking for anything
        let folder = checkout(&w);
        std::fs::write(std::path::Path::new(&folder).join("fix.txt"), "the fix\n").unwrap();
        git(&w.s, std::path::Path::new(&folder), &["add", "fix.txt"]);
        one_line(&prw(&w, T20, &["switch", "orders#167", "auto_push", "on"]));
        let staged = prw(&w, T20, &["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(staged.code, 0, "{}", staged.err);
        assert_eq!(state_of(&w, "h1"), "done");
    }
}

mod pr_fix_description {
    //! Findings about a PR's description, end to end: the finished review session is told nothing and does not hold the
    //! fix session back; the fix session is told the text of each finding, asks PR Watch to edit the description
    //! with `prw pr-edit` (never `--base`; `gh pr edit` is refused), and closes the findings by that edit. `prw` runs as a program with the fake gh and fake claude.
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
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["pr", "edit"], &[], String::new()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
    }

    /// `prw <words>` at `now`, the session files of `tag` on.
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

    /// A private review of PR 167 at `head` ends with `found`: the PR is in Fixing, the review session open and idle.
    fn reviewed(w: &World, head: &str, found: &Value) {
        *w.now.borrow_mut() = T2.into();
        let server = Server::start(&w.s, &[("PRW_NOW", T2), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let press = server.api(
            "POST",
            "/api/action",
            &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
        );
        assert_eq!(press.json()["ok"], true, "{}", press.body);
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

        // a private review ends with two findings about the description; its session stays open and idle
        let found = json!([
            {"where": "description", "title": "Say what changes", "problem": "The description names no change.",
             "fix": "Add one line of what changes for the user.", "severity": "minor"},
            {"where": "title", "title": "Name the ticket", "problem": "The title has no ticket key.",
             "fix": "Start the title with ORD-5.", "severity": "minor"},
        ]);
        reviewed(&w, &remote.head, &found);

        // the fix session starts at the check that reads them, although the review session lives; it is told nothing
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

        // nothing edited yet: the mark is refused; the body edit is allowed, `--base` is not
        let say = |id: &str| {
            prw(
                &w,
                "fix",
                T12,
                &["settled", "orders", "167", id, "no-code", "Edited."],
            )
        };
        assert!(refused(&say(F1)).contains("prw pr-edit"));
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

        // PR Watch makes the edit the session asks for, and it closes both findings, with no push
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
        let pushes =
            w.s.gh_calls()
                .iter()
                .filter(|c| c.join(" ").contains("push"))
                .count();
        assert_eq!(pushes, 0);
    }

    const BOARD: &str = "UPL-018-orders";

    /// PR 167 in Fixing with one finding about its description, and ORD-5 read as a subtask of the story "UPL-018".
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

    /// `prw pr-edit orders#167 <flags>` from a shell with no `PR_WATCH_BACKGROUND`, as a session of yours says it.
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
        w.s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.starts_with("pr edit"))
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
            [format!("pr edit 167 -R acme/orders --body-file {body}")]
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
        assert_eq!(said, "prw: orders#167: no session of yours holds it");
        assert!(edits(&w).is_empty());
    }

    #[test]
    fn a_session_of_yours_is_refused_the_base() {
        let w = one_description_finding();
        yours(&w, BOARD, &w.folder("elsewhere"));
        let said = refused(&your_edit(&w, &["--base", "main"]));
        assert_eq!(said, "prw: only PR Watch's build session sets the base");
        assert!(edits(&w).is_empty());
    }
}

mod fix_beside_ticket {
    //! A fix session does not work beside the ticket's own session. While your session holds the ticket, Throw away and Keep
    //! clean the copy and move the PR on but start no fix session (it starts once the hold goes; the card's start word
    //! still starts one), a fix session that runs hears no new item, and `prw not-mine` hands a comment back by its id.
    use crate::common;

    use crate::fix::fix_start_fails::{check, dirty, FIXING};
    use crate::fix::pr_fix::{fix_id, github, prw, refused, CONFIG, T0, T10, T20};
    use crate::tickets::claimed_ticket::{clone_on, story_read, yours};
    use common::gitworld::{git, kept, remote};
    use common::server::Server;
    use common::{wait, World};
    use serde_json::{json, Value};

    /// The first check after the presses sees the hold; a day after them the limit has passed.
    const SOON: &str = "2026-11-02T10:11:00Z";
    const LATER: &str = "2026-12-01T10:00:00Z";
    const HELD: &str = "ORD-5 void flag";

    fn press(server: &Server, what: &str) -> Value {
        let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": what});
        server.api("POST", "/api/action", &body).json()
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

    /// A PR Behind main with a finding (the item f1) open: the fix job that holds it ended, and main moved on.
    fn behind() -> World {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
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
        github(&w, &remote, json!({"mergeStateStatus": "BEHIND"}));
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
        check(&w); // the picture knows the teammate's push; the hold keeps the session away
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
        github(&w, &remote, json!({}));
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
        github(&w, &remote, json!({"reviewThreads": threads}));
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
        github(&w, &remote, json!({}));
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
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let said: String = db
            .query_row(
                "SELECT value FROM serve WHERE name = 'note:said:orders#167/t-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(said, "not changed: the ticket's session has it");
        let replies: i64 = db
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
        let held = yours(&w, "UPL-018-orders", &clone);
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
        github(&w, &remote, json!({}));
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
        github(&w, &remote, json!({"reviewThreads": threads}));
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
        github(&w, &remote, json!({"reviewThreads": threads}));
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
        let quit = w.s.prw(&["send", session["id"].as_str().unwrap(), "quit"]);
        assert_eq!(quit.code, 0, "{}", quit.err);
        assert!(wait(|| w.session(fix_id()).is_none()), "the session ended");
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
        github(&w, &remote, json!({}));
        then_check(&w, T0);
        let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        then_check(&w, T10);
        assert!(
            wait(|| w.session(fix_id()).is_some()),
            "the fix session runs"
        );
        let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?")]});
        github(&w, &remote, json!({"reviewThreads": threads}));
        then_check(&w, LATER);
        let server = Server::start(&w.s, &[("PRW_NOW", LATER)]);
        let before = card(&server);
        assert_eq!(
            before["thread"]["owners"]["c1"]["who"],
            fix_id(),
            "{before}"
        );

        // your session takes the ticket: the comments are its round now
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
    //! A fix start that fails is counted per PR: the third failure puts the PR in Your call with the reason; a start that
    //! works clears the count. `prw` as a program with real git on a temp remote, a dirty checkout and the fake claude.
    use crate::common;

    use crate::fix::pr_fix::{fix_id, github, prw, CONFIG, T0, T10};
    use common::gitworld::{git, kept, remote, Remote};
    use common::server::Server;
    use common::{wait, World};
    use serde_json::json;
    use std::path::PathBuf;

    const COUNT: &str = "note:fixfails:%";

    /// A PR in Fixing whose checkout has unsaved changes behind the head: no fix session can start in it.
    pub(crate) fn dirty() -> (World, Remote, PathBuf) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
        assert_eq!(prw(&w, T0, &["switch", FIXING, "auto_fix", "on"]).code, 0);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = PathBuf::from(run.out.trim());
        std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
        let theirs = remote.teammate_pushes(&w.s);
        github(&w, &remote, json!({"headRefOid": theirs}));
        (w, remote, folder)
    }

    pub(crate) const FIXING: &str = "orders#167";

    pub(crate) fn check(w: &World) {
        let run = prw(w, T10, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn count(w: &World) -> Option<String> {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT value FROM serve WHERE name LIKE ?1",
            [COUNT],
            |row| row.get(0),
        )
        .ok()
    }

    #[test]
    fn the_third_failed_fix_start_puts_the_pr_in_your_call_with_the_reason() {
        let (w, _, _) = dirty();
        check(&w);
        check(&w);
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing", "two failures retry");
        assert_eq!(count(&w).as_deref(), Some("2"));
        check(&w);
        let pr = kept(&w.s, FIXING);
        assert_eq!(pr["state"], "your_call");
        let why = pr["why"].as_str().unwrap();
        assert!(
            why.contains("The fix session did not start 3 times: ")
                && why.contains("Unsaved changes left from an earlier session"),
            "{why}"
        );
        assert!(w.session(fix_id()).is_none(), "no session started");
    }

    #[test]
    fn the_third_failed_fix_start_s_your_call_says_what_the_read_found() {
        let (w, _, _) = dirty();
        for _ in 0..3 {
            check(&w);
        }
        let pr = kept(&w.s, FIXING);
        assert_eq!(pr["state"], "your_call");
        let why = pr["why"].as_str().unwrap();
        assert!(
            why.starts_with("The fix session did not start 3 times")
                && why.contains("; the read found: ")
                && why.contains("1 unsaved file")
                && why.contains("its folder is at"),
            "{why}"
        );
    }

    #[test]
    fn a_start_that_works_in_between_clears_the_count() {
        let (w, _, folder) = dirty();
        check(&w);
        check(&w);
        assert_eq!(count(&w).as_deref(), Some("2"));
        git(&w.s, &folder, &["checkout", "--", "b.txt"]);
        check(&w);
        assert!(w.session(fix_id()).is_some(), "the start worked");
        assert_eq!(count(&w), None, "the count is cleared");
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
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
        let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "throw"});
        let said = server.api("POST", "/api/action", &body).json();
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
}

mod fix_start_stopped_rebase {
    //! A rebase stopped in a PR's folder is not leftover files for a session's start: the checkout gives it up, unless a
    //! live session works there, and the session starts at the pushed head. A PR that sits in Your call because a fix
    //! start met one leaves it at the next check, with no press. Real leftover files still wait for Keep or Set aside.
    //! `prw` as a program with real git on a temp remote, the fake gh and the fake claude.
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
    const T40: &str = "2026-11-02T10:40:00Z";

    /// A rebase of the folder's head stopped there on b.txt, on a commit made beside it: two commits that clash.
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
            .output()
            .unwrap();
        assert!(!stopped.status.success(), "the rebase stops on b.txt");
        assert!(rebasing(&w.s));
    }

    /// acme-orders#167 in Fixing with Auto-fix on: its folder holds a rebase stopped from the head before the one pushed
    /// now, which is not behind its base. The pushed head comes with it.
    fn stopped_from_an_older_head() -> (World, Remote, PathBuf, String) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
        assert_eq!(prw(&w, T0, &["switch", FIXING, "auto_fix", "on"]).code, 0);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = PathBuf::from(run.out.trim());
        stop_a_rebase_in(&w, &folder);
        let pushed = remote.teammate_pushes(&w.s);
        github(&w, &remote, json!({"headRefOid": pushed}));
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
        // the check reads the pushed head; Auto-fix is off for the PR, so no session starts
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

    /// The PR in Your call after 3 fix starts that met leftover files in its folder, which is behind the pushed head.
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
    fn a_your_call_that_only_a_stopped_rebase_caused_is_left_at_the_next_check_with_no_press() {
        let (w, folder) = in_your_call();
        git(&w.s, &folder, &["checkout", "--", "b.txt"]);
        stop_a_rebase_in(&w, &folder);

        check(&w);
        let pr = kept(&w.s, FIXING);
        assert_eq!(pr["state"], "fixing", "{pr}");
        assert!(!pr["why"].as_str().unwrap_or_default().contains(UNSAVED));
        assert!(!rebasing(&w.s), "the stopped rebase is given up");
        assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");

        // a second check moves nothing, and the fix session starts once
        check(&w);
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
        for _ in 0..2 {
            assert_eq!(prw(&w, T40, &["check", "--once"]).code, 0);
        }
        assert_eq!(kept(&w.s, FIXING)["state"], "fixing");
        let fixes = w.sessions();
        let fixes: Vec<_> = fixes.iter().filter(|one| one["kind"] == "fix").collect();
        assert_eq!(fixes.len(), 1, "one fix session: {fixes:?}");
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

    #[test]
    fn a_your_call_for_real_leftover_files_is_left_alone_by_the_check() {
        let (w, folder) = in_your_call();
        check(&w);
        let pr = kept(&w.s, FIXING);
        assert_eq!(pr["state"], "your_call");
        assert!(pr["why"].as_str().unwrap().contains(UNSAVED), "{pr}");
        assert_eq!(
            std::fs::read_to_string(folder.join("b.txt")).unwrap(),
            "my fix\n"
        );
        assert!(w.session(fix_id()).is_none(), "no session started");
    }
}

mod fix_threads {
    //! A fix session settles its PR's threads itself: `prw threads <repo> <pr>` lists them with their ids and
    //! `prw resolve <repo> <thread id>` resolves one, the same reads and writes as a review session's, with no review
    //! session. The pr-fix skill and the guard's fix words name both; PR Watch itself never resolves a thread.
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
        let threads = json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
            thread("PRRT_1", None, 1, "why?\nand more"),
            thread("PRRT_2", Some("me"), 2, "rename it"),
        ]}}}}});
        s.world(
            &json!({"answers": [
                answer(&["api", "graphql"], &["reviewThreads(first: 100)"], threads.to_string()),
                answer(&["api", "graphql"], &["resolveReviewThread"], "{}".into()),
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
            .gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("resolveReviewThread"))
            .collect();
        assert_eq!(resolves.len(), 1, "{resolves:?}");
        assert!(resolves[0].contains("id=PRRT_1"), "{resolves:?}");

        let unknown = s.prw(&["threads", "nowhere", "167"]);
        assert_eq!(unknown.code, 1, "{}", unknown.out);
    }
}

mod fixing_yours {
    //! A PR of yours in Fixing: with its Auto-fix off you own it, so it is never parked at 70 minutes; with Auto-fix on the
    //! fix session owns it and nothing parks at 70 minutes either: the check reads the PR again (the replies tests). `prw` runs as a program in the sandbox with the fake gh.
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
            "key": "orders#182", "mine": true, "head": "h1", "base": "main", "main": "main", "findings": 1,
            "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}],
        });
        let body = json!({"pictures": [picture]}).to_string();
        let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn parked(s: &Sandbox) -> Value {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let (state, parked): (String, i64) = db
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
    //! `prw settled` closes each item of a fix session with one of four outcomes, `prw your-call` hands a comment over, and
    //! the old words answer one line that names the new word and change nothing.
    use crate::common::fixworld::{at, item_state, told, B};
    use crate::common::World;
    use serde_json::Value;

    fn run(w: &World, words: &[&str]) -> testkit::Run {
        at(w, B, words)
    }

    /// A world with f1 and a second finding f2.
    fn with_f2() -> World {
        let w = told();
        let job = crate::common::gitworld::kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let found = [
            "state",
            "item",
            "orders#167",
            "f2",
            "found",
            "--by",
            "app",
            "--job",
            &job,
            "--kind",
            "finding",
        ];
        assert_eq!(run(&w, &found).code, 0);
        w
    }

    fn log(w: &World, name: &str) -> String {
        std::fs::read_to_string(w.s.state().join("logs").join(name)).unwrap_or_default()
    }

    fn hand(w: &World, what: &str) {
        assert_eq!(run(w, &["change", "orders", "167", what]).code, 0);
    }

    fn said(w: &World, id: &str) -> String {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.query_row(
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
        let done = run(
            &w,
            &[
                "settled",
                "orders",
                "167",
                "f1",
                "fixed",
                "renamed",
                "--diff",
                diff.to_str().unwrap(),
            ],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(item_state(&w, "f1"), "fixed_locally");
        assert!(log(&w, "state-machine.log").contains("fixed"));
    }

    #[test]
    fn settled_no_code_on_a_change_is_done_by_edited_and_never_fixed() {
        let w = told();
        hand(&w, "redraft the reply");
        let done = run(
            &w,
            &["settled", "orders", "167", "h1", "no-code", "redrafted"],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(item_state(&w, "h1"), "done");
        let machine = log(&w, "state-machine.log");
        let agree = machine.find("agree").expect("agree");
        let edited = machine.find("edited").expect("edited");
        assert!(agree < edited, "{machine}");
        assert!(!machine.contains("fixed"), "{machine}");
    }

    #[test]
    fn settled_no_change_leaves_a_change_as_is_and_sends_a_finding_to_the_debate() {
        let w = told();
        hand(&w, "rename it");
        let left = run(
            &w,
            &[
                "settled",
                "orders",
                "167",
                "h1",
                "no-change",
                "the name stays",
            ],
        );
        assert_eq!(left.code, 0, "{}", left.err);
        assert_eq!(item_state(&w, "h1"), "left_as_is");
        assert!(log(&w, "state-machine.log").contains("leave"));
        let debated = run(
            &w,
            &["settled", "orders", "167", "f1", "no-change", "not needed"],
        );
        assert_eq!(debated.code, 0, "{}", debated.err);
        assert_eq!(item_state(&w, "f1"), "debating");
    }

    #[test]
    fn settled_no_change_on_a_comment_keeps_the_note_and_writes_the_actions_log_line() {
        let w = told();
        let done = run(
            &w,
            &[
                "settled",
                "orders",
                "167",
                "t-1",
                "no-change",
                "out of scope",
            ],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(said(&w, "t-1"), "not changed: out of scope");
        let actions = log(&w, "actions.log");
        assert!(
            actions.contains("orders#167: t-1 settled no-change by session:"),
            "{actions}"
        );
    }

    #[test]
    fn settled_not_mine_sets_not_relevant() {
        let w = with_f2();
        let done = run(
            &w,
            &[
                "settled",
                "orders",
                "167",
                "f2",
                "not-mine",
                "another ticket's",
            ],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(item_state(&w, "f2"), "not_relevant");
        assert_eq!(item_state(&w, "f1"), "open", "only the one named");
    }

    #[test]
    fn settled_refuses_no_change_and_not_mine_without_a_why() {
        let w = told();
        for outcome in ["no-change", "not-mine"] {
            let refused = run(&w, &["settled", "orders", "167", "f1", outcome]);
            assert_ne!(refused.code, 0);
            assert!(refused.err.contains("say why"), "{}", refused.err);
        }
        assert_eq!(item_state(&w, "f1"), "open");
    }

    #[test]
    fn your_call_sets_the_note_comment_your_call_set() {
        let w = told();
        let done = run(
            &w,
            &["your-call", "orders", "167", "t-1", "a matter of taste"],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(said(&w, "t-1"), "your call: a matter of taste");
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
                run.err.contains("use prw settled"),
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

    #[test]
    fn settled_all_takes_every_open_item_and_a_list_with_an_unknown_id_closes_nothing() {
        let w = with_f2();
        let partial = run(&w, &["settled", "orders", "167", "f1,f9", "not-mine", "no"]);
        assert_ne!(partial.code, 0);
        assert_eq!(item_state(&w, "f1"), "open", "f1 waits: f9 is unknown");
        let all = run(
            &w,
            &[
                "settled",
                "orders",
                "167",
                "all",
                "not-mine",
                "another ticket's",
            ],
        );
        assert_eq!(all.code, 0, "{}", all.err);
        for id in ["f1", "f2"] {
            assert_eq!(item_state(&w, id), "not_relevant");
        }
    }

    #[test]
    fn settled_reply_is_for_a_comment_only() {
        let w = told();
        let said = run(
            &w,
            &[
                "settled",
                "orders",
                "167",
                "f1",
                "no-change",
                "why",
                "--reply",
                "x",
            ],
        );
        assert_ne!(said.code, 0);
        assert_eq!(item_state(&w, "f1"), "open");
    }
}

mod handed_closed {
    //! A handed change that moves the branch ("... onto <sha>") needs no answer once a newer change is handed or the PR's
    //! head is the commit it names: the card shows it closed, "replaced by h3" or "done in <sha>", and it no longer holds
    //! the PR in Fixing. `prw` runs as a program with the fake gh (spec dev/specs/rust-parity.md, the `handed` rows).
    use crate::common;
    use crate::common::fixworld::{at, my_card, thread, told_on, B};

    use common::ghworld::{answer, node, world_for};
    use common::World;
    use serde_json::{json, Value};

    const HEAD: &str = "abc1234def5678";
    const T2: &str = "2026-11-02T10:02:00Z";

    /// GitHub's world: PR 167 of yours at a head that is a commit id, with a finding of yours open.
    fn github(w: &World) {
        let fields = json!({"headRefOid": HEAD, "reviewThreads": {"nodes": [thread("PRRT_me", "me", "rename it")]}});
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    fn hand(w: &World, what: &str) {
        let run = at(w, B, &["change", "orders", "167", what]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    /// The `closed` words of a handed change on the card; null while it is open.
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

        // the check reads the head: it is the commit h4 names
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
    //! A Late moves row names the real fix of its state, says when checks are Manual, and says when the key is parked.
    use std::collections::HashSet;

    use crate::common::PRW;
    use prw_core::table::Registry;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const OLD_LINE: &str = "Open the card that stays in this state.";
    const MANUAL: &str = "Checks are Manual: press Check now in the header.";
    const DEBATING: &str = "The check read it again at its limit, once. The review has not read your session's answer. Open the card.";
    const FIXING: &str = "The check read it again at its limit, once. If your own session holds the ticket, answer on the card, or wait for that session.";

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
            &["item", "payouts-146-f1", "found", "--by", "session"],
        );
        mv(
            s,
            at,
            &["item", "payouts-146-f1", "debate", "--by", "session"],
        );
    }

    /// The Late row of `key` in `prw health --json`: its `checks` entry.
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
            "key": "orders#182", "mine": true, "head": "h1", "base": "main", "main": "main", "findings": 1,
            "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}],
        });
        let body = json!({"pictures": [picture]}).to_string();
        let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn while_checks_are_manual_every_late_row_says_so() {
        let s = sandbox(0);
        debating(&s, "2026-11-08T09:00:00Z");
        let row = late(&s, "2026-11-08T09:31:00Z", "item:payouts-146-f1");
        assert_eq!(row["fix"], MANUAL);
    }

    #[test]
    fn with_checks_on_a_late_row_names_its_states_own_action() {
        let s = sandbox(120);
        debating(&s, "2026-11-08T09:00:00Z");
        let row = late(&s, "2026-11-08T09:31:00Z", "item:payouts-146-f1");
        assert_eq!(row["fix"], DEBATING);
        assert_ne!(row["fix"], MANUAL);
        assert_ne!(row["fix"], OLD_LINE);
    }

    #[test]
    fn a_fixing_pr_gets_the_fixing_line_not_the_debating_one() {
        let s = sandbox(120);
        fixing_pr(&s, "2026-11-08T09:00:00Z");
        auto_fix_on(&s, "orders#182");
        let row = late(&s, "2026-11-08T10:11:00Z", "pr:orders#182");
        assert_eq!(row["fix"], FIXING);
    }

    #[test]
    fn with_auto_fix_off_a_fixing_pr_raises_no_late_row() {
        let s = sandbox(120);
        fixing_pr(&s, "2026-11-08T09:00:00Z");
        let found = s
            .prw_at("2026-11-08T10:11:00Z", &["health", "--json"])
            .json();
        let ids: Vec<_> = found["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["id"].as_str().unwrap_or_default().to_string())
            .collect();
        assert!(!ids.iter().any(|id| id == "late:pr:orders#182"), "{ids:?}");
    }

    /// Orders #`number` in Your call since `at`: a check saw it open, a finding, then the app called you.
    fn your_call(s: &Sandbox, number: u32, at: &str) {
        let key = format!("orders#{number}");
        for (event, by) in [
            ("seen_open", "check"),
            ("findings", "app"),
            ("your_call", "app"),
        ] {
            mv(s, at, &["pr", &key, event, "--by", by]);
        }
    }

    #[test]
    fn a_your_call_of_26_hours_gives_a_late_row_owner_you() {
        let s = sandbox(120);
        your_call(&s, 301, "2026-11-08T00:00:00Z");
        let row = late(&s, "2026-11-09T02:00:00Z", "pr:orders#301");
        let text = row["text"].as_str().unwrap();
        assert!(text.contains("26 h, owner you"), "{row}");
        assert_ne!(row["fix"], OLD_LINE);
    }

    #[test]
    fn a_your_call_of_23_hours_quiet_or_draft_of_30_hours_give_none() {
        let s = sandbox(120);
        your_call(&s, 301, "2026-11-08T23:00:00Z");
        let quiet = "2026-11-08T00:00:00Z";
        mv(
            &s,
            quiet,
            &["pr", "orders#302", "seen_open", "--by", "check"],
        );
        mv(&s, quiet, &["pr", "orders#302", "hold", "--by", "you"]);
        mv(
            &s,
            quiet,
            &["pr", "orders#303", "seen_draft", "--by", "check"],
        );
        let found = s
            .prw_at("2026-11-09T06:00:00Z", &["health", "--json"])
            .json();
        let ids: Vec<_> = found["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["id"].as_str().unwrap_or_default().to_string())
            .collect();
        assert!(!ids.iter().any(|id| id.starts_with("late:pr:")), "{ids:?}");
    }

    #[test]
    fn every_state_with_a_limit_has_a_line_of_its_own() {
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        prw_sessions::register(&mut registry);
        prw_reviews::register(&mut registry);
        let s = sandbox(120);
        assert_eq!(s.prw(&["db"]).code, 0);
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let at = prw_core::clock::parse("2026-11-08T01:00:00Z").unwrap();
        let mut rows = Vec::new();
        for table in registry.tables() {
            for state in table
                .states
                .iter()
                .filter(|state| matches!(state.limit, Some(prw_core::table::Limit::After { .. })))
            {
                let key = format!("{}-{}", table.name, state.id);
                db.execute(
                "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version, refused)
                 VALUES (?1, ?2, 'x', '', ?3, 'app', ?4, 'x', 1, 0)",
                rusqlite::params![table.name, key, state.id, at],
            )
            .unwrap();
                rows.push(format!("{}:{key}", table.name));
            }
        }
        assert!(rows.len() >= 19, "{rows:?}");
        db.execute(
            "INSERT INTO switches (key, name, value) VALUES ('pr-fixing', 'auto_fix', 1)",
            [],
        )
        .unwrap();
        let mut seen = HashSet::new();
        for id in rows {
            let fix = late(&s, "2026-11-08T08:00:00Z", &id)["fix"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(
                !fix.is_empty() && fix != OLD_LINE && fix != MANUAL,
                "{id}: {fix}"
            );
            assert!(seen.insert(fix.clone()), "{id} shares its line: {fix}");
        }
    }

    /// A move out of Fixing the table has no row for: the door refuses it and parks the key at `at`.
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
        let s = sandbox(120);
        fixing_pr(&s, "2026-11-08T09:00:00Z");
        auto_fix_on(&s, "orders#182");
        // 75 minutes in Fixing, a move with no row parks it at 10:15.
        refused_park(&s, "2026-11-08T10:15:00Z");
        let row = late(&s, "2026-11-08T10:30:00Z", "pr:orders#182");
        let text = row["text"].as_str().unwrap();
        assert!(
            text.ends_with("owner fix session, parked 10:15 UTC · app · late"),
            "{text}"
        );
        // An unparked key says nothing of it.
        let other = sandbox(120);
        fixing_pr(&other, "2026-11-08T09:00:00Z");
        auto_fix_on(&other, "orders#182");
        let row = late(&other, "2026-11-08T10:30:00Z", "pr:orders#182");
        assert!(!row["text"].as_str().unwrap().contains("parked"), "{row}");
    }

    #[test]
    fn a_move_out_of_the_state_clears_the_park_time_with_the_flag() {
        let s = sandbox(120);
        fixing_pr(&s, "2026-11-08T09:00:00Z");
        auto_fix_on(&s, "orders#182");
        refused_park(&s, "2026-11-08T10:15:00Z");
        let read = || {
            let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
            db.query_row(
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
    //! The old `pullnote` (dev/specs/rust-parity.md): after PR Watch pushed a PR's fixes, a Claude of yours on the PR's
    //! branch whose checkout lacks that push hears once, at its prompt, to pull. `prw` runs as a program.
    use crate::common::World;
    use crate::sessions::session_page::{clone_of, git, hook, picture, CONFIG, T0};
    use serde_json::json;

    const SHA: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";

    /// A note of `prw serve`'s table, as the app keeps it.
    fn note(w: &World, name: &str, value: &str) {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT OR REPLACE INTO serve (name, value) VALUES (?1, ?2)",
            [name, value],
        )
        .unwrap();
    }

    /// PR Watch's push of the PR, as the push keeps it: its head, the items, the session that held the PR.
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
        picture(&w, "orders#13", facts(SHA));

        // Nothing pushed by PR Watch's own session yet: nothing to say.
        assert_eq!(prompt(&w, "s1", &mine), "");
        pushed(&w, SHA, "fix-orders#13-1");
        let told = prompt(&w, "s1", &mine);
        assert!(
            told.contains("PR Watch pushed a1b2c3d on feat-x: pull before you work")
                && told.contains("orders #13"),
            "{told}"
        );
        assert_eq!(prompt(&w, "s1", &mine), "", "once to this session");
        assert!(
            prompt(&w, "s2", &mine).contains("pull before you work"),
            "another session hears it"
        );

        // The session that held the PR for the push hears nothing; nor one you stopped telling the PR's work.
        assert_eq!(prompt(&w, "fix-orders#13-1", &mine), "");
        note(&w, "note:tellstopped:orders#13", "s3");
        assert_eq!(prompt(&w, "s3", &mine), "");

        // A later push moves the PR's head on: nobody hears of the old one.
        picture(
            &w,
            "orders#13",
            facts("0000000000000000000000000000000000000002"),
        );
        assert_eq!(prompt(&w, "s4", &mine), "");

        // A checkout that has the push (a commit of its own, pushed as it is) is not behind.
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
        picture(&w, "orders#13", facts(&head));
        assert_eq!(prompt(&w, "s5", &mine), "", "the checkout has the push");
    }
}

mod fix_error_words {
    #[test]
    fn the_fix_errors_keep_their_words() {
        use prw_core::wire::refused;
        use prw_fix::Error;
        assert_eq!(Error::NoPr.to_string(), "which PR?");
        assert_eq!(
            Error::NotYours("api#1".into()).to_string(),
            "api#1 is not one of your open PRs"
        );
        assert_eq!(
            Error::Sessions(prw_sessions::Error::NotKept("s1".into())).to_string(),
            "s1 is not kept"
        );
        assert_eq!(Error::from(refused("kept")).to_string(), "kept");
        let bad = "nonsense".parse::<prw_core::prkey::PrKey>().unwrap_err();
        let said = bad.to_string();
        assert_eq!(Error::from(bad).to_string(), said);
    }
}
