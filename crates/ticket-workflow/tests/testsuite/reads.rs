mod read_pr_head {
    use crate::common;

    use common::chatworld::{jira_with_create, story};
    use common::gitworld::git;
    use common::ticketworld::world_of;
    use serde_json::json;

    #[test]
    fn a_name_only_the_pr_head_has_is_found_there_and_not_at_main() {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the gift flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let remote = common::gitworld::remote(&w.s);
        git(
            &w.s,
            &remote.teammate,
            &["push", "-q", "origin", "HEAD:refs/pull/190/head"],
        );
        w.s.world(&json!({"answers": []}).to_string());

        let on_pr =
            w.s.prw(&["read", "pr", "orders", "190", "grep", "the thing"]);
        assert_eq!(on_pr.code, 0, "{}", on_pr.err);
        assert_eq!(on_pr.out, "acme/orders\nb.txt:1:the thing\n");
        let on_main = w.s.prw(&["read", "code", "orders", "the thing"]);
        assert_eq!(on_main.code, 0, "{}", on_main.err);
        assert!(on_main.out.ends_with("no match\n"), "{}", on_main.out);
        assert_eq!(
            w.s.prw(&["read", "pr", "orders", "190", "grep", "-x"]).code,
            2
        );
    }
}

mod read_usage {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::PRW;
    use testkit::Sandbox;

    fn usage(s: &Sandbox, id: &str, kind: &str) -> String {
        usage_under(s, id, kind, "")
    }

    fn usage_under(s: &Sandbox, id: &str, row: &str, guarded: &str) -> String {
        let run = s.prw(&["state", "list", "pr", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, ?2, '', '', '', '', '', 1, 'live')",
                [id, row],
            )
        })
        .unwrap();
        let env = [("PR_WATCH_BACKGROUND", id), ("PRW_SESSION_KIND", guarded)];
        let run = s.prw_with(&env, "", &["read", "pr"]);
        assert_ne!(run.code, 0, "{}", run.out);
        run.err
    }

    #[test]
    fn a_review_session_s_read_usage_names_only_its_own_reads() {
        let s = Sandbox::new(PRW);
        let line = usage(&s, session_id(Kind::Review, "", "orders", "190"), "review");
        for read in ["refs", "code <repo>", "pr <repo>", "prs", "log <repo>"] {
            assert!(line.contains(read), "{read} is missing: {line}");
        }
        for other in ["list", "<address>", "ticket <KEY>", "board", "session <id>"] {
            assert!(!line.contains(other), "{other} is not a review's: {line}");
        }
    }

    #[test]
    fn a_short_pass_s_read_usage_follows_the_kind_its_guard_holds_it_to() {
        let s = Sandbox::new(PRW);
        let id = session_id(Kind::Review, "", "orders", "190");
        let line = usage_under(&s, id, "check", "review");
        assert!(
            line.contains("code <repo>[@<commit>] <pattern> [<path>]"),
            "{line}"
        );
        assert!(!line.contains("not this session's read"), "{line}");
    }

    #[test]
    fn a_chat_s_read_usage_still_names_the_list() {
        let s = Sandbox::new(PRW);
        let line = usage(&s, "c0ffee00", "chat");
        for read in [
            "list",
            "<address>",
            "ticket <KEY>",
            "board",
            "pr <repo>",
            "session <id>",
        ] {
            assert!(line.contains(read), "{read} is missing: {line}");
        }
    }

    #[test]
    fn a_session_that_reads_only_refs_gets_the_refs_forms_and_is_told_code_is_not_its_read() {
        let s = Sandbox::new(PRW);
        let line = usage(&s, session_id(Kind::Fix, "", "orders", "190"), "fix");
        assert!(
            line.contains("refs sync | refs status | refs ls <repo> [<dir>] | refs show <repo> <path> | refs grep"),
            "{line}"
        );
        assert!(line.contains("; code is not this session's read"), "{line}");
        assert!(!line.contains("refs ..."), "{line}");
        for call in [
            "refs ls ",
            "refs show ",
            "refs grep ",
            "refs diff ",
            "refs permalink ",
        ] {
            assert!(line.contains(call), "{call} is missing: {line}");
        }
        assert!(
            !line.contains("| ls ") && !line.contains("| show "),
            "{line}"
        );
    }
}

