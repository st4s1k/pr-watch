mod read_pr_head {
    use crate::common;

    use common::chatworld::{jira_with_create, story};
    use common::ghworld::answer;
    use common::gitworld::git;
    use common::ticketworld::world_of;
    use serde_json::json;

    const PAGE: usize = 400;

    #[test]
    fn a_name_only_the_pr_head_has_is_found_there_and_not_at_main() {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the void flag to orders")]);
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
        assert_eq!(on_pr.out, "gh -R acme/orders\nb.txt:1:the thing\n");
        let on_main = w.s.prw(&["read", "code", "orders", "the thing"]);
        assert_eq!(on_main.code, 0, "{}", on_main.err);
        assert!(on_main.out.ends_with("no match\n"), "{}", on_main.out);
        assert_eq!(
            w.s.prw(&["read", "pr", "orders", "190", "grep", "-x"]).code,
            2
        );
    }

    #[test]
    fn a_file_only_on_the_pr_head_is_read_there_and_a_long_diff_is_paged_with_its_next_word() {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the void flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let remote = common::gitworld::remote(&w.s);
        git(
            &w.s,
            &remote.teammate,
            &["push", "-q", "origin", "HEAD:refs/pull/190/head"],
        );
        let diff: String = (1..=728).map(|n| format!("+line {n}\n")).collect();
        w.s.world(
        &json!({"answers": [
            answer(&["pr", "diff", "190"], &[], diff),
            answer(&["pr", "view", "190"], &[], json!({"title": "t", "state": "OPEN", "author": {"login": "ann"},
                "headRefName": "feature/x", "baseRefName": "main", "body": "", "files": [],
                "comments": [], "reviews": [], "statusCheckRollup": []}).to_string()),
            answer(&["api", "repos/acme/orders/pulls/190/comments"], &[], "[]".into()),
        ]})
        .to_string(),
    );

        let on_main = w.s.prw(&["read", "code", "orders", "show", "b.txt"]);
        assert_ne!(on_main.code, 0, "{}", on_main.out);
        let file = w.s.prw(&["read", "pr", "orders", "190", "file", "b.txt"]);
        assert_eq!(file.code, 0, "{}", file.err);
        assert_eq!(file.out, "the thing\n");
        assert_eq!(
            w.s.prw(&["read", "pr", "orders", "190", "file", "../x"])
                .code,
            2
        );
        assert_eq!(
            w.s.prw(&["read", "pr", "orders", "190", "file", "nothing.txt"])
                .code,
            2
        );

        let pr = w.s.prw(&["read", "pr", "orders", "190"]);
        assert_eq!(pr.code, 0, "{}", pr.err);
        assert!(
            pr.out.contains(&format!(
                "cut at {PAGE} of 728 lines; read the rest with `prw read pr orders 190 diff {}`",
                PAGE + 1
            )),
            "{}",
            pr.out
        );
        let second = w.s.prw(&["read", "pr", "orders", "190", "diff", "401"]);
        assert_eq!(second.code, 0, "{}", second.err);
        assert!(second.out.starts_with("+line 401\n"), "{}", second.out);
        assert!(second.out.contains("+line 728\n"), "{}", second.out);
        assert!(
            second.out.contains("end of the diff (728 lines)"),
            "{}",
            second.out
        );
        assert_eq!(
            w.s.prw(&["read", "pr", "orders", "190", "diff", "801"])
                .code,
            2
        );
        assert_eq!(
            w.s.prw(&["read", "pr", "orders", "190", "diff", "x"]).code,
            2
        );
    }

    #[test]
    fn a_recheck_reads_only_what_changed_between_the_last_reviewed_head_and_the_new_one() {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the void flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let remote = common::gitworld::remote(&w.s);
        let old = git(&w.s, &remote.teammate, &["rev-parse", "HEAD"]);
        std::fs::write(
            remote.teammate.join("later.txt"),
            "pushed after the review\n",
        )
        .unwrap();
        git(&w.s, &remote.teammate, &["add", "later.txt"]);
        git(&w.s, &remote.teammate, &["commit", "-q", "-m", "later"]);
        let new = git(&w.s, &remote.teammate, &["rev-parse", "HEAD"]);
        git(
            &w.s,
            &remote.teammate,
            &["push", "-q", "origin", "HEAD:refs/pull/190/head"],
        );

        let range =
            w.s.prw(&["read", "pr", "orders", "190", "range", &old, &new]);
        assert_eq!(range.code, 0, "{}", range.err);
        assert!(
            range.out.contains("+pushed after the review"),
            "{}",
            range.out
        );
        assert!(
            !range.out.contains("the thing"),
            "only the new commit: {}",
            range.out
        );
        let bad =
            w.s.prw(&["read", "pr", "orders", "190", "range", "--output=x", &new]);
        assert_eq!(bad.code, 2, "{}", bad.out);
    }
}

