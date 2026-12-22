mod pushes {

    mod comments {
        use crate::common;

        use common::ghworld::{node, open_prs};
        use common::gitworld::{remote, stage, TITLE};
        use common::server::Server;
        use common::ticketworld::{
            check as tickets_check, github as tickets_github, jira_of, sub, world, T0,
        };
        use common::World;
        use serde_json::{json, Value};

        const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

        fn comment(id: u32, by: &str, body: &str) -> Value {
            json!({"author": {"login": by, "name": by}, "body": body,
        "url": format!("https://github.com/acme/orders/pull/167#r{id}"), "createdAt": "2026-11-02T09:00:00Z"})
        }

        fn thread(id: &str, resolved: bool, comments: &[Value]) -> Value {
            let last = comments
                .iter()
                .rev()
                .take(3)
                .rev()
                .cloned()
                .collect::<Vec<_>>();
            json!({"id": id, "isResolved": resolved, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": comments}, "last": {"nodes": last}})
        }

        fn github(w: &World, head: &str, threads: &[Value]) {
            let fields = json!({"headRefOid": head, "reviewThreads": {"nodes": threads}});
            open_prs(&w.s, &[(167, node(167, "me", TITLE, &fields))]);
        }

        fn check(w: &World) {
            let run = w.run(&[], "", &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }

        fn card(server: &Server, number: u64) -> Value {
            let status = server.api("GET", "/api/status", &json!({})).json();
            status["myPrs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["number"] == number)
                .cloned()
                .unwrap_or_else(|| panic!("no card {number} in {status:#}"))
        }

        fn thread_of(card: &Value, id: &str) -> Value {
            card["fromReviewers"]["threads"]
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["id"] == id)
                .cloned()
                .unwrap_or_else(|| panic!("no thread {id} in {}", card["fromReviewers"]))
        }

        #[test]
        fn a_thread_on_the_card_shows_its_last_three_comments() {
            let w = World::new(CONFIG);
            let says = vec![
                comment(1, "ann", "c1"),
                comment(2, "me", "c2"),
                comment(3, "ann", "c3"),
                comment(4, "ann", "c4"),
            ];
            github(&w, "h167", &[thread("t-1", false, &says)]);
            check(&w);
            let server = Server::start(&w.s, &[]);
            let one = thread_of(&card(&server, 167), "t-1");
            let bodies: Vec<&str> = one["comments"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|c| c["text"].as_str())
                .collect();
            assert_eq!(bodies, ["c2", "c3", "c4"], "the card's comments");
        }

        #[test]
        fn a_thread_resolved_on_github_shows_muted_and_is_not_counted() {
            let w = World::new(CONFIG);
            let open = thread("t-1", false, &[comment(1, "ann", "why?")]);
            let done = thread("t-2", true, &[comment(2, "bob", "and this?")]);
            github(&w, "h167", &[open, done]);
            check(&w);
            let server = Server::start(&w.s, &[]);
            let from = card(&server, 167)["fromReviewers"].clone();
            assert_eq!(from["count"], 1, "the resolved one is not counted: {from}");
            let one = thread_of(&card(&server, 167), "t-2");
            assert_eq!(one["resolved"], true);
        }

        #[test]
        fn a_word_on_a_comment_shows_under_it_on_the_card() {
            let w = World::new(CONFIG);
            let remote = remote(&w.s);
            let ids = ["t-1", "t-2", "t-3"];
            let threads = ids
                .iter()
                .enumerate()
                .map(|(n, id)| {
                    thread(
                        id,
                        false,
                        &[comment(u32::try_from(n).unwrap() + 1, "ann", "why?")],
                    )
                })
                .collect::<Vec<_>>();
            github(&w, &remote.head, &threads);
            check(&w);
            let folder = stage(&w.s, "fix.txt", "the fix\n");
            let folder = folder.to_str().unwrap();
            let words: [&[&str]; 3] = [
                &[
                    "settled", "orders", "167", "t-1", "fixed", "renamed", "--folder", folder,
                ],
                &["your-call", "orders", "167", "t-2", "which one?"],
                &[
                    "settled",
                    "orders",
                    "167",
                    "t-3",
                    "no-change",
                    "outside the ticket",
                ],
            ];
            for args in words {
                let run = w.run(&[], "", args);
                assert_eq!(run.code, 0, "{args:?}: {}{}", run.out, run.err);
            }
            let server = Server::start(&w.s, &[]);
            let shown = card(&server, 167);
            for (id, state, why) in [
                ("t-1", "fixed", "renamed"),
                ("t-2", "your call", "which one?"),
                ("t-3", "not changed", "outside the ticket"),
            ] {
                let said = &thread_of(&shown, id)["said"];
                assert_eq!(said["state"], state, "{id}: {said}");
                assert_eq!(said["why"], why, "{id}: {said}");
            }
        }

        fn merge_on(w: &World) {
            let path = w.s.state().join("config.json");
            let mut config: Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            config["auto_merge"] = json!({"on": true});
            std::fs::write(path, config.to_string()).unwrap();
        }

        fn set_mark(w: &World, who: &str) {
            let run = w.run(&[], "", &["wait", "orders", "167", who, "the answer"]);
            assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        }

        #[test]
        fn a_mark_on_you_is_yours_by_login_by_name_and_by_first_word() {
            let w = World::new(CONFIG);
            merge_on(&w);
            github(&w, "h167", &[]);
            check(&w);
            let server = Server::start(&w.s, &[]);
            set_mark(&w, "you");
            assert_eq!(card(&server, 167)["merge"]["text"], "held: your go");
            for who in ["me", "Name of me", "Name"] {
                set_mark(&w, who);
                assert_eq!(
                    card(&server, 167)["merge"]["text"],
                    "held: your go",
                    "a mark on {who:?}"
                );
            }
        }

        #[test]
        fn a_mark_goes_when_its_pr_is_no_longer_open() {
            let w = World::new(CONFIG);
            github(&w, "h167", &[]);
            check(&w);
            set_mark(&w, "Lena");
            let merged = json!({"merged": true, "closed": true});
            open_prs(&w.s, &[(167, node(167, "me", TITLE, &merged))]);
            check(&w);
            let run = w.run(&[], "", &["unwait", "orders", "167"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert!(
                run.out.contains("had no wait mark"),
                "the mark of a merged PR was still there: {}",
                run.out
            );
        }

        #[test]
        fn a_mark_on_the_whole_story_holds_the_pr_of_a_sibling_subtask() {
            let jira = jira_of(&[
                sub("ORD-5", ("To Do", "new"), "ORD-1"),
                sub("ORD-6", ("To Do", "new"), "ORD-1"),
            ]);
            let w = world(&jira);
            merge_on(&w);
            tickets_github(&w, &[(167, "ORD-5", "open"), (168, "ORD-6", "open")]);
            tickets_check(&w, T0);
            let run = w.run(
                &[],
                "",
                &["wait", "orders", "167", "Lena", "the answer", "--story"],
            );
            assert_eq!(run.code, 0, "{}{}", run.out, run.err);
            let server = Server::start(&w.s, &[]);
            assert_eq!(card(&server, 167)["merge"]["text"], "held: waits for Lena");
            assert_eq!(
                card(&server, 168)["merge"]["text"],
                "held: waits for Lena",
                "the sibling's PR of the same story"
            );
        }
    }
    mod fixes {
        use crate::common;
        use crate::common::session_id;
        use prw_core::session::Kind;

        use std::path::PathBuf;
        use std::time::Duration;

        use common::ghworld::{answer, node, world_for};
        use common::gitworld::{git, kept, picture, remote, send, stage, Remote, BRANCH, TITLE};
        use common::server::Server;
        use common::{wait, World, CONFIG};
        use serde_json::{json, Value};

        const FIXING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
        const T0: &str = "2026-11-02T10:00:00Z";
        const T1: &str = "2026-11-02T10:01:00Z";
        const T2: &str = "2026-11-02T10:02:00Z";
        const T10: &str = "2026-11-02T10:10:00Z";
        fn fix_id() -> &'static str {
            session_id(Kind::Fix, "ORD-5", "orders", "167")
        }
        fn review_id() -> &'static str {
            session_id(Kind::Review, "ORD-5", "orders", "167")
        }
        fn conflict_id() -> &'static str {
            session_id(Kind::Conflict, "ORD-5", "orders", "167")
        }

        fn log_of(w: &World, tag: &str) -> String {
            std::fs::read_to_string(w.log(tag)).unwrap_or_default()
        }

        fn staged_world() -> (World, Remote) {
            let w = World::new(CONFIG);
            common::auto_on(&w.s, "orders#167");
            let remote = remote(&w.s);
            send(&w.s, &[picture(&remote.head, &json!({"ticket": "ORD-5"}))]);
            assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
            (w, remote)
        }

        fn plan_session(w: &World) {
            let folder = w.folder("plan");
            let flags = [
                "--repo",
                "orders",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ];
            assert_eq!(w.start("plan", "plan", &flags)["result"], "started");
        }

        #[test]
        fn after_a_push_the_fix_session_is_told_to_settle_the_threads_and_prw_resolves_none() {
            let (w, remote) = staged_world();
            let folder = w.folder("fix");
            let flags = [
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ];
            w.start("fix", "fix", &flags);
            stage(&w.s, "fix.txt", "the fix\n");
            let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(run.json()["outcome"], "pushed");
            assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
            assert!(
                wait(|| log_of(&w, "fix").contains("resolve")),
                "the fix session was told after the push: {:?}",
                log_of(&w, "fix")
            );
            let heard = log_of(&w, "fix");
            assert!(heard.contains("PR Watch pushed"), "{heard:?}");
            assert!(!heard.contains("posted your replies"), "{heard:?}");
            assert!(
                heard.contains("keep open, with a reply saying why"),
                "{heard:?}"
            );
            assert!(
                heard.contains("ticket-workflow threads orders 167"),
                "{heard:?}"
            );
            let resolved =
                w.s.github_seen()
                    .iter()
                    .any(|call| call.contains("resolveReviewThread"));
            assert!(!resolved, "prw itself resolves no thread");
        }

        #[test]
        fn a_word_held_while_the_session_was_busy_is_told_at_the_next_check() {
            let (w, remote) = staged_world();
            let job = kept(&w.s, "orders#167")["job"]
                .as_str()
                .unwrap()
                .to_string();
            for (event, by, kind) in [
                ("found", "app", Some("finding")),
                ("agree", "session", None),
                ("fixed", "session", None),
            ] {
                let mut item = vec![
                    "state",
                    "item",
                    "orders#167",
                    "f1",
                    event,
                    "--by",
                    by,
                    "--job",
                    &job,
                ];
                if let Some(k) = kind {
                    item.extend(["--kind", k]);
                }
                assert_eq!(w.s.prw(&item).code, 0);
            }
            let folder = w.folder("fix");
            let flags = [
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ];
            w.start("fix", "fix", &flags);
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            let prev_state: String = db
                .read(|tx| {
                    tx.query_row(
                        "SELECT state FROM sessions WHERE id = ?1",
                        [fix_id()],
                        |row| row.get(0),
                    )
                })
                .unwrap();
            db.write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'waits_for_approval' WHERE id = ?1",
                    [fix_id()],
                )
            })
            .unwrap();
            stage(&w.s, "fix.txt", "the fix\n");
            let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(run.json()["outcome"], "pushed");
            assert!(prw_store::keep::Keep::on(&db)
                .note_get("settle-held", "orders#167")
                .unwrap()
                .is_some());
            assert!(!log_of(&w, "fix").contains("resolve"));

            let pushed = remote.branch_head(&w.s);
            let pr_open = node(
                167,
                "me",
                TITLE,
                &json!({"headRefOid": pushed, "headRefName": BRANCH}),
            );
            w.s.world(
                &json!({"answers": [
                    common::ghworld::user("me"),
                    common::ghworld::open_list("acme/orders", &[167]),
                    answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, pr_open)]).to_string()),
                ]})
                .to_string(),
            );
            db.write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = ?1 WHERE id = ?2",
                    [prev_state.as_str(), fix_id()],
                )
            })
            .unwrap();
            assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
            assert!(
                wait(|| log_of(&w, "fix").contains("resolve")),
                "held word told at next check: {:?}",
                log_of(&w, "fix")
            );
            assert!(log_of(&w, "fix").contains("f1"), "{:?}", log_of(&w, "fix"));

            let w2 = World::new(CONFIG);
            common::gitworld::keep_auto_push(&w2.s, true);
            let remote2 = common::gitworld::remote(&w2.s);
            send(
                &w2.s,
                &[picture(&remote2.head, &json!({"ticket": "ORD-5"}))],
            );
            assert_eq!(
                w2.s.prw(&["reply", "orders", "167", "t-1", "Fixed."]).code,
                0
            );
            let folder2 = w2.folder("fix");
            let flags2 = [
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder2.to_str().unwrap(),
            ];
            w2.start("fix", "fix", &flags2);
            let db2 = prw_store::store::open(&w2.s.state().join("pr-watch.db")).unwrap();
            db2.write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'waits_for_approval' WHERE id = ?1",
                    [fix_id()],
                )
            })
            .unwrap();
            stage(&w2.s, "fix.txt", "the fix\n");
            let run2 = w2.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(run2.code, 0, "{}", run2.err);
            assert_eq!(run2.json()["outcome"], "pushed");
            let pushed2 = remote2.branch_head(&w2.s);
            let t1 = json!({
                "id": "t-1",
                "isResolved": false,
                "isOutdated": false,
                "path": "b.txt",
                "line": 1,
                "comments": {"nodes": [{"author": {"login": "ann", "name": "Ann"}, "body": "why?", "url": "https://github.com/acme/orders/pull/167#t-1", "createdAt": "2026-11-02T09:00:00Z"}]}
            });
            let pr_open2 = node(
                167,
                "me",
                TITLE,
                &json!({"headRefOid": pushed2, "headRefName": BRANCH, "reviewThreads": {"nodes": [t1]}}),
            );
            w2.s.world(
                &json!({"answers": [
                    common::ghworld::user("me"),
                    common::ghworld::thread_quiet(),
                    json!({
                        "call": "POST graphql",
                        "has": ["addPullRequestReviewThreadReply"],
                        "body": {"data": {"addPullRequestReviewThreadReply": {"comment": {"id": "c-1"}}}}
                    }),
                    common::ghworld::open_list("acme/orders", &[167]),
                    answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, pr_open2)]).to_string()),
                ]})
                .to_string(),
            );
            assert_eq!(w2.s.prw(&["check", "--once"]).code, 0);
            assert!(prw_store::keep::Keep::on(&db2)
                .note_get("settle-held", "orders#167")
                .unwrap()
                .is_some());

            db2.write(|tx| {
                tx.exec(
                    "UPDATE sessions SET state = 'running' WHERE id = ?1",
                    [fix_id()],
                )
            })
            .unwrap();
            w2.crash_end("fix", fix_id());
            assert_eq!(w2.s.prw(&["check", "--once"]).code, 0);
            assert!(
                wait(|| w2.session(fix_id()).is_some()),
                "the ended fix session is reopened"
            );
            assert!(prw_store::keep::Keep::on(&db2)
                .note_get("settle-held", "orders#167")
                .unwrap()
                .is_none());
        }

        #[test]
        fn staging_from_a_fix_session_takes_the_pr_back_from_ready_to_merge() {
            let ready_pic = |head: &str| {
                picture(
                    head,
                    &json!({
                        "ticket": "ORD-5",
                        "main": "main",
                        "merge_state": "CLEAN",
                        "findings": 0,
                        "threads": [],
                        "teammate_comments": 0,
                        "approvals": 1,
                        "review_decision": "APPROVED",
                        "reviews": [{"by": "ann", "state": "APPROVED", "head": head, "mine": false, "by_a_person": true}],
                        "checks": {"total": 1, "passed": 1}
                    }),
                )
            };

            let w = World::new(CONFIG);
            let remote_a = remote(&w.s);
            send(&w.s, &[ready_pic(&remote_a.head)]);
            assert_eq!(kept(&w.s, "orders#167")["state"], "ready_to_merge");
            let mut conn = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            let sid: prw_types::SessionId = fix_id().parse().unwrap();
            let rec = prw_sessions::record::Record {
                kind: Kind::Fix,
                pr: "orders#167".into(),
                host: Some(sid.clone()),
                ..prw_sessions::record::Record::new(sid)
            };
            prw_sessions::record::Record::claim(&mut conn, &rec, false).unwrap();
            let _ = w.s.prw(&["fixes-staged", "orders", "167"]);
            assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");

            let w2 = World::new(CONFIG);
            let remote_b = remote(&w2.s);
            send(&w2.s, &[ready_pic(&remote_b.head)]);
            assert_eq!(kept(&w2.s, "orders#167")["state"], "ready_to_merge");
            let mut conn2 = prw_store::store::open(&w2.s.state().join("pr-watch.db")).unwrap();
            let rsid: prw_types::SessionId = review_id().parse().unwrap();
            let rrec = prw_sessions::record::Record {
                kind: Kind::Review,
                pr: "orders#167".into(),
                host: Some(rsid.clone()),
                ..prw_sessions::record::Record::new(rsid)
            };
            prw_sessions::record::Record::claim(&mut conn2, &rrec, false).unwrap();
            let _ = w2.s.prw(&["fixes-staged", "orders", "167"]);
            assert_eq!(kept(&w2.s, "orders#167")["state"], "ready_to_merge");
        }

        #[test]
        fn stage_with_a_folder_that_is_no_worktree_is_refused() {
            let (w, _) = staged_world();
            let checkout = stage(&w.s, "fix.txt", "the fix\n");
            let plain = checkout.join("plain");
            std::fs::create_dir_all(&plain).unwrap();
            let run = w.s.prw(&[
                "fixes-staged",
                "orders",
                "167",
                "--folder",
                plain.to_str().unwrap(),
            ]);
            assert_eq!(run.code, 1, "{}", run.err);
            assert!(run.err.contains("is no worktree"), "{}", run.err);
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            assert!(prw_store::keep::Keep::on(&db)
                .staged("orders#167")
                .unwrap()
                .is_none());
        }

        #[cfg(unix)]
        #[test]
        fn a_push_the_remote_refuses_keeps_its_words() {
            use std::os::unix::fs::PermissionsExt;
            let (w, remote) = staged_world();
            let hooks = remote.dir.join("hooks");
            std::fs::create_dir_all(&hooks).unwrap();
            let hook = hooks.join("pre-receive");
            std::fs::write(&hook, "#!/bin/sh\necho \"hook-denied-77\" >&2\nexit 1\n").unwrap();
            let mut perms = std::fs::metadata(&hook).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&hook, perms).unwrap();
            stage(&w.s, "fix.txt", "the fix\n");
            let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(run.json()["outcome"], "push_refused");
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            let outcome = prw_store::pushoutcome::PushOutcome::of(&db, "orders#167")
                .expect("PushOutcome kept");
            assert_eq!(outcome.word, "push_refused");
            assert!(outcome.why.contains("hook-denied-77"), "{outcome:?}");

            let (w2, _) = staged_world();
            stage(&w2.s, "fix.txt", "the fix\n");
            let ok = w2.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(ok.code, 0, "{}", ok.err);
            assert_eq!(ok.json()["outcome"], "pushed");
            let db2 = prw_store::store::open(&w2.s.state().join("pr-watch.db")).unwrap();
            let why: String = db2
                .read(|tx| {
                    tx.query_row(
                        "SELECT why FROM moves WHERE tbl = 'pr' AND key = 'orders#167' AND refused = 0 ORDER BY id DESC LIMIT 1",
                        [],
                        |row| row.get(0),
                    )
                })
                .unwrap();
            assert!(why.ends_with("done: pushed"), "{why:?}");
        }

        #[test]
        fn a_refused_stage_keeps_push_refused_with_its_line() {
            let (w, _) = staged_world();
            assert_eq!(w.s.prw(&["checkout", "orders", "167"]).code, 0);
            let run = w.s.prw(&["fixes-staged", "orders", "167"]);
            assert_eq!(run.code, 1, "{}", run.err);
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            let outcome = prw_store::pushoutcome::PushOutcome::of(&db, "orders#167")
                .expect("PushOutcome kept");
            assert_eq!(outcome.word, "push_refused");
            assert!(outcome.why.contains("nothing is staged"), "{outcome:?}");
        }

        #[test]
        fn a_network_cut_in_the_middle_of_a_push_never_pushes_or_comments_twice() {
            let (w, remote) = staged_world();
            assert_eq!(
                w.s.prw(&["reply", "orders", "167", "t-1", "Fixed: renamed it."])
                    .code,
                0
            );
            stage(&w.s, "fix.txt", "the fix\n");
            let pr_open = node(
                167,
                "me",
                TITLE,
                &json!({"headRefOid": remote.head, "headRefName": BRANCH}),
            );
            w.s.world(
                &json!({"answers": [
                    common::ghworld::user("me"),
                    common::ghworld::thread_quiet(),
                    json!({
                        "call": "POST graphql",
                        "has": ["addPullRequestReviewThreadReply"],
                        "body": {"data": {"addPullRequestReviewThreadReply": {"comment": {"id": "c-1"}}}},
                        "cut_after_bytes": 12
                    }),
                    common::ghworld::open_list("acme/orders", &[167]),
                    answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, pr_open)]).to_string()),
                ]})
                .to_string(),
            );

            let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(run.json()["outcome"], "pushed");
            let pushed = remote.branch_head(&w.s);
            assert_ne!(pushed, remote.head);
            assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
            let reply_calls = || {
                w.s.github_seen()
                    .into_iter()
                    .filter(|call| call.contains("addPullRequestReviewThreadReply"))
                    .collect::<Vec<_>>()
            };
            let first_posts = reply_calls();
            assert_eq!(first_posts.len(), 1, "{first_posts:?}");
            let sent_json: Value = serde_json::from_str(
                first_posts[0]
                    .strip_prefix("POST graphql ")
                    .expect("graphql body"),
            )
            .unwrap();
            let sent_body = sent_json["variables"]["body"]
                .as_str()
                .expect("reply body")
                .to_string();

            let pr_after = node(
                167,
                "me",
                TITLE,
                &json!({"headRefOid": pushed, "headRefName": BRANCH}),
            );
            let thread_with_reply = answer(
                &["api", "graphql"],
                &["node(id: $thread)"],
                &json!({"data": {"node": {"isResolved": false, "comments": {"nodes": [
                    {"createdAt": "2020-01-01T00:00:00Z", "author": {"login": "ann"}, "body": "rename it"},
                    {"createdAt": T1, "author": {"login": "me"}, "body": sent_body}
                ]}}}})
                .to_string(),
            );
            w.s.world(
                &json!({"answers": [
                    common::ghworld::user("me"),
                    thread_with_reply,
                    json!({
                        "call": "POST graphql",
                        "has": ["addPullRequestReviewThreadReply"],
                        "body": {"data": {"addPullRequestReviewThreadReply": {"comment": {"id": "c-2"}}}}
                    }),
                    common::ghworld::open_list("acme/orders", &[167]),
                    answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, pr_after)]).to_string()),
                ]})
                .to_string(),
            );

            let check = w.s.prw(&["check", "--once"]);
            assert_eq!(check.code, 0, "{}", check.err);
            assert_eq!(remote.branch_head(&w.s), pushed, "no second push");
            assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
            assert_eq!(reply_calls().len(), 1, "no second comment");
        }

        fn staged_for_the_review(file: &str, text: &str) -> (World, Remote, PathBuf) {
            staged_before(file, text, |_| {})
        }

        fn staged_before(
            file: &str,
            text: &str,
            before: impl FnOnce(&World),
        ) -> (World, Remote, PathBuf) {
            let (w, remote) = staged_world();
            w.s.config(&CONFIG.replace(
                r#""auto_review": {"#,
                r#""auto_review": {"mine": {"on": true}, "#,
            ));
            github(&w, &remote, false);
            let job = kept(&w.s, "orders#167")["job"]
                .as_str()
                .unwrap()
                .to_string();
            let item = [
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
            ];
            assert_eq!(w.s.prw(&item).code, 0);
            assert_eq!(w.s.prw(&["ack", "orders", "167", "f1"]).code, 0);
            before(&w);
            let folder = stage(&w.s, file, text);
            let said = w.s.prw(&[
                "settled",
                "orders",
                "167",
                "f1",
                "fixed",
                "Fixed: renamed.",
                "--folder",
                folder.to_str().unwrap(),
            ]);
            assert_eq!(said.code, 0, "{}", said.err);
            let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(
                run.json()["outcome"],
                "staged",
                "pushed with no private review read of the fix: {}",
                remote.over_main(&w.s).0
            );
            assert_eq!(
                remote.branch_head(&w.s),
                remote.head,
                "nothing is pushed yet"
            );
            assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
            (w, remote, folder)
        }

        fn as_review(w: &World, words: &[&str]) -> testkit::Run {
            w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", words)
        }

        fn review_starts(w: &World, remote: &Remote) -> (String, String) {
            at(w, T0, &["check", "--once"]);
            assert!(
                wait(|| w.state_of(review_id()) == "working"),
                "the review reads the staged fix: {}",
                w.state_of(review_id())
            );
            assert_eq!(remote.branch_head(&w.s), remote.head, "still waiting");
            let start = as_review(w, &["review", "self-start", "orders", "167"]);
            assert_eq!(start.code, 0, "{}", start.err);
            let file = start
                .out
                .lines()
                .find_map(|line| line.strip_prefix("findings file: "))
                .expect("the findings file")
                .to_string();
            (start.out, file)
        }

        fn review_ends(w: &World, remote: &Remote, file: &str, findings: &Value) {
            let written =
                json!({"head": remote.head, "summary": "fine", "findings": findings, "fixed": []});
            std::fs::write(file, written.to_string()).unwrap();
            let end = as_review(w, &["review", "self-end", "orders", "167", "--file", file]);
            assert_eq!(end.code, 0, "{}", end.err);
        }

        fn review_reads(w: &World, remote: &Remote, findings: &Value) -> String {
            let (told, file) = review_starts(w, remote);
            review_ends(w, remote, &file, findings);
            told
        }

        #[test]
        fn staged_fixes_wait_for_the_private_review_to_read_them() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            let told = review_reads(&w, &remote, &json!([]));
            assert!(told.contains("+the fix"), "{told}");

            at(&w, T1, &["check", "--once"]);
            assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
            assert_ne!(remote.branch_head(&w.s), remote.head);
        }

        fn note_of(w: &World, name: &str) -> Option<String> {
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            db.rx()
                .query_row("SELECT value FROM serve WHERE name = ?1", [name], |row| {
                    row.get(0)
                })
                .ok()
        }

        fn private_head(w: &World) -> Option<String> {
            note_of(w, "note:privreviewed:orders#167")
        }

        fn tree_note(w: &World) -> Option<String> {
            note_of(w, "note:read-tree:orders#167")
        }

        fn pass_state(w: &World) -> String {
            let list = w.s.prw(&["state", "list", "pass", "--json"]).json();
            list["states"]
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["key"] == "orders#167")
                .map_or("none".into(), |one| one["state"].as_str().unwrap().into())
        }

        fn new_finding() -> Value {
            json!({"file": "b.txt", "line": 1, "title": "t", "problem": "p", "severity": "minor", "fix": "do it"})
        }

        fn pushed_at(w: &World, remote: &Remote, now: &str) -> String {
            at(w, now, &["check", "--once"]);
            let new = remote.branch_head(&w.s);
            assert_ne!(new, remote.head, "the fix is pushed");
            github_at(w, &new, false);
            new
        }

        #[test]
        fn a_fix_read_while_staged_is_not_reviewed_again() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, &json!([]));
            let new = pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "done");
            assert_eq!(private_head(&w), Some(new.clone()));
            assert_eq!(tree_note(&w), None, "the note goes with the push");
            at(&w, T2, &["check", "--once"]);
            assert_eq!(pass_state(&w), "ended", "no pass for the new head");
            assert_eq!(
                note_of(&w, "note:pass-ended:orders#167"),
                Some(new),
                "the card shows the new head as reviewed"
            );
        }

        #[test]
        fn a_file_staged_after_the_read_gets_its_pass() {
            let (w, remote, folder) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, &json!([]));
            std::fs::write(folder.join("more.txt"), "more\n").unwrap();
            git(&w.s, &folder, &["add", "more.txt"]);
            pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "pushed");
            at(&w, T2, &["check", "--once"]);
            assert_ne!(pass_state(&w), "ended", "the pass reads the new head");
        }

        #[test]
        fn a_cut_read_notes_nothing() {
            let long = format!("{}\n", "x".repeat(25_000));
            let (w, remote, _) = staged_for_the_review("fix.txt", &long);
            let told = review_reads(&w, &remote, &json!([]));
            assert!(told.contains("(cut at 20000 characters)"), "{told}");
            assert_eq!(tree_note(&w), None);
            pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "pushed");
            at(&w, T2, &["check", "--once"]);
            assert_ne!(pass_state(&w), "ended", "the pass reads the new head");
        }

        #[test]
        fn a_commit_made_in_the_worktree_after_staging_notes_nothing() {
            let (w, remote, folder) = staged_for_the_review("fix.txt", "the fix\n");
            git(&w.s, &folder, &["commit", "-q", "-m", "made by hand"]);
            review_reads(&w, &remote, &json!([]));
            assert_eq!(tree_note(&w), None);
            pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "pushed");
            at(&w, T2, &["check", "--once"]);
            assert_ne!(pass_state(&w), "ended", "the pass reads the new head");
        }

        #[test]
        fn a_change_not_staged_notes_nothing() {
            let (w, remote, folder) = staged_for_the_review("fix.txt", "the fix\n");
            std::fs::write(folder.join("fix.txt"), "the fix\nand a change not staged\n").unwrap();
            review_reads(&w, &remote, &json!([]));
            assert_eq!(tree_note(&w), None);
            pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "pushed");
            at(&w, T2, &["check", "--once"]);
            assert_ne!(pass_state(&w), "ended", "the pass reads the new head");
        }

        #[test]
        fn a_finding_the_read_named_again_is_not_sent_to_done() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            let mut again = new_finding();
            again["earlier"] = json!("f1");
            review_reads(&w, &remote, &json!([again]));
            let new = pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "pushed");
            assert_eq!(private_head(&w), Some(new), "the head itself is reviewed");
        }

        #[test]
        fn a_new_finding_from_the_first_read_is_open_on_the_new_head() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, &json!([new_finding()]));
            let new = pushed_at(&w, &remote, T1);
            github_with(&w, &new, false, true);
            at(&w, T2, &["check", "--once"]);
            assert_eq!(item_state(&w, "f1"), "done");
            assert_eq!(item_state(&w, "orders-167-f2"), "open");
            assert_eq!(private_head(&w), Some(new));
            assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        }

        #[test]
        fn no_new_finding_from_the_first_read_leaves_nothing_to_fix_on_the_new_head() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, &json!([]));
            let new = pushed_at(&w, &remote, T1);
            github_with(&w, &new, false, true);
            at(&w, T2, &["check", "--once"]);
            assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
        }

        #[test]
        fn a_pass_stopped_before_its_end_notes_nothing() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_starts(&w, &remote);
            at(&w, T0, &["review-stop", "orders", "167"]);
            pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "pushed");
            assert_eq!(tree_note(&w), None);
            at(&w, T2, &["check", "--once"]);
            assert_ne!(pass_state(&w), "ended", "the pass reads the new head");
        }

        #[test]
        fn a_fix_to_a_teammates_comment_alone_gets_its_one_pass_after_the_push() {
            let (w, remote) = staged_world();
            w.s.config(&CONFIG.replace(
                r#""auto_review": {"#,
                r#""auto_review": {"mine": {"on": true}, "#,
            ));
            github(&w, &remote, true);
            plan_session(&w);
            stage(&w.s, "fix.txt", "the fix\n");
            let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(run.json()["outcome"], "pushed");
            let new = remote.branch_head(&w.s);
            github_at(&w, &new, true);
            at(&w, T1, &["check", "--once"]);
            assert_ne!(pass_state(&w), "none", "the pass reads the new head");
            assert_ne!(private_head(&w), Some(new));
        }

        #[test]
        fn a_fix_staged_beside_a_teammates_comment_fix_is_marked_like_any_other() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            let job = kept(&w.s, "orders#167")["job"]
                .as_str()
                .unwrap()
                .to_string();
            for (event, by) in [
                ("found", "app"),
                ("agree", "session"),
                ("fixed", "session"),
                ("stage", "session"),
            ] {
                let moved = w.s.prw(&[
                    "state",
                    "item",
                    "orders#167",
                    "c1",
                    event,
                    "--by",
                    by,
                    "--job",
                    &job,
                    "--kind",
                    "change",
                ]);
                assert_eq!(moved.code, 0, "{event}: {}", moved.err);
            }
            review_reads(&w, &remote, &json!([]));
            assert!(tree_note(&w).is_some(), "the read noted the tree");
            pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "done");
            assert_eq!(item_state(&w, "c1"), "pushed");
            at(&w, T2, &["check", "--once"]);
            assert_eq!(pass_state(&w), "ended", "no second pass for the same tree");
        }

        #[test]
        fn a_second_push_after_the_push_moves_each_finding_once() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, &json!([]));
            let new = pushed_at(&w, &remote, T1);
            at(&w, T2, &["check", "--once"]);
            let server = Server::start(&w.s, &[("PRW_NOW", T2)]);
            let again = server
                .press_button(prw_action::action::Button::Fix(
                    prw_action::action::FixButton::Push(Server::pr("orders", 167)),
                ))
                .json();
            server.stop();
            assert_eq!(again["ok"], false, "nothing is staged any more: {again}");
            let moves =
                w.s.prw(&["state", "moves", "--since", "2000-01-01", "--json"])
                    .json();
            let read = moves["moves"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|one| one["key"] == "orders#167/f1" && one["to"] == "done")
                .count();
            assert_eq!(read, 1, "{moves}");
            assert_eq!(private_head(&w), Some(new));
        }

        #[test]
        fn the_push_press_marks_the_head_with_auto_push_off() {
            let (w, remote, _) = staged_before("fix.txt", "the fix\n", |w| {
                let off = w.s.prw(&["switch", "orders#167", "auto_push", "off"]);
                assert_eq!(off.code, 0, "{}", off.err);
            });
            review_reads(&w, &remote, &json!([]));
            at(&w, T1, &["check", "--once"]);
            assert_eq!(remote.branch_head(&w.s), remote.head, "held for your press");
            let server = Server::start(&w.s, &[("PRW_NOW", T1)]);
            let pushed = server
                .press_button(prw_action::action::Button::Fix(
                    prw_action::action::FixButton::Push(Server::pr("orders", 167)),
                ))
                .json();
            assert_eq!(pushed["ok"], true);
            server.stop();
            let new = remote.branch_head(&w.s);
            assert_ne!(new, remote.head);
            assert_eq!(item_state(&w, "f1"), "done");
            assert_eq!(private_head(&w), Some(new));
        }

        #[test]
        fn a_word_on_a_failing_check_is_kept_for_the_card_and_given_to_no_review() {
            let (w, _) = staged_world();
            let job = kept(&w.s, "orders#167")["job"]
                .as_str()
                .unwrap()
                .to_string();
            let item = [
                "state",
                "item",
                "orders#167",
                "k1",
                "found",
                "--by",
                "app",
                "--job",
                &job,
                "--kind",
                "check",
            ];
            assert_eq!(w.s.prw(&item).code, 0);
            let said = w.s.prw(&[
                "settled",
                "orders",
                "167",
                "k1",
                "no-change",
                "flaky on CI, run it again",
            ]);
            assert_eq!(said.code, 0, "{}", said.err);
            let items = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
            let row = items["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["item"] == "k1")
                .unwrap()
                .clone();
            let server = Server::start(&w.s, &[]);
            let status = server.api("GET", "/api/status", &json!({})).json();
            let card = status["myPrs"][0].to_string();
            assert_ne!(row["state"], "debating", "given to the review: {row}");
            assert!(
                card.contains("flaky on CI"),
                "the card does not show the word"
            );
            server.stop();
        }

        fn github(w: &World, remote: &Remote, comment: bool) {
            github_at(w, &remote.head, comment);
        }

        fn github_at(w: &World, head: &str, comment: bool) {
            github_with(w, head, comment, false);
        }

        fn github_with(w: &World, head: &str, comment: bool, mine_resolved: bool) {
            let thread = |id: &str, by: &str, body: &str| {
                json!({"id": id, "isResolved": mine_resolved && id == "PRRT_me", "isOutdated": false, "path": "b.txt", "line": 1,
            "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": body,
                "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
            };
            let mut threads = vec![thread("PRRT_me", "me", "rename it")];
            if comment {
                threads.push(thread("t-1", "ann", "why?"));
            }
            let fields = json!({"headRefOid": head, "headRefName": BRANCH,
        "reviewThreads": {"nodes": threads}});
            let prs = [(167, node(167, "me", TITLE, &fields))];
            w.s.world(
                &json!({"answers": [
                    common::ghworld::user("me"),
                    common::ghworld::open_list("acme/orders", &[167]),
                    answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
                ]})
                .to_string(),
            );
        }

        fn at(w: &World, now: &str, words: &[&str]) -> testkit::Run {
            *w.now.borrow_mut() = now.into();
            let run = w.run(&[], "", words);
            assert_eq!(run.code, 0, "{words:?}: {}{}", run.out, run.err);
            run
        }

        #[test]
        fn tell_again_sends_the_open_work_to_the_session_once_more() {
            let w = World::new(FIXING);
            let remote = remote(&w.s);
            github(&w, &remote, true);
            at(&w, T0, &["check", "--once"]);
            common::auto_on(&w.s, "orders#167");
            let folder = w.folder("fix");
            let flags = [
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ];
            w.start("fix", "fix", &flags);
            at(&w, T1, &["check", "--once"]);
            let heard = |w: &World| log_of(w, "fix").matches("why?").count();
            assert!(wait(|| heard(&w) == 1), "told once: {}", log_of(&w, "fix"));
            at(&w, T1, &["check", "--once"]);
            std::thread::sleep(Duration::from_secs(1));
            assert_eq!(heard(&w), 1, "a second check says nothing new");

            let server = Server::start(&w.s, &[("PRW_NOW", T1)]);
            let press = |what: &str| {
                let id = fix_id();
                let how = match what {
                    "stop" => {
                        prw_action::action::Tell::Session(Ok(prw_action::action::Told::Stop {
                            session: id,
                            name: id,
                        }))
                    }
                    "again" => {
                        prw_action::action::Tell::Session(Ok(prw_action::action::Told::Again {
                            session: id,
                            name: id,
                        }))
                    }
                    other => panic!("unexpected tell {other}"),
                };
                server
                    .press_button(prw_action::action::Button::Fix(
                        prw_action::action::FixButton::Tell {
                            pr: Server::pr("orders", 167),
                            how,
                        },
                    ))
                    .json()
            };
            assert_eq!(press("stop")["ok"], true);
            assert_eq!(press("again")["ok"], true);
            server.stop();
            at(&w, T1, &["check", "--once"]);
            assert!(
                wait(|| heard(&w) == 2),
                "Tell again sent the open work once more: {}",
                log_of(&w, "fix")
            );
        }

        fn end(w: &World) {
            end_of(w, fix_id());
        }

        fn end_of(w: &World, id: &str) {
            assert!(w.session(id).is_some(), "session runs");
            assert_eq!(w.s.prw(&["send", id, "quit"]).code, 0);
            assert!(wait(|| w.session(id).is_none()), "session ended");
        }

        #[test]
        fn a_fix_session_that_ended_twice_is_not_started_a_third_time() {
            let w = World::new(FIXING);
            common::auto_on(&w.s, "orders#167");
            let remote = remote(&w.s);
            github(&w, &remote, true);
            at(&w, T0, &["check", "--once"]);
            at(&w, T10, &["check", "--once"]);
            assert!(w.session(fix_id()).is_some(), "the fix session started");

            end(&w);
            at(&w, T10, &["check", "--once"]);
            assert!(w.session(fix_id()).is_some(), "started again, once");

            end(&w);
            at(&w, T10, &["check", "--once"]);
            assert!(
                w.session(fix_id()).is_none(),
                "a third fix session started by itself"
            );
        }

        #[test]
        fn a_ticket_s_plan_or_build_session_never_hears_a_pr_s_findings() {
            let w = World::new(FIXING);
            common::auto_on(&w.s, "orders#167");
            let remote = remote(&w.s);
            github(&w, &remote, false);
            at(&w, T0, &["check", "--once"]);
            let job = kept(&w.s, "orders#167")["job"]
                .as_str()
                .unwrap()
                .to_string();
            let item = [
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
            ];
            at(&w, T0, &item);
            plan_session(&w);
            at(&w, T1, &["check", "--once"]);
            std::thread::sleep(Duration::from_secs(2));
            let heard = log_of(&w, "plan");
            assert!(
                !heard.contains("f1"),
                "the ticket's plan session was told the finding: {heard:?}"
            );
            assert!(
                wait(|| w.session(fix_id()).is_some()),
                "the fix session started for the finding"
            );
            assert!(
                !log_of(&w, "plan").contains("f1"),
                "still unheard by the plan session"
            );
        }

        #[test]
        fn a_conflict_session_never_hears_a_pr_s_findings_and_the_fix_session_starts_once_it_ended()
        {
            let w = World::new(FIXING);
            common::auto_on(&w.s, "orders#167");
            let remote = remote(&w.s);
            github(&w, &remote, false);
            at(&w, T0, &["check", "--once"]);
            let job = kept(&w.s, "orders#167")["job"]
                .as_str()
                .unwrap()
                .to_string();
            let item = [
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
            ];
            at(&w, T0, &item);
            let folder = w.folder("conflict");
            let flags = [
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ];
            assert_eq!(w.start("conflict", "conflict", &flags)["result"], "started");
            assert!(w.session(conflict_id()).is_some(), "{:?}", w.sessions());

            at(&w, T10, &["check", "--once"]);
            std::thread::sleep(Duration::from_secs(2));
            let heard = log_of(&w, "conflict");
            assert!(
                !heard.contains("f1"),
                "the conflict session was told the finding: {heard:?}"
            );
            assert!(
                w.session(fix_id()).is_none(),
                "no fix session beside the conflict session"
            );

            w.crash_end("conflict", conflict_id());
            at(&w, T10, &["check", "--once"]);
            assert!(
                wait(|| w.session(fix_id()).is_some()),
                "the fix session started once the conflict session ended"
            );
        }

        fn item_state(w: &World, id: &str) -> String {
            let list = w.s.prw(&["state", "list", "item", "--json"]).json();
            list["states"]
                .as_array()
                .unwrap()
                .iter()
                .find(|kept| kept["key"] == format!("orders#167/{id}"))
                .unwrap_or_else(|| panic!("no item {id}: {list}"))["state"]
                .as_str()
                .unwrap()
                .to_string()
        }

        #[test]
        fn an_agreed_finding_whose_fix_is_in_the_pushed_head_is_settled_fixed_with_nothing_staged()
        {
            let (w, remote) = staged_world();
            let job = kept(&w.s, "orders#167")["job"]
                .as_str()
                .unwrap()
                .to_string();
            for event in ["found", "agree"] {
                let by = if event == "found" { "app" } else { "session" };
                let mut item = vec![
                    "state",
                    "item",
                    "orders#167",
                    "f1",
                    event,
                    "--by",
                    by,
                    "--job",
                    &job,
                ];
                if event == "found" {
                    item.extend(["--kind", "finding"]);
                }
                let run = w.s.prw(&item);
                assert_eq!(run.code, 0, "{event}: {}", run.err);
            }
            let only =
                json!({"ticket": "ORD-5", "findings": 0, "threads": [], "teammate_comments": 0});
            send(&w.s, &[picture(&remote.head, &only)]);
            assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
            let folder = w.folder("fix");
            let flags = [
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ];
            w.start("fix", "fix", &flags);
            let checkout = w.s.prw(&["checkout", "orders", "167"]);
            assert_eq!(checkout.code, 0, "{}", checkout.err);
            let worktree = std::path::PathBuf::from(checkout.out.trim());
            let fixed = |why: &str| {
                w.s.prw(&[
                    "settled",
                    "orders",
                    "167",
                    "f1",
                    "fixed",
                    why,
                    "--folder",
                    worktree.to_str().unwrap(),
                ])
            };

            let disputed =
                w.s.prw(&["settled", "orders", "167", "f1", "no-change", "It is in."]);
            assert_ne!(disputed.code, 0);
            assert!(
                disputed.err.contains("ticket-workflow settled <id> fixed"),
                "{}",
                disputed.err
            );
            let nothing = w.s.prw(&["fixes-staged", "orders", "167"]);
            assert_ne!(nothing.code, 0);
            assert!(
                nothing.err.contains("ticket-workflow settled <id> fixed"),
                "{}",
                nothing.err
            );
            std::fs::write(worktree.join("b.txt"), "half a fix\n").unwrap();
            let dirty = fixed("Half.");
            assert_ne!(dirty.code, 0);
            assert!(dirty.err.contains("nothing is staged"), "{}", dirty.err);
            common::gitworld::git(&w.s, &worktree, &["checkout", "b.txt"]);

            let said = fixed("Already in the pushed head.");
            assert_eq!(said.code, 0, "{}", said.err);
            assert_eq!(item_state(&w, "f1"), "fixed_locally");
            let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(run.json()["outcome"], "no_push");
            assert_eq!(item_state(&w, "f1"), "pushed", "the review reads it next");
            assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
            assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        }

        #[test]
        fn a_local_fix_not_in_the_pushed_head_is_refused_and_posts_nothing() {
            let (w, remote) = staged_world();
            let job = kept(&w.s, "orders#167")["job"]
                .as_str()
                .unwrap()
                .to_string();
            for (event, by, kind) in [
                ("found", "app", Some("finding")),
                ("agree", "session", None),
                ("fixed", "session", None),
            ] {
                let mut item = vec![
                    "state",
                    "item",
                    "orders#167",
                    "f1",
                    event,
                    "--by",
                    by,
                    "--job",
                    &job,
                ];
                if let Some(k) = kind {
                    item.extend(["--kind", k]);
                }
                let run = w.s.prw(&item);
                assert_eq!(run.code, 0, "{event}: {}", run.err);
            }
            let diff = w.folder("diff").join("f1.diff");
            std::fs::write(
                &diff,
                "--- /dev/null\n+++ b/crates/app/src/x.rs\n@@ -0,0 +1 @@\n+x\n",
            )
            .unwrap();
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            prw_store::keep::Keep::on(&db)
                .note_put(
                    prw_pr::items::FIXED_AT,
                    "orders#167/f1",
                    diff.to_string_lossy().as_ref(),
                )
                .unwrap();
            assert_eq!(
                w.s.prw(&["reply", "orders", "167", "t-1", "Fixed."]).code,
                0
            );
            let pr_open = node(
                167,
                "me",
                TITLE,
                &json!({"headRefOid": remote.head, "headRefName": BRANCH}),
            );
            w.s.world(
                &json!({"answers": [
                    common::ghworld::user("me"),
                    common::ghworld::thread_quiet(),
                    json!({
                        "call": "POST graphql",
                        "has": ["addPullRequestReviewThreadReply"],
                        "body": {"data": {"addPullRequestReviewThreadReply": {"comment": {"id": "c-1"}}}}
                    }),
                    common::ghworld::open_list("acme/orders", &[167]),
                    answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, pr_open)]).to_string()),
                ]})
                .to_string(),
            );
            assert_eq!(w.s.prw(&["checkout", "orders", "167"]).code, 0);
            let run = w.s.prw(&["fixes-staged", "orders", "167"]);
            assert_ne!(run.code, 0);
            assert!(run.err.contains("nothing is staged"), "{}", run.err);
            assert!(
                !w.s.github_seen()
                    .iter()
                    .any(|call| call.contains("addPullRequestReviewThreadReply")),
                "{:?}",
                w.s.github_seen()
            );
            assert_eq!(item_state(&w, "f1"), "fixed_locally");
        }

        #[test]
        fn prw_open_lists_only_the_comments_that_wait_for_an_answer() {
            let w = World::new(CONFIG);
            let remote = remote(&w.s);
            let threads = json!([
                {"id": "t-1", "by": "ann", "name": "Ann", "path": "b.txt", "line": 1, "body": "why?", "answered": true},
                {"id": "t-2", "by": "bob", "name": "Bob", "path": "b.txt", "line": 2, "body": "and this?"},
            ]);
            send(&w.s, &[picture(&remote.head, &json!({"threads": threads}))]);
            let open = w.s.prw(&["open", "orders", "167"]);
            assert_eq!(open.code, 0, "{}", open.err);
            assert!(open.out.contains("t-2 comment by Bob"), "{}", open.out);
            assert!(!open.out.contains("t-1"), "{}", open.out);
        }
    }
    mod rebase {
        use crate::common;

        #[cfg(unix)]
        use std::path::Path;

        use common::ghworld::{base_tip, mine, open_prs, open_prs_with};
        use common::gitworld::{git, kept, remote, Remote, BRANCH};
        use common::server::Server;
        use common::wait;
        use common::{World, PRW};
        use serde_json::{json, Value};
        use testkit::Sandbox;

        const OFF: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
        const ON: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
        #[cfg(unix)]
        const SERVING: &str = r#"{"me": "me", "check_interval": 60, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
        const OTHER: &str = "feature/z-169";

        fn check(s: &Sandbox) {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }

        fn second_branch(s: &Sandbox, remote: &Remote) -> String {
            git(
                s,
                &remote.teammate,
                &["checkout", "-q", "-b", OTHER, "main"],
            );
            std::fs::write(remote.teammate.join("e.txt"), "the other\n").unwrap();
            git(s, &remote.teammate, &["add", "e.txt"]);
            git(s, &remote.teammate, &["commit", "-q", "-m", "ORD-5 more"]);
            git(s, &remote.teammate, &["push", "-q", "origin", OTHER]);
            let head = git(s, &remote.teammate, &["rev-parse", "HEAD"]);
            git(s, &remote.teammate, &["checkout", "-q", BRANCH]);
            head
        }

        fn two_behind(s: &Sandbox) -> (Remote, String) {
            let remote = remote(s);
            let other = second_branch(s, &remote);
            remote.main_moves(s, "c.txt", "from main\n");
            open_prs_with(
                s,
                &[
                    mine(167, (&remote.head, BRANCH, "main"), "behind"),
                    mine(169, (&other, OTHER, "main"), "behind"),
                ],
                vec![base_tip("mainsha1234")],
            );
            (remote, other)
        }

        fn status(server: &Server) -> Value {
            server.api("GET", "/api/status", &json!({})).json()
        }

        #[test]
        fn rebase_all_behind_is_one_press_that_rebases_every_pr_it_lists() {
            let s = Sandbox::new(PRW);
            s.config(OFF);
            let (remote, other) = two_behind(&s);
            check(&s);
            check(&s);
            let server = Server::start(&s, &[]);

            let cards = status(&server);
            for number in [167, 169] {
                let card = cards["myPrs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|card| card["number"] == number)
                    .unwrap_or_else(|| panic!("no card {number}"))
                    .clone();
                assert!(
                    card["behindMain"]["main"]
                        .as_str()
                        .is_some_and(|m| !m.is_empty()),
                    "{number}: {}",
                    card["behindMain"]
                );
            }
            let asked = server.rebase_ask(&["orders#167", "orders#169"]);
            assert_eq!(
                asked.json()["prs"].as_array().map(Vec::len),
                Some(2),
                "{}",
                asked.body
            );

            let go = server.press_button(prw_action::action::Button::RebaseNow {
                keys: vec!["orders#167", "orders#169"],
                ask: false,
            });
            assert_eq!(go.code, 200, "{}", go.body);
            let said = go.json()["message"].as_str().unwrap().to_string();
            assert!(
                said.contains("orders #167") && said.contains("orders #169"),
                "{said}"
            );
            assert_ne!(remote.branch_head(&s), remote.head);
            assert_ne!(remote.head_of(&s, OTHER), other);
            assert_eq!(remote.commits_over(&s, "main", OTHER), 1);
            assert_eq!(kept(&s, "orders#169")["state"], "waits_for_approval");
            let at = |n: &str| s.state().join("checkouts").join(format!("orders-{n}"));
            assert_eq!(
                git(&s, &at("167"), &["rev-parse", "HEAD"]),
                remote.branch_head(&s)
            );
            assert_eq!(
                git(&s, &at("169"), &["rev-parse", "HEAD"]),
                remote.head_of(&s, OTHER)
            );
            server.stop();
        }

        #[test]
        fn a_rebase_leaves_its_result_on_the_card() {
            let s = Sandbox::new(PRW);
            s.config(ON);
            let remote = remote(&s);
            remote.main_moves(&s, "c.txt", "from main\n");
            open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
            check(&s);
            check(&s);
            assert_ne!(remote.branch_head(&s), remote.head, "the rebase ran");
            let server = Server::start(&s, &[]);
            let card = status(&server)["myPrs"][0].clone();
            assert_eq!(
                card["rebase"]["state"],
                "rebased",
                "the card has no rebase result, its keys: {:?}",
                card.as_object().map(|c| c.keys().collect::<Vec<_>>())
            );
            assert!(
                card["rebase"]["text"].is_string() && card["rebase"]["at"].is_string(),
                "{}",
                card["rebase"]
            );
            server.stop();
        }

        #[test]
        fn the_tickets_session_hears_a_rebase_in_one_line() {
            let w = World::new(ON);
            let remote = remote(&w.s);
            remote.main_moves(&w.s, "c.txt", "from main\n");
            open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            prw_store::keep::Keep::on(&db)
                .put_switch("orders#167", "auto_fix", true)
                .unwrap();
            let folder = w.folder("plan");
            let flags = [
                "--repo",
                "orders",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ];
            assert_eq!(w.start("plan", "plan", &flags)["result"], "started");
            check(&w.s);
            check(&w.s);
            assert_ne!(remote.branch_head(&w.s), remote.head, "the rebase ran");
            let heard = || std::fs::read_to_string(w.log("plan")).unwrap_or_default();
            assert!(
                wait(|| heard().to_lowercase().contains("rebase")),
                "the plan session of ORD-5 heard: {:?}",
                heard()
            );
        }

        #[cfg(unix)]
        fn slow_rebase(s: &Sandbox) -> std::path::PathBuf {
            use std::os::unix::fs::PermissionsExt;
            let trace = s.home().join("rebase-trace.log");
            let script = format!(
        "#!/bin/sh\nfor a in \"$@\"; do if [ \"$a\" = rebase ]; then echo start >> {t}; sleep 1; /usr/bin/git \"$@\"; c=$?; echo end >> {t}; exit $c; fi; done\nexec /usr/bin/git \"$@\"\n",
        t = trace.display()
    );
            let wrapper = s.bin().join("git");
            std::fs::write(&wrapper, script).unwrap();
            std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
            trace
        }

        #[cfg(unix)]
        fn most_at_once(trace: &Path) -> i32 {
            let (mut open, mut most) = (0, 0);
            for line in std::fs::read_to_string(trace).unwrap_or_default().lines() {
                open += if line == "start" { 1 } else { -1 };
                most = most.max(open);
            }
            most
        }

        #[cfg(unix)]
        #[test]
        fn a_rebase_now_press_waits_while_the_watchers_rebase_runs() {
            let s = Sandbox::new(PRW);
            s.config(SERVING);
            let (remote, other) = two_behind(&s);
            check(&s);
            let trace = slow_rebase(&s);
            let server = Server::start(&s, &[]);
            assert!(wait(|| trace.exists()), "the watcher's rebase started");
            let go = server.press_button(prw_action::action::Button::RebaseNow {
                keys: vec!["orders#169"],
                ask: false,
            });
            assert!(wait(|| remote.head_of(&s, OTHER) != other), "{}", go.body);
            assert!(
                wait(|| remote.branch_head(&s) != remote.head),
                "the watcher's rebase finished"
            );
            assert_eq!(most_at_once(&trace), 1, "two git rebase runs side by side");
            server.stop();
        }
    }
    mod replay {
        use crate::common;

        use common::ghworld::{mine, node, open_prs};
        use common::gitworld::{git, kept, remote, BRANCH};
        use common::reviewsworld::{prw as at, CONFIG as REVIEWING, T1};
        use common::ticketworld::{
            check as tickets_check, github as tickets_github, jira_of, sub, world, T0,
        };
        use common::{flag, World};
        use serde_json::{json, Value};

        const ON: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
        const OTHER: &str = "feature/z-169";

        #[test]
        fn a_conflict_solved_once_is_replayed_when_the_same_conflict_comes_again() {
            let w = World::new(ON);
            let s = &w.s;
            let remote = remote(s);
            git(
                s,
                &remote.teammate,
                &["checkout", "-q", "-b", OTHER, "main"],
            );
            std::fs::write(remote.teammate.join("b.txt"), "the thing\n").unwrap();
            git(s, &remote.teammate, &["add", "b.txt"]);
            git(
                s,
                &remote.teammate,
                &["commit", "-q", "-m", "ORD-5 same thing"],
            );
            git(s, &remote.teammate, &["push", "-q", "origin", OTHER]);
            let other = git(s, &remote.teammate, &["rev-parse", "HEAD"]);
            git(s, &remote.teammate, &["checkout", "-q", BRANCH]);
            remote.main_moves(s, "b.txt", "main's version\n");

            open_prs(s, &[mine(167, (&remote.head, BRANCH, "main"), "conflict")]);
            assert_eq!(s.prw(&["check", "--once"]).code, 0);
            assert_eq!(s.prw(&["check", "--once"]).code, 0);
            assert_eq!(kept(s, "orders#167")["state"], "conflicts_with_main");
            let folder = s.state().join("checkouts").join("orders-167");
            std::fs::write(folder.join("b.txt"), "both\n").unwrap();
            git(s, &folder, &["add", "b.txt"]);
            let solved = s.prw(&["conflicts-solved", "orders", "167"]);
            assert_eq!(solved.code, 0, "{}", solved.err);
            assert_eq!(remote.file(s, "b.txt"), "both");

            open_prs(s, &[mine(169, (&other, OTHER, "main"), "conflict")]);
            assert_eq!(s.prw(&["check", "--once"]).code, 0);
            assert_eq!(s.prw(&["check", "--once"]).code, 0);
            assert_eq!(
                remote.file_of(s, OTHER, "b.txt"),
                "both",
                "the branch was pushed with the replayed resolution; its state is {}",
                kept(s, "orders#169")["state"]
            );
            assert_eq!(kept(s, "orders#169")["state"], "waits_for_approval");
        }

        #[test]
        fn a_failing_required_check_of_anothers_pr_gets_an_investigation_pass() {
            let w = World::new(REVIEWING);
            let mut pr = node(201, "ann", "Fix a thing", &json!({}));
            pr["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true}]}}}}]});
            open_prs(&w.s, &[(201, pr)]);
            let run = at(&w, T1, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
            let sessions = w.sessions();
            let kinds: Vec<String> = sessions
                .iter()
                .map(|one| format!("{} {}", one["kind"], one["id"]))
                .collect();
            assert!(
                sessions
                    .iter()
                    .any(|one| one["pr"] == "orders#201" && one["kind"] != "review"),
                "the sessions on orders#201: {kinds:?}"
            );
        }

        fn comment(w: &World, launched: &Value, key: &str) -> i32 {
            let args = launched["args"].as_array().unwrap();
            let settings: Value = serde_json::from_str(flag(args, "--settings")).unwrap();
            let hook = settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
                .as_str()
                .unwrap();
            let limits = hook
                .split_once(" guard '")
                .unwrap()
                .1
                .trim_end_matches('\'');
            let folder = serde_json::from_str::<Value>(limits).unwrap()["folders"][0].clone();
            let call = json!({"tool_name": "Bash", "cwd": folder,
        "tool_input": {"command": format!("ticket-workflow jira comment {key} note.md")}});
            w.s.prw_with(&[], &call.to_string(), &["guard", limits])
                .code
        }

        #[test]
        fn a_ticket_session_may_comment_on_a_subtask_read_after_it_started() {
            let jira = jira_of(&[sub("ORD-6", ("To Do", "new"), "ORD-5")]);
            let w = world(&jira);
            tickets_github(&w, &[(167, "ORD-6", "open")]);
            let folder = w.folder("plan");
            let flags = [
                "--repo",
                "orders",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ];
            assert_eq!(w.start("plan", "plan", &flags)["result"], "started");
            tickets_check(&w, T0);

            let launched = w.launched("plan");
            let comment = |key: &str| comment(&w, &launched, key);
            assert_eq!(comment("ORD-5"), 0, "its own ticket is allowed");
            assert_eq!(
                comment("ORD-6"),
                0,
                "its subtask, read at the check, is allowed"
            );
        }

        #[test]
        fn a_ticket_session_may_comment_on_its_story_from_its_start_and_when_taken_up_again() {
            let jira = jira_of(&[sub("ORD-6", ("In Progress", "indeterminate"), "ORD-5")]);
            let w = world(&jira);
            tickets_check(&w, T0);
            let folder = w.folder("build");
            let flags = ["--ticket", "ORD-6", "--folder", folder.to_str().unwrap()];
            let id = w.start("build", "build", &flags)["id"]
                .as_str()
                .unwrap()
                .to_string();
            let first = w.launched("build");
            w.plant_log(flag(first["args"].as_array().unwrap(), "--session-id"), &[]);
            assert_eq!(comment(&w, &first, "ORD-5"), 0, "no check since its start");

            w.s.prw(&["send", &id, "quit"]);
            assert!(common::wait(|| w.session(&id).is_none()), "it ended");
            tickets_check(&w, "2026-11-02T09:05:00Z");
            let starts = std::fs::read_to_string(w.log("build-args"))
                .unwrap()
                .lines()
                .count();

            let (args, log) = (w.log("build-args"), w.log("build"));
            let told = w.run(
                &common::tag_env(&args, &log),
                "",
                &["sessions", "restart", &id, "merged"],
            );
            assert_eq!(told.code, 0, "{}", told.err);
            let again = w.launches("build", starts + 1).remove(starts);
            assert_eq!(
                flag(again["args"].as_array().unwrap(), "--resume"),
                flag(first["args"].as_array().unwrap(), "--session-id"),
                "the same conversation"
            );
            assert_eq!(comment(&w, &again, "ORD-5"), 0, "no check since it went on");
            assert_eq!(
                comment(&w, &again, "ORD-9"),
                2,
                "another story stays refused"
            );
        }
    }
}

mod pr_push {
    use crate::common;

    use common::ghworld::{answer, node, thread_quiet, world_for};
    use common::gitworld::{git, kept, picture, remote, send, stage, Remote, BRANCH, TITLE};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn github(s: &Sandbox, remote: &Remote, extra: &Value) {
        let mut fields = json!({"headRefOid": remote.head, "headRefName": BRANCH});
        for (name, value) in extra.as_object().expect("extra") {
            fields[name] = value.clone();
        }
        let pr = node(167, "me", TITLE, &fields);
        s.world(
            &json!({"answers": [
                common::ghworld::user("me"),
                thread_quiet(),
                json!({"call": "POST graphql", "has": ["addPullRequestReviewThreadReply"], "body": {}}),
                common::ghworld::open_list("acme/orders", &[167]),
                answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, pr)]).to_string()),
            ]})
            .to_string(),
        );
    }

    fn checkout_dir(s: &Sandbox) -> std::path::PathBuf {
        s.state().join("checkouts").join("orders-167")
    }

    fn posted(s: &Sandbox) -> usize {
        s.github_seen()
            .iter()
            .filter(|call| call.contains("addPullRequestReviewThreadReply"))
            .count()
    }

    #[test]
    fn what_prw_does_to_a_pr_part_one() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        common::auto_on(&s, "orders#167");
        let remote = remote(&s);
        github(&s, &remote, &json!({}));

        let none = s.prw(&["checkout", "orders", "167"]);
        assert_eq!(
            (none.code, none.err.lines().count()),
            (1, 1),
            "{}",
            none.err
        );
        assert_eq!(s.prw(&["fixes-staged", "orders", "167"]).code, 1);

        send(
            &s,
            &[picture(
                &remote.head,
                &json!({"findings": 0, "teammate_comments": 0}),
            )],
        );
        let idle = s.prw(&["fixes-staged", "orders", "167"]);
        assert_eq!(
            (idle.code, idle.err.lines().count()),
            (1, 1),
            "{}",
            idle.err
        );
        assert!(idle.err.contains("fix"), "{}", idle.err);

        send(&s, &[picture(&remote.head, &json!({}))]);
        assert_eq!(kept(&s, "orders#167")["state"], "fixing");
        let run = s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.trim(), checkout_dir(&s).to_str().unwrap());
        assert_eq!(
            git(&s, &checkout_dir(&s), &["rev-parse", "HEAD"]),
            remote.head
        );

        let off = s.prw(&["switch", "orders#167", "auto_push", "off"]);
        assert_eq!(off.code, 0, "{}", off.err);
        let reply = s.prw(&["reply", "orders", "167", "t-1", "Fixed: renamed it."]);
        assert_eq!(reply.code, 0, "{}", reply.err);
        stage(&s, "fix.txt", "the fix\n");
        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "staged");
        assert_eq!(kept(&s, "orders#167")["state"], "staged");
        assert_eq!(remote.branch_head(&s), remote.head);
        let cards = s.prw(&["cards", "--json"]).json();
        let card = &cards["cards"][0];
        assert_eq!(card["key"], "orders#167");
        assert_eq!(
            card["fixPush"]["says"],
            "Fixes staged, waiting for you: Auto-push is off"
        );
        assert_eq!(
            card["fixPush"]["line"],
            json!({"text": "Fixes staged, waiting for you: Auto-push is off", "needs": true}),
            "the Push step's line says why nothing is pushed"
        );
        let text = s.prw(&["fixes-staged", "orders", "167"]);
        assert_eq!(
            text.code, 1,
            "a second word with nothing running is refused"
        );
        github(&s, &remote, &json!({}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(kept(&s, "orders#167")["state"], "staged");
        assert_eq!(remote.branch_head(&s), remote.head);
        assert_eq!(posted(&s), 0);

        let on = s.prw(&["switch", "orders#167", "auto_push", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        let check = s.prw(&["check", "--once"]);
        assert_eq!(check.code, 0, "{}", check.err);
        assert_eq!(remote.over_main(&s), (1, TITLE.to_string()));
        assert_eq!(remote.file(&s, "fix.txt"), "the fix");
        assert_eq!(kept(&s, "orders#167")["state"], "waits_for_approval");
        assert_eq!(posted(&s), 1);

        let pushed = remote.branch_head(&s);
        github(&s, &remote, &json!({"headRefOid": pushed}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        let line = s.prw(&["cards", "--json"]).json()["cards"][0]["fixPush"]["line"].clone();
        assert_eq!(line["sha"], pushed.as_str(), "{line}");
        assert_eq!(line["text"], format!("pushed {}", &pushed[..7]));
        assert_eq!(line["needs"], false);
        assert!(
            line["ids"].is_array() && line["others"].is_array(),
            "{line}"
        );

        assert!(checkout_dir(&s).exists());
        github(&s, &remote, &json!({"merged": true}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(kept(&s, "orders#167")["state"], "merged");
        assert!(
            !checkout_dir(&s).exists(),
            "the merged PR's worktree is removed"
        );
    }

    #[test]
    fn a_merged_prs_leftover_stashes_are_dropped_with_its_worktree_and_no_others() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        github(&s, &remote, &json!({}));
        send(&s, &[picture(&remote.head, &json!({}))]);
        assert_eq!(s.prw(&["checkout", "orders", "167"]).code, 0);
        let clone = s.state().join("checkouts").join(".repos").join("orders");
        let stash = |name: &str, message: &str| {
            let folder = checkout_dir(&s);
            std::fs::write(folder.join(name), "left\n").unwrap();
            git(
                &s,
                &folder,
                &["stash", "push", "--include-untracked", "-m", message],
            );
        };
        stash(
            "one.txt",
            "pr-watch: orders#16 leftovers 2026-11-06T09:00:00Z",
        );
        stash(
            "two.txt",
            "pr-watch: orders#167 leftovers 2026-11-06T10:00:00Z",
        );
        stash("three.txt", "my own idea");
        stash(
            "four.txt",
            "pr-watch: orders#167 leftovers 2026-11-06T11:00:00Z",
        );

        github(&s, &remote, &json!({"merged": true}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert!(!checkout_dir(&s).exists(), "the worktree is removed");
        let left = git(&s, &clone, &["stash", "list"]);
        assert_eq!(left.lines().count(), 2, "{left}");
        assert!(left.contains("orders#16 leftovers"), "{left}");
        assert!(left.contains("my own idea"), "{left}");
        assert!(!left.contains("orders#167"), "{left}");
    }

    #[test]
    fn a_worktree_with_a_live_session_is_kept_when_its_pr_is_merged() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        github(&s, &remote, &json!({}));
        send(&s, &[picture(&remote.head, &json!({}))]);
        assert_eq!(s.prw(&["checkout", "orders", "167"]).code, 0);
        assert!(checkout_dir(&s).exists());

        let mut conn = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
        let record = prw_sessions::record::Record {
            kind: prw_core::session::Kind::Fix,
            pr: "orders#167".into(),
            since: prw_types::clock::now(),
            folder: checkout_dir(&s).join("src").to_string_lossy().into_owned(),
            host: Some(sid.clone()),
            ..prw_sessions::record::Record::new(sid)
        };
        prw_sessions::record::Record::claim(&mut conn, &record, false).unwrap();

        github(&s, &remote, &json!({"merged": true}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert!(
            checkout_dir(&s).exists(),
            "the worktree is kept while a live session is in it"
        );

        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'ended' WHERE id = ?1",
                ["fix-orders-167"],
            )
        })
        .unwrap();
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert!(
            !checkout_dir(&s).exists(),
            "the worktree is removed once the session ends"
        );
    }

    #[test]
    fn a_worktree_is_kept_while_a_session_of_another_pr_works_in_it() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        github(&s, &remote, &json!({}));
        send(&s, &[picture(&remote.head, &json!({}))]);
        assert_eq!(s.prw(&["checkout", "orders", "167"]).code, 0);
        assert!(checkout_dir(&s).exists());

        let mut conn = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let sid: prw_types::SessionId = "fix-orders-168".parse().unwrap();
        let record = prw_sessions::record::Record {
            kind: prw_core::session::Kind::Fix,
            pr: "orders#168".into(),
            since: prw_types::clock::now(),
            folder: checkout_dir(&s).join("src").to_string_lossy().into_owned(),
            host: Some(sid.clone()),
            ..prw_sessions::record::Record::new(sid)
        };
        prw_sessions::record::Record::claim(&mut conn, &record, false).unwrap();

        github(&s, &remote, &json!({"merged": true}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert!(
            checkout_dir(&s).exists(),
            "the worktree is kept while a live session of another PR works in it"
        );

        let elsewhere = s.home().join("elsewhere").to_string_lossy().into_owned();
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET folder = ?1 WHERE id = ?2",
                [elsewhere.as_str(), "fix-orders-168"],
            )
        })
        .unwrap();
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert!(
            !checkout_dir(&s).exists(),
            "the worktree is removed once the other session moves elsewhere"
        );
    }
}

mod push_moved_mergeable {
    use prw_pr::engine::{Ctx, PR};
    use prw_pr::picture::Picture;
    use prw_reviews::Standing;
    use prw_store::registry::Registry;
    use prw_store::{keep, store};
    use prw_types::statedir::StateDir;
    use testkit::Sandbox;

    use crate::common::PRW;

    const KEY: &str = "orders#196";

    fn mergeable_after_push(level: bool) -> String {
        let s = Sandbox::new(PRW);
        let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
        let before = Picture {
            head: "aaaa111".parse().ok(),
            main_diff: prw_pr::picture::MainDiff {
                conflicts: true,
                ..Default::default()
            },
            merge_state: "DIRTY".into(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, KEY, 0, &serde_json::to_string(&before).unwrap())
            .unwrap();
        let reg = Registry::default();
        let state_dir = StateDir::new(s.state());
        let settings = prw_core::config::Settings::of(&state_dir);
        let mut ctx = Ctx::new(&mut conn, &reg, &state_dir, &settings);
        ctx.now = 0;
        ctx.auto_work.fix = true;
        ctx.auto_work.push = true;
        let new_head = "bbbb222".parse().unwrap();
        Picture::moved(&mut ctx, KEY, &new_head, level).unwrap();
        let kept = keep::Keep::on(&conn).picture(PR, KEY).unwrap().unwrap();
        let after: Picture = serde_json::from_str(&kept).unwrap();
        assert_eq!(after.head, Some(new_head));
        Standing(&after).lines()
    }

    #[test]
    fn a_rebases_push_leaves_mergeable_unknown() {
        assert!(mergeable_after_push(true).starts_with("mergeable: unknown\n"));
    }

    #[test]
    fn a_push_that_is_no_rebase_keeps_the_conflict_the_check_read() {
        assert!(mergeable_after_push(false).starts_with("mergeable: conflicts with its base\n"));
    }
}