mod libfile_pom {
    use crate::common::PRW;
    use testkit::Sandbox;

    #[test]
    fn a_pom_in_the_maven_cache_is_shown_and_found_but_a_sha1_is_refused() {
        let s = Sandbox::new(PRW);
        let version = s.home().join(".m2/repository/acme/platform/1.0-SNAPSHOT");
        std::fs::create_dir_all(&version).unwrap();
        std::fs::write(
            version.join("platform-1.0-SNAPSHOT.pom"),
            "<plugin>x</plugin>\n",
        )
        .unwrap();
        std::fs::write(
            version.join("platform-1.0-SNAPSHOT.pom.sha1"),
            "plugin abc\n",
        )
        .unwrap();
        let pom = version.join("platform-1.0-SNAPSHOT.pom");
        let sha = version.join("platform-1.0-SNAPSHOT.pom.sha1");

        let shown = s.prw(&["libfile", pom.to_str().unwrap()]);
        assert_eq!(shown.code, 0, "{}", shown.err);
        assert!(shown.out.contains("<plugin>x</plugin>"), "{}", shown.out);

        let found = s.prw(&["libfile", version.to_str().unwrap(), "--grep", "plugin"]);
        assert_eq!(found.code, 0, "{}", found.err);
        assert!(
            found.out.contains("platform-1.0-SNAPSHOT.pom"),
            "{}",
            found.out
        );
        assert!(!found.out.contains(".sha1"), "{}", found.out);

        let refused = s.prw(&["libfile", sha.to_str().unwrap()]);
        assert_eq!(refused.code, 2, "{}", refused.out);
        assert!(
            refused.err.contains("not in a package cache"),
            "{}",
            refused.err
        );
    }

