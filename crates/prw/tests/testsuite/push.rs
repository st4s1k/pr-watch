mod pushes {
    //! The pushes of prw: rebases, fix pushes and their sessions, team comments and wait marks, the conflict replay.
    //! Settled by running prw with real git on a temp remote and the fake gh. A test that fails is ignored and names the
    //! item that un-ignores it.

    mod comments {
        //! Parity check, part 2 (dev/specs/rust-parity.md): the team comments and the wait marks of the pushes group, settled
        //! by running prw with the fake gh (and the fake Jira for the story).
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

        /// The thread as GitHub answers the query: all its comments, and its `last` three.
        fn thread(id: &str, resolved: bool, comments: Vec<Value>) -> Value {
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

        /// GitHub's world: PR 167 of yours at `head` with these review threads.
        fn github(w: &World, head: &str, threads: Vec<Value>) {
            let fields = json!({"headRefOid": head, "reviewThreads": {"nodes": threads}});
            open_prs(&w.s, &[(167, node(167, "me", TITLE, fields))]);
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
            github(&w, "h167", vec![thread("t-1", false, says)]);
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
            let open = thread("t-1", false, vec![comment(1, "ann", "why?")]);
            let done = thread("t-2", true, vec![comment(2, "bob", "and this?")]);
            github(&w, "h167", vec![open, done]);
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
                .map(|(n, id)| thread(id, false, vec![comment(n as u32 + 1, "ann", "why?")]))
                .collect();
            github(&w, &remote.head, threads);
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

        /// Merge on, so the card's merge line says why a PR is held.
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
            github(&w, "h167", vec![]);
            check(&w);
            let server = Server::start(&w.s, &[]);
            set_mark(&w, "you");
            assert_eq!(card(&server, 167)["merge"]["text"], "held: your go");
            // the login of the config, the GitHub name the card read (Name of me), and its first word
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
            github(&w, "h167", vec![]);
            check(&w);
            set_mark(&w, "Lena");
            let merged = json!({"merged": true, "closed": true});
            open_prs(&w.s, &[(167, node(167, "me", TITLE, merged))]);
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
        //! Parity check, part 2 (dev/specs/rust-parity.md): the fix pushes and the fix sessions of the pushes group, settled by
        //! running prw with real git on a temp remote, the fake gh and the fake claude.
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

        /// A world with PR 167 in Fixing (the picture's findings), a plan session of ORD-5 running, and a fix staged.
        fn staged_world() -> (World, Remote) {
            let w = World::new(CONFIG);
            common::auto_on(&w.s, "orders#167");
            let remote = remote(&w.s);
            send(
                &w.s,
                vec![picture(&remote.head, json!({"ticket": "ORD-5"}))],
            );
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
            assert!(heard.contains("posted your replies"), "{heard:?}");
            assert!(
                heard.contains("keep open, with a reply saying why"),
                "{heard:?}"
            );
            assert!(heard.contains("prw threads orders 167"), "{heard:?}");
            let resolved =
                w.s.gh_calls()
                    .iter()
                    .any(|call| call.join(" ").contains("resolveReviewThread"));
            assert!(!resolved, "prw itself resolves no thread");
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

        fn review_ends(w: &World, remote: &Remote, file: &str, findings: Value) {
            let written =
                json!({"head": remote.head, "summary": "fine", "findings": findings, "fixed": []});
            std::fs::write(file, written.to_string()).unwrap();
            let end = as_review(w, &["review", "self-end", "orders", "167", "--file", file]);
            assert_eq!(end.code, 0, "{}", end.err);
        }

        fn review_reads(w: &World, remote: &Remote, findings: Value) -> String {
            let (told, file) = review_starts(w, remote);
            review_ends(w, remote, &file, findings);
            told
        }

        #[test]
        fn staged_fixes_wait_for_the_private_review_to_read_them() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            let told = review_reads(&w, &remote, json!([]));
            assert!(told.contains("+the fix"), "{told}");

            // it read them: the next check pushes, with the lease
            at(&w, T1, &["check", "--once"]);
            assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
            assert_ne!(remote.branch_head(&w.s), remote.head);
        }

        fn note_of(w: &World, name: &str) -> Option<String> {
            let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
            db.query_row("SELECT value FROM serve WHERE name = ?1", [name], |row| {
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
            review_reads(&w, &remote, json!([]));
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
            review_reads(&w, &remote, json!([]));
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
            let told = review_reads(&w, &remote, json!([]));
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
            review_reads(&w, &remote, json!([]));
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
            review_reads(&w, &remote, json!([]));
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
            review_reads(&w, &remote, json!([again]));
            let new = pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "pushed");
            assert_eq!(private_head(&w), Some(new), "the head itself is reviewed");
        }

        #[test]
        fn a_new_finding_from_the_first_read_is_open_on_the_new_head() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, json!([new_finding()]));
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
            review_reads(&w, &remote, json!([]));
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
            review_reads(&w, &remote, json!([]));
            assert!(tree_note(&w).is_some(), "the read noted the tree");
            pushed_at(&w, &remote, T1);
            assert_eq!(item_state(&w, "f1"), "done");
            assert_eq!(item_state(&w, "c1"), "pushed");
            at(&w, T2, &["check", "--once"]);
            assert_eq!(pass_state(&w), "ended", "no second pass for the same tree");
        }

        #[test]
        fn a_lost_lease_marks_nothing_and_drops_the_note() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, json!([]));
            assert!(tree_note(&w).is_some(), "the read is noted");
            let theirs = remote.teammate_pushes(&w.s);
            at(&w, T1, &["check", "--once"]);
            assert_eq!(remote.branch_head(&w.s), theirs, "nothing was pushed");
            assert_eq!(tree_note(&w), None);
            assert_ne!(private_head(&w), Some(theirs));
            assert_eq!(item_state(&w, "f1"), "open");
        }

        #[test]
        fn a_push_that_failed_keeps_the_note_and_the_next_try_marks_the_head() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, json!([]));
            let away = remote.dir.with_extension("away");
            std::fs::rename(&remote.dir, &away).unwrap();
            at(&w, T1, &["check", "--once"]);
            assert!(tree_note(&w).is_some(), "kept for the next try");
            assert_eq!(item_state(&w, "f1"), "staged");
            std::fs::rename(&away, &remote.dir).unwrap();
            let new = pushed_at(&w, &remote, T2);
            assert_eq!(item_state(&w, "f1"), "done");
            assert_eq!(private_head(&w), Some(new));
        }

        #[test]
        fn a_second_push_after_the_push_moves_each_finding_once() {
            let (w, remote, _) = staged_for_the_review("fix.txt", "the fix\n");
            review_reads(&w, &remote, json!([]));
            let new = pushed_at(&w, &remote, T1);
            at(&w, T2, &["check", "--once"]);
            let server = Server::start(&w.s, &[("PRW_NOW", T2)]);
            let body = json!({"action": "pr-push", "repo": "orders", "pr": 167});
            let again = server.api("POST", "/api/action", &body).json();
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
            review_reads(&w, &remote, json!([]));
            at(&w, T1, &["check", "--once"]);
            assert_eq!(remote.branch_head(&w.s), remote.head, "held for your press");
            let server = Server::start(&w.s, &[("PRW_NOW", T1)]);
            let body = json!({"action": "pr-push", "repo": "orders", "pr": 167});
            assert_eq!(server.api("POST", "/api/action", &body).json()["ok"], true);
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

        /// GitHub's world: PR 167 of yours with a teammate's comment (`ann`, t-1) and a finding of yours.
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
            let prs = [(167, node(167, "me", TITLE, fields))];
            w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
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
                let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": what,
            "session": fix_id(), "name": fix_id()});
                server.api("POST", "/api/action", &body).json()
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
            assert!(w.session(id).is_some(), "{id} runs");
            assert_eq!(w.s.prw(&["send", id, "quit"]).code, 0);
            assert!(wait(|| w.session(id).is_none()), "{id} ended");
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

            // it ends with work waiting: started once more
            end(&w);
            at(&w, T10, &["check", "--once"]);
            assert!(w.session(fix_id()).is_some(), "started again, once");

            // that one ends too: nothing starts by itself a third time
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
            // the PR's own fix session starts at that check, and it is the one that hears the finding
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

            // later: the conflict session hears nothing, and no fix session starts beside it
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

            end_of(&w, conflict_id());
            at(&w, T10, &["check", "--once"]);
            assert!(
                wait(|| w.session(fix_id()).is_some()),
                "the fix session started once the conflict session ended"
            );
        }

        /// The state of item `id` of PR 167.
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
            // the finding is all that is left: GitHub has no finding and no comment that waits
            let only =
                json!({"ticket": "ORD-5", "findings": 0, "threads": [], "teammate_comments": 0});
            send(&w.s, vec![picture(&remote.head, only)]);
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

            // each refusal on the way names the word
            let disputed =
                w.s.prw(&["settled", "orders", "167", "f1", "no-change", "It is in."]);
            assert_ne!(disputed.code, 0);
            assert!(
                disputed.err.contains("prw settled <id> fixed"),
                "{}",
                disputed.err
            );
            let nothing = w.s.prw(&["fixes-staged", "orders", "167"]);
            assert_ne!(nothing.code, 0);
            assert!(
                nothing.err.contains("prw settled <id> fixed"),
                "{}",
                nothing.err
            );
            // a change that is not staged is no fix in the head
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
        fn prw_open_lists_only_the_comments_that_wait_for_an_answer() {
            let w = World::new(CONFIG);
            let remote = remote(&w.s);
            let threads = json!([
                {"id": "t-1", "by": "ann", "name": "Ann", "path": "b.txt", "line": 1, "body": "why?", "answered": true},
                {"id": "t-2", "by": "bob", "name": "Bob", "path": "b.txt", "line": 2, "body": "and this?"},
            ]);
            send(
                &w.s,
                vec![picture(&remote.head, json!({"threads": threads}))],
            );
            let open = w.s.prw(&["open", "orders", "167"]);
            assert_eq!(open.code, 0, "{}", open.err);
            assert!(open.out.contains("t-2 comment by Bob"), "{}", open.out);
            assert!(!open.out.contains("t-1"), "{}", open.out);
        }
    }
    mod rebase {
        //! Parity check, part 2 (dev/specs/rust-parity.md): the rebase lines of the pushes group, settled by running prw with
        //! real git on a temp remote. A test that fails is ignored and names the item that un-ignores it.
        use crate::common;

        use std::path::Path;
        use std::time::Duration;

        use common::ghworld::{answer, mine, open_prs, open_prs_with};
        use common::gitworld::{git, kept, remote, Remote, BRANCH};
        use common::server::Server;
        use common::{wait, World, PRW};
        use serde_json::{json, Value};
        use testkit::Sandbox;

        const OFF: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
        const ON: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
        const SERVING: &str = r#"{"me": "me", "check_interval": 60, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
        const OTHER: &str = "feature/z-169";

        fn check(s: &Sandbox) {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }

        /// A second branch of the teammate, off main as it is now (one commit adding e.txt); its head.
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

        /// Two PRs of yours behind main (167 and 169, built on main), main moved once.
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
                vec![answer(
                    &["api", "repos/acme/orders/branches/main"],
                    &[],
                    "mainsha1234\n".into(),
                )],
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

            // the cards carry what the page's "Rebase all behind (2)" button is built from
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
            let asked = server.api(
                "POST",
                "/api/action",
                &json!({"action": "rebase-now", "prs": ["orders#167", "orders#169"], "ask": true}),
            );
            assert_eq!(
                asked.json()["prs"].as_array().map(Vec::len),
                Some(2),
                "{}",
                asked.body
            );

            // the press: one answer, both branches rebased and pushed
            let go = server.api(
                "POST",
                "/api/action",
                &json!({"action": "rebase-now", "prs": ["orders#167", "orders#169"]}),
            );
            assert_eq!(go.code, 200, "{}", go.body);
            let said = go.json()["message"].as_str().unwrap().to_string();
            assert!(
                said.contains("orders #167") && said.contains("orders #169"),
                "{said}"
            );
            assert_ne!(remote.branch_head(&s), remote.head);
            assert_ne!(remote.head_of(&s, OTHER), other);
            assert_eq!(remote.commits_over(&s, "main", OTHER), 1);
            assert_eq!(kept(&s, "orders#169")["state"], "in_review");
            // each PR's own worktree sits at the pushed head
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
            // the page draws `pr.rebase.state === "rebased"` with its text and time under the card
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
            std::thread::sleep(Duration::from_secs(2));
            let heard = std::fs::read_to_string(w.log("plan")).unwrap_or_default();
            assert!(
                heard.to_lowercase().contains("rebase"),
                "the plan session of ORD-5 heard: {heard:?}"
            );
        }

        /// A `git` first on the PATH that logs the start and end of each `git rebase` and holds it for one second.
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

        fn most_at_once(trace: &Path) -> i32 {
            let (mut open, mut most) = (0, 0);
            for line in std::fs::read_to_string(trace).unwrap_or_default().lines() {
                open += if line == "start" { 1 } else { -1 };
                most = most.max(open);
            }
            most
        }

        #[test]
        fn a_rebase_now_press_waits_while_the_watchers_rebase_runs() {
            let s = Sandbox::new(PRW);
            s.config(SERVING);
            let (remote, other) = two_behind(&s);
            // first check records both PRs as behind main, so the watcher's first check rebases 167 at once
            check(&s);
            let trace = slow_rebase(&s);
            let server = Server::start(&s, &[]);
            // the watcher's first check rebases 167 (it sleeps in git); the press for 169 comes while that runs
            assert!(wait(|| trace.exists()), "the watcher's rebase started");
            let go = server.api(
                "POST",
                "/api/action",
                &json!({"action": "rebase-now", "prs": ["orders#169"]}),
            );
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
        //! Parity check, part 2 (dev/specs/rust-parity.md): the conflict replay, the failing-check pass of others' PRs and the
        //! session's grants of the pushes group, settled by running prw.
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
            // a second PR adds the same b.txt as the first, cut from main before main changes it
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

            // the first conflict is solved by the session's words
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

            // the same conflict on the other PR: the resolution seen before is replayed, no session is asked
            open_prs(s, &[mine(169, (&other, OTHER, "main"), "conflict")]);
            assert_eq!(s.prw(&["check", "--once"]).code, 0);
            assert_eq!(s.prw(&["check", "--once"]).code, 0);
            assert_eq!(
                remote.file_of(s, OTHER, "b.txt"),
                "both",
                "the branch was pushed with the replayed resolution; its state is {}",
                kept(s, "orders#169")["state"]
            );
            assert_eq!(kept(s, "orders#169")["state"], "in_review");
        }

        #[test]
        fn a_failing_required_check_of_anothers_pr_gets_an_investigation_pass() {
            let w = World::new(REVIEWING);
            let mut pr = node(201, "ann", "Fix a thing", json!({}));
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

        /// The guard as the launch's settings name it, called with a Jira comment on `key`: its exit code.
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
        "tool_input": {"command": format!("prw jira comment {key} note.md")}});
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

            // it ends, and the next check removes its keys
            w.s.prw(&["send", &id, "quit"]);
            assert!(common::wait(|| w.session(&id).is_none()), "it ended");
            tickets_check(&w, "2026-11-02T09:05:00Z");
            let starts = std::fs::read_to_string(w.log("build-args"))
                .unwrap()
                .lines()
                .count();

            // told the merge, it goes on, and writes on its story before any check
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
    //! What prw does to a PR, part 1 end to end: the git adapter and Pushing. `prw` runs as a program in the testkit's
    //! sandbox with real git on a temp bare remote and the fake gh. One scenario: the PR's worktree, Auto-push off keeps
    //! the fixes staged, on pushes them at the next check, a word that has no fix job is refused, and a merged PR's
    //! worktree is gone at the next check.
    use crate::common;

    use common::ghworld::{answer, node, thread_quiet, world_for};
    use common::gitworld::{git, kept, picture, remote, send, stage, Remote, BRANCH, TITLE};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    /// GitHub's world: PR 167 as `extra` changes it, and the thread reply's answer.
    fn github(s: &Sandbox, remote: &Remote, extra: Value) {
        let mut fields = json!({"headRefOid": remote.head, "headRefName": BRANCH});
        for (name, value) in extra.as_object().expect("extra") {
            fields[name] = value.clone();
        }
        let pr = node(167, "me", TITLE, fields);
        s.world(
        &json!({"answers": [
            thread_quiet(),
            answer(&["api", "graphql"], &["addPullRequestReviewThreadReply"], "{}".into()),
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, pr)]).to_string()),
        ]})
        .to_string(),
    );
    }

    fn checkout_dir(s: &Sandbox) -> std::path::PathBuf {
        s.state().join("checkouts").join("orders-167")
    }

    fn posted(s: &Sandbox) -> usize {
        s.gh_calls()
            .iter()
            .filter(|call| call.join(" ").contains("addPullRequestReviewThreadReply"))
            .count()
    }

    #[test]
    fn what_prw_does_to_a_pr_part_one() {
        let s = Sandbox::new(PRW);
        common::auto_on(&s, "orders#167");
        s.config(CONFIG);
        let remote = remote(&s);
        github(&s, &remote, json!({}));

        // a PR prw knows nothing of has no worktree and no fix to stage
        let none = s.prw(&["checkout", "orders", "167"]);
        assert_eq!(
            (none.code, none.err.lines().count()),
            (1, 1),
            "{}",
            none.err
        );
        assert_eq!(s.prw(&["fixes-staged", "orders", "167"]).code, 1);

        // a word of the fix job with no fix job running is refused with one line, and nothing is staged
        send(
            &s,
            vec![picture(
                &remote.head,
                json!({"findings": 0, "teammate_comments": 0}),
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

        // the PR gets findings: Fixing. Its worktree is the one place the fix is made, at the head that was read.
        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(kept(&s, "orders#167")["state"], "fixing");
        let run = s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.trim(), checkout_dir(&s).to_str().unwrap());
        assert_eq!(
            git(&s, &checkout_dir(&s), &["rev-parse", "HEAD"]),
            remote.head
        );

        // Auto-push off for this PR: the fixes stay staged and say so, nothing is pushed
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
        // a check with Auto-push off pushes nothing either
        github(&s, &remote, json!({}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(kept(&s, "orders#167")["state"], "staged");
        assert_eq!(remote.branch_head(&s), remote.head);
        assert_eq!(posted(&s), 0);

        // switched on, the next check pushes the staged fix in the PR's one commit, then posts the reply
        let on = s.prw(&["switch", "orders#167", "auto_push", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        let check = s.prw(&["check", "--once"]);
        assert_eq!(check.code, 0, "{}", check.err);
        assert_eq!(remote.over_main(&s), (1, TITLE.to_string()));
        assert_eq!(remote.file(&s, "fix.txt"), "the fix");
        assert_eq!(kept(&s, "orders#167")["state"], "in_review");
        assert_eq!(posted(&s), 1);

        // the push is the Push step's line once GitHub shows the new head: its sha, the items it fixed and nothing held
        let pushed = remote.branch_head(&s);
        github(&s, &remote, json!({"headRefOid": pushed}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        let line = s.prw(&["cards", "--json"]).json()["cards"][0]["fixPush"]["line"].clone();
        assert_eq!(line["sha"], pushed.as_str(), "{line}");
        assert_eq!(line["text"], format!("pushed {}", &pushed[..7]));
        assert_eq!(line["needs"], false);
        assert!(
            line["ids"].is_array() && line["others"].is_array(),
            "{line}"
        );

        // merged: the worktree is gone at the next check
        assert!(checkout_dir(&s).exists());
        github(&s, &remote, json!({"merged": true}));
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
        github(&s, &remote, json!({}));
        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(s.prw(&["checkout", "orders", "167"]).code, 0);
        let clone = s.state().join("checkouts").join(".repos").join("orders");
        // what Throw away saves, of this PR, of PR 16 (its number starts the same) and one of the maintainer's own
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

        github(&s, &remote, json!({"merged": true}));
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert!(!checkout_dir(&s).exists(), "the worktree is removed");
        let left = git(&s, &clone, &["stash", "list"]);
        assert_eq!(left.lines().count(), 2, "{left}");
        assert!(left.contains("orders#16 leftovers"), "{left}");
        assert!(left.contains("my own idea"), "{left}");
        assert!(!left.contains("orders#167"), "{left}");
    }
}

mod push_local {
    //! Your own checkout of a repo (the repo's `folder`) and PR Watch's push of a PR's branch, end to end with real git on a
    //! temp remote: a clean local branch at the pushed-over head follows the push; commits not on GitHub or uncommitted
    //! changes in your checkout hold the push, the card says why, and the push goes at the next check once they are gone.
    use crate::common;

    use common::ghworld::{mine, open_prs_with};
    use common::gitworld::{git, kept, picture, remote, send, stage, Remote, BRANCH};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    /// The sandbox with the remote, your clone of it with the PR's branch checked out, PR 167 fixing and a fix staged.
    fn world() -> (Sandbox, Remote, std::path::PathBuf) {
        let s = Sandbox::new(PRW);
        let remote = remote(&s);
        let yours = s.home().join("mine");
        git(
            &s,
            &s.home(),
            &[
                "clone",
                "-q",
                remote.dir.to_str().unwrap(),
                yours.to_str().unwrap(),
            ],
        );
        git(&s, &yours, &["checkout", "-q", BRANCH]);
        s.config(
        &json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "folder": yours}]})
            .to_string(),
    );
        open_prs_with(
            &s,
            &[mine(167, (&remote.head, BRANCH, "main"), "clean")],
            vec![],
        );
        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(kept(&s, "orders#167")["state"], "fixing");
        stage(&s, "fix.txt", "the fix\n");
        (s, remote, yours)
    }

    #[test]
    fn a_clean_local_branch_at_the_old_head_follows_the_push() {
        let (s, remote, yours) = world();
        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "pushed");
        let pushed = remote.branch_head(&s);
        assert_ne!(pushed, remote.head);
        assert_eq!(
            git(&s, &yours, &["rev-parse", "HEAD"]),
            pushed,
            "your branch moved"
        );
        assert_eq!(
            git(&s, &yours, &["status", "--porcelain"]),
            "",
            "and nothing of yours was touched"
        );
    }

    #[test]
    fn a_local_branch_that_is_not_at_the_old_head_is_left_alone_after_the_push() {
        let (s, remote, yours) = world();
        // behind the head the push read, on GitHub already: nothing holds the push, and nothing of yours is moved
        git(&s, &yours, &["reset", "-q", "--hard", "HEAD~1"]);
        let older = git(&s, &yours, &["rev-parse", "HEAD"]);
        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "pushed");
        assert_ne!(remote.branch_head(&s), remote.head);
        assert_eq!(git(&s, &yours, &["rev-parse", "HEAD"]), older);
    }

    #[test]
    fn a_local_branch_at_the_head_a_rebase_started_from_does_not_hold_the_rebased_push() {
        let (s, remote, yours) = world();
        // the rebase is made in the PR's worktree; your own clone stays at origin's head
        remote.main_moves(&s, "c.txt", "from main\n");
        let folder = s.prw(&["checkout", "orders", "167"]).out.trim().to_string();
        let folder = std::path::Path::new(&folder);
        git(&s, folder, &["stash", "-q"]);
        git(&s, folder, &["fetch", "-q", "origin", "main"]);
        git(&s, folder, &["rebase", "-q", "origin/main"]);
        git(&s, folder, &["stash", "pop", "-q", "--index"]);
        assert_eq!(git(&s, &yours, &["rev-parse", "HEAD"]), remote.head);

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "pushed", "{}", run.out);
        assert_ne!(remote.branch_head(&s), remote.head);
    }

    #[test]
    fn commits_not_on_github_hold_the_push_and_it_goes_once_they_are_gone() {
        let (s, remote, yours) = world();
        git(
            &s,
            &yours,
            &["commit", "-q", "--allow-empty", "-m", "my work"],
        );

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "held");
        assert_eq!(remote.branch_head(&s), remote.head);
        assert_eq!(kept(&s, "orders#167")["state"], "pushing");
        let says = s.prw(&["cards", "--json"]).json()["cards"][0]["fixPush"]["says"].clone();
        assert!(
            says.as_str()
                .unwrap_or_default()
                .contains("commits not on GitHub"),
            "the card says why: {says}"
        );

        // a check while it is still so pushes nothing
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(remote.branch_head(&s), remote.head);

        // your commit gone, the next check pushes
        git(
            &s,
            &yours,
            &["reset", "-q", "--hard", &format!("origin/{BRANCH}")],
        );
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_ne!(remote.branch_head(&s), remote.head, "pushed at the check");
    }

    #[test]
    fn uncommitted_changes_in_your_checkout_of_the_branch_hold_the_push() {
        let (s, remote, yours) = world();
        std::fs::write(yours.join("b.txt"), "changed by hand\n").unwrap();

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "held");
        assert_eq!(remote.branch_head(&s), remote.head);
        let says = s.prw(&["cards", "--json"]).json()["cards"][0]["fixPush"]["says"].clone();
        assert!(
            says.as_str()
                .unwrap_or_default()
                .contains("uncommitted changes"),
            "{says}"
        );
    }
}

