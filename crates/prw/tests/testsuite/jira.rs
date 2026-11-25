mod jira_time {
    //! Time on Jira subtasks, end to end: `prw` runs as a program in the sandbox with the fake Jira, the fake gh and the
    //! fake `claude`. A session's worked time (its Claude log's gaps of 15 minutes or less) is logged on its subtask when
    //! the session ends, and up to now before the move to Pending; a fix session's time is split over the tickets of the
    //! PRs it pushed; a story gets none; a failed worklog is one line in Errors and is tried again; a move Jira refuses
    //! with a 400 names the fields it needs.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, open_prs_with};
    use common::jiraworld::{issue, page, SEARCH};
    use common::ticketworld::{check, jira_with, sub, T0};
    use common::{wait, World};
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const WORKLOG: &str = "POST /rest/api/3/issue/PRJ-2/worklog";
    fn build_id() -> &'static str {
        session_id(Kind::Build, "PRJ-2", "orders", "")
    }

    fn entry(at: &str) -> Value {
        json!({"type": "assistant", "timestamp": format!("2026-11-04T{at}:00.000Z"), "message": {"content": "x"}})
    }

    /// Claude's log of the session `id` with an entry at each of these times (hours:minutes).
    fn log_at(w: &World, id: &str, times: &[&str]) {
        let claude = w.session(id).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let entries: Vec<Value> = times.iter().map(|at| entry(at)).collect();
        w.plant_log(&claude, &entries);
    }

    fn ends(w: &World, id: &str) {
        assert_eq!(w.s.prw(&["send", id, "quit"]).code, 0);
        // any call that looks for a PR's session reaps the records whose host is gone
        let reaped = || {
            w.s.prw(&["sessions", "tell", "orders#0", "x"]);
            w.state_of(id) == "ended"
        };
        assert!(wait(reaped), "{id} ended");
    }

    /// The worklogs the fake Jira got: (ticket, seconds, started).
    fn logged(jira: &FakeJira) -> Vec<(String, i64, String)> {
        jira.writes()
            .iter()
            .filter(|one| one.path.ends_with("/worklog"))
            .map(|one| {
                let body: Value = serde_json::from_str(&one.body).unwrap();
                (
                    one.path.split('/').nth(5).unwrap().to_string(),
                    body["timeSpentSeconds"].as_i64().unwrap(),
                    body["started"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    }

    fn parent(key: &str) -> (String, String) {
        (
            format!("GET /rest/api/3/issue/{key}?fields=parent"),
            r#"{"fields": {"parent": {"key": "PRJ-1"}}}"#.into(),
        )
    }

    /// A world with a subtask PRJ-2 of yours; `more` are its extra Jira routes.
    fn world(more: &[(String, String)], pending: bool) -> (World, FakeJira) {
        let mine = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("To Do", "new"), "PRJ-1"),
        ];
        // every ticket that takes a worklog also lists its worklogs (empty unless the test says so): the post reads first
        let lists: Vec<(String, String)> = more
            .iter()
            .filter_map(|(route, _)| route.strip_suffix("/worklog")?.strip_prefix("POST "))
            .map(|issue| {
                (
                    format!("GET {issue}/worklog"),
                    r#"{"worklogs": []}"#.to_string(),
                )
            })
            .filter(|(list, _)| !more.iter().any(|(route, _)| route == list))
            .collect();
        let routes: Vec<(&str, &str)> = more
            .iter()
            .chain(&lists)
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let jira = jira_with(&mine, &routes);
        let moves = json!({"start": {"status": "—", "how": "auto"},
        "pr": {"status": if pending { "Pending" } else { "—" }, "how": "auto"},
        "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "ask"}});
        let w = World::new(
            &json!({"jira_site": jira.url, "me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}], "tickets": {"jira_moves": moves}})
            .to_string(),
        );
        w.s.jira_login();
        *w.now.borrow_mut() = T0.into();
        (w, jira)
    }

    fn start(w: &World, tag: &str, kind: &str, ticket: &str, pr: Option<&str>) -> String {
        *w.now.borrow_mut() = "2026-11-04T10:00:00Z".into();
        let folder = w.folder(tag);
        let mut flags = vec![
            "--repo",
            "orders",
            "--ticket",
            ticket,
            "--folder",
            folder.to_str().unwrap(),
        ];
        if let Some(number) = pr {
            flags.extend(["--pr", number]);
        }
        w.start(tag, kind, &flags)["id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// The session reports its PR: PRJ-2's step walks to "pr", as its own `step` words do.
    fn reported_pr(w: &World) {
        for (event, by) in [
            ("plan", "session:b"),
            ("written", "session:b"),
            ("build_it", "you"),
            ("test", "session:b"),
            ("pr_opened", "session:b"),
        ] {
            let run = w.run(
                &[],
                "",
                &["state", "move", "step", "PRJ-2", event, "--by", by],
            );
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
    }

    fn github(w: &World, prs: &[(u32, &str)]) {
        let nodes: Vec<(u32, Value)> = prs
            .iter()
            .map(|(number, ticket)| {
                (
                    *number,
                    node(*number, "me", &format!("{ticket} Do the thing"), json!({})),
                )
            })
            .collect();
        let none = answer(
            &["api", "graphql"],
            &["refPrefix"],
            json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        );
        open_prs_with(&w.s, &nodes, vec![none]);
    }

    fn errors(w: &World) -> String {
        w.s.prw(&["errors", "--json"]).json()["errors"].to_string()
    }

    fn db(w: &World) -> rusqlite::Connection {
        w.s.prw(&["state", "list", "pr", "--json"]);
        rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap()
    }

    #[test]
    fn a_session_that_ends_logs_its_worked_time_on_its_subtask_once() {
        let (w, jira) = world(
            &[parent("PRJ-2"), (WORKLOG.into(), r#"{"id": "1"}"#.into())],
            false,
        );
        let id = start(&w, "b", "build", "PRJ-2", None);
        assert_eq!(id, build_id());
        // 10:00 to 10:05 and 10:30 to 10:40 count; the 25 minutes between are a wait
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        ends(&w, &id);
        assert_eq!(
            logged(&jira),
            [(
                "PRJ-2".to_string(),
                900,
                "2026-11-04T10:00:00.000+0000".to_string()
            )]
        );
        w.sheet();
        assert_eq!(logged(&jira).len(), 1, "time is posted once");
    }

    #[test]
    fn a_session_with_one_entry_or_under_a_minute_logs_nothing() {
        let (w, jira) = world(
            &[parent("PRJ-2"), (WORKLOG.into(), r#"{"id": "1"}"#.into())],
            false,
        );
        let id = start(&w, "b", "build", "PRJ-2", None);
        log_at(&w, &id, &["10:00"]);
        ends(&w, &id);
        w.sheet();
        assert!(logged(&jira).is_empty());
    }

    #[test]
    fn a_story_gets_no_time() {
        let (w, jira) = world(
            &[
                (
                    "GET /rest/api/3/issue/PRJ-2?fields=parent".into(),
                    r#"{"fields": {}}"#.into(),
                ),
                (WORKLOG.into(), r#"{"id": "1"}"#.into()),
            ],
            false,
        );
        let id = start(&w, "b", "build", "PRJ-2", None);
        log_at(&w, &id, &["10:00", "10:05"]);
        ends(&w, &id);
        assert!(logged(&jira).is_empty(), "no parent: a story");
    }

    /// The routes of PRJ-2's move to Pending (two transitions), and a world that makes it; `worklogs` are the answers to
    /// its worklog posts.
    fn pending_world(worklogs: &[&str]) -> (World, FakeJira, common::gitworld::Remote) {
        let transitions = |id: &str, name: &str, to: &str| {
            json!({"transitions": [{"id": id, "name": name, "to": {"name": to, "statusCategory": {"key": "indeterminate"}}}]}).to_string()
        };
        let mut routes = vec![
            parent("PRJ-2"),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                json!({"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}},
                "issuetype": {"name": "Sub-task"}, "project": {"key": "PRJ"}}})
                .to_string(),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions("11", "Start", "In Progress"),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions("21", "Pend", "Pending"),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
            // how the path to Pending is learned: another ticket of the project that stands in progress
            (
                SEARCH.into(),
                page(&[json!({"key": "PRJ-9", "fields": {"status": {"name": "In Progress"}}})]),
            ),
            (
                "GET /rest/api/3/issue/PRJ-9/transitions".into(),
                transitions("21", "Pend", "Pending"),
            ),
        ];
        routes.extend(
            worklogs
                .iter()
                .map(|said| (WORKLOG.to_string(), said.to_string())),
        );
        let (w, jira) = world(&routes, true);
        let remote = common::gitworld::remote(&w.s);
        (w, jira, remote)
    }

    #[test]
    fn the_move_to_pending_logs_the_time_so_far_first_and_the_end_logs_only_the_rest() {
        let (w, jira, _remote) = pending_world(&[r#"{"id": "1"}"#]);
        let id = start(&w, "b", "build", "PRJ-2", None);
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        reported_pr(&w);
        github(&w, &[(167, "PRJ-2")]);
        let done = check(&w, "2026-11-04T10:41:00Z");
        assert_eq!(done["jira"]["state"], "done", "{done}");
        let order: Vec<String> = jira
            .writes()
            .iter()
            .map(|one| one.path.rsplit('/').next().unwrap().to_string())
            .collect();
        assert_eq!(
            order,
            ["worklog", "transitions", "transitions"],
            "the time first"
        );
        assert_eq!(logged(&jira).len(), 1);

        // a check with no new time posts nothing; the end logs only what came after the mark
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40", "10:46"]);
        ends(&w, &id);
        assert_eq!(
            logged(&jira),
            [
                (
                    "PRJ-2".to_string(),
                    900,
                    "2026-11-04T10:00:00.000+0000".to_string()
                ),
                (
                    "PRJ-2".to_string(),
                    360,
                    "2026-11-04T10:40:00.000+0000".to_string()
                ),
            ]
        );
    }

    #[test]
    fn a_fix_session_splits_its_time_over_the_tickets_of_the_prs_it_pushed_to() {
        let (w, jira) = world(
            &[
                parent("PRJ-1843"),
                parent("PRJ-1844"),
                (
                    "POST /rest/api/3/issue/PRJ-1843/worklog".into(),
                    r#"{"id": "1"}"#.into(),
                ),
                (
                    "POST /rest/api/3/issue/PRJ-1844/worklog".into(),
                    r#"{"id": "2"}"#.into(),
                ),
            ],
            false,
        );
        let id = start(&w, "f", "fix", "PRJ-1843", Some("167"));
        let conn = db(&w);
        for (pr, ticket) in [("orders#167", "PRJ-1843"), ("orders#168", "PRJ-1844")] {
            conn.execute(
                "INSERT INTO pictures (tbl, key, at, facts) VALUES ('pr', ?1, 0, ?2)",
                rusqlite::params![pr, json!({"key": pr, "ticket": ticket}).to_string()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                rusqlite::params![
                    format!("note:pushed:{pr}"),
                    json!({"sha": "abc", "ids": [], "own": id}).to_string()
                ],
            )
            .unwrap();
        }
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        ends(&w, &id);
        let started = "2026-11-04T10:00:00.000+0000".to_string();
        assert_eq!(
            logged(&jira),
            [
                ("PRJ-1843".to_string(), 450, started.clone()),
                ("PRJ-1844".to_string(), 450, started)
            ]
        );
    }

    #[test]
    fn a_fix_session_that_pushed_nowhere_logs_all_its_time_on_its_own_ticket() {
        let (w, jira) = world(
            &[
                parent("PRJ-1843"),
                (
                    "POST /rest/api/3/issue/PRJ-1843/worklog".into(),
                    r#"{"id": "1"}"#.into(),
                ),
            ],
            false,
        );
        let id = start(&w, "f", "fix", "PRJ-1843", Some("167"));
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        ends(&w, &id);
        assert_eq!(
            logged(&jira)
                .iter()
                .map(|one| (one.0.as_str(), one.1))
                .collect::<Vec<_>>(),
            [("PRJ-1843", 900)]
        );
    }

    #[test]
    fn a_failed_worklog_is_one_line_in_errors_and_the_next_try_posts_the_time() {
        let (w, jira, _remote) =
            pending_world(&[r#"500 {"errorMessages": ["down"]}"#, r#"{"id": "1"}"#]);
        let id = start(&w, "b", "build", "PRJ-2", None);
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        reported_pr(&w);
        github(&w, &[(167, "PRJ-2")]);
        // the check's worklog fails: one line in Errors, and the move still goes
        let done = check(&w, "2026-11-04T10:41:00Z");
        assert_eq!(done["jira"]["state"], "done", "{done}");
        assert!(
            errors(&w).contains("PRJ-2: its time in Jira failed"),
            "{}",
            errors(&w)
        );
        assert_eq!(logged(&jira).len(), 1, "one attempt at the check");
        // the mark did not move: the end posts the whole time
        ends(&w, &id);
        assert_eq!(logged(&jira).len(), 2, "the failed post and the retry");
        assert_eq!(logged(&jira).last().unwrap().1, 900);
    }

    #[test]
    fn a_move_jira_refuses_with_a_400_names_the_fields_it_needs() {
        let needs = json!({"transitions": [{"id": "21", "fields": {
        "timetracking": {"required": true, "name": "Time spent"},
        "comment": {"required": false, "name": "Comment"}}}]})
        .to_string();
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-1?fields=status",
                r#"{"fields": {"status": {"name": "In Progress"}}}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/transitions",
                r#"{"transitions": [{"id": "21", "name": "Pend", "to": {"name": "Pending"}}]}"#,
            ),
            (
                "POST /rest/api/3/issue/PRJ-1/transitions",
                r#"400 {"errorMessages": [], "errors": {"timetracking": "Time spent is required"}}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/transitions?transitionId=21&expand=transitions.fields",
                &needs,
            ),
        ]);
        let s = testkit::Sandbox::new(common::PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        let run = s.prw(&["jira", "transition", "PRJ-1", "21"]);
        assert_ne!(run.code, 0);
        assert!(run.err.contains("needs: Time spent"), "{}", run.err);
        assert!(
            !run.err.contains("Comment"),
            "only the required fields: {}",
            run.err
        );
    }

    #[test]
    fn time_jira_already_has_is_not_posted_again_when_the_mark_was_lost() {
        // the post went through, then the mark was not kept (a kill, a failed write): Jira lists the worklog already
        let there = json!({"worklogs": [{"id": "5", "started": "2026-11-04T10:00:00.000+0000",
        "comment": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": format!("Worked by {} (build)", build_id())}]}]}}]});
        let (w, jira) = world(
            &[
                parent("PRJ-2"),
                (
                    "GET /rest/api/3/issue/PRJ-2/worklog".into(),
                    there.to_string(),
                ),
                (WORKLOG.into(), r#"{"id": "6"}"#.into()),
            ],
            false,
        );
        let id = start(&w, "b", "build", "PRJ-2", None);
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        ends(&w, &id);
        assert!(
            logged(&jira).is_empty(),
            "the time is there: nothing posted"
        );
        // the mark was written, so the next sheet reads and posts nothing either
        w.sheet();
        assert!(logged(&jira).is_empty());
        let marks: String = db(&w)
            .query_row(
                "select value from serve where name like 'note:worklog:%'",
                [],
                |row| row.get(0),
            )
            .unwrap_or_default();
        assert!(marks.contains("\"upto\""), "the mark is kept: {marks}");
    }

    #[test]
    fn a_worklog_of_another_start_is_posted_even_when_jira_lists_others() {
        let other = json!({"worklogs": [{"id": "5", "started": "2026-11-04T08:00:00.000+0000",
        "comment": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": format!("Worked by {} (build)", build_id())}]}]}}]});
        let (w, jira) = world(
            &[
                parent("PRJ-2"),
                (
                    "GET /rest/api/3/issue/PRJ-2/worklog".into(),
                    other.to_string(),
                ),
                (WORKLOG.into(), r#"{"id": "6"}"#.into()),
            ],
            false,
        );
        let id = start(&w, "b", "build", "PRJ-2", None);
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        ends(&w, &id);
        assert_eq!(logged(&jira).len(), 1);
    }
}

mod jira_words {
    //! The jira-ticket skill's words as `prw jira ...`, run as a program against the fake Jira and the fake gh: fetch, root,
    //! sync (ours and an outside team's), text, render, description get and put, transition, changes, attachments, comment
    //! (the State column read from GitHub, update, reply, dry run, the kept (key, id) row), create, and login. With no
    //! login each says to run `prw jira login`.
    use crate::common;

    use common::ghworld::answer;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    fn export(
        key: &str,
        kind: &str,
        status: &str,
        parent: &str,
        subtasks: &[&str],
        extra: &str,
    ) -> String {
        let parent = if parent.is_empty() {
            String::new()
        } else {
            format!("<parent id=\"9\">{parent}</parent>")
        };
        let subs: String = subtasks
            .iter()
            .map(|k| format!("<subtask id=\"1\">{k}</subtask>"))
            .collect();
        format!(
        "<rss><channel><item><title>[{key}] Title of {key}</title><key id=\"1\">{key}</key><summary>Title of {key}</summary>\
         <type id=\"5\">{kind}</type><status id=\"1\">{status}</status>{parent}<subtasks>{subs}</subtasks>\
         <description>&lt;p&gt;Text of {key}&lt;/p&gt;</description>{extra}\
         <comments><comment id=\"7\" author=\"ann\" created=\"Tue, 27 Oct 2026\">&lt;p&gt;A comment&lt;/p&gt;</comment></comments>\
         </item></channel></rss>"
    )
    }

    fn xml_route(key: &str) -> String {
        format!("GET /si/jira.issueviews:issue-xml/{key}/{key}.xml")
    }

    fn sandbox(jira: &FakeJira) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(
        &json!({"me": "me", "jira_site": jira.url, "jira_team": "Mine", "tickets_dir": s.home().join("tickets"),
            "repos": [{"repo": "acme/orders", "name": "orders"}]})
        .to_string(),
    );
        s.jira_login();
        s
    }

    fn story_world() -> Vec<(String, String)> {
        let epic = export("PRJ-100", "Epic", "Open", "", &[], "<customfield><customfieldname>Team</customfieldname><customfieldvalues>Other</customfieldvalues></customfield>");
        vec![
            (xml_route("PRJ-100"), epic),
            (
                xml_route("PRJ-1"),
                export(
                    "PRJ-1",
                    "Story",
                    "In Progress",
                    "PRJ-100",
                    &["PRJ-2", "PRJ-3"],
                    "",
                ),
            ),
            (
                xml_route("PRJ-2"),
                export("PRJ-2", "Sub-task", "To Do", "PRJ-1", &[], ""),
            ),
            (
                xml_route("PRJ-3"),
                export("PRJ-3", "Sub-task", "Done", "PRJ-1", &[], ""),
            ),
        ]
    }

    fn start(routes: &[(String, String)]) -> FakeJira {
        let list: Vec<(&str, &str)> = routes
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        FakeJira::start(&list)
    }

    #[test]
    fn each_word_with_no_login_says_to_run_prw_jira_login() {
        let jira = FakeJira::start(&[]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url, "tickets_dir": "/tmp/none"}).to_string());
        for words in [
            vec!["jira", "fetch", "PRJ-1"],
            vec!["jira", "root", "PRJ-1"],
            vec!["jira", "sync", "PRJ-1", "orders"],
            vec!["jira", "text", "PRJ-1"],
            vec!["jira", "transition", "PRJ-1"],
            vec!["jira", "attachments", "PRJ-1", "/tmp/none"],
        ] {
            let run = s.prw(&words);
            assert_eq!(run.code, 1, "{words:?}: {}", run.err);
            assert!(run.err.contains("prw jira login"), "{words:?}: {}", run.err);
        }
        assert!(jira.seen().is_empty(), "nothing was asked of Jira");
    }

    #[test]
    fn login_saves_the_email_and_token_where_only_you_can_read_them() {
        let s = Sandbox::new(PRW);
        let run = s.prw_with(&[], "me@example.test\nsecret-token\n", &["jira", "login"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let file = s.home().join(".config/jira/credentials");
        let text = std::fs::read_to_string(&file).expect("the credentials");
        assert!(
            text.contains("JIRA_EMAIL=me@example.test") && text.contains("JIRA_TOKEN=secret-token")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        assert!(!std::fs::read_to_string(s.state().join("config.json"))
            .unwrap()
            .contains("secret-token"));
    }

    #[test]
    fn fetch_root_sync_text_and_render_read_the_ticket() {
        let jira = start(&story_world());
        let s = sandbox(&jira);
        let file = s.home().join("one.xml");
        assert_eq!(
            s.prw(&["jira", "fetch", "PRJ-2", file.to_str().unwrap()])
                .code,
            0
        );
        assert!(std::fs::read_to_string(&file)
            .unwrap()
            .contains("<key id=\"1\">PRJ-2</key>"));
        // a sub-task's root is its story; a story's is itself (its epic is no work root)
        let roots = s.prw(&["jira", "root", "PRJ-2", "PRJ-1"]).out;
        let lines: Vec<&str> = roots.lines().collect();
        assert!(
            lines[0].contains("PRJ-2") && lines[0].contains("-> PRJ-1"),
            "{roots}"
        );
        assert!(
            lines[1].contains("PRJ-1") && lines[1].contains("-> PRJ-1"),
            "{roots}"
        );
        // sync files the story and its subtasks under <service>/<EPIC>/<ROOT>/
        let said = s.prw(&["jira", "sync", "PRJ-2", "orders"]);
        assert_eq!(said.code, 0, "{}", said.err);
        let dir = s.home().join("tickets/orders/PRJ-100/PRJ-1");
        for key in ["PRJ-1", "PRJ-2", "PRJ-3"] {
            assert!(
                dir.join(format!("{key}.xml")).is_file(),
                "{key} is filed: {}",
                said.out
            );
        }
        assert!(s
            .home()
            .join("tickets/orders/PRJ-100/PRJ-100.xml")
            .is_file());
        // render prints an export as plain text
        let shown = s
            .prw(&[
                "jira",
                "render",
                dir.join("PRJ-1.xml").to_str().unwrap(),
                "--comments",
            ])
            .out;
        assert!(
            shown.contains("Story")
                && shown.contains("subtasks: PRJ-2, PRJ-3")
                && shown.contains("Text of PRJ-1"),
            "{shown}"
        );
        assert!(
            shown.contains("COMMENTS (1)") && shown.contains("A comment"),
            "{shown}"
        );
        // an outside team's service goes under _external/ (on a fresh tickets folder: a folder that exists is reused)
        std::fs::remove_dir_all(s.home().join("tickets")).unwrap();
        assert_eq!(s.prw(&["jira", "sync", "PRJ-2", "billing"]).code, 0);
        assert!(s
            .home()
            .join("tickets/_external/billing/PRJ-100/PRJ-1/PRJ-2.xml")
            .is_file());
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn text_prints_the_description_and_comments() {
        let issue = json!({"key": "PRJ-1", "fields": {"summary": "A story", "status": {"name": "To Do"},
        "description": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Plain words"}]}]},
        "comment": {"total": 2, "comments": [{"id": "7", "author": {"displayName": "Ann"}, "created": "2026-10-27",
            "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Hello"}]}]}},
            {"id": "8", "parentId": "7", "author": {"displayName": "Bob"}, "created": "2026-10-28",
            "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Hi back"}]}]}}]}}})
    .to_string();
        let jira = FakeJira::start(&[(
            "GET /rest/api/3/issue/PRJ-1?fields=summary,description,comment,status",
            &issue,
        )]);
        let s = sandbox(&jira);
        let out = s.prw(&["jira", "text", "PRJ-1"]).out;
        assert!(
            out.contains("===== PRJ-1 | To Do | A story") && out.contains("Plain words"),
            "{out}"
        );
        assert!(
            out.contains("comments: 2") && out.contains("by Ann") && out.contains("Hello"),
            "{out}"
        );
        let line = |id: &str| {
            out.lines()
                .find(|l| l.starts_with(&format!("--- comment {id} ")))
                .unwrap_or("")
        };
        assert!(line("8").contains("reply to 7"), "{out}");
        assert!(!line("7").contains("reply to"), "{out}");
    }

    #[test]
    fn description_get_then_put_round_trips_and_a_dry_run_sends_nothing() {
        let doc =
            json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": []}]})
                .to_string();
        let issue =
            json!({"fields": {"description": serde_json::from_str::<Value>(&doc).unwrap()}})
                .to_string();
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/issue/PRJ-1?fields=description", &issue),
            ("PUT /rest/api/3/issue/PRJ-1", ""),
        ]);
        let s = sandbox(&jira);
        let file = s.home().join("d.json");
        assert_eq!(
            s.prw(&[
                "jira",
                "description",
                "PRJ-1",
                "get",
                file.to_str().unwrap()
            ])
            .code,
            0
        );
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(saved["type"], "doc");
        assert_eq!(
            s.prw(&[
                "jira",
                "description",
                "PRJ-1",
                "put",
                file.to_str().unwrap(),
                "--dry-run"
            ])
            .code,
            0
        );
        assert!(jira.writes().is_empty(), "a dry run sends nothing");
        assert_eq!(
            s.prw(&[
                "jira",
                "description",
                "PRJ-1",
                "put",
                file.to_str().unwrap()
            ])
            .code,
            0
        );
        let writes = jira.writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].method, "PUT");
        let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
        assert_eq!(sent["fields"]["description"], saved);
    }

    #[test]
    fn transition_lists_the_moves_and_applies_one() {
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-1?fields=status",
                r#"{"fields": {"status": {"name": "To Do"}}}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/transitions",
                r#"{"transitions": [{"id": "31", "name": "Start", "to": {"name": "In Progress"}}]}"#,
            ),
            ("POST /rest/api/3/issue/PRJ-1/transitions", ""),
        ]);
        let s = sandbox(&jira);
        let listed = s.prw(&["jira", "transition", "PRJ-1"]).out;
        assert!(
            listed.contains("PRJ-1 status: To Do") && listed.contains("31: Start -> In Progress"),
            "{listed}"
        );
        assert!(jira.writes().is_empty());
        assert_eq!(s.prw(&["jira", "transition", "PRJ-1", "31"]).code, 0);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(
            serde_json::from_str::<Value>(&writes[0].body).unwrap(),
            json!({"transition": {"id": "31"}})
        );
    }

    #[test]
    fn changes_names_what_moved_since_mark_and_attachments_saves_the_files() {
        let found = |updated: &str| {
            json!({"issues": [{"key": "PRJ-1", "fields": {"updated": updated, "summary": "A story", "status": {"name": "In Progress"}}}]}).to_string()
        };
        let search = "GET /rest/api/3/search/jql?jql=key%20in%20(PRJ-1)&fields=updated,summary,status&maxResults=1";
        let (first, second) = (
            found("2026-10-28T10:00:00.000+0000"),
            found("2026-10-29T10:00:00.000+0000"),
        );
        let log = json!({"values": [{"created": "2026-10-29T09:00:00.000+0000", "author": {"displayName": "Ann"},
        "items": [{"field": "status", "fromString": "To Do", "toString": "In Progress"},
                  {"field": "description", "fromString": "old line", "toString": "new line"}]}], "isLast": true}).to_string();
        let attached = json!({"fields": {"attachment": [
        {"id": "5", "filename": "shot one.png", "size": 3, "created": "2026-10-28", "author": {"displayName": "Ann"}}]}}).to_string();
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/myself", r#"{"accountId": "me"}"#),
            (search, &first),
            (search, &second),
            (
                "GET /rest/api/3/issue/PRJ-1/changelog?startAt=0&maxResults=100",
                &log,
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/comment?orderBy=-created&maxResults=50",
                r#"{"comments": []}"#,
            ),
            ("GET /rest/api/3/issue/PRJ-1?fields=attachment", &attached),
            ("GET /rest/api/3/attachment/content/5", "abc"),
        ]);
        let s = sandbox(&jira);
        let run = s.prw(&["jira", "changes", "--mark", "PRJ-1"]);
        let marked = run.out;
        assert!(
            marked.contains("CHANGED since ever (no baseline)"),
            "{marked} {} {:?}",
            run.err,
            jira.seen()
        );
        let tickets = s.home().join("tickets");
        assert!(std::fs::read_to_string(tickets.join(".jira-seen.json"))
            .unwrap()
            .contains("2026-10-28"));
        let later = s.prw(&["jira", "changes", "PRJ-1"]).out;
        assert!(
            later.contains("CHANGED since 2026-10-28 10:00Z (last --mark)"),
            "{later}"
        );
        assert!(
            later.contains("status: To Do -> In Progress")
                && later.contains("-old line")
                && later.contains("+new line"),
            "{later}"
        );
        let out = s.home().join("files");
        let said = s
            .prw(&["jira", "attachments", "PRJ-1", out.to_str().unwrap()])
            .out;
        assert!(
            said.contains("shot_one.png") && said.contains("Ann"),
            "{said}"
        );
        assert_eq!(std::fs::read(out.join("shot_one.png")).unwrap(), b"abc");
    }

    fn world_of_prs(s: &Sandbox) {
        let pr = |number: &str, repo: &str, state: &str, sha: &str| {
            let body = if sha.is_empty() {
                json!({"state": state})
            } else {
                json!({"state": state, "mergeCommit": {"oid": sha}})
            };
            answer(
                &[
                    "pr",
                    "view",
                    number,
                    "--repo",
                    repo,
                    "--json",
                    "state,mergeCommit",
                ],
                &[],
                body.to_string(),
            )
        };
        s.world(
            &json!({"answers": [
                pr("369", "acme/platform", "MERGED", "abcdef1234567"),
                pr("167", "acme/orders", "MERGED", "9999999aaaa"),
                pr("12", "acme/orders", "CLOSED", ""),
            ]})
            .to_string(),
        );
    }

    const STATUS: &str = "#### Status\n\nIt does **a thing**, see [the page](https://example.test/x) and https://example.test/y.\n\n- first point\n- second `code`\n\n1. one\n2. two\n\n```sh\nls -l\n```\n\n| Subtask | What | Pull request | State |\n|---|---|---|---|\n| PRJ-2 | platform | [platform #369](https://github.com/acme/platform/pull/369) | Open |\n| PRJ-3 | orders | [orders #167](https://github.com/acme/orders/pull/167) | Open |\n| PRJ-4 | tried | [orders #12](https://github.com/acme/orders/pull/12) | Open |\n";

    fn texts(node: &Value, out: &mut Vec<String>) {
        if let Some(text) = node["text"].as_str() {
            out.push(text.to_string());
        }
        for child in node["content"].as_array().into_iter().flatten() {
            texts(child, out);
        }
    }

    #[test]
    fn comment_posts_a_markdown_file_as_adf_with_the_state_column_read_from_github() {
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
            (
                "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
                r#"{"comments": [], "total": 0}"#,
            ),
            ("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "77"}"#),
            ("PUT /rest/api/3/issue/PRJ-1/comment/77", r#"{"id": "77"}"#),
            (
                "GET /rest/api/3/issue/PRJ-1/comment/77",
                r#"{"id": "77", "parentId": "70"}"#,
            ),
            (
                "POST /rest/api/3/issue/PRJ-1/comment",
                r#"{"id": "78", "parentId": "70"}"#,
            ),
        ]);
        let s = sandbox(&jira);
        world_of_prs(&s);
        let file = s.home().join("status.md");
        std::fs::write(&file, STATUS).unwrap();
        let path = file.to_str().unwrap();
        // a dry run prints the document and posts nothing
        let dry = s.prw(&["jira", "comment", "PRJ-1", path, "--dry-run"]);
        assert_eq!(dry.code, 0, "{}", dry.err);
        assert_eq!(
            serde_json::from_str::<Value>(&dry.out).unwrap()["type"],
            "doc"
        );
        assert!(jira.seen().is_empty(), "a dry run asks Jira nothing");
        // a post: the document in Atlassian format, every State cell from GitHub
        let posted = s.prw(&["jira", "comment", "PRJ-1", path]);
        assert_eq!(posted.code, 0, "{}", posted.err);
        assert!(
            posted.out.contains("77") && posted.out.contains("focusedCommentId=77"),
            "{}",
            posted.out
        );
        let writes = jira.writes();
        assert_eq!(writes.len(), 1);
        let doc = serde_json::from_str::<Value>(&writes[0].body).unwrap()["body"].clone();
        let kinds: Vec<&str> = doc["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|b| b["type"].as_str())
            .collect();
        assert_eq!(
            kinds,
            [
                "heading",
                "paragraph",
                "bulletList",
                "orderedList",
                "codeBlock",
                "table"
            ]
        );
        let mut words = Vec::new();
        texts(&doc["content"][5], &mut words);
        let table = words.join("|");
        assert!(
            table.contains("abcdef1") && table.contains("9999999"),
            "every row is read again: {table}"
        );
        assert!(
            table.contains("Closed") && !table.contains("Open"),
            "{table}"
        );
        // an update edits that comment and sends no second post
        assert_eq!(
            s.prw(&["jira", "comment", "PRJ-1", path, "--update", "77"])
                .code,
            0
        );
        let writes = jira.writes();
        assert_eq!(writes.len(), 2);
        assert_eq!(
            (writes[1].method.as_str(), writes[1].path.as_str()),
            ("PUT", "/rest/api/3/issue/PRJ-1/comment/77")
        );
        // a reply threads under the first comment of the target's thread
        assert_eq!(
            s.prw(&["jira", "comment", "PRJ-1", path, "--reply-to", "77"])
                .code,
            0
        );
        let last = jira.writes().pop().unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&last.body).unwrap()["parentId"],
            70
        );
        // each comment posted or edited is kept as a (key, id) row
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let kept: i64 = db
            .query_row(
                "SELECT count(*) FROM serve WHERE name = 'note:jira-own:PRJ-1 77'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kept, 1, "the posted comment is kept as a (key, id) row");
    }

    #[test]
    fn create_copies_the_siblings_fields_but_none_of_its_planning() {
        let types = json!({"issueTypes": [{"id": "10", "name": "Task"}]}).to_string();
        let meta = json!({"fields": [
        {"fieldId": "labels", "name": "Labels", "schema": {"type": "array", "items": "string"}},
        {"fieldId": "customfield_1", "name": "Team", "schema": {"type": "team", "custom": "x:atlassian-team"}},
        {"fieldId": "customfield_2", "name": "Sprint", "schema": {"type": "array", "items": "json"}},
        {"fieldId": "assignee", "name": "Assignee", "schema": {"type": "user"}},
    ]}).to_string();
        let like = json!({"fields": {"labels": ["backend"], "customfield_1": {"id": "team-9", "name": "Mine"},
        "customfield_2": [{"id": 4}], "assignee": {"accountId": "x"}, "parent": {"key": "PRJ-100"}}}).to_string();
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/issue/createmeta/PRJ/issuetypes", &types),
            (
                "GET /rest/api/3/issue/createmeta/PRJ/issuetypes/10?maxResults=200",
                &meta,
            ),
            ("GET /rest/api/3/issue/PRJ-5", &like),
            ("POST /rest/api/3/issue", r#"{"key": "PRJ-9"}"#),
            ("POST /rest/api/3/search/jql", r#"{"issues": []}"#),
            ("POST /rest/api/3/issueLink", ""),
        ]);
        let s = sandbox(&jira);
        let body = s.home().join("body.md");
        std::fs::write(
            &body,
            "# A new task\n\nIts first line\nstill the first paragraph.\n",
        )
        .unwrap();
        let args = [
            "jira",
            "create",
            body.to_str().unwrap(),
            "--project",
            "PRJ",
            "--type",
            "Task",
            "--like",
            "PRJ-5",
        ];
        let mut dry = args.to_vec();
        dry.push("--dry-run");
        assert_eq!(s.prw(&dry).code, 0);
        assert!(jira.writes().is_empty(), "a dry run sends nothing");
        let mut more = args.to_vec();
        more.extend(["--relates", "PRJ-6"]);
        let made = s.prw(&more);
        assert_eq!(made.code, 0, "{}", made.err);
        assert!(made.out.contains("created PRJ-9"), "{}", made.out);
        let writes = jira.writes();
        assert_eq!(writes.len(), 2, "the issue, then its link");
        let fields = serde_json::from_str::<Value>(&writes[0].body).unwrap()["fields"].clone();
        assert_eq!(fields["summary"], "A new task");
        assert!(
            fields.get("labels").is_none(),
            "a label the text does not name is not copied"
        );
        assert_eq!(fields["customfield_1"], "team-9");
        assert_eq!(fields["parent"], json!({"key": "PRJ-100"}));
        assert!(
            fields.get("customfield_2").is_none() && fields.get("assignee").is_none(),
            "no sprint, no assignee"
        );
    }

    /// A create under a story: `parent_assignee` is the story's assignee account, the user being "me-1".
    fn create_under_a_story(
        parent_assignee: &str,
        sibling_labels: &[&str],
        body_text: &str,
        extra: &[&str],
    ) -> (String, Value) {
        let types = json!({"issueTypes": [{"id": "10", "name": "Task"}]}).to_string();
        let meta = json!({"fields": [
            {"fieldId": "labels", "name": "Labels", "schema": {"type": "array", "items": "string"}},
        ]})
        .to_string();
        let like =
            json!({"fields": {"labels": sibling_labels, "parent": {"key": "PRJ-100"}}}).to_string();
        let story = json!({"fields": {"assignee": {"accountId": parent_assignee}}}).to_string();
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/issue/createmeta/PRJ/issuetypes", &types),
            (
                "GET /rest/api/3/issue/createmeta/PRJ/issuetypes/10?maxResults=200",
                &meta,
            ),
            ("GET /rest/api/3/issue/PRJ-5", &like),
            ("GET /rest/api/3/issue/PRJ-100?fields=assignee", &story),
            ("GET /rest/api/3/myself", r#"{"accountId": "me-1"}"#),
            ("POST /rest/api/3/search/jql", r#"{"issues": []}"#),
            ("POST /rest/api/3/issue", r#"{"key": "PRJ-9"}"#),
        ]);
        let s = sandbox(&jira);
        let body = s.home().join("body.md");
        std::fs::write(&body, format!("# A new task\n\n{body_text}\n")).unwrap();
        let mut args = vec![
            "jira",
            "create",
            body.to_str().unwrap(),
            "--project",
            "PRJ",
            "--type",
            "Task",
            "--like",
            "PRJ-5",
        ];
        args.extend(extra);
        let made = s.prw(&args);
        assert_eq!(made.code, 0, "{}", made.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1);
        (
            made.out,
            serde_json::from_str::<Value>(&writes[0].body).unwrap()["fields"].clone(),
        )
    }

    #[test]
    fn create_under_the_users_story_assigns_the_user_and_says_so() {
        let (out, fields) = create_under_a_story("me-1", &[], "Pin the version.", &[]);
        assert_eq!(fields["assignee"], json!({"accountId": "me-1"}));
        assert!(out.contains("assignee: you"), "{out}");
    }

    #[test]
    fn create_under_someone_elses_story_leaves_the_assignee_empty_and_says_so() {
        let (out, fields) = create_under_a_story("ann-2", &[], "Pin the version.", &[]);
        assert!(fields.get("assignee").is_none());
        assert!(
            out.contains("assignee: nobody (the story is not yours)"),
            "{out}"
        );
    }

    #[test]
    fn create_keeps_a_sibling_label_only_when_the_text_names_it_and_lists_the_rest() {
        let (out, fields) = create_under_a_story(
            "me-1",
            &["BE", "team-alpha"],
            "Pin the version in the BE of team-repo-orders.",
            &[],
        );
        assert_eq!(fields["labels"], json!(["BE"]));
        assert!(out.contains("labels kept: BE"), "{out}");
        assert!(out.contains("labels left out: team-alpha"), "{out}");
    }

    #[test]
    fn create_takes_the_labels_the_caller_names_over_the_siblings() {
        let (_, fields) = create_under_a_story(
            "me-1",
            &["BE", "team-alpha"],
            "Pin it.",
            &["--labels", "BE"],
        );
        assert_eq!(fields["labels"], json!(["BE"]));
    }

    fn team_field(team: &str) -> String {
        format!("<customfield><customfieldname>Team</customfieldname><customfieldvalues>{team}</customfieldvalues></customfield>")
    }

    /// A story under an epic, with the given Teams, and a sandbox whose one repo is `acme/acme-orders` (short name `orders`).
    fn filing_world(story_team: &str, epic_team: &str) -> (FakeJira, Sandbox) {
        let world = vec![
            (
                xml_route("PRJ-100"),
                export("PRJ-100", "Epic", "Open", "", &[], &team_field(epic_team)),
            ),
            (
                xml_route("PRJ-1"),
                export(
                    "PRJ-1",
                    "Story",
                    "To Do",
                    "PRJ-100",
                    &[],
                    &team_field(story_team),
                ),
            ),
        ];
        let jira = start(&world);
        let s = Sandbox::new(PRW);
        s.config(
        &json!({"me": "me", "jira_site": jira.url, "jira_team": "Mine", "tickets_dir": s.home().join("tickets"),
            "repos": [{"repo": "acme/acme-orders", "name": "orders"}]})
        .to_string(),
    );
        s.jira_login();
        (jira, s)
    }

    #[test]
    fn sync_compares_the_folder_part_of_the_repo_not_its_short_name() {
        let (jira, s) = filing_world("", "Other");
        let named = s.prw(&["jira", "sync", "PRJ-1", "acme-orders"]);
        assert_eq!(named.code, 0, "{}", named.err);
        assert!(s
            .home()
            .join("tickets/acme-orders/PRJ-100/PRJ-1/PRJ-1.xml")
            .is_file());
        assert!(!named.err.contains("_external"), "{}", named.err);
        std::fs::remove_dir_all(s.home().join("tickets")).unwrap();
        let short = s.prw(&["jira", "sync", "PRJ-1", "orders"]);
        assert_eq!(short.code, 0, "{}", short.err);
        assert!(s
            .home()
            .join("tickets/_external/orders/PRJ-100/PRJ-1/PRJ-1.xml")
            .is_file());
        assert!(
        short.err.contains("Service orders is not ours and the Team of PRJ-1 is '<absent>', not Mine, so it goes under _external/"),
        "{}",
        short.err
    );
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn the_story_own_team_decides_and_the_epic_team_never_does() {
        let (jira, s) = filing_world("Mine", "Other");
        let run = s.prw(&["jira", "sync", "PRJ-1", "billing"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(s
            .home()
            .join("tickets/billing/PRJ-100/PRJ-1/PRJ-1.xml")
            .is_file());
        assert!(s
            .home()
            .join("tickets/billing/PRJ-100/PRJ-100.xml")
            .is_file());
        assert!(!run.err.contains("_external"), "{}", run.err);
        assert!(jira.writes().is_empty());
        let (jira, s) = filing_world("Other", "Mine");
        let run = s.prw(&["jira", "sync", "PRJ-1", "billing"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(s
            .home()
            .join("tickets/_external/billing/PRJ-100/PRJ-1/PRJ-1.xml")
            .is_file());
        assert!(s
            .home()
            .join("tickets/_external/billing/PRJ-100/PRJ-100.xml")
            .is_file());
        assert!(
            run.err.contains("the Team of PRJ-1 is 'Other', not Mine"),
            "{}",
            run.err
        );
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn a_story_folder_that_exists_is_written_into_whatever_service_is_named() {
        let (jira, s) = filing_world("Other", "Other");
        let there = s.home().join("tickets/acme-orders/PRJ-100/PRJ-1");
        std::fs::create_dir_all(&there).unwrap();
        let run = s.prw(&["jira", "sync", "PRJ-1", "billing"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(there.join("PRJ-1.xml").is_file());
        assert!(there.parent().unwrap().join("PRJ-100.xml").is_file());
        assert!(!s.home().join("tickets/_external").exists());
        assert!(!s.home().join("tickets/billing").exists());
        assert!(!run.err.contains("_external"), "{}", run.err);
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn of_two_story_folders_the_one_with_work_md_wins_else_the_one_outside_external() {
        let (jira, s) = filing_world("Other", "Other");
        let outside = s.home().join("tickets/acme-orders/PRJ-100/PRJ-1");
        let external = s.home().join("tickets/_external/billing/PRJ-1");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&external).unwrap();
        std::fs::write(outside.join("WORK.md"), "w").unwrap();
        assert_eq!(s.prw(&["jira", "sync", "PRJ-1", "x"]).code, 0);
        assert!(outside.join("PRJ-1.xml").is_file() && !external.join("PRJ-1.xml").exists());
        std::fs::remove_file(outside.join("WORK.md")).unwrap();
        std::fs::remove_file(outside.join("PRJ-1.xml")).unwrap();
        assert_eq!(s.prw(&["jira", "sync", "PRJ-1", "x"]).code, 0);
        assert!(outside.join("PRJ-1.xml").is_file() && !external.join("PRJ-1.xml").exists());
        std::fs::write(external.join("WORK.md"), "w").unwrap();
        std::fs::remove_file(outside.join("PRJ-1.xml")).unwrap();
        let run = s.prw(&["jira", "sync", "PRJ-1", "x"]);
        assert!(external.join("PRJ-1.xml").is_file() && !outside.join("PRJ-1.xml").exists());
        assert!(
            run.err.contains("so it goes under _external/"),
            "{}",
            run.err
        );
        assert!(jira.writes().is_empty());
    }
}

mod act_jira_comment {
    //! The act of a Jira comment, on its own: `prw` run as a program with the fake Jira logging every request. One
    //! `prw jira comment` sends one comment (one POST, the document in Atlassian format); `--update` edits that comment
    //! and sends no second; `--dry-run` sends nothing; and a session's comment on a key outside its ticket's family is
    //! refused by the guard before anything is sent.
    use crate::common;

    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    #[test]
    fn a_first_post_writes_no_not_yet_under_for_qa_and_an_edit_keeps_the_sessions_words() {
        let jira = FakeJira::start(&[]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        let file = s.home().join("status.md");
        std::fs::write(
            &file,
            "#### Status\n\nbuilt\n\n#### For QA\n\nNo: nothing until deploy\n\n#### Waiting on\n\nNothing\n",
        )
        .unwrap();
        let path = file.to_str().unwrap();
        let first = s.prw(&["jira", "comment", "PRJ-1", path, "--dry-run"]);
        assert_eq!(first.code, 0, "{}", first.err);
        assert!(first.out.contains("No: not yet"), "{}", first.out);
        assert!(!first.out.contains("until deploy"), "{}", first.out);
        assert!(first.out.contains("Nothing"), "{}", first.out);
        let edit = s.prw(&[
            "jira",
            "comment",
            "PRJ-1",
            path,
            "--update",
            "5",
            "--dry-run",
        ]);
        assert_eq!(edit.code, 0, "{}", edit.err);
        assert!(
            edit.out.contains("No: nothing until deploy"),
            "{}",
            edit.out
        );
    }

    #[test]
    fn a_comment_is_sent_once_edited_in_place_and_never_by_a_dry_run_or_outside_the_family() {
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
            (
                "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
                r#"{"comments": [], "total": 0}"#,
            ),
            ("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "77"}"#),
            ("PUT /rest/api/3/issue/PRJ-1/comment/77", r#"{"id": "77"}"#),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        let file = s.home().join("note.md");
        std::fs::write(&file, "#### Status\n\n- one point\n").unwrap();
        let path = file.to_str().unwrap();

        assert_eq!(
            s.prw(&["jira", "comment", "PRJ-1", path, "--dry-run"]).code,
            0
        );
        assert!(
            jira.seen().is_empty(),
            "a dry run sends nothing and asks nothing"
        );

        assert_eq!(s.prw(&["jira", "comment", "PRJ-1", path]).code, 0);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one comment, one POST");
        assert_eq!(writes[0].method, "POST");
        let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
        assert_eq!(sent["body"]["type"], "doc");
        assert_eq!(sent["body"]["content"][0]["type"], "heading");

        assert_eq!(
            s.prw(&["jira", "comment", "PRJ-1", path, "--update", "77"])
                .code,
            0
        );
        let writes = jira.writes();
        assert_eq!(writes.len(), 2);
        assert_eq!(
            writes.iter().filter(|one| one.method == "POST").count(),
            1,
            "the update sends no second post"
        );
        assert_eq!(writes[1].path, "/rest/api/3/issue/PRJ-1/comment/77");

        // a plan session on PRJ-1 may comment there, and the guard refuses PRJ-9 before anything is sent
        let limits =
            json!({"kind": "plan", "folders": [s.home()], "jira_keys": ["PRJ-1"]}).to_string();
        let ask = |command: &str| {
            let call =
                json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
            s.prw_with(&[], &call.to_string(), &["guard", &limits])
        };
        assert_eq!(ask("prw jira comment PRJ-1 note.md").code, 0);
        let other = ask("prw jira comment PRJ-9 note.md");
        assert_eq!(other.code, 2, "{}", other.err);
        assert!(other.err.contains("PRJ-9"), "{}", other.err);
        assert_eq!(
            jira.writes().len(),
            2,
            "the refused comment never reached Jira"
        );
    }

    fn comment_world(there: &str) -> (FakeJira, Sandbox, String) {
        let jira = FakeJira::start(&[
        ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
        (
            "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
            r#"{"comments": [], "total": 0}"#,
        ),
        (
            "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
            &json!({"comments": [
                {"id": "5", "author": {"accountId": "other-id"}, "body": body_of("A note")},
                {"id": "77", "author": {"accountId": "me-id"}, "body": body_of(there)}], "total": 2})
            .to_string(),
        ),
        ("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "77"}"#),
    ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        let file = s.home().join("note.md");
        std::fs::write(&file, "A note\n").unwrap();
        let path = file.to_str().unwrap().to_string();
        (jira, s, path)
    }

    fn body_of(text: &str) -> Value {
        json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
    }

    #[test]
    fn a_comment_run_twice_is_posted_once_and_the_repeat_names_the_comment() {
        let (jira, s, path) = comment_world("A note");
        assert_eq!(s.prw(&["jira", "comment", "PRJ-1", &path]).code, 0);
        let again = s.prw(&["jira", "comment", "PRJ-1", &path]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert!(again.out.starts_with("Already there 77 "), "{}", again.out);
        assert_eq!(jira.writes().len(), 1, "the repeat posts nothing");
    }

    #[test]
    fn a_comment_with_changed_text_is_posted() {
        let (jira, s, path) = comment_world("A note");
        assert_eq!(s.prw(&["jira", "comment", "PRJ-1", &path]).code, 0);
        std::fs::write(&path, "A changed note\n").unwrap();
        assert_eq!(s.prw(&["jira", "comment", "PRJ-1", &path]).code, 0);
        assert_eq!(jira.writes().len(), 2, "other words are a new comment");
    }

    const ANN: &str = r#"[{"accountId":"a-1","displayName":"AnnLee","active":true}]"#;

    /// A fake Jira with no comment on PRJ-1 yet, plus `routes` (the people Jira's user search answers), and a note file
    /// holding `text`.
    fn mention_world(text: &str, routes: &[(&str, &str)]) -> (FakeJira, Sandbox, String) {
        let mut all = vec![
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
            (
                "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
                r#"{"comments": [], "total": 0}"#,
            ),
            ("POST /rest/api/3/issue/PRJ-1/comment", r#"{"id": "77"}"#),
            ("PUT /rest/api/3/issue/PRJ-1/comment/77", r#"{"id": "77"}"#),
        ];
        all.extend_from_slice(routes);
        let jira = FakeJira::start(&all);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        let file = s.home().join("note.md");
        std::fs::write(&file, text).unwrap();
        let path = file.to_str().unwrap().to_string();
        (jira, s, path)
    }

    /// The inline parts of the first paragraph of the one comment sent.
    fn sent_parts(jira: &FakeJira) -> Vec<Value> {
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one comment");
        let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
        sent["body"]["content"][0]["content"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn mention(id: &str, text: &str) -> Value {
        json!({"type": "mention", "attrs": {"id": id, "text": text}})
    }

    #[test]
    fn a_name_found_in_jira_goes_out_as_a_mention_part() {
        let (jira, s, path) = mention_world(
            "Ask @AnnLee today\n",
            &[("GET /rest/api/3/user/search?query=AnnLee", ANN)],
        );
        let run = s.prw(&["jira", "comment", "PRJ-1", &path]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            sent_parts(&jira),
            vec![
                json!({"type": "text", "text": "Ask "}),
                mention("a-1", "@AnnLee"),
                json!({"type": "text", "text": " today"}),
            ]
        );
    }

    #[test]
    fn a_name_close_but_not_exact_posts_nothing_and_names_the_nearest() {
        let (jira, s, path) = mention_world(
            "@Ann Lee\n",
            &[("GET /rest/api/3/user/search?query=Ann", ANN)],
        );
        for extra in [&[][..], &["--update", "77"][..]] {
            let mut words = vec!["jira", "comment", "PRJ-1", path.as_str()];
            words.extend_from_slice(extra);
            let run = s.prw(&words);
            assert_eq!(run.code, 1, "{}", run.err);
            assert!(run.err.contains("'@Ann'"), "{}", run.err);
            assert!(run.err.contains("AnnLee"), "{}", run.err);
        }
        assert!(jira.writes().is_empty(), "no POST and no PUT");
    }

    #[test]
    fn a_name_with_a_space_is_matched_whole_and_the_longer_name_wins() {
        let (jira, s, path) = mention_world(
            "@Dora Stone said yes\n",
            &[(
                "GET /rest/api/3/user/search?query=Dora",
                r#"[{"accountId":"d-1","displayName":"Dora","active":true},
                {"accountId":"d-2","displayName":"Dora Stone","active":true}]"#,
            )],
        );
        let run = s.prw(&["jira", "comment", "PRJ-1", &path]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            sent_parts(&jira),
            vec![
                mention("d-2", "@Dora Stone"),
                json!({"type": "text", "text": " said yes"}),
            ]
        );
    }

    #[test]
    fn a_name_nobody_has_posts_nothing_and_says_the_name() {
        let (jira, s, path) = mention_world(
            "Ask @Zed\n",
            &[("GET /rest/api/3/user/search?query=Zed", "[]")],
        );
        let run = s.prw(&["jira", "comment", "PRJ-1", &path]);
        assert_eq!(run.code, 1, "{}", run.err);
        assert!(run.err.contains("'@Zed'"), "{}", run.err);
        assert!(!run.err.contains("Nearest"), "{}", run.err);
        assert!(jira.writes().is_empty(), "no POST and no PUT");
    }

    #[test]
    fn two_people_with_one_name_post_nothing_and_both_ids_are_named() {
        let (jira, s, path) = mention_world(
            "@Ann Lee\n",
            &[(
                "GET /rest/api/3/user/search?query=Ann",
                r#"[{"accountId":"a-1","displayName":"Ann Lee","active":true},
                {"accountId":"a-2","displayName":"Ann Lee","active":true}]"#,
            )],
        );
        let run = s.prw(&["jira", "comment", "PRJ-1", &path]);
        assert_eq!(run.code, 1, "{}", run.err);
        for word in ["Ann Lee", "a-1", "a-2"] {
            assert!(run.err.contains(word), "{word}: {}", run.err);
        }
        assert!(jira.writes().is_empty(), "no POST and no PUT");
    }

    #[test]
    fn an_at_in_code_or_in_an_email_is_left_alone_with_no_lookup() {
        let (jira, s, path) = mention_world(
            "Mail ann@acme.test and run `@Test`\n\n```java\n@Override\n```\n",
            &[],
        );
        let run = s.prw(&["jira", "comment", "PRJ-1", &path]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(
            jira.seen()
                .iter()
                .all(|one| !one.path.contains("user/search")),
            "no lookup"
        );
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one POST");
        assert!(writes[0].body.contains("ann@acme.test"));
        assert!(!writes[0].body.contains("\"mention\""));
    }

    #[test]
    fn a_dry_run_shows_the_mention_part_and_writes_nothing() {
        let (jira, s, path) = mention_world(
            "Ask @AnnLee today\n",
            &[("GET /rest/api/3/user/search?query=AnnLee", ANN)],
        );
        let run = s.prw(&["jira", "comment", "PRJ-1", &path, "--dry-run"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains(r#""type": "mention""#), "{}", run.out);
        assert!(run.out.contains(r#""a-1""#), "{}", run.out);
        let shown: Value = serde_json::from_str(&run.out).unwrap();
        assert_eq!(shown["type"], "doc", "the bare document, as with no name");
        assert!(jira.writes().is_empty(), "a dry run writes nothing");
    }

    #[test]
    fn a_comment_with_a_mention_run_twice_is_posted_once() {
        let mine = json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "Ask "}, mention("a-1", "@AnnLee"), {"type": "text", "text": " today"}]}]});
        let listed = json!({"comments": [{"id": "77", "author": {"accountId": "me-id"}, "body": mine}], "total": 1})
        .to_string();
        let (jira, s, path) = mention_world(
            "Ask @AnnLee today\n",
            &[
                ("GET /rest/api/3/user/search?query=AnnLee", ANN),
                (
                    "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
                    &listed,
                ),
            ],
        );
        assert_eq!(s.prw(&["jira", "comment", "PRJ-1", &path]).code, 0);
        let again = s.prw(&["jira", "comment", "PRJ-1", &path]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert!(again.out.starts_with("Already there 77 "), "{}", again.out);
        assert_eq!(jira.writes().len(), 1, "the repeat posts nothing");
    }

    #[test]
    fn two_names_in_one_line_both_go_out_and_a_closed_account_or_a_link_is_no_name() {
        let (jira, s, path) = mention_world(
            "@AnnLee and @Bo see [@docs](https://acme.test/docs) or mail @AnnLee@acme.test\n",
            &[
                ("GET /rest/api/3/user/search?query=AnnLee", ANN),
                (
                    "GET /rest/api/3/user/search?query=Bo",
                    r#"[{"accountId":"b-0","displayName":"Bo","active":false},
                    {"accountId":"b-1","displayName":"Bo","active":true}]"#,
                ),
            ],
        );
        let run = s.prw(&["jira", "comment", "PRJ-1", &path]);
        assert_eq!(run.code, 0, "{}", run.err);
        let parts = sent_parts(&jira);
        assert_eq!(parts[0], mention("a-1", "@AnnLee"));
        assert_eq!(parts[1], json!({"type": "text", "text": " and "}));
        assert_eq!(parts[2], mention("b-1", "@Bo"), "the closed account is out");
        assert_eq!(parts[4]["text"], "@docs", "a link's label stays text");
        assert_eq!(parts[6], mention("a-1", "@AnnLee"));
        assert_eq!(
            parts[7],
            json!({"type": "text", "text": "@acme.test"}),
            "an @ straight after a name is no second name"
        );
    }
}

mod act_jira_create {
    //! The act of creating a Jira ticket, on its own: `prw` run as a program with the fake Jira logging every request.
    //! The draft's edits, the preview and the chat's words send nothing; your press of Create sends one create, with the
    //! body converted for Jira; a ticket that looks the same sends nothing until you answer "Create anyway?".
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{get, jira_with_create, open_started, serve_at, story};
    use common::ticketworld::{post, say, world_of, T0};
    use serde_json::{json, Value};

    #[test]
    fn a_ticket_is_created_once_on_your_press_and_a_likely_duplicate_waits_for_your_answer() {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the void flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        common::ticketworld::check(&w, T0);
        let before = jira.writes().len();
        let server = serve_at(&w, "act", T0);
        let id = open_started(&server, "Chat", json!({"about": "retry"}));
        let session = session_id(Kind::Chat, &id, "", "");
        let run = |words: &[&str]| say(&w, (session, "act"), words);

        // the edits, the card and the preview send nothing
        for words in [
            vec![
                "ticket-draft",
                &id,
                "set",
                "type=Task",
                "project=PRJ",
                "summary=Add the retry flag",
            ],
            vec![
                "ticket-draft",
                &id,
                "set",
                "customfield_10300=1 (Orders)",
                "looks-like=PRJ-2121",
            ],
            vec![
                "ticket-draft",
                &id,
                "body",
                "# Add the retry flag\n\nStop after three tries.\n",
            ],
            vec!["ticket-draft", &id, "show"],
            vec!["chat", &id, "say", "Here is the draft."],
        ] {
            let said = run(&words);
            assert_eq!(said.code, 0, "{words:?}: {}", said.err);
        }
        let draft = get(&server, &format!("/api/newticket/draft?chat={id}"));
        assert_eq!(draft["looksLike"], "PRJ-2121", "{draft}");
        assert_eq!(jira.writes().len(), before, "{:?}", jira.writes());

        // a ticket that looks the same: nothing is sent until you answer
        let version = draft["version"].clone();
        let held = post(
            &server,
            "/api/newticket/create",
            &json!({"chat": id, "version": version}),
        );
        assert_eq!(held["ok"], false, "{held}");
        assert!(
            held["message"].as_str().unwrap().contains("Create anyway?"),
            "{held}"
        );
        assert_eq!(held["duplicate"], "PRJ-2121");
        assert_eq!(
            jira.writes().len(),
            before,
            "a likely duplicate sends nothing"
        );

        // your answer sends one create with the converted body, and a second press sends nothing more
        let made = post(
            &server,
            "/api/newticket/create",
            &json!({"chat": id, "version": version, "anyway": true}),
        );
        assert_eq!(made["ok"], true, "{made}");
        let writes = jira.writes();
        assert_eq!(writes.len(), before + 1, "{writes:?}");
        let sent: Value = serde_json::from_str(&writes[before].body).unwrap();
        assert_eq!(sent["fields"]["description"]["type"], "doc");
        assert!(sent["fields"]["description"]
            .to_string()
            .contains("Stop after three tries."));
        assert_eq!(sent["fields"]["customfield_10300"]["id"], "1");
        let again = post(
            &server,
            "/api/newticket/create",
            &json!({"chat": id, "anyway": true}),
        );
        assert_eq!(again["ok"], false);
        assert_eq!(jira.writes().len(), before + 1);
        server.stop();
    }
}

mod act_jira_create_once {
    //! `prw jira create` twice with the same summary under the same parent makes one issue: it searches for yours of
    //! the last 10 minutes first, and says "Already there" with that key. Another parent is another issue.
    use crate::common;

    use common::PRW;
    use serde_json::json;
    use testkit::{FakeJira, Sandbox};

    fn world(found: &str) -> (FakeJira, Sandbox, String) {
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/createmeta/PRJ/issuetypes",
                r#"{"issueTypes": [{"id": "10", "name": "Task"}]}"#,
            ),
            (
                "GET /rest/api/3/issue/createmeta/PRJ/issuetypes/10?maxResults=200",
                r#"{"fields": []}"#,
            ),
            ("GET /rest/api/3/issue/PRJ-5", r#"{"fields": {}}"#),
            ("POST /rest/api/3/search/jql", r#"{"issues": []}"#),
            ("POST /rest/api/3/search/jql", found),
            ("POST /rest/api/3/issue", r#"{"key": "PRJ-9"}"#),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        let body = s.home().join("body.md");
        std::fs::write(&body, "# A task\n\nIts text\n").unwrap();
        let path = body.to_str().unwrap().to_string();
        (jira, s, path)
    }

    fn create(s: &Sandbox, path: &str, parent: &str) -> testkit::Run {
        s.prw(&[
            "jira",
            "create",
            path,
            "--project",
            "PRJ",
            "--type",
            "Task",
            "--like",
            "PRJ-5",
            "--parent",
            parent,
        ])
    }

    #[test]
    fn a_ticket_created_twice_with_the_same_summary_is_created_once() {
        let found = json!({"issues": [{"key": "PRJ-9", "fields": {"summary": "A task", "parent": {"key": "PRJ-7"}}}]});
        let (jira, s, path) = world(&found.to_string());
        assert_eq!(create(&s, &path, "PRJ-7").code, 0);
        let again = create(&s, &path, "PRJ-7");
        assert_eq!(again.code, 0, "{}", again.err);
        assert!(again.out.contains("Already there PRJ-9"), "{}", again.out);
        assert_eq!(jira.writes().len(), 1, "the repeat creates nothing");
        let asked = jira
            .seen()
            .into_iter()
            .find(|one| one.path.ends_with("/search/jql"))
            .unwrap();
        assert!(
            asked.body.contains("parent = PRJ-7") && asked.body.contains("currentUser()"),
            "{}",
            asked.body
        );
    }

    #[test]
    fn the_same_summary_under_another_parent_is_created() {
        let found = json!({"issues": [{"key": "PRJ-9", "fields": {"summary": "A task", "parent": {"key": "PRJ-7"}}}]});
        let (jira, s, path) = world(&found.to_string());
        assert_eq!(create(&s, &path, "PRJ-7").code, 0);
        let other = create(&s, &path, "PRJ-8");
        assert_eq!(other.code, 0, "{}", other.err);
        assert!(other.out.contains("created PRJ-9"), "{}", other.out);
        assert_eq!(jira.writes().len(), 2);
    }
}

mod act_jira_foreign {
    //! The Jira guard the old app kept round a story that is not yours: a subtask of yours under a story someone else has
    //! is never moved by PR Watch (the old `family.foreign()`). `prw` run as a program with the fake Jira logging every
    //! write and the fake gh. Parity check of 2026-11-03 (dev/specs/rust-parity.md); a guard Rust lacks is an ignored test
    //! that names the item which builds it.
    use crate::common;

    use common::ghworld::{node, open_prs};
    use common::jiraworld::{base, check, issue, sandbox, start};
    use serde_json::{json, Value};

    fn story_of_ann() -> Value {
        let mut story = issue(
            "PRJ-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        story["fields"]["assignee"] = json!({"accountId": "ann-id", "displayName": "Ann"});
        story
    }

    fn subtask_of_mine() -> Value {
        let mut sub = issue(
            "PRJ-2",
            "Add the thing",
            "Sub-task",
            ("To Do", "new"),
            Some("active"),
        );
        sub["fields"]["parent"] = json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
        sub
    }

    #[test]
    fn a_subtask_under_a_story_someone_else_has_is_never_moved() {
        let mut routes = base(&[story_of_ann(), subtask_of_mine()]);
        routes.extend([
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                json!({"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}},
                "issuetype": {"name": "Sub-task"}, "project": {"key": "PRJ"}}})
                .to_string(),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                json!({"transitions": [{"id": "11", "name": "Start", "to": {"name": "In Progress",
                "statusCategory": {"key": "indeterminate"}}}]})
                .to_string(),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
        ]);
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            json!({"start": {"status": "In Progress", "how": "auto"}, "pr": {"status": "In Progress", "how": "auto"},
            "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "auto"}}),
        );
        open_prs(
            &s,
            &[(167, node(167, "me", "PRJ-2 Add the thing", json!({})))],
        );
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    }
}

mod act_jira_move {
    //! The act of a Jira move by hand, on its own: `prw jira transition <KEY> <id>` sends that one transition and nothing
    //! else; listing the moves sends none; and a session may move only its ticket's family. The moves PR Watch makes by
    //! itself (By itself, Ask me, no path, a failed call) are tests/tickets_jira.rs's, each with the fake Jira logging
    //! every write.
    use crate::common;

    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    #[test]
    fn a_transition_sends_that_one_move_and_listing_sends_none() {
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-1?fields=status",
                r#"{"fields": {"status": {"name": "In Progress"}}}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/transitions",
                r#"{"transitions": [{"id": "31", "name": "Done", "to": {"name": "Done"}}]}"#,
            ),
            ("POST /rest/api/3/issue/PRJ-1/transitions", ""),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        assert_eq!(s.prw(&["jira", "transition", "PRJ-1"]).code, 0);
        assert!(jira.writes().is_empty(), "listing the moves sends none");
        assert_eq!(s.prw(&["jira", "transition", "PRJ-1", "31"]).code, 0);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "that one transition and nothing else");
        assert_eq!(
            serde_json::from_str::<Value>(&writes[0].body).unwrap(),
            json!({"transition": {"id": "31"}})
        );

        // the guard: a move with an id only on the session's family; listing any ticket is a read
        let limits =
            json!({"kind": "build", "folders": [s.home()], "jira_keys": ["PRJ-1"]}).to_string();
        let ask = |command: &str| {
            let call =
                json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
            s.prw_with(&[], &call.to_string(), &["guard", &limits])
        };
        assert_eq!(ask("prw jira transition PRJ-1 31").code, 0);
        assert_eq!(
            ask("prw jira transition PRJ-9").code,
            0,
            "listing is a read"
        );
        assert_eq!(ask("prw jira transition PRJ-9 31").code, 2);
    }
}

mod act_jira_qa {
    //! The act of the QA note, on its own: `prw` run as a program with the fake Jira logging every request. One
    //! `prw jira qa <KEY> <file>` edits the For QA part of the story's status comment in place (one PUT, the other parts
    //! kept as they are, no second comment); `--dry-run` sends nothing; a story with no status comment gets nothing; and a
    //! session's note on a key outside its ticket's family is refused by the guard before anything is sent.
    use crate::common;

    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    fn paragraph(text: &str) -> Value {
        json!({"type": "paragraph", "content": [{"type": "text", "text": text}]})
    }

    fn heading(text: &str) -> Value {
        json!({"type": "heading", "attrs": {"level": 4}, "content": [{"type": "text", "text": text}]})
    }

    fn comment(id: &str, nodes: &[Value]) -> Value {
        json!({"id": id, "body": {"type": "doc", "version": 1, "content": nodes}})
    }

    fn comments(list: &[Value]) -> String {
        json!({"comments": list, "total": list.len()}).to_string()
    }

    const LIST: &str =
        "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created";

    #[test]
    fn the_qa_note_edits_the_status_comments_for_qa_part_once_and_nothing_else() {
        let status = comment(
            "77",
            &[
                heading("Status"),
                paragraph("built"),
                heading("For QA"),
                paragraph("No: not yet"),
            ],
        );
        let chatter = comment("78", &[paragraph("a teammate's words")]);
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-2?fields=parent",
                r#"{"fields": {"parent": {"key": "PRJ-1"}}}"#,
            ),
            (LIST, &comments(&[chatter.clone(), status])),
            ("PUT /rest/api/3/issue/PRJ-1/comment/77", r#"{"id": "77"}"#),
            (
                "GET /rest/api/3/issue/PRJ-5?fields=parent",
                r#"{"fields": {}}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-5/comment?startAt=0&maxResults=100&orderBy=-created",
                &comments(&[chatter]),
            ),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        story_of_two(&s, true);
        let file = s.home().join("qa.md");
        std::fs::write(
            &file,
            "1. Open the orders page.\n2. Cancel an order; it says Cancelled.\n",
        )
        .unwrap();
        let path = file.to_str().unwrap();

        let dry = s.prw(&["jira", "qa", "PRJ-2", path, "--dry-run"]);
        assert_eq!(dry.code, 0, "{}", dry.err);
        assert!(jira.writes().is_empty(), "a dry run sends nothing");

        let done = s.prw(&["jira", "qa", "PRJ-2", path]);
        assert_eq!(done.code, 0, "{}", done.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one edit, no second comment");
        assert_eq!(writes[0].method, "PUT");
        assert_eq!(
            writes[0].path, "/rest/api/3/issue/PRJ-1/comment/77",
            "the story's comment"
        );
        let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
        let content = sent["body"]["content"].as_array().unwrap();
        assert_eq!(
            content[0]["content"][0]["text"], "Status",
            "the parts before are kept"
        );
        assert_eq!(content[1]["content"][0]["text"], "built");
        assert_eq!(content[2]["content"][0]["text"], "For QA");
        assert_eq!(
            content[3]["type"], "orderedList",
            "the steps replace the old words"
        );
        assert_eq!(content.len(), 4);

        let none = s.prw(&["jira", "qa", "PRJ-5", path]);
        assert_eq!(none.code, 1, "no status comment is refused: {}", none.err);
        assert!(none.err.contains("status comment"), "{}", none.err);
        assert_eq!(
            jira.writes().len(),
            1,
            "nothing written without a status comment"
        );

        let limits =
            json!({"kind": "build", "folders": [s.home()], "jira_keys": ["PRJ-1", "PRJ-2"]})
                .to_string();
        let ask = |command: &str| {
            let call =
                json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
            s.prw_with(&[], &call.to_string(), &["guard", &limits])
        };
        assert_eq!(ask("prw jira qa PRJ-2 qa.md").code, 0);
        let other = ask("prw jira qa PRJ-9 qa.md");
        assert_eq!(other.code, 2, "{}", other.err);
        assert!(other.err.contains("PRJ-9"), "{}", other.err);
        assert_eq!(
            jira.writes().len(),
            1,
            "the refused note never reached Jira"
        );
    }

    #[test]
    fn a_task_under_an_epic_gets_its_own_status_comment_never_the_epics() {
        let own = comment(
            "91",
            &[heading("Status"), heading("For QA"), paragraph("No")],
        );
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-6?fields=parent",
                r#"{"fields": {"parent": {"key": "PRJ-4"}}}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-6/comment?startAt=0&maxResults=100&orderBy=-created",
                &comments(&[own]),
            ),
            ("PUT /rest/api/3/issue/PRJ-6/comment/91", r#"{"id": "91"}"#),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        keep_read(
            &s,
            &[
                json!({"key": "PRJ-6", "title": "A task", "category": "In Progress", "mine": true,
                "subtask": false, "parent": {"key": "PRJ-4", "title": "An epic"}}),
            ],
        );
        let file = s.home().join("qa.md");
        std::fs::write(&file, "1. Open the page.\n").unwrap();
        let done = s.prw(&["jira", "qa", "PRJ-6", file.to_str().unwrap()]);
        assert_eq!(done.code, 0, "{}", done.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].path, "/rest/api/3/issue/PRJ-6/comment/91");
    }

    /// Keeps the tickets' read with `rows`.
    fn keep_read(s: &Sandbox, rows: &[Value]) {
        s.prw(&["state", "list", "pr", "--json"]); // opens the db, with its tables
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let read = json!({"rows": rows, "family": []});
        db.execute(
            "INSERT OR REPLACE INTO serve (name, value) VALUES ('tickets-read', ?1)",
            [read.to_string()],
        )
        .unwrap();
    }

    /// A story PRJ-1 with subtasks PRJ-2 (merged) and PRJ-3 (merged only when `third_merged`): its kept read and PRs.
    fn story_of_two(s: &Sandbox, third_merged: bool) {
        let row = |key: &str, title: &str, sub: bool| {
            let mut one =
                json!({"key": key, "title": title, "category": "In Progress", "mine": true});
            if sub {
                one["subtask"] = json!(true);
                one["parent"] = json!({"key": "PRJ-1", "title": "The story"});
            }
            one
        };
        keep_read(
            s,
            &[
                row("PRJ-1", "The story", false),
                row("PRJ-2", "Two columns", true),
                row("PRJ-3", "Tests only", true),
            ],
        );
        let picture = |number: u32, ticket: &str, merged: bool| {
            json!({"key": format!("orders#{number}"), "head": "h1", "base": "main", "title": "t", "author": "ann",
                "mine": true, "ticket": ticket, "merged": merged, "reviews": []})
        };
        let all = [
            picture(167, "PRJ-2", true),
            picture(168, "PRJ-3", third_merged),
        ];
        let body = json!({"pictures": all}).to_string();
        let sent = s.prw_with(&[], &body, &["state", "pictures", "--json"]);
        assert_eq!(sent.code, 0, "{}", sent.err);
    }

    fn qa_world(third_merged: bool) -> (FakeJira, Sandbox, String) {
        let status = comment(
            "77",
            &[
                heading("Status"),
                paragraph("built"),
                heading("For QA"),
                paragraph("The two new columns show."),
            ],
        );
        let parent = r#"{"fields": {"parent": {"key": "PRJ-1"}}}"#;
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/issue/PRJ-2?fields=parent", parent),
            ("GET /rest/api/3/issue/PRJ-3?fields=parent", parent),
            (LIST, &comments(&[status])),
            ("PUT /rest/api/3/issue/PRJ-1/comment/77", r#"{"id": "77"}"#),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        story_of_two(&s, third_merged);
        let file = s.home().join("qa.md");
        std::fs::write(&file, "1. Open the PRJ-2 and PRJ-3 pages.\n").unwrap();
        let path = file.to_str().unwrap().to_string();
        (jira, s, path)
    }

    #[test]
    fn the_qa_note_waits_while_a_subtask_of_the_story_is_open_and_the_old_note_stays() {
        let (jira, s, path) = qa_world(false);
        for extra in [&[][..], &["--dry-run"][..]] {
            let mut call = vec!["jira", "qa", "PRJ-2", &path];
            call.extend(extra);
            let run = s.prw(&call);
            assert_eq!(run.code, 1, "{}", run.err);
            assert!(
                run.err.contains("PRJ-3"),
                "names the open subtask: {}",
                run.err
            );
            assert!(run.err.contains("last merge"), "{}", run.err);
        }
        assert!(
            jira.writes().is_empty(),
            "the story's note was never touched"
        );
    }

    #[test]
    fn a_subtask_of_someone_else_never_holds_the_qa_note() {
        let (jira, s, path) = qa_world(true);
        let row = |key: &str, mine: bool| {
            json!({"key": key, "title": "t", "category": "In Progress", "mine": mine, "subtask": true,
                "parent": {"key": "PRJ-1", "title": "The story"}})
        };
        keep_read(
            &s,
            &[
                json!({"key": "PRJ-1", "title": "The story", "category": "In Progress", "mine": true}),
                row("PRJ-2", true),
                row("PRJ-3", true),
                row("PRJ-4", false), // a DevOps subtask: no PR, never merges
            ],
        );
        let run = s.prw(&["jira", "qa", "PRJ-3", &path]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(jira.writes().len(), 1, "one note, one PUT");
    }

    #[test]
    fn the_qa_note_of_the_last_merge_is_one_put_that_covers_the_story() {
        let (jira, s, path) = qa_world(true);
        let run = s.prw(&["jira", "qa", "PRJ-3", &path]);
        assert_eq!(run.code, 0, "{}", run.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one note, one PUT");
        assert_eq!(writes[0].path, "/rest/api/3/issue/PRJ-1/comment/77");
        let body = &writes[0].body;
        assert!(body.contains("PRJ-2") && body.contains("PRJ-3"), "{body}");
    }

    #[test]
    fn the_qa_note_names_a_person_with_a_mention_and_a_wrong_name_edits_nothing() {
        let status = comment("77", &[heading("Status"), paragraph("built")]);
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-2?fields=parent",
                r#"{"fields": {"parent": {"key": "PRJ-1"}}}"#,
            ),
            (LIST, &comments(&[status])),
            ("PUT /rest/api/3/issue/PRJ-1/comment/77", r#"{"id": "77"}"#),
            (
                "GET /rest/api/3/user/search?query=AnnLee",
                r#"[{"accountId":"a-1","displayName":"AnnLee","active":true}]"#,
            ),
            (
                "GET /rest/api/3/user/search?query=Ann",
                r#"[{"accountId":"a-1","displayName":"AnnLee","active":true}]"#,
            ),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        story_of_two(&s, true);
        let file = s.home().join("qa.md");
        let path = file.to_str().unwrap();

        std::fs::write(&file, "1. Ask @Ann Lee.\n").unwrap();
        let wrong = s.prw(&["jira", "qa", "PRJ-2", path]);
        assert_eq!(wrong.code, 1, "{}", wrong.err);
        assert!(wrong.err.contains("AnnLee"), "{}", wrong.err);
        assert!(jira.writes().is_empty(), "a wrong name edits nothing");

        std::fs::write(&file, "1. Ask @AnnLee for the test user.\n").unwrap();
        let done = s.prw(&["jira", "qa", "PRJ-2", path]);
        assert_eq!(done.code, 0, "{}", done.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one PUT");
        let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
        let item = &sent["body"]["content"][3]["content"][0]["content"][0]["content"];
        assert_eq!(
            item[1],
            json!({"type": "mention", "attrs": {"id": "a-1", "text": "@AnnLee"}}),
            "{sent}"
        );
    }
}

mod act_jira_worklog {
    //! The act of a worklog by hand, on its own: `prw jira worklog <KEY> <time> [--comment] [--started] [--dry-run]` posts
    //! one worklog (seconds, start, comment) and nothing else; `--dry-run` prints the request and sends nothing; a time
    //! in the wrong shape is refused in plain words before anything is sent; and the guard keeps the word from every
    //! session: only prw logs time.
    use crate::common;

    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    fn world() -> (FakeJira, Sandbox) {
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/issue/PRJ-1/worklog", r#"{"worklogs": []}"#),
            ("POST /rest/api/3/issue/PRJ-1/worklog", r#"{"id": "900"}"#),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        (jira, s)
    }

    #[test]
    fn a_dry_run_prints_the_request_and_sends_nothing() {
        let (jira, s) = world();
        let run = s.prw(&["jira", "worklog", "PRJ-1", "1h 30m", "--dry-run"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains("timeSpentSeconds: 5400"), "{}", run.out);
        assert!(jira.writes().is_empty(), "a dry run sends no write");
    }

    #[test]
    fn the_time_is_minutes_hours_and_minutes_or_seconds() {
        let (_, s) = world();
        for (said, seconds) in [
            ("90m", 5400),
            ("1h 30m", 5400),
            ("5400", 5400),
            ("2h", 7200),
        ] {
            let run = s.prw(&["jira", "worklog", "PRJ-1", said, "--dry-run"]);
            assert!(
                run.out.contains(&format!("timeSpentSeconds: {seconds}")),
                "{said}: {}",
                run.out
            );
        }
    }

    #[test]
    fn a_time_in_the_wrong_shape_is_refused_in_plain_words_and_nothing_is_sent() {
        let (jira, s) = world();
        for bad in ["soon", "1.5h", "0", "-5m", ""] {
            let run = s.prw(&["jira", "worklog", "PRJ-1", bad]);
            assert_ne!(run.code, 0, "{bad:?}");
            assert!(run.err.contains("time"), "{bad:?}: {}", run.err);
        }
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn one_worklog_is_posted_with_its_seconds_start_and_comment() {
        let (jira, s) = world();
        let run = s.prw(&[
            "jira",
            "worklog",
            "PRJ-1",
            "90m",
            "--comment",
            "Corrected by hand",
            "--started",
            "2026-11-04T09:00:00Z",
        ]);
        assert_eq!(run.code, 0, "{}", run.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one worklog and nothing else");
        assert_eq!(writes[0].path, "/rest/api/3/issue/PRJ-1/worklog");
        let body: Value = serde_json::from_str(&writes[0].body).unwrap();
        assert_eq!(body["timeSpentSeconds"], 5400);
        assert_eq!(body["started"], "2026-11-04T09:00:00.000+0000");
        assert_eq!(body["comment"]["type"], "doc");
        assert!(body["comment"].to_string().contains("Corrected by hand"));
    }

    #[test]
    fn a_session_may_not_log_time() {
        let (_, s) = world();
        for kind in ["plan", "build", "fix", "check", "conflict", "review"] {
            let limits =
                json!({"kind": kind, "folders": [s.home()], "jira_keys": ["PRJ-1"]}).to_string();
            let call = json!({"tool_name": "Bash", "tool_input": {"command": "prw jira worklog PRJ-1 1h"}, "cwd": s.home()});
            let run = s.prw_with(&[], &call.to_string(), &["guard", &limits]);
            assert_eq!(run.code, 2, "{kind}: {}", run.err);
        }
    }

    fn said(text: &str) -> Value {
        json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]})
    }

    /// A fake Jira whose worklog list answers empty first, then holds `there` (a worklog's start and words).
    fn world_with_a_worklog_after_the_first_post(
        started: &str,
        words: &str,
    ) -> (FakeJira, Sandbox) {
        let listed =
            json!({"worklogs": [{"id": "900", "started": started, "comment": said(words)}]});
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/issue/PRJ-1/worklog", r#"{"worklogs": []}"#),
            ("GET /rest/api/3/issue/PRJ-1/worklog", &listed.to_string()),
            ("POST /rest/api/3/issue/PRJ-1/worklog", r#"{"id": "900"}"#),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        (jira, s)
    }

    fn by_hand(s: &Sandbox, started: &str) -> testkit::Run {
        s.prw(&[
            "jira",
            "worklog",
            "PRJ-1",
            "90m",
            "--comment",
            "Corrected by hand",
            "--started",
            started,
        ])
    }

    #[test]
    fn a_worklog_run_twice_reaches_jira_once_and_the_repeat_says_already_there() {
        // Jira shows the start in its own zone: 10:00 at +0100 is 09:00 at +0000
        let (jira, s) = world_with_a_worklog_after_the_first_post(
            "2026-11-04T10:00:00.000+0100",
            "Corrected by hand",
        );
        assert_eq!(by_hand(&s, "2026-11-04T09:00:00Z").code, 0);
        let again = by_hand(&s, "2026-11-04T09:00:00Z");
        assert_eq!(again.code, 0, "{}", again.err);
        assert!(again.out.starts_with("Already there 900"), "{}", again.out);
        assert_eq!(jira.writes().len(), 1, "the repeat posts nothing");
    }

    #[test]
    fn a_worklog_with_another_start_or_other_words_is_posted() {
        let (jira, s) = world_with_a_worklog_after_the_first_post(
            "2026-11-04T09:00:00.000+0000",
            "Corrected by hand",
        );
        assert_eq!(by_hand(&s, "2026-11-04T09:00:00Z").code, 0);
        assert_eq!(by_hand(&s, "2026-11-04T11:00:00Z").code, 0);
        assert_eq!(jira.writes().len(), 2, "a different start is a new worklog");
    }

    #[test]
    fn a_worklog_comment_names_a_person_with_a_mention() {
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/issue/PRJ-1/worklog", r#"{"worklogs": []}"#),
            ("GET /rest/api/3/user/search?query=Zed", "[]"),
            ("POST /rest/api/3/issue/PRJ-1/worklog", r#"{"id": "900"}"#),
            (
                "GET /rest/api/3/user/search?query=AnnLee",
                r#"[{"accountId":"a-1","displayName":"AnnLee","active":true}]"#,
            ),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();

        let plain = s.prw(&["jira", "worklog", "PRJ-1", "30m"]);
        assert_eq!(plain.code, 0, "{}", plain.err);
        let first: Value = serde_json::from_str(&jira.writes()[0].body).unwrap();
        assert!(first.get("comment").is_none(), "no comment key: {first}");
        assert!(
            jira.seen()
                .iter()
                .all(|one| !one.path.contains("user/search")),
            "no lookup without a name"
        );

        let wrong = s.prw(&["jira", "worklog", "PRJ-1", "90m", "--comment", "with @Zed"]);
        assert_eq!(wrong.code, 1, "{}", wrong.err);
        assert_eq!(jira.writes().len(), 1, "a wrong name logs nothing");

        let run = s.prw(&[
            "jira",
            "worklog",
            "PRJ-1",
            "90m",
            "--comment",
            "with @AnnLee",
        ]);
        assert_eq!(run.code, 0, "{}", run.err);
        let body: Value = serde_json::from_str(&jira.writes()[1].body).unwrap();
        assert_eq!(
            body["comment"]["content"][0]["content"][1],
            json!({"type": "mention", "attrs": {"id": "a-1", "text": "@AnnLee"}}),
            "{body}"
        );
    }
}

mod act_jira_writes {
    //! The acts of a new issue and a description change, on their own: `prw jira create` and `prw jira description put`
    //! each send one write, none with `--dry-run`, and none from any session: the guard refuses them to every kind.
    use crate::common;

    use common::PRW;
    use serde_json::json;
    use testkit::{FakeJira, Sandbox};

    const KINDS: [&str; 6] = ["review", "fix", "conflict", "check", "plan", "build"];

    #[test]
    fn create_and_description_put_each_send_one_write_and_none_from_any_session() {
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/createmeta/PRJ/issuetypes",
                r#"{"issueTypes": [{"id": "10", "name": "Task"}]}"#,
            ),
            (
                "GET /rest/api/3/issue/createmeta/PRJ/issuetypes/10?maxResults=200",
                r#"{"fields": []}"#,
            ),
            ("GET /rest/api/3/issue/PRJ-5", r#"{"fields": {}}"#),
            ("POST /rest/api/3/search/jql", r#"{"issues": []}"#),
            ("POST /rest/api/3/issue", r#"{"key": "PRJ-9"}"#),
            ("PUT /rest/api/3/issue/PRJ-1", ""),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        let body = s.home().join("body.md");
        std::fs::write(&body, "# A task\n\nIts text\n").unwrap();
        let doc = s.home().join("d.json");
        std::fs::write(
            &doc,
            json!({"type": "doc", "version": 1, "content": []}).to_string(),
        )
        .unwrap();
        let create = [
            "jira",
            "create",
            body.to_str().unwrap(),
            "--project",
            "PRJ",
            "--type",
            "Task",
            "--like",
            "PRJ-5",
        ];
        let put = ["jira", "description", "PRJ-1", "put", doc.to_str().unwrap()];

        for words in [&create[..], &put[..]] {
            let mut dry = words.to_vec();
            dry.push("--dry-run");
            assert_eq!(s.prw(&dry).code, 0);
        }
        assert!(jira.writes().is_empty(), "a dry run sends no write");

        assert_eq!(s.prw(&create).code, 0);
        assert_eq!(jira.writes().len(), 1, "create is one write");
        assert_eq!(s.prw(&put).code, 0);
        let writes = jira.writes();
        assert_eq!(writes.len(), 2, "description put is one write");
        assert_eq!(
            (writes[0].method.as_str(), writes[1].method.as_str()),
            ("POST", "PUT")
        );

        // no session of any kind may run either
        for kind in KINDS {
            let limits =
                json!({"kind": kind, "folders": [s.home()], "jira_keys": ["PRJ-1", "PRJ-5"]})
                    .to_string();
            for command in [
                "prw jira create body.md --project PRJ --type Task --like PRJ-5",
                "prw jira description PRJ-1 put d.json",
                "prw jira sync PRJ-1 orders",
                "prw jira changes --mark PRJ-1",
                "prw jira login",
            ] {
                let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
                let run = s.prw_with(&[], &call.to_string(), &["guard", &limits]);
                assert_eq!(run.code, 2, "{kind}: {command}: {}", run.err);
            }
        }
        assert_eq!(jira.writes().len(), 2, "no session reached Jira");
    }
}

mod act_jira_row {
    //! `prw jira row <story> <PR> <file>` changes one PR's row of the status comment's Pull requests table in place:
    //! the other row and a smart link stay byte for byte; a PR with no row gets one at the end; no status comment is refused.
    use crate::common;

    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    fn cell(kind: &str, content: Value) -> Value {
        json!({"type": kind, "content": [{"type": "paragraph", "content": content}]})
    }

    fn text(words: &str) -> Value {
        json!([{"type": "text", "text": words}])
    }

    fn row(pr: &str, state: &str) -> Value {
        json!({"type": "tableRow", "content": [
            cell("tableCell", text("PRJ-1")),
            cell("tableCell", text("the change")),
            cell("tableCell", text(pr)),
            cell("tableCell", text(state)),
        ]})
    }

    fn smart_link() -> Value {
        json!({"type": "inlineCard", "attrs": {"url": "https://jira.example/browse/PRJ-9"}})
    }

    fn status() -> Value {
        let header = json!({"type": "tableRow", "content": [
            cell("tableHeader", text("Subtask")), cell("tableHeader", text("What")),
            cell("tableHeader", text("Pull request")), cell("tableHeader", text("State")),
        ]});
        let mut mine = row("orders #207", "Open");
        mine["content"][1] = cell("tableCell", json!([smart_link()]));
        json!({"id": "63", "body": {"type": "doc", "version": 1, "content": [
            {"type": "heading", "attrs": {"level": 4}, "content": text("Status")},
            {"type": "heading", "attrs": {"level": 4}, "content": text("Pull requests")},
            {"type": "table", "attrs": {"layout": "default"}, "content": [
                header, row("billing #12", "Open"), mine, row("orders #2070", "Open"),
            ]},
        ]}})
    }

    const LIST: &str =
        "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created";

    fn world(list: &str) -> (FakeJira, Sandbox) {
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-1?fields=parent",
                r#"{"fields": {}}"#,
            ),
            (LIST, list),
            ("PUT /rest/api/3/issue/PRJ-1/comment/63", r#"{"id": "63"}"#),
        ]);
        let s = Sandbox::new(PRW);
        let repos = json!([
            {"repo": "acme/orders", "name": "orders"},
            {"repo": "acme/billing", "name": "billing"},
        ]);
        s.config(&json!({"jira_site": jira.url, "repos": repos}).to_string());
        s.jira_login();
        (jira, s)
    }

    fn put(s: &Sandbox, jira: &FakeJira, line: &str, pr: &str) -> Vec<Value> {
        let file = s.home().join("row.md");
        std::fs::write(&file, line).unwrap();
        let done = s.prw(&["jira", "row", "PRJ-1", pr, file.to_str().unwrap()]);
        assert_eq!(done.code, 0, "{}", done.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one edit");
        let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
        sent["body"]["content"][2]["content"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn list() -> String {
        json!({"comments": [status()], "total": 1}).to_string()
    }

    #[test]
    fn the_prs_row_changes_and_the_other_row_and_the_smart_link_stay() {
        let (jira, s) = world(&list());
        let rows = put(
            &s,
            &jira,
            "| PRJ-1 | the change | orders #207 | Merged (abc1234) |\n",
            "orders#207",
        );
        let before = status()["body"]["content"][2]["content"].clone();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0], before[0]);
        assert_eq!(rows[1], before[1], "the other row stays byte for byte");
        assert_eq!(rows[3], before[3], "orders #2070 is another PR");
        assert!(
            adf_text(&rows[2]).contains("Merged (abc1234)"),
            "{}",
            rows[2]
        );
        assert_eq!(rows[2]["content"][3]["type"], "tableCell");
    }

    #[test]
    fn a_pr_with_no_row_gets_one_at_the_end() {
        let (jira, s) = world(&list());
        let rows = put(&s, &jira, "| PRJ-2 | more | web #5 | Open |\n", "web#5");
        assert_eq!(rows.len(), 5);
        assert!(adf_text(&rows[4]).contains("web #5"), "{}", rows[4]);
        assert_eq!(
            rows[..4],
            status()["body"]["content"][2]["content"]
                .as_array()
                .unwrap()[..]
        );
    }

    #[test]
    fn a_story_with_no_status_comment_refuses() {
        let (jira, s) = world(&json!({"comments": [], "total": 0}).to_string());
        let file = s.home().join("row.md");
        std::fs::write(&file, "| a | b | c | d |\n").unwrap();
        let none = s.prw(&["jira", "row", "PRJ-1", "orders#207", file.to_str().unwrap()]);
        assert_eq!(none.code, 1, "{}", none.err);
        assert!(none.err.contains("status comment"), "{}", none.err);
        assert!(jira.writes().is_empty());
    }

    fn linked(words: &str, url: &str) -> Value {
        json!([{"type": "text", "text": words, "marks": [{"type": "link", "attrs": {"href": url}}]}])
    }

    const PR_207: &str = "https://github.com/acme/orders/pull/207";

    fn with_pr_cell(content: Value) -> String {
        let mut comment = status();
        comment["body"]["content"][2]["content"][2]["content"][2] = cell("tableCell", content);
        json!({"comments": [comment], "total": 1}).to_string()
    }

    fn table(list: &str) -> Vec<Value> {
        let list: Value = serde_json::from_str(list).unwrap();
        list["comments"][0]["body"]["content"][2]["content"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn replaces_the_third_row(content: Value) {
        let (jira, s) = world(&with_pr_cell(content));
        let rows = put(
            &s,
            &jira,
            "| PRJ-1 | the change | orders #207 | Merged (abc1234) |\n",
            "orders#207",
        );
        assert_eq!(rows.len(), 4, "no second row");
        assert!(
            adf_text(&rows[2]).contains("Merged (abc1234)"),
            "{}",
            rows[2]
        );
    }

    #[test]
    fn a_cell_linking_the_pr_is_its_row_whatever_its_text() {
        replaces_the_third_row(linked("#207", PR_207));
    }

    #[test]
    fn a_smart_link_to_the_pr_is_its_row() {
        replaces_the_third_row(json!([{"type": "inlineCard", "attrs": {"url": PR_207}}]));
    }

    fn adds_a_row_beside_the_link_to(url: &str) {
        let list = with_pr_cell(linked("#207", url));
        let (jira, s) = world(&list);
        let rows = put(
            &s,
            &jira,
            "| PRJ-1 | x | orders #207 | Open |\n",
            "orders#207",
        );
        assert_eq!(rows.len(), 5, "a new row");
        assert_eq!(rows[..4], table(&list)[..]);
    }

    #[test]
    fn a_link_to_the_same_number_in_another_repo_is_not_the_row() {
        adds_a_row_beside_the_link_to("https://github.com/acme/billing/pull/207");
    }

    #[test]
    fn a_link_to_a_longer_number_is_not_the_row() {
        adds_a_row_beside_the_link_to("https://github.com/acme/orders/pull/2070");
    }

    fn remove(s: &Sandbox, pr: &str) -> testkit::Run {
        s.prw(&["jira", "row", "PRJ-1", pr, "--remove"])
    }

    fn removes_only_the_third_row(list: &str) {
        let (jira, s) = world(list);
        let done = remove(&s, "orders#207");
        assert_eq!(done.code, 0, "{}", done.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one edit");
        let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
        let mut want = table(list);
        want.remove(2);
        assert_eq!(sent["body"]["content"][2]["content"], Value::Array(want));
    }

    #[test]
    fn remove_takes_off_the_prs_row_by_its_text() {
        removes_only_the_third_row(&list());
    }

    #[test]
    fn remove_takes_off_the_row_that_links_the_pr() {
        removes_only_the_third_row(&with_pr_cell(linked("#207", PR_207)));
    }

    #[test]
    fn remove_of_a_pr_with_no_row_refuses_and_sends_nothing() {
        let (jira, s) = world(&list());
        let done = remove(&s, "web#5");
        assert_eq!(done.code, 1, "{}", done.err);
        assert!(done.err.contains("web#5"), "{}", done.err);
        assert!(jira.writes().is_empty());
    }

    fn adf_text(node: &Value) -> String {
        node.to_string()
    }
}

mod act_jira_line {
    //! `prw jira line <story> "<section>" <old-line-match> <file>` changes the one line under the heading that holds the
    //! words; the rest of the comment stays byte for byte; no line or two lines that hold them are refused, nothing sent.
    use crate::common;

    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    fn text(words: &str) -> Value {
        json!([{"type": "text", "text": words}])
    }

    fn para(words: &str) -> Value {
        json!({"type": "paragraph", "content": text(words)})
    }

    fn heading(words: &str) -> Value {
        json!({"type": "heading", "attrs": {"level": 4}, "content": text(words)})
    }

    fn item(words: &str) -> Value {
        json!({"type": "listItem", "content": [para(words)]})
    }

    fn status() -> Value {
        json!({"id": "63", "body": {"type": "doc", "version": 1, "content": [
            heading("Status"),
            heading("Waiting on"),
            {"type": "bulletList", "content": [
                item("A rejected single does not yet return maxAllowedStake."),
                item("A review of billing #12."),
            ]},
            para("Twice: same words here"),
            para("Twice: same words there"),
            heading("Not changed"),
            para("A rejected single does not yet return maxAllowedStake."),
        ]}})
    }

    fn world() -> (FakeJira, Sandbox) {
        let list = json!({"comments": [status()], "total": 1}).to_string();
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-1?fields=parent",
                r#"{"fields": {}}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
                &list,
            ),
            ("PUT /rest/api/3/issue/PRJ-1/comment/63", r#"{"id": "63"}"#),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        (jira, s)
    }

    fn line(s: &Sandbox, old: &str, new: &str) -> testkit::Run {
        let file = s.home().join("line.md");
        std::fs::write(&file, new).unwrap();
        s.prw(&[
            "jira",
            "line",
            "PRJ-1",
            "Waiting on",
            old,
            file.to_str().unwrap(),
        ])
    }

    #[test]
    fn the_one_line_that_holds_the_words_is_replaced_and_the_rest_stays() {
        let (jira, s) = world();
        let done = line(
            &s,
            "does not yet return  maxAllowedStake",
            "Orders #237 adds it.\n",
        );
        assert_eq!(done.code, 0, "{}", done.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one edit");
        let sent: Value = serde_json::from_str(&writes[0].body).unwrap();
        let mut want = status()["body"].clone();
        want["content"][2]["content"][0]["content"] = json!([para("Orders #237 adds it.")]);
        assert_eq!(sent["body"], want, "only that line changes");
    }

    #[test]
    fn no_line_that_holds_the_words_refuses_and_sends_nothing() {
        let (jira, s) = world();
        let done = line(&s, "never written", "x\n");
        assert_eq!(done.code, 1, "{}", done.err);
        assert!(
            done.err.contains("No line under Waiting on holds"),
            "{}",
            done.err
        );
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn two_lines_that_hold_the_words_refuse_and_send_nothing() {
        let (jira, s) = world();
        let done = line(&s, "same words", "x\n");
        assert_eq!(done.code, 1, "{}", done.err);
        assert!(
            done.err.contains("2 lines under Waiting on hold"),
            "{}",
            done.err
        );
        assert!(done.err.contains("Give more of the line."), "{}", done.err);
        assert!(jira.writes().is_empty());
    }

    fn remove(s: &Sandbox, section: &str, old: &str) -> testkit::Run {
        s.prw(&["jira", "line", "PRJ-1", section, old, "--remove"])
    }

    fn sent(jira: &FakeJira) -> Value {
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "one edit");
        let body: Value = serde_json::from_str(&writes[0].body).unwrap();
        body["body"].clone()
    }

    #[test]
    fn remove_takes_one_list_item_and_leaves_the_rest() {
        let (jira, s) = world();
        let done = remove(&s, "Waiting on", "review of billing");
        assert_eq!(done.code, 0, "{}", done.err);
        let mut want = status()["body"].clone();
        want["content"][2]["content"]
            .as_array_mut()
            .unwrap()
            .remove(1);
        assert_eq!(sent(&jira), want);
    }

    #[test]
    fn removing_the_last_item_of_waiting_on_leaves_nothing_and_no_empty_list() {
        let list =
            json!({"comments": [{"id": "63", "body": {"type": "doc", "version": 1, "content": [
            heading("Status"),
            heading("Waiting on"),
            {"type": "bulletList", "content": [item("Only one.")]},
            heading("Not changed"),
            para("Same."),
        ]}}], "total": 1})
            .to_string();
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-1?fields=parent",
                r#"{"fields": {}}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created",
                &list,
            ),
            ("PUT /rest/api/3/issue/PRJ-1/comment/63", r#"{"id": "63"}"#),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        let done = remove(&s, "Waiting on", "Only one");
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(
            sent(&jira)["content"],
            json!([
                heading("Status"),
                heading("Waiting on"),
                para("Nothing."),
                heading("Not changed"),
                para("Same."),
            ])
        );
    }

    #[test]
    fn remove_takes_a_paragraph_line() {
        let (jira, s) = world();
        let done = remove(&s, "Not changed", "does not yet return");
        assert_eq!(done.code, 0, "{}", done.err);
        let mut want = status()["body"].clone();
        want["content"].as_array_mut().unwrap().pop();
        want["content"]
            .as_array_mut()
            .unwrap()
            .push(para("Nothing."));
        assert_eq!(sent(&jira), want);
    }

    #[test]
    fn remove_with_no_or_two_matches_refuses_and_sends_nothing() {
        let (jira, s) = world();
        let none = remove(&s, "Waiting on", "never written");
        assert_eq!(none.code, 1, "{}", none.err);
        assert!(
            none.err.contains("No line under Waiting on holds"),
            "{}",
            none.err
        );
        let two = remove(&s, "Waiting on", "same words");
        assert_eq!(two.code, 1, "{}", two.err);
        assert!(
            two.err.contains("2 lines under Waiting on hold"),
            "{}",
            two.err
        );
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn remove_under_a_missing_heading_refuses() {
        let (jira, s) = world();
        let done = remove(&s, "Nowhere", "x");
        assert_eq!(done.code, 1, "{}", done.err);
        assert!(done.err.contains("no Nowhere heading"), "{}", done.err);
        assert!(jira.writes().is_empty());
    }
}