    #[cfg(unix)]
    fn platform(s: &Sandbox, poms: &[(&str, &str)]) -> std::path::PathBuf {
        let platform = s.home().join(".m2/repository/acme/platform");
        for (version, text) in poms {
            let folder = platform.join(version);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(format!("platform-{version}.pom")), text).unwrap();
        }
        platform
    }

    #[cfg(unix)]
    fn set_mode(folder: &std::path::Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[cfg(unix)]
    fn locked(folder: &std::path::Path) -> bool {
        set_mode(folder, 0o000);
        if std::fs::read_dir(folder).is_ok() {
            set_mode(folder, 0o755);
            eprintln!("not run: this user is not refused by a file mode");
            return false;
        }
        true
    }

    #[cfg(unix)]
    #[test]
    fn a_grep_skips_a_folder_it_cannot_read_and_counts_it_under_its_hits() {
        let s = Sandbox::new(PRW);
        let platform = platform(
            &s,
            &[
                ("1.0", "<plugin>x</plugin>\n"),
                ("2.0", "<plugin>x</plugin>\n"),
            ],
        );
        let unreadable = platform.join("2.0");
        if !locked(&unreadable) {
            return;
        }

        let found = s.prw(&["libfile", platform.to_str().unwrap(), "--grep", "plugin"]);
        set_mode(&unreadable, 0o755);

        assert_eq!(found.code, 0, "{} {}", found.out, found.err);
        assert!(found.out.contains("1.0/platform-1.0.pom"), "{}", found.out);
        assert!(!found.out.contains("platform-2.0.pom"), "{}", found.out);
        assert!(
            found
                .out
                .ends_with("-- 1 folder or file could not be read\n"),
            "{}",
            found.out
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_grep_with_no_hit_says_what_it_could_not_read() {
        let s = Sandbox::new(PRW);
        let platform = platform(
            &s,
            &[
                ("1.0", "<build>x</build>\n"),
                ("2.0", "<plugin>x</plugin>\n"),
            ],
        );
        let unreadable = platform.join("2.0");
        if !locked(&unreadable) {
            return;
        }

        let none = s.prw(&["libfile", platform.to_str().unwrap(), "--grep", "plugin"]);
        set_mode(&unreadable, 0o755);

        assert_eq!(none.code, 1, "{} {}", none.out, none.err);
        assert!(none.err.contains("no file holds plugin"), "{}", none.err);
        assert!(
            none.err.contains("1 folder or file could not be read"),
            "{}",
            none.err
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_grep_of_a_folder_it_cannot_read_fails_whole() {
        let s = Sandbox::new(PRW);
        let platform = platform(&s, &[("1.0", "<plugin>x</plugin>\n")]);
        if !locked(&platform) {
            return;
        }

        let failed = s.prw(&["libfile", platform.to_str().unwrap(), "--grep", "plugin"]);
        set_mode(&platform, 0o755);

        assert_eq!(failed.code, 2, "{} {}", failed.out, failed.err);
        assert!(failed.err.contains("could not be read"), "{}", failed.err);
    }

    #[cfg(unix)]
    #[test]
    fn a_find_skips_a_folder_it_cannot_read_and_counts_it_under_its_names() {
        let s = Sandbox::new(PRW);
        let platform = platform(&s, &[("1.0", "x\n"), ("2.0", "x\n")]);
        let unreadable = platform.join("2.0");
        if !locked(&unreadable) {
            return;
        }

        let found = s.prw(&["libfile", platform.to_str().unwrap(), "--find", "platform"]);
        set_mode(&unreadable, 0o755);

        assert_eq!(found.code, 0, "{} {}", found.out, found.err);
        assert!(found.out.contains("1.0/platform-1.0.pom"), "{}", found.out);
        assert!(!found.out.contains("platform-2.0.pom"), "{}", found.out);
        assert!(
            found
                .out
                .ends_with("-- 1 folder or file could not be read\n"),
            "{}",
            found.out
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_find_with_no_hit_says_how_many_folders_and_jars_it_could_not_read() {
        let s = Sandbox::new(PRW);
        let platform = platform(&s, &[("1.0", "x\n"), ("2.0", "x\n")]);
        std::fs::write(platform.join("1.0/broken.jar"), "not a zip\n").unwrap();
        let unreadable = platform.join("2.0");
        if !locked(&unreadable) {
            return;
        }

        let none = s.prw(&[
            "libfile",
            platform.to_str().unwrap(),
            "--find",
            "platform-2.0",
        ]);
        set_mode(&unreadable, 0o755);

        assert_eq!(none.code, 1, "{} {}", none.out, none.err);
        assert!(
            none.err.contains("no folder or entry holds platform-2.0"),
            "{}",
            none.err
        );
        assert!(
            none.err
                .trim_end()
                .ends_with("; 2 folders or files could not be read"),
            "{}",
            none.err
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_find_and_a_grep_count_a_jar_they_cannot_open() {
        let s = Sandbox::new(PRW);
        let platform = platform(&s, &[("1.0", "<plugin>x</plugin>\n")]);
        std::fs::write(platform.join("1.0/broken.jar"), "not a zip\n").unwrap();
        let folder = platform.to_str().unwrap();

        for (flag, word) in [("--find", "platform"), ("--grep", "plugin")] {
            let found = s.prw(&["libfile", folder, flag, word]);

            assert_eq!(found.code, 0, "{flag}: {} {}", found.out, found.err);
            assert!(
                found.out.contains("1.0/platform-1.0.pom"),
                "{flag}: {}",
                found.out
            );
            assert!(
                found
                    .out
                    .ends_with("-- 1 folder or file could not be read\n"),
                "{flag}: {}",
                found.out
            );
        }
    }
}

mod guard_plain_reads {
    use crate::common;

    use common::guardworld::{bash, limits, refused, world, KINDS};

    #[test]
    fn a_plan_session_may_search_code_and_not_open_its_page() {
        let (s, folder) = world();
        let plan = limits("plan", &folder, &[]);

        let found = bash(&s, &plan, &folder, "ticket-workflow read code o/r x");
        assert_eq!(found.code, 0, "{}", found.err);
        for command in [
            "ticket-workflow read checks o/r 1",
            "gh search code x --owner o",
            "gh search repos x",
        ] {
            let run = bash(&s, &plan, &folder, command);
            assert!(refused(&run), "{command}: {} {}", run.code, run.err);
        }
    }

    #[test]
    fn a_review_session_may_search_prs_and_not_open_their_page() {
        let (s, folder) = world();
        let review = limits("review", &folder, &[]);

        let found = bash(&s, &review, &folder, "pr-watch read prs --search x");
        assert_eq!(found.code, 0, "{}", found.err);
        for command in [
            "gh search prs x --web",
            "gh search prs x -w",
            "gh search repos x",
        ] {
            let run = bash(&s, &review, &folder, command);
            assert!(refused(&run), "{command}: {} {}", run.code, run.err);
        }
    }

    #[test]
    fn a_review_session_may_read_code() {
        let (s, folder) = world();
        let review = limits("review", &folder, &[]);

        let found = bash(&s, &review, &folder, "pr-watch read code o/r x");
        assert_eq!(found.code, 0, "{}", found.err);
        for command in [
            "gh search code x --web",
            "gh search code x -w",
            "gh search repos x",
        ] {
            let run = bash(&s, &review, &folder, command);
            assert!(refused(&run), "{command}: {} {}", run.code, run.err);
        }
    }

    #[test]
    fn a_build_session_may_search_prs_and_not_open_their_page() {
        let (s, folder) = world();
        let build = limits("build", &folder, &[]);

        for command in [
            "ticket-workflow read prs --search API-1",
            "ticket-workflow read prs orders --state all",
        ] {
            let found = bash(&s, &build, &folder, command);
            assert_eq!(found.code, 0, "{command}: {}", found.err);
        }
        for command in [
            "gh search prs x --web",
            "gh search prs x -w",
            "gh search repos x",
        ] {
            let run = bash(&s, &build, &folder, command);
            assert!(refused(&run), "{command}: {} {}", run.code, run.err);
        }
    }

    #[test]
    fn a_plan_session_may_search_prs_and_not_open_their_page() {
        let (s, folder) = world();
        let plan = limits("plan", &folder, &[]);

        for command in [
            "ticket-workflow read prs --search API-1",
            "ticket-workflow read prs orders --state merged",
        ] {
            let found = bash(&s, &plan, &folder, command);
            assert_eq!(found.code, 0, "{command}: {}", found.err);
        }
        for command in [
            "gh search prs x --web",
            "gh search prs x -w",
            "gh search repos x",
        ] {
            let run = bash(&s, &plan, &folder, command);
            assert!(refused(&run), "{command}: {} {}", run.code, run.err);
        }
    }

    #[test]
    fn a_build_session_may_read_code() {
        let (s, folder) = world();
        let build = limits("build", &folder, &[]);

        let found = bash(&s, &build, &folder, "ticket-workflow read code o/r x");
        assert_eq!(found.code, 0, "{}", found.err);
        for command in [
            "gh search code x --web",
            "gh search code x -w",
            "gh search repos x",
        ] {
            let run = bash(&s, &build, &folder, command);
            assert!(refused(&run), "{command}: {} {}", run.code, run.err);
        }
    }

    #[test]
    fn every_session_may_list_branches_and_not_change_one() {
        let (s, folder) = world();
        for kind in KINDS {
            let lim = limits(kind, &folder, &[]);
            let in_folder = format!(
                "git -C {} branch -a",
                prw_types::hostpath::HostPath::to_slashes(&folder)
            );
            for command in [
                "git branch",
                "git branch -a",
                "git branch -r -vv",
                "git branch --list",
                "git branch --show-current",
                "git branch --contains HEAD",
                "git branch -a --merged origin/main",
                in_folder.as_str(),
            ] {
                let run = bash(&s, &lim, &folder, command);
                assert_eq!(run.code, 0, "{kind}: {command}: {}", run.err);
            }
            for command in [
                "git branch x",
                "git branch -D x",
                "git branch -m x y",
                "git branch -v x",
                "git branch -a x",
                "git branch --contains HEAD x",
                "git branch --contains -D x",
                "git branch --list x",
                "git branch --edit-description",
            ] {
                let run = bash(&s, &lim, &folder, command);
                assert!(refused(&run), "{kind}: {command}: {} {}", run.code, run.err);
            }
            let named = bash(&s, &lim, &folder, "git branch x");
            assert!(named.err.contains("branch -a"), "{}", named.err);
        }
    }
}

mod read_session {
    use crate::common::PRW;
    use testkit::Sandbox;

    fn keep(s: &Sandbox, id: &str, claude: &str, state: &str) {
        let run = s.prw(&["state", "list", "pr", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, 'build', '', '', '', '', ?2, 1, ?3)",
                [id, claude, state],
            )
        })
        .unwrap();
        let folder = s.home().join(".claude/projects/x");
        std::fs::create_dir_all(&folder).unwrap();
        let lines = [
            format!(r#"{{"type":"user","message":{{"content":"first of {id}"}}}}"#),
            format!(
                r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"last of {id}"}}]}}}}"#
            ),
        ];
        std::fs::write(folder.join(format!("{claude}.jsonl")), lines.join("\n")).unwrap();
    }

    #[test]
    fn a_live_and_an_ended_session_give_their_last_lines() {
        let s = Sandbox::new(PRW);
        keep(&s, "live-one", "claude-live", "live");
        keep(&s, "ended-one", "claude-ended", "ended");
        for id in ["live-one", "ended-one"] {
            let run = s.prw(&["read", "session", id, "--last", "1"]);
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(run.out, format!("answer: last of {id}\n"));
        }
        let run = s.prw(&["read", "session", "no-such-one"]);
        assert_eq!(run.code, 2, "{}", run.out);
        assert!(
            run.err.contains("ticket-workflow sessions --all"),
            "{}",
            run.err
        );
    }
}