mod read_repo_name {
    use crate::common;

    use common::gitworld::remote;
    use common::guardworld::{bash, limits, refused, world};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    fn watching(host: &str) -> Sandbox {
        let s = Sandbox::new(PRW);
        let repos = json!([{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/ledger", "name": "ledger"}]);
        s.config(&json!({"me": "me", "github_host": host, "repos": repos}).to_string());
        let remote = remote(&s);
        let gitconfig = s.home().join(".gitconfig");
        let mut text = std::fs::read_to_string(&gitconfig).unwrap();
        text.push_str(&format!(
            "[url \"{}\"]\n\tinsteadOf = https://{host}/acme/ledger.git\n",
            remote.dir.display()
        ));
        std::fs::write(&gitconfig, text).unwrap();
        s.world(&json!({"answers": []}).to_string());
        s
    }

    fn first_line(s: &Sandbox, words: &[&str]) -> String {
        let run = s.prw(words);
        assert_eq!(run.code, 0, "{}", run.err);
        run.out.lines().next().unwrap_or_default().to_string()
    }

    #[test]
    fn the_log_and_the_search_of_another_watched_repo_start_with_its_full_name() {
        let s = watching("github.com");
        assert_eq!(
            first_line(&s, &["read", "log", "ledger"]),
            "gh -R acme/ledger"
        );
        assert_eq!(
            first_line(&s, &["read", "code", "ledger", "one"]),
            "gh -R acme/ledger"
        );
        assert_eq!(
            first_line(&s, &["read", "code", "ledger", "no-such-text"]),
            "gh -R acme/ledger"
        );
    }

    #[test]
    fn a_search_pattern_with_a_bar_finds_lines_with_either_word() {
        let s = watching("github.com");
        let run = s.prw(&["read", "code", "ledger", "no-such-text|one"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains("a.txt:1:one"), "{}", run.out);
    }

    #[test]
    fn on_an_enterprise_host_the_full_name_starts_with_the_host() {
        let s = watching("ghe.test");
        assert_eq!(
            first_line(&s, &["read", "log", "ledger"]),
            "gh -R ghe.test/acme/ledger"
        );
    }

    #[test]
    fn a_repo_settings_do_not_list_is_a_usage_error_naming_the_watched_repos() {
        let s = watching("github.com");
        let run = s.prw(&["read", "log", "billing"]);
        assert_eq!(run.code, 2, "{}", run.out);
        assert!(
            run.err
                .contains("billing is not one of your repos: orders, ledger"),
            "{}",
            run.err
        );
    }

    #[test]
    fn a_refused_gh_read_names_the_word_that_prints_a_repos_full_name_to_the_kinds_that_hold_it() {
        let (s, folder) = world();
        let said = |kind: &str| {
            bash(
                &s,
                &limits(kind, &folder, &[]),
                &folder,
                "gh search repos x",
            )
        };
        let review = said("review");
        assert!(refused(&review), "{}", review.err);
        assert!(
            review.err.contains("`prw read log <repo>`"),
            "{}",
            review.err
        );
        let fix = said("fix");
        assert!(refused(&fix), "{}", fix.err);
        assert!(!fix.err.contains("prw read log"), "{}", fix.err);
    }
}

mod read_usage {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::PRW;
    use testkit::Sandbox;

    fn usage(s: &Sandbox, id: &str, kind: &str) -> String {
        let run = s.prw(&["state", "list", "pr", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, ?2, '', '', '', '', '', 1, 'live')",
            [id, kind],
        )
        .unwrap();
        let run = s.prw_with(&[("PR_WATCH_BACKGROUND", id)], "", &["read", "pr"]);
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
        for other in ["list", "<address>", "ticket", "board", "session <id>"] {
            assert!(!line.contains(other), "{other} is not a review's: {line}");
        }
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
    fn a_session_that_reads_only_refs_gets_the_refs_forms_and_is_told_pr_and_code_are_not_its_reads(
    ) {
        let s = Sandbox::new(PRW);
        let line = usage(&s, session_id(Kind::Fix, "", "orders", "190"), "fix");
        assert!(
            line.contains("usage: prw read refs sync | refs status | refs ls <repo> [<dir>] | refs show <repo> <path> | refs grep"),
            "{line}"
        );
        assert!(
            line.contains("; pr and code are not this session's reads"),
            "{line}"
        );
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

mod read_job {
    use crate::common;

    use common::chatworld::{jira_with_create, story};
    use common::ghworld::answer;
    use common::ticketworld::world_of;
    use serde_json::json;

    #[test]
    fn a_jobs_log_with_colour_codes_is_saved_whole_with_its_line_count() {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the void flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        w.s.world(
            &json!({"answers": [
                answer(
                    &["api", "repos/acme/orders/actions/jobs/671598/logs", "--allow-escape-sequences"],
                    &[],
                    "one\n\x1b[31mtwo\x1b[0m\nthree\n".into(),
                ),
            ]})
            .to_string(),
        );
        let file = w.s.home().join("x.log");
        let file = file.to_str().unwrap();

        let saved = w.s.prw(&["read", "job", "orders", "671598", file]);
        assert_eq!(saved.code, 0, "{}", saved.err);
        assert!(saved.out.contains("x.log: 3 lines"), "{}", saved.out);
        assert_eq!(
            std::fs::read_to_string(file).unwrap(),
            "one\n\x1b[31mtwo\x1b[0m\nthree\n"
        );

        let bad = w.s.prw(&["read", "job", "orders", "67a", file]);
        assert_eq!(bad.code, 2, "{}", bad.err);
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
}

mod guard_plain_reads {
    use crate::common;

    use common::guardworld::{bash, limits, refused, world, KINDS};

    #[test]
    fn a_plan_session_may_search_code_and_not_open_its_page() {
        let (s, folder) = world();
        let plan = limits("plan", &folder, &[]);

        let found = bash(&s, &plan, &folder, "gh search code x --owner o --json path");
        assert_eq!(found.code, 0, "{}", found.err);
        for command in [
            "gh search code x --web",
            "gh search code x -w",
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

        let found = bash(&s, &review, &folder, "gh search prs --repo o/r x");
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
    fn a_review_session_may_run_gh_search_code() {
        let (s, folder) = world();
        let review = limits("review", &folder, &[]);

        let found = bash(&s, &review, &folder, "gh search code x --repo o/r");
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
    fn a_review_session_may_read_releases_and_not_change_one() {
        let (s, folder) = world();
        let review = limits("review", &folder, &[]);

        for command in [
            "gh release list -R github.example.com/acme/orders --limit 6",
            "gh release view v1 -R o/r",
        ] {
            let found = bash(&s, &review, &folder, command);
            assert_eq!(found.code, 0, "{command}: {}", found.err);
        }
        for command in [
            "gh release view v1 --web",
            "gh release view v1 -w",
            "gh release create v2",
            "gh release edit v1",
            "gh release delete v1",
            "gh release delete-asset v1 a",
            "gh release upload v1 a",
            "gh release download v1",
        ] {
            let run = bash(&s, &review, &folder, command);
            assert!(refused(&run), "{command}: {} {}", run.code, run.err);
        }
    }

    #[test]
    fn a_build_session_may_run_gh_search_code() {
        let (s, folder) = world();
        let build = limits("build", &folder, &[]);

        let found = bash(&s, &build, &folder, "gh search code x --repo o/r");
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
            let in_folder = format!("git -C {folder} branch -a");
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
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
         VALUES (?1, 'build', '', '', '', '', ?2, 1, ?3)",
            [id, claude, state],
        )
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
        assert!(run.err.contains("prw sessions --all"), "{}", run.err);
    }
}
