mod jira_time {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, open_prs_with};
    use common::jiraworld::{issue, page, SEARCH};
    use common::ticketworld::{check, jira_with, sub, T0};
    use common::World;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const WORKLOG: &str = "POST /rest/api/3/issue/PRJ-2/worklog";
    fn build_id() -> &'static str {
        session_id(Kind::Build, "PRJ-2", "orders", "")
    }

    fn entry(at: &str) -> Value {
        json!({"type": "assistant", "timestamp": format!("2026-11-04T{at}:00.000Z"), "message": {"content": "x"}})
    }

    fn log_at(w: &World, id: &str, times: &[&str]) {
        let claude = w.session(id).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let entries: Vec<Value> = times.iter().map(|at| entry(at)).collect();
        w.plant_log(&claude, &entries);
    }

    fn ends(w: &World, id: &str) {
        w.crash_end("jira", id);
    }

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
                    node(*number, "me", &format!("{ticket} Do the thing"), &json!({})),
                )
            })
            .collect();
        let none = answer(
            &["api", "graphql"],
            &["refPrefix"],
            &json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        );
        open_prs_with(&w.s, &nodes, vec![none]);
    }

    fn errors(w: &World) -> String {
        w.s.prw(&["errors", "--json"]).json()["errors"].to_string()
    }

    fn db(w: &World) -> prw_store::store::Db {
        w.s.prw(&["state", "list", "pr", "--json"]);
        prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap()
    }

    #[test]
    fn a_session_that_ends_logs_its_worked_time_on_its_subtask_once() {
        let (w, jira) = world(
            &[parent("PRJ-2"), (WORKLOG.into(), r#"{"id": "1"}"#.into())],
            false,
        );
        let id = start(&w, "b", "build", "PRJ-2", None);
        assert_eq!(id, build_id());
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        ends(&w, &id);
        check(&w, "2026-11-04T11:00:00Z");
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
    fn each_part_of_a_ticket_logs_its_own_time_on_the_ticket_and_closes_its_error() {
        let (w, jira) = world(
            &[parent("PRJ-2"), (WORKLOG.into(), r#"{"id": "1"}"#.into())],
            false,
        );
        let parts = ["orders", "auth"].map(|repo| {
            let ticket = format!("PRJ-2@{repo}");
            let id = start(&w, repo, "build", &ticket, None);
            log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
            let source = format!("jira-worklog:{id}:{ticket}");
            let what = format!("{ticket}: its time in Jira failed");
            let run = w.s.prw(&["report", &what]);
            assert_eq!(run.code, 0, "{}", run.err);
            let named = db(&w).write(|tx| {
                tx.exec(
                    "update errors set source = ?1 where source = 'report'",
                    [&source],
                )
            });
            assert_eq!(named.unwrap(), 1);
            id
        });
        for id in &parts {
            ends(&w, id);
        }
        github(&w, &[]);
        check(&w, "2026-11-04T11:00:00Z");
        let times: Vec<(String, i64)> = logged(&jira)
            .into_iter()
            .map(|(key, seconds, _)| (key, seconds))
            .collect();
        assert_eq!(times, vec![("PRJ-2".to_string(), 900); 2]);
        let open: i64 = db(&w)
            .rx()
            .query_row(
                "select count(*) from errors where recovered_at is null",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(open, 0, "{}", errors(&w));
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
        check(&w, "2026-11-04T11:00:00Z");
        w.sheet();
        assert_eq!(logged(&jira), []);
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
        check(&w, "2026-11-04T11:00:00Z");
        assert!(logged(&jira).is_empty(), "no parent: a story");
    }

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
            .filter(|word| word != "comment")
            .collect();
        assert_eq!(
            order,
            ["worklog", "transitions", "transitions"],
            "the time first"
        );
        assert_eq!(logged(&jira).len(), 1);

        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40", "10:46"]);
        ends(&w, &id);
        check(&w, "2026-11-04T11:00:00Z");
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
            conn.write(|tx| {
                tx.exec(
                    "INSERT INTO pictures (tbl, key, at, facts) VALUES ('pr', ?1, 0, ?2)",
                    prw_store::store::params![pr, json!({"key": pr, "ticket": ticket}).to_string()],
                )
            })
            .unwrap();
            conn.write(|tx| {
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                    prw_store::store::params![
                        format!("note:pushed:{pr}"),
                        json!({"sha": "abc", "ids": [], "own": id}).to_string()
                    ],
                )
            })
            .unwrap();
        }
        log_at(&w, &id, &["10:00", "10:05", "10:30", "10:40"]);
        ends(&w, &id);
        check(&w, "2026-11-04T11:00:00Z");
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
        check(&w, "2026-11-04T11:00:00Z");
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
        let done = check(&w, "2026-11-04T10:41:00Z");
        assert_eq!(done["jira"]["state"], "done", "{done}");
        assert!(
            errors(&w).contains("PRJ-2: its time in Jira failed"),
            "{}",
            errors(&w)
        );
        assert_eq!(logged(&jira).len(), 1, "one attempt at the check");
        ends(&w, &id);
        check(&w, "2026-11-04T11:00:00Z");
        assert_eq!(logged(&jira).len(), 2, "the failed post and the retry");
        assert_eq!(logged(&jira).last().unwrap().1, 900);
    }

    #[test]
    fn time_jira_already_has_is_not_posted_again_when_the_mark_was_lost() {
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
        check(&w, "2026-11-04T11:00:00Z");
        assert!(
            logged(&jira).is_empty(),
            "the time is there: nothing posted"
        );
        w.sheet();
        assert_eq!(logged(&jira), []);
        let marks: String = db(&w)
            .rx()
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
        check(&w, "2026-11-04T11:00:00Z");
        assert_eq!(logged(&jira).len(), 1);
    }
}

mod jira_words {
    use crate::common;
    use std::fmt::Write as _;

    use common::jiraworld::SEARCH;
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
        let subs: String = subtasks.iter().fold(String::new(), |mut out, k| {
            let _ = write!(out, "<subtask id=\"1\">{k}</subtask>");
            out
        });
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
    fn each_word_with_no_login_says_to_paste_a_token_in_settings() {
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
            assert!(
                run.err.contains("paste a token in Settings › Jira"),
                "{words:?}: {}",
                run.err
            );
        }
        assert!(jira.seen().is_empty(), "nothing was asked of Jira");
    }

    #[test]
    fn login_saves_the_email_and_token_in_the_password_store() {
        let s = Sandbox::new(PRW);
        let run = s.prw_with(&[], "me@example.test\nsecret-token\n", &["jira", "login"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains("Saved. Kept in"), "{}", run.out);
        assert!(!s.home().join(".config/jira/credentials").exists());
        let stored = s.github_tokens();
        let body = stored["pr-watch-jira/jira"].as_str().expect("stored jira");
        assert!(
            body.contains("me@example.test") && body.contains("secret-token"),
            "{body}"
        );
        assert!(!std::fs::read_to_string(s.state().join("config.json"))
            .unwrap()
            .contains("secret-token"));
    }

    #[test]
    fn credential_prints_site_email_and_token_or_fails_with_empty_stdout() {
        let s = Sandbox::new(PRW);
        let missing = s.prw(&["jira", "credential"]);
        assert_eq!(missing.code, 1);
        assert!(missing.out.is_empty(), "{}", missing.out);
        assert_eq!(missing.err.lines().count(), 1, "{}", missing.err);

        s.config(&json!({"jira_site": "https://acme.atlassian.net/"}).to_string());
        s.jira_login();
        let got = s.prw(&["jira", "credential"]);
        assert_eq!(got.code, 0, "{}", got.err);
        assert_eq!(
            got.out,
            "JIRA_SITE=https://acme.atlassian.net\nJIRA_EMAIL=me@example.test\nJIRA_TOKEN=secret-token\n"
        );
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
        std::fs::remove_dir_all(s.home().join("tickets")).unwrap();
        assert_eq!(s.prw(&["jira", "sync", "PRJ-2", "billing"]).code, 0);
        assert!(s
            .home()
            .join("tickets/_external/billing/PRJ-100/PRJ-1/PRJ-2.xml")
            .is_file());
        assert!(jira.writes().is_empty());
    }

    fn searched(answer: &Value, text: &str) -> (String, Value, bool) {
        let jira = FakeJira::start(&[(SEARCH, &answer.to_string())]);
        let s = sandbox(&jira);
        let run = s.prw(&["jira", "search", text]);
        assert_eq!(run.code, 0, "{}", run.err);
        let asked = serde_json::from_str(&jira.seen()[0].body).unwrap();
        (run.out, asked, jira.writes().is_empty())
    }

    #[test]
    fn search_lists_the_tickets_whose_text_holds_the_words() {
        let found = json!({"issues": [{"key": "OPS-412", "fields": {"summary": "Schema checks for ops",
            "status": {"name": "In Progress"}}}]});
        let (out, asked, wrote_nothing) = searched(&found, "SHP-768");
        assert_eq!(out.trim(), "OPS-412 · In Progress · Schema checks for ops");
        assert_eq!(asked["jql"], r#"text ~ "\"SHP-768\"""#);
        assert_eq!(asked["maxResults"], 10);
        assert!(wrote_nothing);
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
    fn jira_parent_sends_the_parent_and_prints_it() {
        let jira = FakeJira::start(&[
            ("PUT /rest/api/3/issue/PRJ-2", ""),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=parent",
                r#"{"fields": {"parent": {"key": "PRJ-7"}}}"#,
            ),
        ]);
        let s = sandbox(&jira);
        let run = s.prw(&["jira", "parent", "PRJ-2", "PRJ-7"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains("PRJ-2 parent: PRJ-7"), "{}", run.out);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].path, "/rest/api/3/issue/PRJ-2");
        assert_eq!(
            serde_json::from_str::<Value>(&writes[0].body).unwrap(),
            json!({"fields": {"parent": {"key": "PRJ-7"}}})
        );
    }

    fn assigned(jira: &FakeJira) -> Vec<Value> {
        jira.writes()
            .iter()
            .filter(|one| one.method == "PUT" && one.path == "/rest/api/3/issue/PRJ-2/assignee")
            .map(|one| serde_json::from_str(&one.body).unwrap())
            .collect()
    }

    fn people_jira(people: &str) -> FakeJira {
        FakeJira::start(&[
            ("PUT /rest/api/3/issue/PRJ-2/assignee", ""),
            ("GET /rest/api/3/user/search", people),
            (
                "GET /rest/api/3/myself",
                r#"{"accountId": "me-id", "displayName": "Me Self"}"#,
            ),
        ])
    }

    #[test]
    fn jira_assign_with_one_match_sends_its_account_id() {
        let jira = people_jira(
            r#"[{"accountId":"d-1","displayName":"Dora Kay","active":true},
            {"accountId":"d-2","displayName":"Dora Kayla","active":true}]"#,
        );
        let s = sandbox(&jira);
        let run = s.prw(&["jira", "assign", "PRJ-2", "Dora Kay"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains("PRJ-2 assignee: Dora Kay"), "{}", run.out);
        assert_eq!(assigned(&jira), vec![json!({"accountId": "d-1"})]);
    }

    #[test]
    fn jira_assign_with_two_matches_lists_them_and_sends_nothing() {
        let jira = people_jira(
            r#"[{"accountId":"a-1","displayName":"Ann Lee","active":true},
            {"accountId":"a-2","displayName":"Ann Lee","active":true}]"#,
        );
        let s = sandbox(&jira);
        let twice = s.prw(&["jira", "assign", "PRJ-2", "Ann Lee"]);
        assert_eq!(twice.code, 1, "{}", twice.err);
        assert!(
            twice.err.contains("a-1") && twice.err.contains("a-2"),
            "{}",
            twice.err
        );
        let never = s.prw(&["jira", "assign", "PRJ-2", "Zed"]);
        assert_eq!(never.code, 1, "{}", never.err);
        assert!(never.err.contains("'Zed'"), "{}", never.err);
        assert!(jira.writes().is_empty(), "nothing is sent");
    }

    #[test]
    fn jira_assign_me_assigns_you() {
        let jira = people_jira("[]");
        let s = sandbox(&jira);
        let run = s.prw(&["jira", "assign", "PRJ-2", "me"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains("PRJ-2 assignee: Me Self"), "{}", run.out);
        assert_eq!(assigned(&jira), vec![json!({"accountId": "me-id"})]);
        assert!(
            !jira
                .seen()
                .iter()
                .any(|one| one.path.contains("user/search")),
            "me is not looked up"
        );
    }

    #[test]
    fn jira_sprint_moves_a_ticket_into_the_active_or_named_sprint() {
        let jira = FakeJira::start(&[
            (
                "GET /rest/agile/1.0/board?projectKeyOrId=PRJ&type=scrum",
                r#"{"values": [{"id": 7}]}"#,
            ),
            (
                "GET /rest/agile/1.0/board/7/sprint?state=active,future",
                r#"{"values": [{"id": 42, "name": "Sprint 42", "state": "active"}, {"id": 43, "name": "Sprint 43", "state": "future"}]}"#,
            ),
            ("POST /rest/agile/1.0/sprint/42/issue", ""),
            ("POST /rest/agile/1.0/sprint/43/issue", ""),
        ]);
        let s = sandbox(&jira);
        let active = s.prw(&["jira", "sprint", "PRJ-2", "active"]);
        assert_eq!(active.code, 0, "{}", active.err);
        assert!(
            active.out.contains("PRJ-2 sprint: Sprint 42"),
            "{}",
            active.out
        );
        let named = s.prw(&["jira", "sprint", "PRJ-2", "Sprint 43"]);
        assert_eq!(named.code, 0, "{}", named.err);
        assert!(
            named.out.contains("PRJ-2 sprint: Sprint 43"),
            "{}",
            named.out
        );
        let writes: Vec<(String, Value)> = jira
            .writes()
            .into_iter()
            .map(|one| (one.path, serde_json::from_str(&one.body).unwrap()))
            .collect();
        assert_eq!(
            writes,
            vec![
                (
                    "/rest/agile/1.0/sprint/42/issue".into(),
                    json!({"issues": ["PRJ-2"]})
                ),
                (
                    "/rest/agile/1.0/sprint/43/issue".into(),
                    json!({"issues": ["PRJ-2"]})
                ),
            ]
        );
    }

    #[test]
    fn changes_names_what_moved_since_mark_and_attachments_saves_the_files() {
        let found = |updated: &str| {
            json!({"issues": [{"key": "PRJ-1", "fields": {"updated": updated, "summary": "A story", "status": {"name": "In Progress"}}}]}).to_string()
        };
        let search = "POST /rest/api/3/search/jql";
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
            let name = repo.rsplit('/').next().unwrap_or_default();
            json!({"call": "POST graphql",
                "has": [format!("pullRequest(number: {number})"), format!("name={name}")],
                "body": {"data": {"repository": {"again": body}}}})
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
        let dry = s.prw(&["jira", "comment", "PRJ-1", path, "--dry-run"]);
        assert_eq!(dry.code, 0, "{}", dry.err);
        assert_eq!(
            serde_json::from_str::<Value>(&dry.out).unwrap()["type"],
            "doc"
        );
        assert!(jira.seen().is_empty(), "a dry run asks Jira nothing");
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
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let kept: i64 = db
            .rx()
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
}

mod act_jira_comment {
    use crate::common;

    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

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
            (
                "GET /rest/api/3/issue/PRJ-1/comment/77",
                r#"{"id": "77", "body": {"type": "doc", "version": 1, "content": []}}"#,
            ),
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

        let limits =
            json!({"kind": "plan", "folders": [s.home()], "jira_keys": ["PRJ-1"]}).to_string();
        let ask = |command: &str| {
            let call =
                json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
            s.prw_with(&[], &call.to_string(), &["guard", &limits])
        };
        assert_eq!(ask("ticket-workflow jira comment PRJ-1 note.md").code, 0);
        let other = ask("ticket-workflow jira comment PRJ-9 note.md");
        assert_eq!(other.code, 2, "{}", other.err);
        assert!(other.err.contains("PRJ-9"), "{}", other.err);
        assert_eq!(
            jira.writes().len(),
            2,
            "the refused comment never reached Jira"
        );
    }
}

mod act_jira_create {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{get, jira_with_create, open_started, serve_at, story};
    use common::ticketworld::{say, world_of, T0};
    use serde_json::{json, Value};

    #[test]
    fn a_ticket_is_created_once_on_your_press_and_a_likely_duplicate_waits_for_your_answer() {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the gift flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        common::ticketworld::check(&w, T0);
        let before = jira.writes().len();
        let server = serve_at(&w, "act", T0);
        let id = open_started(&server, "Chat", &json!({"about": "retry"}));
        let session = session_id(Kind::Chat, &id, "", "");
        let run = |words: &[&str]| say(&w, (session, "act"), words);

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

        let version = draft["version"].as_i64();
        let held = server
            .draft_press(
                &id,
                version,
                &prw_answers::newticket::DraftPress::Create { anyway: false },
            )
            .json();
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

        let made = server
            .draft_press(
                &id,
                version,
                &prw_answers::newticket::DraftPress::Create { anyway: true },
            )
            .json();
        assert_eq!(made["ok"], true, "{made}");
        let writes = jira.writes();
        assert_eq!(writes.len(), before + 1, "{writes:?}");
        let sent: Value = serde_json::from_str(&writes[before].body).unwrap();
        assert_eq!(sent["fields"]["description"]["type"], "doc");
        assert!(sent["fields"]["description"]
            .to_string()
            .contains("Stop after three tries."));
        assert_eq!(sent["fields"]["customfield_10300"]["id"], "1");
        let again = server
            .draft_press(
                &id,
                None,
                &prw_answers::newticket::DraftPress::Create { anyway: true },
            )
            .json();
        assert_eq!(again["ok"], false);
        assert_eq!(jira.writes().len(), before + 1);
        server.stop();
    }
}

mod act_jira_foreign {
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
            &json!({"start": {"status": "In Progress", "how": "auto"}, "pr": {"status": "In Progress", "how": "auto"},
            "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "auto"}}),
        );
        open_prs(
            &s,
            &[(167, node(167, "me", "PRJ-2 Add the thing", &json!({})))],
        );
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    }
}

mod act_jira_move {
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

        let limits =
            json!({"kind": "build", "folders": [s.home()], "jira_keys": ["PRJ-1"]}).to_string();
        let ask = |command: &str| {
            let call =
                json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": s.home()});
            s.prw_with(&[], &call.to_string(), &["guard", &limits])
        };
        assert_eq!(ask("ticket-workflow jira transition PRJ-1 31").code, 0);
        assert_eq!(
            ask("ticket-workflow jira transition PRJ-9").code,
            0,
            "listing is a read"
        );
        assert_eq!(ask("ticket-workflow jira transition PRJ-9 31").code, 2);
    }
}

mod act_jira_qa {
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
        let mut status = comment(
            "77",
            &[
                heading("Status"),
                paragraph("built"),
                heading("For QA"),
                paragraph("No: not yet"),
            ],
        );
        status["author"] = json!({"accountId": "me-id"});
        let chatter = comment("78", &[paragraph("a teammate's words")]);
        let mut teammates = comment("79", &[paragraph("Status update: on staging")]);
        teammates["author"] = json!({"accountId": "other-id"});
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-2?fields=parent",
                r#"{"fields": {"parent": {"key": "PRJ-1"}}}"#,
            ),
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
            (LIST, &comments(&[teammates, chatter.clone(), status])),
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
        assert_eq!(ask("ticket-workflow jira qa PRJ-2 qa.md").code, 0);
        let other = ask("ticket-workflow jira qa PRJ-9 qa.md");
        assert_eq!(other.code, 2, "{}", other.err);
        assert!(other.err.contains("PRJ-9"), "{}", other.err);
        assert_eq!(
            jira.writes().len(),
            1,
            "the refused note never reached Jira"
        );
    }

    #[test]
    fn a_move_takes_the_words_of_the_storys_comment_and_refuses_an_early_qa_note() {
        let status = comment(
            "77",
            &[
                heading("Status"),
                heading("Differs from the ticket"),
                paragraph("Nothing."),
                heading("For QA"),
                paragraph("No: not yet"),
            ],
        );
        let mut own = status;
        own["author"] = json!({"accountId": "me-id", "displayName": "Me"});
        let jira = FakeJira::start(&[
            (LIST, &comments(&[own])),
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
            ("PUT /rest/api/3/issue/PRJ-1/comment/77", r#"{"id": "77"}"#),
            ("POST /rest/api/3/issue/PRJ-2/transitions", ""),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions",
                r#"{"transitions": []}"#,
            ),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status",
                r#"{"key": "PRJ-2", "fields": {"status": {"name": "Closed", "statusCategory": {"key": "done"}}}}"#,
            ),
        ]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"jira_site": jira.url}).to_string());
        s.jira_login();
        story_of_two(&s, false);
        let file = s.home().join("words.md");
        let path = file.to_str().unwrap();

        std::fs::write(&file, "#### For QA\nYes: open the orders page.\n").unwrap();
        let early = s.prw(&["jira", "transition", "PRJ-2", "31", "--words", path]);
        assert_eq!(early.code, 1, "{}", early.out);
        assert!(early.err.contains("PRJ-3"), "{}", early.err);
        assert!(jira.writes().is_empty(), "nothing moved, nothing written");

        std::fs::write(&file, "#### Differs from the ticket\nTwo columns.\n").unwrap();
        let moved = s.prw(&["jira", "transition", "PRJ-2", "31", "--words", path]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        assert!(
            moved.out.contains("/browse/PRJ-1?focusedCommentId=77"),
            "{}",
            moved.out
        );
        let writes = jira.writes();
        assert_eq!(writes.len(), 2, "one move, one edit");
        assert!(
            writes[1].body.contains("Two columns."),
            "{}",
            writes[1].body
        );
        assert!(writes[1].body.contains("No: not yet"), "{}", writes[1].body);

        let owed = s.prw(&["jira", "transition", "PRJ-2", "31"]);
        assert!(owed.out.contains("Owed: "), "{}", owed.out);
    }

    fn keep_read(s: &Sandbox, rows: &[Value]) {
        s.prw(&["state", "list", "pr", "--json"]);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let read = json!({"rows": rows, "family": []});
        db.write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO serve (name, value) VALUES ('tickets-read', ?1)",
                [read.to_string()],
            )
        })
        .unwrap();
    }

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
            json!({"key": format!("orders#{number}"), "head": "a000001", "base": "main", "title": "t", "author": "ann",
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
        let mut status = comment(
            "77",
            &[
                heading("Status"),
                paragraph("built"),
                heading("For QA"),
                paragraph("The two new columns show."),
            ],
        );
        status["author"] = json!({"accountId": "me-id"});
        let parent = r#"{"fields": {"parent": {"key": "PRJ-1"}}}"#;
        let jira = FakeJira::start(&[
            ("GET /rest/api/3/issue/PRJ-2?fields=parent", parent),
            ("GET /rest/api/3/issue/PRJ-3?fields=parent", parent),
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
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
                row("PRJ-4", false),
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
}

mod act_jira_worklog {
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
}

mod act_jira_writes {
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
    use crate::common;

    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    fn cell(kind: &str, content: &Value) -> Value {
        json!({"type": kind, "content": [{"type": "paragraph", "content": content}]})
    }

    fn text(words: &str) -> Value {
        json!([{"type": "text", "text": words}])
    }

    fn row(pr: &str, state: &str) -> Value {
        json!({"type": "tableRow", "content": [
            cell("tableCell", &text("PRJ-1")),
            cell("tableCell", &text("the change")),
            cell("tableCell", &text(pr)),
            cell("tableCell", &text(state)),
        ]})
    }

    fn smart_link() -> Value {
        json!({"type": "inlineCard", "attrs": {"url": "https://jira.example/browse/PRJ-9"}})
    }

    fn status() -> Value {
        let header = json!({"type": "tableRow", "content": [
            cell("tableHeader", &text("Subtask")), cell("tableHeader", &text("What")),
            cell("tableHeader", &text("Pull request")), cell("tableHeader", &text("State")),
        ]});
        let mut mine = row("orders #207", "Open");
        mine["content"][1] = cell("tableCell", &json!([smart_link()]));
        json!({"id": "63", "author": {"accountId": "me-id"}, "body": {"type": "doc", "version": 1, "content": [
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
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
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

    fn adf_text(node: &Value) -> String {
        node.to_string()
    }
}

mod act_jira_line {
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
        json!({"id": "63", "author": {"accountId": "me-id"}, "body": {"type": "doc", "version": 1, "content": [
            heading("Status"),
            heading("Waiting on"),
            {"type": "bulletList", "content": [
                item("An unpaid basket does not yet return maxGiftWrapFees."),
                item("A review of billing #12."),
            ]},
            para("Twice: same words here"),
            para("Twice: same words there"),
            heading("Not changed"),
            para("An unpaid basket does not yet return maxGiftWrapFees."),
        ]}})
    }

    fn world() -> (FakeJira, Sandbox) {
        let list = json!({"comments": [status()], "total": 1}).to_string();
        let jira = FakeJira::start(&[
            (
                "GET /rest/api/3/issue/PRJ-1?fields=parent",
                r#"{"fields": {}}"#,
            ),
            ("GET /rest/api/3/myself", r#"{"accountId": "me-id"}"#),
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
            "does not yet return  maxGiftWrapFees",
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
}