mod github_reads {
    use crate::common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    fn orders_sandbox(answers: &serde_json::Value) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        s.world(&json!({"answers": answers}).to_string());
        s
    }

    #[test]
    fn read_repo_checks_runs_run_log_comments_and_prs_work_through_fake_github() {
        let s = orders_sandbox(&json!([
            {
                "call": "POST graphql",
                "has": ["isRequired(pullRequestNumber: 7)"],
                "body": {"data": {"repository": {"again": {
                    "title": "PR", "state": "OPEN", "author": {"login": "ann"},
                    "headRefName": "b", "baseRefName": "main", "body": "",
                    "comments": {"nodes": [{"databaseId": 511, "author": {"login": "carl"}, "body": "Hi"}]},
                    "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"totalCount": 2, "nodes": [
                        {"__typename": "CheckRun", "name": "ci", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://ci/1", "startedAt": null, "completedAt": null, "isRequired": true},
                        {"__typename": "CheckRun", "name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS", "detailsUrl": null, "startedAt": null, "completedAt": null, "isRequired": false}
                    ]}}}}]}
                }}}}
            },
            {
                "call": "GET repos/acme/orders/pulls/7/comments",
                "body": [{"id": 44, "path": "a.rs", "line": 3, "user": {"login": "bob"}, "body": "Fix"}]
            },
            {
                "call": "GET repos/acme/orders/pulls/7",
                "body": "+a\n"
            },
            {
                "call": "POST graphql",
                "has": ["repo:acme/orders is:pr is:merged PRJ-1"],
                "body": {"data": {"search": {"nodes": [
                    {"number": 9, "title": "Done", "state": "MERGED", "headRefName": "PRJ-1", "baseRefName": "main", "author": {"login": "ann"}}
                ]}}}
            },
            {
                "call": "GET repos/acme/orders/actions/runs?per_page=50&branch=main",
                "body": {"workflow_runs": [
                    {"id": 55, "name": "Build", "path": ".github/workflows/build.yml", "status": "completed", "conclusion": "failure", "run_attempt": 1, "head_sha": "h1", "pull_requests": [], "event": "push"}
                ]}
            },
            {
                "call": "GET repos/acme/orders/actions/runs/55/jobs?per_page=100",
                "body": {"jobs": [
                    {"id": 901, "name": "test", "status": "completed", "conclusion": "FAILURE", "run_attempt": 1}
                ]}
            },
            {
                "call": "GET repos/acme/orders/actions/jobs/901/logs",
                "body": "failed here\n"
            },
            {
                "call": "GET repos/acme/orders/pulls/comments?per_page=100&sort=created&direction=desc&page=1",
                "body": [{"id": 44, "path": "a.rs", "line": 3, "user": {"login": "bob"}, "body": "Fix"}]
            }
        ]));

        let pr = s.prw(&["read", "pr", "orders", "7"]);
        assert_eq!(pr.code, 0, "{}", pr.err);
        assert!(pr.out.contains("  [511] carl: Hi\n"), "{}", pr.out);
        assert!(pr.out.contains("  [44] a.rs:3 bob: Fix\n"), "{}", pr.out);

        let repo = s.prw(&["read", "repo", "orders"]);
        assert_eq!(repo.code, 0, "{}", repo.err);
        assert_eq!(repo.out, "acme/orders\n");

        let checks = s.prw(&["read", "checks", "orders", "7", "--required"]);
        assert_eq!(checks.code, 0, "{}", checks.err);
        assert_eq!(checks.out, "ci: FAILURE (required) · https://ci/1\n");

        let runs = s.prw(&["read", "runs", "orders", "--branch", "main"]);
        assert_eq!(runs.code, 0, "{}", runs.err);
        assert!(runs.out.contains("55 · Build · failure"), "{}", runs.out);

        let log_file = s.home().join("run55.log");
        let run_log = s.prw(&[
            "read",
            "run-log",
            "orders",
            "55",
            log_file.to_str().unwrap(),
        ]);
        assert_eq!(run_log.code, 0, "{}", run_log.err);
        assert_eq!(
            std::fs::read_to_string(&log_file).unwrap(),
            "=== test (901)\nfailed here\n"
        );

        let comments = s.prw(&["read", "comments", "orders", "--page", "1"]);
        assert_eq!(comments.code, 0, "{}", comments.err);
        assert_eq!(comments.out, "[44] a.rs:3 bob: Fix\n");

        let prs = s.prw(&[
            "read", "prs", "orders", "--state", "merged", "--search", "PRJ-1",
        ]);
        assert_eq!(prs.code, 0, "{}", prs.err);
        assert_eq!(prs.out, "orders #9 · Done · ann · PRJ-1 · MERGED\n");

        for word in ["repo", "checks", "runs", "run-log", "comments"] {
            let help = s.prw(&["read", word, "--help"]);
            assert_eq!(help.code, 0, "{word}: {}", help.err);
        }
    }
}