mod push_moved_mergeable {
    //! A rebase's push ends the conflict GitHub reported for the old head: the kept picture says so, and a review pass is
    //! told "mergeable: unknown" until the next check reads GitHub. Any other push leaves what the last check read.
    use prw_core::statedir::StateDir;
    use prw_core::table::Registry;
    use prw_core::{keep, store};
    use prw_pr::engine::{Ctx, PR};
    use prw_pr::picture::Picture;
    use prw_reviews::Standing;
    use testkit::Sandbox;

    use crate::common::PRW;

    const KEY: &str = "orders#196";

    /// The `mergeable:` line of a PR that GitHub read in conflict at head `old`, after PR Watch pushed head `new`.
    fn mergeable_after_push(level: bool) -> String {
        let s = Sandbox::new(PRW);
        let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
        let before = Picture {
            head: "old".into(),
            conflicts: true,
            merge_state: "DIRTY".into(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, KEY, 0, &serde_json::to_string(&before).unwrap())
            .unwrap();
        let reg = Registry::default();
        let state_dir = StateDir::new(s.state());
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 0,
            auto_fix: true,
            auto_push: true,
            auto_merge: false,
        };
        Picture::moved(&mut ctx, KEY, "new", level).unwrap();
        let kept = keep::Keep::on(&conn).picture(PR, KEY).unwrap().unwrap();
        let after: Picture = serde_json::from_str(&kept).unwrap();
        assert_eq!(after.head, "new");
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

mod push_refused {
    //! A push GitHub refuses stops at once and the PR is your call with git's text; a push that fails on the network is
    //! tried again at the next check. `prw` as a program with real git on a temp remote whose hook refuses, and the fake gh.
    use crate::common;

    use crate::fix::pr_fix::{github, prw, CONFIG, T0, T10};
    use common::gitworld::{git, kept, remote, stage};
    use common::World;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    const REFUSAL: &str = "refusing to allow an OAuth App to create or update workflow `.github/workflows/ci.yml` without `workflow` scope";

    fn refuse_pushes(remote: &std::path::Path) {
        let hook = remote.join("hooks").join("pre-receive");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(
            &hook,
            format!("#!/bin/sh\necho 'remote: error: {REFUSAL}' >&2\nexit 1\n"),
        )
        .unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn staged_rows(w: &World) -> i64 {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT COUNT(*) FROM staged WHERE key = 'orders#167'",
            [],
            |row| row.get(0),
        )
        .unwrap()
    }

    fn replies_posted(w: &World) -> usize {
        w.s.gh_calls()
            .iter()
            .filter(|call| call.join(" ").contains("addPullRequestReviewThreadReply"))
            .count()
    }

    fn write_reply(w: &World) {
        let said = w.s.prw(&["reply", "orders", "167", "t-1", "Fixed."]);
        assert_eq!(said.code, 0, "{}", said.err);
    }

    #[test]
    fn a_push_github_refuses_stops_at_once_keeps_the_staged_row_and_is_your_call_with_the_whole_line(
    ) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        refuse_pushes(&remote.dir);
        write_reply(&w);
        stage(&w.s, "fix.txt", "the fix\n");

        let run = prw(&w, T10, &["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "push_refused");
        assert_eq!(replies_posted(&w), 0, "no reply of a fix that is not up");

        let pr = kept(&w.s, "orders#167");
        assert_eq!(pr["state"], "your_call");
        let why = pr["why"].as_str().unwrap();
        assert!(
            why.contains("[remote rejected]") && why.contains(REFUSAL),
            "{why}"
        );
        assert!(!why.contains('\n'), "{why}");
        assert_eq!(staged_rows(&w), 1, "the staged row stays");
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing went up");

        // no later check tries again
        assert_eq!(prw(&w, T10, &["check", "--once"]).code, 0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
    }

    #[test]
    fn a_push_that_fails_on_the_network_stays_pushing_and_goes_up_at_the_next_check() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        write_reply(&w);
        let folder = stage(&w.s, "fix.txt", "the fix\n");
        git(
            &w.s,
            &folder,
            &[
                "config",
                "remote.origin.pushurl",
                "http://127.0.0.1:1/acme/orders.git",
            ],
        );
        git(
            &w.s,
            &folder,
            &[
                "config",
                "remote.origin.url",
                "http://127.0.0.1:1/acme/orders.git",
            ],
        );

        let run = prw(&w, T10, &["fixes-staged", "orders", "167", "--json"]);
        assert_ne!(run.code, 0, "the push failed");
        assert_eq!(replies_posted(&w), 0, "no reply of a fix that is not up");
        assert_eq!(kept(&w.s, "orders#167")["state"], "pushing");

        git(
            &w.s,
            &folder,
            &["config", "remote.origin.url", remote.dir.to_str().unwrap()],
        );
        git(
            &w.s,
            &folder,
            &["config", "--unset", "remote.origin.pushurl"],
        );
        assert_eq!(prw(&w, T10, &["check", "--once"]).code, 0);
        assert_ne!(
            remote.branch_head(&w.s),
            remote.head,
            "the next check pushed"
        );
        assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
    }
}

mod act_push_lease {
    //! The act of a git push with a lease, on its own: `prw` run as a program with real git on a temp bare remote. The
    //! staged fix is folded into the PR's one commit and pushed with --force-with-lease on the head its owner read; a
    //! teammate's push first refuses it, and the remote stays as it was.
    use crate::common;

    use common::ghworld::{answer, thread_quiet};
    use common::gitworld::{git, kept, picture, remote, send, stage, BRANCH, TITLE};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn refs(s: &Sandbox, dir: &std::path::Path) -> String {
        git(
            s,
            dir,
            &["for-each-ref", "--format=%(refname) %(objectname)"],
        )
    }

    #[test]
    fn a_staged_fix_is_pushed_with_a_lease_on_the_head_its_owner_read() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(kept(&s, "orders#167")["state"], "fixing");
        stage(&s, "fix.txt", "the fix\n");

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "pushed");

        // one commit over main, its message kept, the fix in it, and it is not the head that was read
        assert_ne!(remote.branch_head(&s), remote.head);
        assert_eq!(remote.over_main(&s), (1, TITLE.to_string()));
        assert_eq!(remote.file(&s, "fix.txt"), "the fix");
        assert_eq!(remote.file(&s, "b.txt"), "the thing");
        assert_eq!(kept(&s, "orders#167")["state"], "in_review");
    }

    /// The PR's two patches on origin (a teammate's push), its worktree on them, and main moved on.
    fn two_patches_and_main_moved(
        s: &Sandbox,
    ) -> (common::gitworld::Remote, String, std::path::PathBuf) {
        let remote = remote(s);
        send(s, vec![picture(&remote.head, json!({}))]);
        let theirs = remote.teammate_pushes(s);
        send(s, vec![picture(&theirs, json!({}))]);
        let folder = stage(s, "pre.txt", "x\n");
        git(s, &folder, &["reset", "-q", "--hard", "HEAD"]);
        remote.main_moves(s, "c.txt", "from main\n");
        (remote, theirs, folder)
    }

    #[test]
    fn a_staged_fix_on_a_branch_rebased_from_origin_is_pushed_with_a_lease_on_origins_head() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let (remote, theirs, folder) = two_patches_and_main_moved(&s);
        git(&s, &folder, &["fetch", "-q", "origin", "main"]);
        git(&s, &folder, &["rebase", "-q", "origin/main"]);
        std::fs::write(folder.join("fix.txt"), "the fix\n").unwrap();
        git(&s, &folder, &["add", "fix.txt"]);

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "pushed");
        assert_ne!(remote.branch_head(&s), theirs);
        assert_eq!(
            remote.branch_head(&s),
            git(&s, &folder, &["rev-parse", "HEAD"])
        );
        assert_eq!(remote.commits_over(&s, "main", BRANCH), 2);
        assert_eq!(remote.file(&s, "fix.txt"), "the fix");
        assert_eq!(remote.file(&s, "c.txt"), "from main");
    }

    #[test]
    fn a_rebased_branch_is_not_pushed_over_a_teammates_push_made_after_its_head_was_read() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let (remote, _, folder) = two_patches_and_main_moved(&s);
        git(&s, &folder, &["fetch", "-q", "origin", "main"]);
        git(&s, &folder, &["rebase", "-q", "origin/main"]);
        std::fs::write(folder.join("fix.txt"), "the fix\n").unwrap();
        git(&s, &folder, &["add", "fix.txt"]);
        std::fs::write(remote.teammate.join("later.txt"), "later\n").unwrap();
        git(&s, &remote.teammate, &["add", "later.txt"]);
        git(
            &s,
            &remote.teammate,
            &["commit", "-q", "-m", "a later push"],
        );
        git(&s, &remote.teammate, &["push", "-q", "origin", BRANCH]);
        let later = remote.branch_head(&s);

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "lease_lost");
        assert_eq!(remote.branch_head(&s), later, "the teammate's push is kept");
    }

    #[test]
    fn a_branch_that_swapped_a_patch_for_another_on_the_new_base_is_diverged() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let (remote, theirs, folder) = two_patches_and_main_moved(&s);
        git(&s, &folder, &["fetch", "-q", "origin", "main"]);
        git(&s, &folder, &["reset", "-q", "--hard", "origin/main"]);
        for name in ["one.txt", "two.txt"] {
            std::fs::write(folder.join(name), "other\n").unwrap();
            git(&s, &folder, &["add", name]);
            git(&s, &folder, &["commit", "-q", "-m", name]);
        }
        std::fs::write(folder.join("fix.txt"), "the fix\n").unwrap();
        git(&s, &folder, &["add", "fix.txt"]);

        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_ne!(run.code, 0, "{}", run.out);
        assert!(
            run.err.contains("your branch and origin have diverged"),
            "{}",
            run.err
        );
        assert_eq!(remote.branch_head(&s), theirs);
    }

    #[test]
    fn a_branch_with_a_patch_origin_lacks_is_still_diverged() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let (remote, theirs, folder) = two_patches_and_main_moved(&s);
        std::fs::write(folder.join("own.txt"), "mine only\n").unwrap();
        git(&s, &folder, &["add", "own.txt"]);
        git(&s, &folder, &["commit", "-q", "-m", "a patch origin lacks"]);
        std::fs::write(folder.join("fix.txt"), "the fix\n").unwrap();
        git(&s, &folder, &["add", "fix.txt"]);

        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_ne!(run.code, 0, "{}", run.out);
        assert!(
            run.err.contains("your branch and origin have diverged"),
            "{}",
            run.err
        );
        assert_eq!(remote.branch_head(&s), theirs);
    }

    #[test]
    fn a_teammates_push_first_refuses_the_lease_and_nothing_else_is_pushed() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        stage(&s, "fix.txt", "the fix\n");
        let theirs = remote.teammate_pushes(&s);
        let before = refs(&s, &remote.dir);

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "lease_lost");

        assert_eq!(
            remote.branch_head(&s),
            theirs,
            "the teammate's commit is still the head"
        );
        assert_eq!(refs(&s, &remote.dir), before, "nothing else was pushed");
        assert_eq!(remote.over_main(&s).0, 2);
        assert_eq!(kept(&s, "orders#167")["state"], "in_review");
        let none = git(&s, &remote.dir, &["ls-tree", "--name-only", &theirs]);
        assert!(!none.contains("fix.txt"), "{none}");
        // the card says so, until the next check reads the teammate's head
        let card = s.prw(&["cards", "--json"]).json()["cards"][0].clone();
        assert_eq!(
            card["fixPush"]["line"]["text"], "not pushed: pushed meanwhile",
            "{}",
            card["fixPush"]
        );
    }

    #[test]
    fn a_push_that_went_through_does_not_say_pushed_meanwhile() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        stage(&s, "fix.txt", "the fix\n");
        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.json()["outcome"], "pushed");
        let card = s.prw(&["cards", "--json"]).json()["cards"][0].clone();
        assert_ne!(
            card["fixPush"]["line"]["text"],
            "not pushed: pushed meanwhile"
        );
    }

    #[test]
    fn a_staged_fix_on_a_branch_diverged_from_origin_pushes_nothing_and_keeps_the_reply() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [
                thread_quiet(),
                answer(&["api", "graphql"], &["addPullRequestReviewThreadReply"], "{}".into()),
            ]})
            .to_string(),
        );
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        let said = s.prw(&["reply", "orders", "167", "t-1", "Fixed: renamed it."]);
        assert_eq!(said.code, 0, "{}", said.err);
        stage(&s, "fix.txt", "the fix\n");
        // the app's own rebase push: origin moved and the picture read it
        let theirs = remote.teammate_pushes(&s);
        send(&s, vec![picture(&theirs, json!({}))]);

        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_ne!(run.code, 0, "{}", run.out);
        assert!(run.err.contains("diverged"), "{}", run.err);
        assert!(run.err.contains("origin/"), "{}", run.err);
        assert_eq!(remote.branch_head(&s), theirs);
        let posted = s
            .gh_calls()
            .iter()
            .any(|call| call.join(" ").contains("addPullRequestReviewThreadReply"));
        assert!(!posted, "the reply stays unposted");
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        let again = s
            .gh_calls()
            .iter()
            .any(|call| call.join(" ").contains("addPullRequestReviewThreadReply"));
        assert!(!again, "and is not due");
        let card = s.prw(&["cards", "--json"]).json()["cards"][0].clone();
        assert_ne!(
            card["fixPush"]["line"]["text"],
            "not pushed: pushed meanwhile"
        );
    }
}

