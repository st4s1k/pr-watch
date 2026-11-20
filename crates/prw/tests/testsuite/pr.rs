mod pr_ask {
    //! Asking reviewers, end to end with the fake gh: a PR you opened yourself asks nobody, the switches and the working
    //! hours hold the asking back, and a push that only rebased asks nobody again.
    use crate::common;

    use common::ghworld::{answer, mine, open_prs_with, ticket_session};
    use common::gitworld::{kept, remote, BRANCH};
    use serde_json::json;
    use testkit::Sandbox;

    use crate::merge::pr_merge::{asked, check, post, review, search};

    fn config(extra: &str) -> String {
        format!(
            r#"{{"me": "me", "repos": [{{"repo": "acme/orders", "name": "orders"}}], "auto_merge": {{"on": true}}{extra}}}"#
        )
    }

    /// PR 167 of yours (ORD-5), clean, at `head`, with ann's approval given at `reviewed`.
    fn github(s: &Sandbox, (head, reviewed): (&str, &str)) {
        let (number, mut node) = mine(167, (head, BRANCH, "main"), "clean");
        node["reviews"] = json!({"nodes": [review("ann", "APPROVED", reviewed)]});
        open_prs_with(s, &[(number, node)], vec![search(), post()]);
    }

    fn check_at(s: &Sandbox, now: &str) {
        let run = s.prw_with(
            &[("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")],
            "",
            &["check", "--once"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn a_pr_you_opened_yourself_asks_nobody_and_a_ticket_sessions_pr_asks_one() {
        let s = Sandbox::new(common::PRW);
        s.config(&config(""));
        let (number, node) = mine(167, ("h167", BRANCH, "main"), "clean");
        open_prs_with(&s, &[(number, node)], vec![search(), post()]);
        check(&s);
        assert!(asked(&s).is_empty(), "{:?}", asked(&s));
        // PR Watch's session worked on ORD-5: its PR is asked, once
        ticket_session(&s, "ORD-5");
        check(&s);
        assert_eq!(asked(&s).len(), 1, "{:?}", asked(&s));
        check(&s);
        assert_eq!(asked(&s).len(), 1, "once per PR");
    }

    #[test]
    fn with_ask_for_reviewers_off_a_ticket_sessions_pr_asks_nobody() {
        let s = Sandbox::new(common::PRW);
        s.config(&config(r#", "tickets": {"ask_reviewers": false}"#));
        ticket_session(&s, "ORD-5");
        let (number, node) = mine(167, ("h167", BRANCH, "main"), "clean");
        open_prs_with(&s, &[(number, node)], vec![search(), post()]);
        check(&s);
        assert!(asked(&s).is_empty(), "{:?}", asked(&s));
    }

    #[test]
    fn ask_again_is_held_back_by_its_switch_and_by_the_working_hours() {
        let hours = r#", "working_hours": {"on": true, "from": "08:00", "to": "19:00"}"#;
        for (extra, now, asks) in [
            (hours, "2026-11-02T22:00:00Z", false),
            (
                r#", "ask_again": {"on": false}"#,
                "2026-11-02T10:00:00Z",
                false,
            ),
            (hours, "2026-11-02T10:00:00Z", true),
        ] {
            let s = Sandbox::new(common::PRW);
            s.config(&config(extra));
            github(&s, ("h2", "h1"));
            check_at(&s, now);
            assert_eq!(
                !asked(&s).is_empty(),
                asks,
                "{extra} at {now}: {:?}",
                asked(&s)
            );
        }
    }

    #[test]
    fn a_push_that_only_rebased_asks_nobody_again() {
        let s = Sandbox::new(common::PRW);
        s.config(&config(r#", "auto_rebase": {"on": true}"#));
        let remote = remote(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "behind");
        node["reviews"] = json!({"nodes": [review("ann", "APPROVED", &remote.head)]});
        open_prs_with(
            &s,
            &[(number, node)],
            vec![
                search(),
                post(),
                answer(
                    &["api", "-X", "POST"],
                    &["issues/167/comments"],
                    "{}".into(),
                ),
            ],
        );
        check(&s);
        check(&s);
        let rebased = remote.branch_head(&s);
        assert_ne!(rebased, remote.head, "PR Watch rebased the branch");
        // GitHub shows the new head, ann's approval is of the old one: the rebase changed no patch, it still stands
        github(&s, (&rebased, &remote.head));
        check(&s);
        assert!(asked(&s).is_empty(), "{:?}", asked(&s));
        assert_ne!(kept(&s, "orders#167")["state"], "behind_main");
    }

    #[test]
    fn right_after_its_own_rebase_a_reviewer_with_an_open_comment_is_asked_again_as_the_old_app_did(
    ) {
        let s = Sandbox::new(common::PRW);
        s.config(&config(r#", "auto_rebase": {"on": true}"#));
        let remote = remote(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "behind");
        node["reviews"] = json!({"nodes": [review("ann", "APPROVED", "old")]});
        node["reviewThreads"] = json!({"nodes": [{"id": "t-ann", "isResolved": false,
        "comments": {"nodes": [{"author": {"login": "ann", "name": "Ann"}}]}}]});
        let note = answer(
            &["api", "-X", "POST"],
            &["issues/167/comments"],
            "{}".into(),
        );
        open_prs_with(&s, &[(number, node)], vec![search(), post(), note]);
        check(&s);
        check(&s);
        assert_ne!(
            remote.branch_head(&s),
            remote.head,
            "PR Watch rebased the branch"
        );
        let sent = asked(&s);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("reviewers[]=ann"), "{sent:?}");
    }

    /// PR 167 of ticket ORD-5, ann already asked or not, then one check.
    fn group_check(s: &Sandbox, already: bool) {
        ticket_session(s, "ORD-5");
        let (number, mut node) = mine(167, ("h167", BRANCH, "main"), "clean");
        if already {
            node["reviewRequests"] = json!({"nodes": [{"requestedReviewer": {"login": "ann"}}]});
        }
        open_prs_with(s, &[(number, node)], vec![search(), post()]);
        check(s);
    }

    fn who(s: &Sandbox) -> Vec<String> {
        let mut who: Vec<String> = asked(s)
            .iter()
            .filter_map(|call| call.rsplit("reviewers[]=").next().map(String::from))
            .collect();
        who.sort();
        who
    }

    #[test]
    fn a_repos_group_is_asked_whole_and_you_are_left_out() {
        let s = Sandbox::new(common::PRW);
        s.config(&group_config(r#""reviewer_group": "team""#, ""));
        group_check(&s, false);
        assert_eq!(who(&s), ["ann", "bob", "dee", "eve"], "{:?}", asked(&s));
        check(&s);
        assert_eq!(asked(&s).len(), 4, "once per PR");
    }

    #[test]
    fn a_pr_with_someone_already_asked_asks_no_one_from_the_group() {
        let s = Sandbox::new(common::PRW);
        s.config(&group_config(r#""reviewer_group": "team""#, ""));
        group_check(&s, true);
        assert!(asked(&s).is_empty(), "{:?}", asked(&s));
    }

    fn group_config(repo_extra: &str, top: &str) -> String {
        format!(
            r#"{{"me": "me", "repos": [{{"repo": "acme/orders", "name": "orders", {repo_extra}}}], "auto_merge": {{"on": true}}, "groups": {{"team": ["ann", "bob", "me", "dee", "eve"]}}{top}}}"#
        )
    }

    #[test]
    fn a_repo_with_no_group_of_its_own_asks_the_default_group() {
        let s = Sandbox::new(common::PRW);
        s.config(&group_config(
            r#""folder": """#,
            r#", "default_reviewer_group": "team""#,
        ));
        group_check(&s, false);
        assert_eq!(who(&s), ["ann", "bob", "dee", "eve"], "{:?}", asked(&s));
    }

    #[test]
    fn with_no_group_at_all_one_reviewer_is_asked_in_turn() {
        let s = Sandbox::new(common::PRW);
        s.config(&group_config(r#""folder": """#, ""));
        group_check(&s, false);
        assert_eq!(who(&s).len(), 1, "{:?}", asked(&s));
    }
}

mod pr_checks_first {
    //! A word about one PR is parsed in prw-core, and its owner still runs its own checks first: a call in a wrong shape
    //! outside a session is told it is for a session, and only a session reads the line of the shape. `prw pr-edit` is
    //! also a word of a session of yours, so it reads the line of its shape in any shell. `prw` runs as a
    //! program.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    fn session_name() -> (&'static str, &'static str) {
        (
            "PR_WATCH_BACKGROUND",
            session_id(Kind::Fix, "ORD-5", "orders", "168"),
        )
    }

    #[test]
    fn a_word_for_a_session_says_so_before_the_line_of_its_wrong_shape() {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let run = s.prw(&["now"]);
        assert_eq!(run.code, 1, "{}", run.err);
        assert!(
            run.err.contains("is for a session PR Watch started"),
            "{}",
            run.err
        );
        let run = s.prw(&["pr-edit", "orders"]);
        assert_eq!(run.code, 1, "{}", run.err);
        assert!(
            run.err.contains("orders is not a PR (repo#number)"),
            "{}",
            run.err
        );
        let in_session = |words: &[&str]| s.prw_with(&[session_name()], "", words);
        for (words, code, line) in [
            (
                &["now", "--waits", "the review"][..],
                2,
                "--waits and --on go together",
            ),
            (&["now"], 2, "usage: prw now <repo> <pr>"),
            (
                &["pr-edit", "orders"],
                1,
                "orders is not a PR (repo#number)",
            ),
        ] {
            let run = in_session(words);
            assert_eq!(run.code, code, "{words:?}: {}", run.err);
            assert!(run.err.contains(line), "{words:?}: {}", run.err);
        }
    }
}

mod pr_edit {
    //! `prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]`: a session asks PR Watch to edit
    //! its PR, and PR Watch makes the one `gh pr edit` call with only the flags named. `prw` runs as a program with the fake
    //! gh; the PR is read by one check first, the session is a row of the database.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, mine, open_prs_with};
    use serde_json::{json, Value};
    use testkit::{Run, Sandbox};

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    fn build_id() -> &'static str {
        session_id(Kind::Build, "ORD-5", "orders", "168")
    }
    fn fix_id() -> &'static str {
        session_id(Kind::Fix, "ORD-5", "orders", "168")
    }
    fn other_id() -> &'static str {
        session_id(Kind::Build, "ORD-9", "orders", "190")
    }

    /// The PR 168 of yours, built on `feature/below`, read by one check; `listed` is the fake gh's list of the PRs from
    /// that branch. The sessions: a build and a fix session on 168, a build session on PR 190.
    fn world(listed: &str) -> Sandbox {
        world_with(listed, vec![])
    }

    /// `world`, with more answers of the fake gh (before the ones every world has).
    fn world_with(listed: &str, more: Vec<Value>) -> Sandbox {
        let s = Sandbox::new(common::PRW);
        s.config(CONFIG);
        let mut answers = more;
        answers.extend([
            answer(&["pr", "list"], &["--head"], listed.into()),
            answer(&["pr", "edit"], &[], String::new()),
        ]);
        open_prs_with(
            &s,
            &[mine(
                168,
                ("h168", "feature/x-168", "feature/below"),
                "clean",
            )],
            answers,
        );
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        for (id, kind, key, pr) in [
            (build_id(), "build", "ORD-5", "orders#168"),
            (fix_id(), "fix", "ORD-5", "orders#168"),
            (other_id(), "build", "ORD-9", "orders#190"),
        ] {
            db.execute(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
             VALUES (?1, ?2, ?3, ?4, '', '', '', 1, 'running')",
                [id, kind, key, pr],
            )
            .unwrap();
        }
        s
    }

    fn below(state: &str, author: &str) -> String {
        format!(
            r#"[{{"number": 167, "state": "{state}", "author": {{"login": "{author}"}}, "headRefOid": "h167",
        "baseRefName": "main", "isCrossRepository": false}}]"#
        )
    }

    fn ask(s: &Sandbox, session: &str, words: &[&str]) -> Run {
        let mut all = vec!["pr-edit", "orders#168"];
        all.extend_from_slice(words);
        s.prw_with(&[("PR_WATCH_BACKGROUND", session)], "", &all)
    }

    fn edits(s: &Sandbox) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.starts_with("pr edit"))
            .collect()
    }

    fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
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

    fn edited_once(s: &Sandbox, run: &Run, call: &str, what: &str) {
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(edits(s), [call]);
        let said = actions(s);
        assert!(
            said.contains(what) && said.contains(build_id()),
            "{what}: {said}"
        );
    }

    #[test]
    fn the_title_flag_edits_only_the_title() {
        let s = world("[]");
        let run = ask(&s, build_id(), &["--title", "ORD-5 New"]);
        edited_once(
            &s,
            &run,
            "pr edit 168 -R acme/orders --title ORD-5 New",
            "title",
        );
    }

    #[test]
    fn the_body_file_flag_edits_only_the_description() {
        let s = world("[]");
        let file = s.home().join("body.md");
        std::fs::write(&file, "text\n").unwrap();
        let file = file.display().to_string();
        let run = ask(&s, build_id(), &["--body-file", &file]);
        edited_once(
            &s,
            &run,
            &format!("pr edit 168 -R acme/orders --body-file {file}"),
            "description",
        );
    }

    const ESCAPES: &str = "a '\\u0000' b\\n\\tc";

    #[test]
    fn a_body_file_with_escape_text_reaches_github_as_it_is() {
        let s = world("[]");
        let file = s.home().join("body.md");
        std::fs::write(&file, ESCAPES).unwrap();
        let run = ask(
            &s,
            build_id(),
            &["--body-file", &file.display().to_string()],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(s.gh_body_file().unwrap(), ESCAPES.as_bytes());
    }

    #[test]
    fn a_title_with_escape_text_reaches_github_as_it_is() {
        let s = world("[]");
        let run = ask(&s, build_id(), &["--title", "a \\u0000 b"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            edits(&s),
            ["pr edit 168 -R acme/orders --title a \\u0000 b"]
        );
    }

    #[test]
    fn a_description_that_differs_on_github_is_named_on_the_answer() {
        let shown = json!({"body": "one\ntwo\u{0}\nthree"}).to_string();
        let s = world_with("[]", vec![answer(&["pr", "view"], &[], shown)]);
        let file = s.home().join("body.md");
        std::fs::write(&file, "one\ntwo\\u0000\nthree").unwrap();
        let run = ask(
            &s,
            build_id(),
            &["--body-file", &file.display().to_string()],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            run.out.trim(),
            "orders#168 edited, the description on GitHub differs from your file at line 2"
        );
        assert!(!actions(&s).contains("error"), "{}", actions(&s));
    }

    #[test]
    fn a_description_that_matches_on_github_says_only_edited() {
        let shown = json!({"body": "one\ntwo\n"}).to_string();
        let s = world_with("[]", vec![answer(&["pr", "view"], &[], shown)]);
        let file = s.home().join("body.md");
        std::fs::write(&file, "one\ntwo\n").unwrap();
        let run = ask(
            &s,
            build_id(),
            &["--body-file", &file.display().to_string()],
        );
        assert_eq!(run.out.trim(), "orders#168 edited");
    }

    #[test]
    fn the_base_flag_edits_only_the_base() {
        let s = world("[]");
        let run = ask(&s, build_id(), &["--base", "feature/other"]);
        edited_once(
            &s,
            &run,
            "pr edit 168 -R acme/orders --base feature/other",
            "base",
        );
    }

    #[test]
    fn a_fix_session_is_refused_the_base() {
        let s = world("[]");
        let said = refused(&ask(&s, fix_id(), &["--base", "main"]));
        assert!(said.contains("never sets the base"), "{said}");
        assert!(edits(&s).is_empty());
    }

    #[test]
    fn a_fix_session_edits_the_title() {
        let s = world("[]");
        let run = ask(&s, fix_id(), &["--title", "ORD-5 New"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(edits(&s).len(), 1);
    }

    #[test]
    fn the_full_owner_slash_repo_key_is_the_sessions_own_pr_too() {
        let s = world("[]");
        let run = s.prw_with(
            &[("PR_WATCH_BACKGROUND", build_id())],
            "",
            &["pr-edit", "acme/orders#168", "--title", "ORD-5 New"],
        );
        edited_once(
            &s,
            &run,
            "pr edit 168 -R acme/orders --title ORD-5 New",
            "title",
        );
    }

    #[test]
    fn a_pr_that_is_not_the_sessions_own_is_refused() {
        let s = world("[]");
        let said = refused(&ask(&s, other_id(), &["--title", "x"]));
        assert!(said.contains("is not your PR"), "{said}");
        assert!(edits(&s).is_empty());
    }

    #[test]
    fn a_word_with_no_flag_is_refused() {
        let s = world("[]");
        let run = ask(&s, build_id(), &[]);
        assert_eq!(run.code, 2, "{}", run.err);
        assert!(run.err.contains("usage"), "{}", run.err);
        assert!(edits(&s).is_empty());
    }

    #[test]
    fn the_base_is_refused_once_the_pr_below_merged() {
        let s = world(&below("MERGED", "me"));
        let said = refused(&ask(&s, build_id(), &["--base", "main"]));
        assert!(said.contains("Auto-rebase sets the base"), "{said}");
        assert!(edits(&s).is_empty());
    }

    #[test]
    fn the_base_is_set_while_the_pr_below_is_open() {
        let s = world(&below("OPEN", "me"));
        let run = ask(&s, build_id(), &["--base", "main"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(edits(&s), ["pr edit 168 -R acme/orders --base main"]);
    }

    #[test]
    fn the_base_is_set_on_a_plain_branch() {
        let s = world("[]");
        let run = ask(&s, build_id(), &["--base", "release/1"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(edits(&s), ["pr edit 168 -R acme/orders --base release/1"]);
    }

    #[test]
    fn a_shell_with_no_session_on_the_pr_is_refused() {
        let s = world("[]");
        let run = s.prw(&["pr-edit", "orders#168", "--title", "x"]);
        assert!(refused(&run).contains("orders#168: no session of yours holds it"));
        assert!(edits(&s).is_empty());
    }

    #[test]
    fn a_pr_of_the_sessions_ticket_is_edited_but_one_of_a_longer_key_is_not() {
        let s = world("[]");
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.execute("UPDATE sessions SET pr = '' WHERE id = ?1", [build_id()])
            .unwrap();
        db.execute(
            "UPDATE sessions SET pr = '', key = 'ORD-50' WHERE id = ?1",
            [other_id()],
        )
        .unwrap();
        let run = ask(&s, build_id(), &["--title", "ORD-5 New"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(refused(&ask(&s, other_id(), &["--title", "x"])).contains("is not your PR"));
        assert_eq!(edits(&s).len(), 1);
    }

    #[test]
    fn a_build_sessions_edit_leaves_no_note_for_a_fix_sessions_description_reply() {
        let s = world("[]");
        assert_eq!(ask(&s, build_id(), &["--title", "ORD-5 New"]).code, 0);
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let notes: i64 = db
            .query_row(
                "SELECT count(*) FROM serve WHERE name LIKE 'note:description_edited:%'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            notes, 0,
            "the fix session's `settled no-code` finds nothing"
        );
    }

    #[test]
    fn a_flag_with_no_value_is_refused() {
        let s = world("[]");
        let run = ask(&s, build_id(), &["--title", "x", "--base"]);
        assert_eq!(run.code, 2, "{}", run.err);
        assert!(edits(&s).is_empty());
    }
}

mod pr_reopened {
    //! A PR closed by hand and opened again leaves Closed at the next check: In review (Draft for a draft). Merged stays
    //! final, and what the closing dropped stays dropped.
    use crate::common;

    use common::ghworld::{answer, thread_quiet};
    use common::gitworld::{kept, picture, remote, send};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const KEY: &str = "orders#167";

    fn world() -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [thread_quiet(), answer(&["api", "graphql"], &[], "{}".into())]})
                .to_string(),
        );
        s
    }

    #[test]
    fn a_closed_pr_that_github_shows_open_again_goes_back_to_in_review() {
        let s = world();
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        send(&s, vec![picture(&remote.head, json!({"closed": true}))]);
        assert_eq!(kept(&s, KEY)["state"], "closed");

        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(kept(&s, KEY)["state"], "in_review");
    }

    #[test]
    fn a_closed_draft_that_github_shows_open_again_goes_back_to_draft() {
        let s = world();
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        send(&s, vec![picture(&remote.head, json!({"closed": true}))]);
        send(&s, vec![picture(&remote.head, json!({"draft": true}))]);
        assert_eq!(kept(&s, KEY)["state"], "draft");
    }

    /// An item in Your call reminds after its hours; a PR that merged closes it first, so it never reminds for a PR
    /// that is gone.
    #[test]
    fn a_merged_pr_closes_its_item_in_your_call() {
        let s = world();
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO items (pr, item, kind) VALUES (?1, 'f1', 'finding')",
            [KEY],
        )
        .unwrap();
        for (event, by) in [("found", "app"), ("your_call", "you")] {
            let moved = s.prw(&["state", "move", "item", "orders#167/f1", event, "--by", by]);
            assert_eq!(moved.code, 0, "{}", moved.err);
        }
        send(&s, vec![picture(&remote.head, json!({"merged": true}))]);
        let items = s.prw(&["state", "list", "item", "--json"]).json();
        assert_eq!(items["states"][0]["state"], "done", "{items}");
    }

    #[test]
    fn a_merged_pr_stays_merged() {
        let s = world();
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        send(&s, vec![picture(&remote.head, json!({"merged": true}))]);
        assert_eq!(kept(&s, KEY)["state"], "merged");

        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(kept(&s, KEY)["state"], "merged");
    }

    #[test]
    fn a_closed_and_reopened_pr_keeps_no_dropped_reply() {
        let s = world();
        let remote = remote(&s);
        send(&s, vec![picture(&remote.head, json!({}))]);
        let drafted = s.prw(&["reply", "orders", "167", "t-1", "Fixed: renamed it."]);
        assert_eq!(drafted.code, 0, "{}", drafted.err);
        send(&s, vec![picture(&remote.head, json!({"closed": true}))]);
        send(&s, vec![picture(&remote.head, json!({}))]);

        let open = s.prw(&["open", "orders", "167"]).out;
        assert!(!open.contains("Your drafted reply"), "{open}");
    }
}

mod pr_state {
    //! A PR's state kept and owned, end to end: `prw` run as a program in the testkit's sandbox with the fake gh. One
    //! scenario in four worlds: the door (pictures, done, jobs, items), one check's read of GitHub, a repo that hangs, and
    //! a big one.
    use std::time::Instant;

    use crate::common;

    use common::ghworld::{answer, node, world_for};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const PRW: &str = env!("CARGO_BIN_EXE_prw");
    const T0: &str = "2026-11-02T10:00:00Z";

    /// A picture with the facts a test sets; every other fact is quiet.
    fn pic(key: &str, facts: Value) -> Value {
        let mut picture = json!({
            "key": key, "mine": true, "head": "h1", "base": "main", "main": "main",
            "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}],
        });
        for (name, value) in facts.as_object().expect("facts") {
            picture[name] = value.clone();
        }
        picture
    }

    fn send(s: &Sandbox, at: &str, pictures: Vec<Value>) -> Value {
        let body = json!({"pictures": pictures}).to_string();
        let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        run.json()
    }

    fn of<'a>(answer: &'a Value, key: &str) -> &'a Value {
        answer["pictures"]
            .as_array()
            .expect("pictures")
            .iter()
            .find(|p| p["key"] == key)
            .unwrap_or_else(|| panic!("no {key} in {answer}"))
    }

    fn started(answer: &Value) -> (String, String) {
        let start = &answer["start"];
        (
            start["kind"].as_str().unwrap_or("").to_string(),
            start["job"].as_str().unwrap_or("").to_string(),
        )
    }

    fn done(s: &Sandbox, key: &str, outcome: &str, job: &str) -> Value {
        let run = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &["state", "done", key, outcome, "--job", job, "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        run.json()
    }

    fn job(s: &Sandbox, key: &str, job: &str, by: &str) -> Value {
        let run = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &["state", "job", key, job, "take", "--by", by, "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        run.json()
    }

    fn kept(s: &Sandbox, key: &str) -> Value {
        let list = s.prw(&["state", "list", "pr", "--json"]).json();
        list["states"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["key"] == key)
            .unwrap_or_else(|| panic!("no {key} kept"))
            .clone()
    }

    fn item(s: &Sandbox, pr: &str, id: &str, event: &str, by: &str, job: &str) -> testkit::Run {
        let mut args = vec![
            "state", "item", pr, id, event, "--by", by, "--kind", "finding",
        ];
        if !job.is_empty() {
            args.extend(["--job", job]);
        }
        s.prw_with(&[("PRW_NOW", T0)], "", &args)
    }

    fn items(s: &Sandbox, pr: &str) -> Vec<(String, String)> {
        let list = s.prw(&["state", "items", pr, "--json"]).json();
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

    #[test]
    fn a_prs_state_is_kept_and_owned() {
        the_door();
        one_check_reads_github();
        a_frozen_repo();
        a_big_repo();
    }

    fn the_door() {
        let s = Sandbox::new(PRW);
        for number in 170..=176 {
            common::auto_on(&s, &format!("orders#{number}"));
        }
        // Auto-merge is off until the config says on: a PR approved and green is Merging only with it on
        s.config(r#"{"auto_merge": {"on": true}}"#);

        // orders#170: the first sight (your own PR, never reviewed by you: counted reviewed) waits for GitHub, the
        // findings are for a fix session; the same picture twice changes nothing.
        let p = pic("orders#170", json!({"findings": 1}));
        let first = send(&s, T0, vec![p.clone()]);
        let r = of(&first, "orders#170");
        assert_eq!(
            (r["state"].as_str(), r["moved"].as_bool()),
            (Some("fixing"), Some(true))
        );
        assert_eq!(started(r), ("fix".into(), "fix-orders#170-2".into()));
        let again = send(&s, T0, vec![p]);
        assert_eq!(of(&again, "orders#170")["moved"], false);
        assert_eq!(started(of(&again, "orders#170")).0, "");
        assert_eq!(kept(&s, "orders#170")["version"], 2);

        // Behind main and two teammates' comments during Fixing: nothing moves; a running step is never interrupted.
        let busy = pic(
            "orders#170",
            json!({"findings": 1, "behind_main": true, "teammate_comments": 2}),
        );
        assert_eq!(
            of(&send(&s, T0, vec![busy.clone()]), "orders#170")["moved"],
            false
        );

        // Behind main on two checks in a row: the done job may move into it.
        assert_eq!(
            of(&send(&s, T0, vec![busy.clone()]), "orders#170")["moved"],
            false
        );

        // The fix is done: the rebase is named first (the priority), the fix on the rebased head after it (orders#170).
        let end = done(&s, "orders#170", "nothing_to_fix", "fix-orders#170-2");
        assert_eq!(end["state"], "behind_main");
        assert_eq!(
            started(&end),
            ("rebase".into(), "rebase-orders#170-3".into())
        );
        assert_eq!(
            job(&s, "orders#170", "rebase-orders#170-3", "app")["answer"],
            "go"
        );
        let end = done(&s, "orders#170", "rebased", "rebase-orders#170-3");
        assert_eq!(end["state"], "fixing");
        assert_eq!(started(&end), ("fix".into(), "fix-orders#170-4".into()));

        // Pushing owns the branch: a picture with behind main moves nothing, a rebase waits, yours parks the push.
        let end = done(&s, "orders#170", "fixes_staged", "fix-orders#170-4");
        assert_eq!(end["state"], "pushing");
        assert_eq!(started(&end), ("push".into(), "push-orders#170-5".into()));
        assert_eq!(of(&send(&s, T0, vec![busy]), "orders#170")["moved"], false);
        let wait = job(&s, "orders#170", "rebase-orders#170-6", "app");
        assert_eq!(wait["answer"], "wait");
        assert!(wait["why"].as_str().unwrap().contains("push"), "{wait}");
        let park = job(&s, "orders#170", "rebase-orders#170-6", "you");
        assert_eq!(park["answer"], "park");
        let row = kept(&s, "orders#170");
        assert_eq!(
            (row["state"].as_str(), row["parked"].as_bool()),
            (Some("pushing"), Some(true))
        );
        assert_eq!(row["why"].as_str().unwrap().lines().count(), 1);
        // The push is done, behind main still holds: the rebase follows.
        let end = done(&s, "orders#170", "pushed", "push-orders#170-5");
        assert_eq!(end["state"], "behind_main");
        assert_eq!(started(&end).0, "rebase");
        assert_eq!(kept(&s, "orders#170")["parked"], false);

        // orders#171: behind main read during Pushing, gone by the time the push is done: no rebase.
        let p = pic("orders#171", json!({"findings": 1}));
        send(&s, T0, vec![p]);
        done(&s, "orders#171", "fixes_staged", "fix-orders#171-2");
        let fresh = pic("orders#171", json!({"head": "h2", "behind_main": false}));
        send(&s, T0, vec![fresh]);
        let end = done(&s, "orders#171", "pushed", "push-orders#171-3");
        assert_eq!(
            end["state"], "in_review",
            "the pushed head is reviewed, no rebase"
        );
        assert_eq!(
            started(&end),
            ("review".into(), "review-orders#171-4".into())
        );

        // orders#175: a done from a job that does not own the state is kept, and taken once the row allows.
        send(&s, T0, vec![pic("orders#175", json!({}))]);
        send(&s, T0, vec![pic("orders#175", json!({"head": "h2"}))]);
        assert_eq!(kept(&s, "orders#175")["state"], "in_review");
        let early = done(&s, "orders#175", "fixes_staged", "fix-orders#175-3");
        assert_eq!(
            (early["state"].as_str(), early["kept"].as_bool()),
            (Some("in_review"), Some(true))
        );
        assert!(kept(&s, "orders#175")["waiting"]
            .as_str()
            .unwrap()
            .contains("waits"));
        let end = done(&s, "orders#175", "findings", "review-orders#175-2");
        assert_eq!(
            end["state"], "pushing",
            "the kept done was taken when Fixing came"
        );
        assert_eq!(started(&end), ("push".into(), "push-orders#175-4".into()));

        // A change asked in a chat during Pushing waits for the push, then Reworking; the merge holds until it is pushed.
        send(&s, T0, vec![pic("orders#172", json!({"findings": 1}))]);
        done(&s, "orders#172", "fixes_staged", "fix-orders#172-2");
        let asked = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &[
                "state",
                "change",
                "orders#172",
                "--why",
                "rename it",
                "--json",
            ],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        assert_eq!(
            (
                asked.json()["state"].as_str(),
                asked.json()["moved"].as_bool()
            ),
            (Some("pushing"), Some(false))
        );
        let green = pic("orders#172", json!({"approvals": 1}));
        assert_eq!(of(&send(&s, T0, vec![green]), "orders#172")["moved"], false);
        let end = done(&s, "orders#172", "pushed", "push-orders#172-3");
        assert_eq!(end["state"], "reworking");
        assert_eq!(started(&end), ("build".into(), "build-orders#172-4".into()));
        let end = done(&s, "orders#172", "fixes_staged", "build-orders#172-4");
        assert_eq!(end["state"], "pushing");
        let end = done(&s, "orders#172", "pushed", "push-orders#172-5");
        assert_eq!(end["state"], "in_review", "reviewed before any merge");
        // Waiting for GitHub with the PR approved and green: a change asked comes before the merge.
        send(&s, T0, vec![pic("orders#173", json!({}))]);
        let asked = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &["state", "change", "orders#173", "--json"],
        );
        assert_eq!(asked.json()["state"], "reworking");
        send(&s, T0, vec![pic("orders#174", json!({"approvals": 1}))]);
        assert_eq!(kept(&s, "orders#174")["state"], "merging");

        // orders#176: items. Three findings asked, then marked done, not relevant and left as is: three moves out of
        // asked, no refusal. A rebase keeps every item's state; the PR merged closes the open ones.
        send(&s, T0, vec![pic("orders#176", json!({"findings": 1}))]);
        let owner = "fix-orders#176-2";
        for id in ["f1", "f2", "f3", "f4", "f5"] {
            let run = item(&s, "orders#176", id, "found", "session:review", owner);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        for id in ["f1", "f2", "f3", "f5"] {
            assert_eq!(
                item(&s, "orders#176", id, "ask", "session:review", owner).code,
                0
            );
        }
        assert_eq!(item(&s, "orders#176", "f1", "mark_done", "you", "").code, 0);
        assert_eq!(
            item(&s, "orders#176", "f2", "not_relevant", "you", "").code,
            0
        );
        assert_eq!(item(&s, "orders#176", "f3", "leave", "you", "").code, 0);
        let moves = s
            .prw(&["state", "moves", "--since", "2000-01-01", "--json"])
            .json();
        let out_of_asked: Vec<&Value> = moves["moves"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| {
                m["tbl"] == "item"
                    && m["from"] == "asked"
                    && m["key"].as_str().unwrap().starts_with("orders#176/")
            })
            .collect();
        assert_eq!(out_of_asked.len(), 3);
        assert!(out_of_asked.iter().all(|m| m["refused"] == false));
        // A staged change of another PR's item is refused with one line; an item nobody knows too.
        let other = item(&s, "orders#170", "f1", "mark_done", "you", "");
        assert_eq!(
            (other.code, other.err.lines().count()),
            (1, 1),
            "{}",
            other.err
        );
        assert!(other.err.contains("orders#176"), "{}", other.err);
        assert_eq!(
            item(
                &s,
                "orders#170",
                "nope",
                "ask",
                "session:x",
                "push-orders#170-5"
            )
            .code,
            1
        );
        // The job must be the PR's owner.
        assert_eq!(
            item(
                &s,
                "orders#176",
                "f4",
                "ask",
                "session:x",
                "fix-orders#176-9"
            )
            .code,
            1
        );

        let before = items(&s, "orders#176");
        assert_eq!(before.len(), 5);
        for _ in 0..2 {
            send(
                &s,
                T0,
                vec![pic(
                    "orders#176",
                    json!({"findings": 1, "behind_main": true}),
                )],
            );
        }
        let end = done(&s, "orders#176", "nothing_to_fix", owner);
        assert_eq!(end["state"], "behind_main");
        let end = done(&s, "orders#176", "rebased", "rebase-orders#176-3");
        assert_eq!(end["state"], "fixing");
        assert_eq!(
            items(&s, "orders#176"),
            before,
            "a rebase moves the PR, never an item"
        );

        // Merged ends the PR from Fixing and closes its open items.
        let merged = send(&s, T0, vec![pic("orders#176", json!({"merged": true}))]);
        assert_eq!(of(&merged, "orders#176")["state"], "merged");
        let after = items(&s, "orders#176");
        let state_of = |id: &str| after.iter().find(|i| i.0 == id).unwrap().1.clone();
        assert_eq!(
            (state_of("f4"), state_of("f5")),
            ("done".into(), "done".into())
        );
        assert_eq!(state_of("f2"), "not_relevant");

        // First sight: your review at the head, or your own open PR never reviewed, names no review; others' PRs wait until a pass is queued.
        let seen = send(
            &s,
            T0,
            vec![
                pic("orders#180", json!({"reviews": []})),
                pic("orders#181", json!({"mine": false})),
                pic("orders#182", json!({"mine": false, "reviews": []})),
                pic("orders#183", json!({"draft": true})),
            ],
        );
        for (key, state, kind) in [
            ("orders#180", "waits_for_github", ""),
            ("orders#181", "waits_for_github", ""),
            ("orders#182", "waits_for_github", ""),
            ("orders#183", "draft", ""),
        ] {
            assert_eq!(of(&seen, key)["state"], state, "{key}");
            assert_eq!(started(of(&seen, key)).0, kind, "{key}");
        }

        // A draft is left when GitHub says ready: yours never reviewed is reviewed; the rest waits for GitHub.
        send(
            &s,
            T0,
            vec![
                pic("orders#184", json!({"draft": true, "reviews": []})),
                pic("orders#185", json!({"draft": true, "mine": false})),
            ],
        );
        let ready = send(
            &s,
            T0,
            vec![
                pic("orders#183", json!({"draft": false})),
                pic("orders#184", json!({"draft": false, "reviews": []})),
                pic("orders#185", json!({"draft": false, "mine": false})),
            ],
        );
        for (key, state) in [
            ("orders#183", "waits_for_github"),
            ("orders#184", "in_review"),
            ("orders#185", "waits_for_github"),
        ] {
            assert_eq!(of(&ready, key)["state"], state, "{key}");
            assert_eq!(kept(&s, key)["state"], state, "{key}");
        }
        assert_eq!(started(of(&ready, "orders#184")).0, "review");

        // A teammate's PR no pass is queued for waits quietly: no park, however long (In review would park at 10 minutes).
        send(&s, "2026-11-02T10:11:00Z", vec![]);
        let row = kept(&s, "orders#182");
        assert_eq!(
            (row["state"].as_str(), row["parked"].as_bool()),
            (Some("waits_for_github"), Some(false)),
            "{row}"
        );
    }

    fn read_only(s: &Sandbox) {
        for call in s.gh_calls() {
            // the trial merge's clone is a read too
            if call[..2] == ["repo", "clone"] {
                continue;
            }
            assert_eq!(call[0], "api", "{call:?}");
            assert!(
                !call
                    .iter()
                    .any(|a| a == "-X" || a == "--method" || a == "PATCH"),
                "{call:?}"
            );
        }
    }

    /// The batches that read PRs (a search for a reviewer to ask is another call).
    fn graphql_calls(s: &Sandbox) -> usize {
        s.gh_calls()
            .iter()
            .filter(|c| c.get(1).map(String::as_str) == Some("graphql"))
            .filter(|c| c.iter().any(|arg| arg.contains("pullRequest(number")))
            .count()
    }

    fn one_check_reads_github() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/auth", "name": "auth"}]}"#);
        let thread = |resolved: bool, by: &str| json!({"isResolved": resolved, "comments": {"nodes": [{"author": {"login": by}}]}});
        let orders = world_for(&[
            (
                167,
                node(
                    167,
                    "me",
                    "ORD-5 Add the thing",
                    json!({
                        "reviews": {"nodes": [{"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h167"}}]},
                        "reviewThreads": {"nodes": [thread(false, "me"), thread(false, "me"), thread(true, "me")]},
                    }),
                ),
            ),
            (
                170,
                node(170, "me", "Move it", json!({"mergeStateStatus": "BEHIND"})),
            ),
        ]);
        let auth = world_for(&[(
            9,
            node(
                9,
                "dana",
                "Fix the auth thing",
                json!({"headRefName": "bugfix/auth-12-x"}),
            ),
        )]);
        let world = |orders_list: &str, pam_extra: Value| {
            let mut pam_list = answer(
                &["api", "repos/acme/auth/pulls?state=open&per_page=100"],
                &[],
                "9\n".into(),
            );
            pam_list
                .as_object_mut()
                .unwrap()
                .extend(pam_extra.as_object().unwrap().clone());
            json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], orders_list.into()),
            pam_list,
            answer(&["api", "graphql"], &["name=orders"], orders.to_string()),
            answer(&["api", "graphql"], &["name=auth"], auth.to_string()),
        ]})
        .to_string()
        };
        s.world(&world("167\n170\n", json!({})));

        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let checked = run.json();
        let prs = &checked["prs"];
        let find = |key: &str| {
            prs.as_array()
                .unwrap()
                .iter()
                .find(|p| p["key"] == key)
                .unwrap_or_else(|| panic!("no {key}"))
                .clone()
        };
        assert_eq!(prs.as_array().unwrap().len(), 3, "three pictures");
        assert_eq!(find("orders#167")["state"], "fixing");
        assert_eq!(find("orders#167")["ticket"], "ORD-5");
        assert_eq!(
            find("orders#170")["state"],
            "waits_for_github",
            "behind main on the first read only: it moves at the next check"
        );
        assert_eq!(find("auth#9")["state"], "waits_for_github");
        assert_eq!(find("auth#9")["ticket"], "AUTH-12");
        assert_eq!(graphql_calls(&s), 2);
        assert_eq!(checked["calls"], 6);
        read_only(&s);
        let actions = std::fs::read_to_string(s.state().join("logs/actions.log")).unwrap();
        assert!(
            actions.contains("check: 2 repos, 3 PRs, 6 calls"),
            "{actions}"
        );
        assert_eq!(checked["names"], 2, "authors' names kept");

        // The same check again moves only the PR that is behind main: its second read.
        let second = s
            .prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"])
            .json();
        let moved: Vec<&str> = second["prs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["moved"] == true)
            .map(|p| p["key"].as_str().unwrap())
            .collect();
        assert_eq!(moved, ["orders#170"], "{second}");

        // And once more changes nothing.
        let again = s
            .prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"])
            .json();
        assert!(
            again["prs"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["moved"] == false),
            "{again}"
        );

        // A PR merged on GitHub (not in the open list any more) becomes Merged.
        let merged = world_for(&[
            (
                167,
                node(
                    167,
                    "me",
                    "ORD-5 Add the thing",
                    json!({"merged": true, "closed": true}),
                ),
            ),
            (
                170,
                node(170, "me", "Move it", json!({"mergeStateStatus": "BEHIND"})),
            ),
        ]);
        let mut gone = serde_json::from_str::<Value>(&world("170\n", json!({}))).unwrap();
        gone["answers"][2] = answer(
            &["api", "graphql"],
            &["name=orders", "pr167: pullRequest"],
            merged.to_string(),
        );
        s.world(&gone.to_string());
        let after = s
            .prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"])
            .json();
        let state = |key: &str| {
            after["prs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["key"] == key)
                .unwrap()["state"]
                .clone()
        };
        assert_eq!(state("orders#167"), "merged");
        read_only(&s);

        // One repo that cannot be read fails alone; the other repo is still read in the same check. It fails at once: no
        // limit runs here, so the healthy repo races no clock (a 3 second limit on both cut it too in a loaded run).
        s.world(&world(
            "170\n",
            json!({"code": 1, "stderr": "HTTP 502: Bad gateway"}),
        ));
        let before = s.gh_calls().len();
        let broken = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(broken.code, 0, "{}", broken.err);
        let broken = broken.json();
        let failed = broken["failed"].as_array().unwrap();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0]["repo"], "auth");
        assert!(
            failed[0]["why"]
                .as_str()
                .unwrap()
                .contains("reading auth failed"),
            "{broken}"
        );
        assert!(broken["prs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["key"] == "orders#170"));
        assert!(s.gh_calls().len() > before);
    }

    /// A repo that hangs stops at its limit. It is the check's only repo: no healthy read has to beat the limit.
    fn a_frozen_repo() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/auth", "name": "auth"}]}"#);
        let mut hang = answer(
            &["api", "repos/acme/auth/pulls?state=open&per_page=100"],
            &[],
            "9\n".into(),
        );
        hang["sleep_ms"] = json!(120_000);
        s.world(&json!({"answers": [hang]}).to_string());
        let began = Instant::now();
        let frozen = s.prw_with(
            &[("PRW_NOW", T0), ("PRW_REPO_LIMIT_SECS", "1")],
            "",
            &["check", "--once", "--json"],
        );
        assert_eq!(frozen.code, 0, "{}", frozen.err);
        assert!(
            began.elapsed().as_secs() < 60,
            "stopped at its limit, not at the hang's end"
        );
        let frozen = frozen.json();
        let failed = frozen["failed"].as_array().unwrap();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0]["repo"], "auth");
        assert!(
            failed[0]["why"]
                .as_str()
                .unwrap()
                .contains("reading auth took over"),
            "{frozen}"
        );
    }

    fn a_big_repo() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/big", "name": "big"}]}"#);
        let all: Vec<(u32, Value)> = (1..=12)
            .map(|n| (n, node(n, "dana", &format!("Change {n}"), json!({}))))
            .collect();
        let list: String = (1..=12).map(|n| format!("{n}\n")).collect();
        s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/big/pulls?state=open&per_page=100"], &[], list),
            answer(&["api", "graphql"], &["pr11: pullRequest"], world_for(&all[10..]).to_string()),
            answer(&["api", "graphql"], &["pr1: pullRequest"], world_for(&all[..10]).to_string()),
        ]})
        .to_string(),
    );
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["prs"].as_array().unwrap().len(), 12);
        assert_eq!(
            graphql_calls(&s),
            2,
            "12 PRs of one repo cost 2 graphql calls"
        );
        read_only(&s);
    }
}