mod read_unlisted_repo {
    use std::fs;
    use std::io::Write as _;

    use crate::common;

    use common::chatworld::{jira_with_create, story};
    use common::gitworld::git;
    use common::ticketworld::world_of;
    use common::World;
    use serde_json::json;

    fn world() -> World {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the gift flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        common::gitworld::remote(&w.s);
        w
    }

    fn library(w: &World) -> (String, String) {
        let home = w.s.home();
        let bare = home.join("money-lib.git");
        git(
            &w.s,
            &home,
            &[
                "init",
                "-q",
                "--bare",
                "--initial-branch=master",
                bare.to_str().unwrap(),
            ],
        );
        let work = home.join("money-lib-work");
        fs::create_dir_all(work.join("src")).unwrap();
        git(&w.s, &work, &["init", "-q", "-b", "master"]);
        git(
            &w.s,
            &work,
            &["remote", "add", "origin", bare.to_str().unwrap()],
        );
        let commit = |text: &str| {
            fs::write(work.join("src/lib.rs"), text).unwrap();
            git(&w.s, &work, &["add", "src/lib.rs"]);
            git(&w.s, &work, &["commit", "-q", "-m", "change"]);
            git(&w.s, &work, &["rev-parse", "HEAD"])
        };
        let pinned = commit("pub fn add() {}\n");
        let latest = commit("pub fn add_two() {}\n");
        git(&w.s, &work, &["push", "-q", "origin", "master"]);
        let mut config = fs::OpenOptions::new()
            .append(true)
            .open(home.join(".gitconfig"))
            .unwrap();
        write!(
            config,
            "[url \"{}\"]\n\tinsteadOf = https://github.com/acme/money-lib.git\n\
             [url \"{}\"]\n\tinsteadOf = https://github.com/acme/billing.git\n",
            prw_types::hostpath::HostPath::to_slashes(&bare.to_string_lossy()),
            prw_types::hostpath::HostPath::to_slashes(
                &home.join("no-such-remote.git").to_string_lossy()
            )
        )
        .unwrap();
        (pinned, latest)
    }