mod act_push_note {
    //! The act of the push note, a GitHub comment: `prw fixes-staged --note <file>` keeps the session's note with the
    //! staged fixes, and the push that lands (Auto-push at once, your Push at the next check) posts it as one PR comment
    //! whose first line is PR Watch's mark. No push, no comment; a lost lease keeps the note for the push that does land.
    use crate::common;

    use common::ghworld::{answer, mine, open_prs_with};
    use common::gitworld::{kept, picture, remote, send, stage, Remote, BRANCH};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const NOTE: &str = "1. Renamed the helper.\n2. Ran `OrdersTest`, green.\n";

    /// GitHub's world: PR 167 clean at `head`, and the comment's post accepted.
    fn github(s: &Sandbox, head: &str) {
        let post = answer(&["api"], &["issues/167/comments"], "{}".into());
        open_prs_with(s, &[mine(167, (head, BRANCH, "main"), "clean")], vec![post]);
    }

    /// The sandbox with the remote, PR 167 fixing, a fix staged in its worktree and the note written to a file.
    fn staged(s: &Sandbox) -> (Remote, String) {
        s.config(CONFIG);
        let remote = remote(s);
        github(s, &remote.head);
        send(s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(kept(s, "orders#167")["state"], "fixing");
        stage(s, "fix.txt", "the fix\n");
        let file = s.home().join("note.md");
        std::fs::write(&file, NOTE).unwrap();
        (remote, file.to_string_lossy().into_owned())
    }

    /// The calls that post a comment in PR 167's conversation.
    fn comments(s: &Sandbox) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("issues/167/comments"))
            .collect()
    }

    #[test]
    fn a_push_that_lands_posts_the_note_once_with_the_mark_of_pr_watch_first() {
        let s = Sandbox::new(PRW);
        let (remote, note) = staged(&s);

        let run = s.prw(&["fixes-staged", "orders", "167", "--note", &note, "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "pushed");

        let posted = comments(&s);
        assert_eq!(posted.len(), 1, "{posted:?}");
        assert!(
            posted[0].contains(&format!("body=<!-- pr-watch:push-note -->\n{NOTE}")),
            "{posted:?}"
        );
        assert_eq!(
            posted[0]
                .matches("🤖 Written by AI. It can be wrong.")
                .count(),
            1,
            "{posted:?}"
        );
        assert!(
            posted[0]
                .trim_end()
                .ends_with("🤖 Written by AI. It can be wrong.</sub>"),
            "{posted:?}"
        );
        let pushed = remote.branch_head(&s);
        assert_ne!(pushed, remote.head);

        // the checks after it say nothing more
        github(&s, &pushed);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(comments(&s).len(), 1);
    }

    #[test]
    fn without_a_push_there_is_no_comment_and_the_push_you_allow_posts_it_at_the_next_check() {
        let s = Sandbox::new(PRW);
        let (remote, note) = staged(&s);
        let off = s.prw(&["switch", "orders#167", "auto_push", "off"]);
        assert_eq!(off.code, 0, "{}", off.err);

        let run = s.prw(&["fixes-staged", "orders", "167", "--note", &note, "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "staged");
        assert_eq!(comments(&s).len(), 0, "nothing was pushed, nothing is said");
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(
            comments(&s).len(),
            0,
            "a check with Auto-push off says nothing"
        );
        assert_eq!(remote.branch_head(&s), remote.head);

        // Auto-push on is the yes: the next check pushes and the note goes up with the push
        let on = s.prw(&["switch", "orders#167", "auto_push", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_ne!(remote.branch_head(&s), remote.head, "the check pushed");
        let posted = comments(&s);
        assert_eq!(posted.len(), 1, "{posted:?}");
        assert!(posted[0].contains(NOTE), "{posted:?}");
    }

    #[test]
    fn a_lost_lease_posts_nothing_and_keeps_the_note_for_the_push_that_does_land() {
        let s = Sandbox::new(PRW);
        let (remote, note) = staged(&s);
        let theirs = remote.teammate_pushes(&s);

        let run = s.prw(&["fixes-staged", "orders", "167", "--note", &note, "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "lease_lost");
        assert_eq!(comments(&s).len(), 0, "{:?}", comments(&s));

        // a fix session stages again with no note of its own: the kept one goes up
        send(&s, vec![picture(&theirs, json!({}))]);
        stage(&s, "second.txt", "again\n");
        let again = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert_eq!(again.json()["outcome"], "pushed");
        assert_eq!(remote.file(&s, "second.txt"), "again");
        let posted = comments(&s);
        assert_eq!(posted.len(), 1, "{posted:?}");
        assert!(posted[0].contains(NOTE), "{posted:?}");
    }

    #[test]
    fn a_note_file_that_cannot_be_read_is_refused_and_nothing_is_pushed() {
        let s = Sandbox::new(PRW);
        let (remote, _) = staged(&s);
        let missing = s.home().join("no-such-note.md");

        let run = s.prw(&[
            "fixes-staged",
            "orders",
            "167",
            "--note",
            &missing.to_string_lossy(),
        ]);
        assert_eq!(run.code, 2, "{}", run.out);
        assert_eq!(run.err.lines().count(), 1, "{}", run.err);
        assert!(run.err.contains("note"), "{}", run.err);
        assert_eq!(remote.branch_head(&s), remote.head);
        assert_eq!(kept(&s, "orders#167")["state"], "fixing");
        assert_eq!(comments(&s).len(), 0);
    }
}

mod act_no_push {
    //! The act of a GitHub post with no push: a fix that is no commit (the files are outside the repo, or only the
    //! description). `prw` run as a program with real git and the fake gh logging every call: the session says its fixes
    //! are staged, nothing is staged, the replies it wrote go up once in their threads, the finding it fixed is done, and
    //! the branch on GitHub stays where it was.
    use crate::common;

    use common::ghworld::{answer, thread_quiet};
    use common::gitworld::{kept, picture, remote, send};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn posts(s: &Sandbox) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("addPullRequestReviewThreadReply"))
            .collect()
    }

    fn item_state(s: &Sandbox, id: &str) -> String {
        let list = s.prw(&["state", "items", "orders#167", "--json"]).json();
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["item"] == id)
            .map_or(String::new(), |item| item["state"].as_str().unwrap().into())
    }

    /// The sandbox with PR 167 in Fixing and its worktree with nothing staged.
    fn base() -> (Sandbox, common::gitworld::Remote) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [
                thread_quiet(),
                answer(&["api", "graphql"], &["addPullRequestReviewThreadReply"], "{}".into()),
            ]})
            .to_string(),
        );
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(s.prw(&["checkout", "orders", "167"]).code, 0);
        (s, remote)
    }

    /// The base, a finding f1 that the session answers with a diff of a file on this Mac (not of the repo), and a draft
    /// reply to Ann's comment.
    fn world() -> (Sandbox, common::gitworld::Remote) {
        let (s, remote) = base();
        let job = kept(&s, "orders#167")["job"].as_str().unwrap().to_string();
        let found = [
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
        assert_eq!(s.prw(&found).code, 0);
        assert_eq!(s.prw(&["ack", "orders", "167", "f1"]).code, 0);
        let doc = s.home().join("notes.md");
        std::fs::write(&doc, "the plan\n").unwrap();
        let diff = s.home().join("notes.diff");
        let path = doc.to_str().unwrap().trim_start_matches('/');
        std::fs::write(
            &diff,
            format!(
            "diff --git a/{path} b/{path}\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1 @@\n+the plan\n"
        ),
        )
        .unwrap();
        let said = s.prw(&[
            "settled",
            "orders",
            "167",
            "f1",
            "fixed",
            "Fixed: written down.",
            "--diff",
            diff.to_str().unwrap(),
        ]);
        assert_eq!(said.code, 0, "{}", said.err);
        let draft = s.prw(&["reply", "orders", "167", "t-1", "Done in the notes."]);
        assert_eq!(draft.code, 0, "{}", draft.err);
        (s, remote)
    }

    #[test]
    fn a_fix_outside_the_repo_with_nothing_staged_keeps_posting_its_replies_once() {
        let (s, remote) = world();
        assert!(
            posts(&s).is_empty(),
            "nothing is posted before the session says so"
        );

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "no_push");

        let posted = posts(&s);
        assert_eq!(posted.len(), 1, "{posted:?}");
        assert!(
            posted[0].contains("t-1") && posted[0].contains("Done in the notes."),
            "{posted:?}"
        );
        assert_eq!(
            item_state(&s, "f1"),
            "done",
            "the finding fixed outside the repo is done"
        );
        assert_eq!(remote.branch_head(&s), remote.head, "no push");
        assert_eq!(remote.over_main(&s).0, 1);

        // a later check posts nothing again
        let again = s.prw(&["check", "--once"]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert_eq!(posts(&s).len(), 1);
    }

    #[test]
    fn a_fix_in_the_repo_with_nothing_staged_is_still_refused() {
        let (s, _) = world();
        let folder = s.prw(&["checkout", "orders", "167"]).out.trim().to_string();
        let job = kept(&s, "orders#167")["job"].as_str().unwrap().to_string();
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
        assert_eq!(s.prw(&found).code, 0);
        assert_eq!(s.prw(&["ack", "orders", "167", "f2"]).code, 0);
        std::fs::write(std::path::Path::new(&folder).join("a.txt"), "x\n").unwrap();
        let diff = s.home().join("repo.diff");
        std::fs::write(
            &diff,
            "diff --git a/a.txt b/a.txt\n--- /dev/null\n+++ b/a.txt\n@@ -0,0 +1 @@\n+x\n",
        )
        .unwrap();
        let said = s.prw(&[
            "settled",
            "orders",
            "167",
            "f2",
            "fixed",
            "Fixed.",
            "--diff",
            diff.to_str().unwrap(),
        ]);
        assert_eq!(said.code, 0, "{}", said.err);
        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_ne!(run.code, 0, "a fix of the repo's files needs a commit");
        assert!(run.err.contains("nothing is staged"), "{}", run.err);
        assert!(posts(&s).is_empty());
        assert_eq!(item_state(&s, "f1"), "fixed_locally", "nothing was settled");
    }

    #[test]
    fn a_reply_that_speaks_of_a_change_with_nothing_staged_in_the_worktree_is_refused() {
        let (s, remote) = base();
        let own = s.home().join("own");
        std::fs::create_dir_all(&own).unwrap();
        let git = |args: &[&str]| {
            let run = std::process::Command::new("git")
                .arg("-C")
                .arg(&own)
                .args(args)
                .output()
                .unwrap();
            assert!(run.status.success(), "{args:?}");
        };
        git(&["init", "-q"]);
        std::fs::write(own.join("t.txt"), "x\n").unwrap();
        git(&["add", "t.txt"]);
        let said = s.prw(&["reply", "orders", "167", "t-1", "Fair point, added."]);
        assert_eq!(said.code, 0, "{}", said.err);

        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_ne!(run.code, 0, "{}", run.out);
        assert!(run.err.contains("speaks of a change"), "{}", run.err);
        assert!(run.err.contains("checkouts"), "{}", run.err);
        assert!(posts(&s).is_empty());
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert!(posts(&s).is_empty(), "the reply is not due");
        assert_eq!(remote.branch_head(&s), remote.head);
    }

    #[test]
    fn a_not_changed_reply_with_nothing_staged_is_posted_and_pushes_nothing() {
        let (s, remote) = base();
        let said = s.prw(&[
            "settled",
            "orders",
            "167",
            "t-1",
            "no-change",
            "the test needs it",
            "--reply",
            "Left as it is.",
        ]);
        assert_eq!(said.code, 0, "{}", said.err);
        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "no_push");
        assert_eq!(posts(&s).len(), 1);
        assert_eq!(remote.branch_head(&s), remote.head);
    }
}

mod push_error_words {
    #[test]
    fn the_push_errors_keep_their_words() {
        use prw_core::wire::refused;
        use prw_push::Error;
        assert_eq!(Error::Git("git said".into()).to_string(), "git said");
        assert_eq!(Error::Refused("rejected".into()).to_string(), "rejected");
        assert_eq!(
            Error::Unsaved("Unsaved changes left from an earlier session: /x".into()).to_string(),
            "Unsaved changes left from an earlier session: /x"
        );
        assert_eq!(Error::from(refused("kept")).to_string(), "kept");
        let bad = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let said = bad.to_string();
        assert_eq!(Error::NoJson(bad).to_string(), format!("no JSON: {said}"));
    }
}