mod pr_type {
    //! A PR is a type: `PullRequest` holds its key, its row and its state, and its actions are methods. A PR built from a
    //! stored row gives back the key, the state and the picture that were stored; no code outside the pr and tickets
    //! crates reads the PR table's flow by a free function (a state is a typed `Pr` value there, never the row's text).
    use std::fs;
    use std::path::{Path, PathBuf};

    use prw_core::statedir::StateDir;
    use prw_core::store;
    use prw_core::table::Registry;
    use prw_pr::engine::Ctx;
    use prw_pr::pr::Pr;
    use prw_pr::request::PullRequest;
    use serde_json::json;
    use testkit::Sandbox;

    use crate::common::PRW;

    fn sandbox() -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "check_interval": 120, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    );
        s
    }

    #[test]
    fn a_pr_built_from_a_stored_row_gives_back_the_same_key_state_and_picture() {
        let s = sandbox();
        let picture = json!({
            "key": "orders#182", "mine": true, "head": "h1", "base": "main", "main": "main", "findings": 1,
            "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}],
        });
        let body = json!({"pictures": [picture]}).to_string();
        let run = s.prw_with(&[], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);

        let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        let state_dir = StateDir::new(s.state());
        let ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 0,
            auto_fix: true,
            auto_push: true,
            auto_merge: false,
        };
        let pr = PullRequest::load(&ctx, "orders#182").unwrap();
        assert_eq!(pr.key(), "orders#182");
        assert_eq!(pr.state(), Pr::Fixing);
        assert_eq!(pr.id(), "fixing");
        assert_eq!(pr.kept().state, "fixing");
        assert!(pr.is_open());
        let again = pr.picture(&ctx).unwrap();
        assert_eq!(
            (again.key.as_str(), again.head.as_str()),
            ("orders#182", "h1")
        );
        assert_eq!(again.findings, 1);
        assert!(PullRequest::is_open_at(&ctx, "orders#182"));
        assert!(!PullRequest::is_open_at(&ctx, "orders#999"));
        assert!(PullRequest::load(&ctx, "orders#999").is_err());
    }

    fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }

    #[test]
    fn no_file_outside_the_pr_and_tickets_crates_names_a_state_of_a_pr() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for folder in fs::read_dir(crates.join("features")).unwrap().flatten() {
            if !["pr", "tickets"].contains(&folder.file_name().to_str().unwrap()) {
                sources(&folder.path().join("src"), &mut files);
            }
        }
        sources(&crates.join("core/src"), &mut files);
        sources(&crates.join("prw/src"), &mut files);
        let state = state_words();
        let naming: Vec<String> = files
            .iter()
            .filter(|path| {
                let code = fs::read_to_string(path).unwrap();
                state.iter().any(|word| code.contains(word))
            })
            .map(|path| path.display().to_string())
            .collect();
        assert!(
        naming.is_empty(),
        "{naming:?} name a state of a PR: ask the PullRequest (`is_open`, `start_review`, ...) or add a method"
    );
    }

    /// The words that read the PR table's flow by a free function, in a source file.
    fn state_words() -> Vec<String> {
        [
            "prw_pr::flow::pick",
            "prw_pr::flow::takes",
            "prw_pr::flow::next",
        ]
        .map(String::from)
        .to_vec()
    }
}

mod pr_read_errors {
    #[test]
    fn the_pr_reads_errors_keep_their_words() {
        use prw_pr::Error;
        let timed = Error::TimedOut {
            repo: "acme/api".into(),
            limit: "5 min".into(),
        };
        assert_eq!(
            timed.to_string(),
            "reading acme/api took over 5 min: stopped, tried again at the next check"
        );
        let failed = Error::Failed {
            repo: "acme/api".into(),
            why: "502".into(),
        };
        assert_eq!(failed.to_string(), "reading acme/api failed: 502");
        let no_json = Error::NoJson {
            repo: "acme/api".into(),
            why: serde_json::from_str::<serde_json::Value>("{").unwrap_err(),
        };
        assert!(no_json
            .to_string()
            .starts_with("reading acme/api gave no JSON: "));
        assert_eq!(Error::Panicked.to_string(), "a read panicked");
    }
}