    #[test]
    fn a_repo_that_is_not_watched_is_read_at_a_commit_and_at_its_default_branch() {
        let w = world();
        let (pinned, _) = library(&w);
        w.s.world(&json!({"answers": []}).to_string());
        let before = fs::read_to_string(w.s.state().join("config.json")).unwrap();

        let old = w.s.prw(&[
            "read",
            "code",
            &format!("acme/money-lib@{pinned}"),
            "show",
            "src/lib.rs",
        ]);
        assert_eq!(old.code, 0, "{}", old.err);
        assert_eq!(old.out, "pub fn add() {}\n");

        let latest =
            w.s.prw(&["read", "code", "money-lib", "show", "src/lib.rs"]);
        assert_eq!(latest.code, 0, "{}", latest.err);
        assert_eq!(latest.out, "pub fn add_two() {}\n");

        let found = w.s.prw(&["read", "code", "money-lib", "add_two"]);
        assert_eq!(found.code, 0, "{}", found.err);
        assert_eq!(
            found.out,
            "acme/money-lib\nsrc/lib.rs:1:pub fn add_two() {}\n"
        );

        let noted = w.s.prw_with(
            &[("PR_WATCH_BACKGROUND", "review-session")],
            "",
            &["read", "code", "money-lib", "show", "src/lib.rs"],
        );
        assert_eq!(noted.code, 0, "{}", noted.err);
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let reads = prw_store::sessionreads::SessionReads::reads_of(&db, "review-session");
        let read = reads.get("acme/money-lib").expect("the repo read is noted");
        assert_eq!(read.get("src/lib.rs").map(String::len), Some(40));

        let clone = w.s.state().join("checkouts/.repos/acme__money-lib");
        assert!(clone.join(".git").exists());
        assert_eq!(
            before,
            fs::read_to_string(w.s.state().join("config.json")).unwrap(),
            "reference_repos and the config stay as they were"
        );
        let refs = w.s.prw(&["read", "refs", "status"]);
        assert!(!refs.out.contains("money-lib"), "{}", refs.out);
        let shown =
            w.s.prw(&["read", "refs", "show", "money-lib", "src/lib.rs"]);
        assert_ne!(shown.code, 0, "{}", shown.out);
    }

    #[test]
    fn a_repo_that_cannot_be_cloned_is_one_line_and_leaves_no_clone() {
        let w = world();
        library(&w);
        w.s.world(&json!({"answers": []}).to_string());

        let gone = w.s.prw(&["read", "code", "acme/billing", "show", "a.rs"]);
        assert_eq!(gone.code, 2, "{}", gone.out);
        assert_eq!(gone.err.trim().lines().count(), 1, "{}", gone.err);
        assert!(gone.err.contains("acme/billing"), "{}", gone.err);
        assert!(!w.s.state().join("checkouts/.repos/acme__billing").exists());
    }

    #[test]
    fn a_review_session_may_read_an_unlisted_repo_and_not_clone_it_by_hand() {
        let (s, folder) = common::guardworld::world();
        let review = common::guardworld::limits("review", &folder, &[]);

        let read = common::guardworld::bash(
            &s,
            &review,
            &folder,
            "pr-watch read code acme/money-lib@abc1234 show src/lib.rs",
        );
        assert_eq!(read.code, 0, "{}", read.err);
        let clone = common::guardworld::bash(&s, &review, &folder, "gh repo clone acme/money-lib");
        assert!(common::guardworld::refused(&clone), "{}", clone.err);
    }

    #[test]
    fn read_code_clones_to_store_without_touching_user_folder() {
        let w = world();
        library(&w);
        w.s.world(&json!({"answers": []}).to_string());

        let user_dir = w.s.home().join("Workspace/money-lib");
        fs::create_dir_all(user_dir.join("src")).unwrap();
        let local_bytes = b"local uncommitted work\n";
        fs::write(user_dir.join("src/lib.rs"), local_bytes).unwrap();

        let out =
            w.s.prw(&["read", "code", "money-lib", "show", "src/lib.rs"]);
        assert_eq!(out.code, 0, "{}", out.err);
        assert_eq!(out.out, "pub fn add_two() {}\n");

        let store_clone = w.s.state().join("checkouts/.repos/acme__money-lib");
        assert!(store_clone.join(".git").exists());
        assert_eq!(fs::read(user_dir.join("src/lib.rs")).unwrap(), local_bytes);
    }
}
