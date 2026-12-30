pub(crate) mod pr_rebase {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;
    use prw_push::rebasedfrom::RebasedFrom;

    use common::ghworld::{merged_by_me, mine, open_prs, open_prs_with, pr_list};
    use common::gitworld::{
        git, kept, picture, remote, send, stage, OnParent, Remote, BRANCH, PARENT, STACK,
    };
    use common::server::Server;
    use common::{World, PRW};
    use serde_json::{json, Value};
    use std::path::PathBuf;
    use testkit::Sandbox;

    pub(crate) const OFF: &str =
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    pub(crate) const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
    pub(crate) fn conflict_session() -> &'static str {
        session_id(Kind::Conflict, "ORD-5", "orders", "167")
    }

    pub(crate) fn check(s: &Sandbox) {
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    pub(crate) fn state(s: &Sandbox) -> String {
        kept(s, "orders#167")["state"].as_str().unwrap().to_string()
    }

    pub(crate) fn checkout_dir(s: &Sandbox) -> PathBuf {
        s.state().join("checkouts").join("orders-167")
    }

    pub(crate) fn rebasing(s: &Sandbox) -> bool {
        let dir = git(
            s,
            &checkout_dir(s),
            &["rev-parse", "--git-path", "rebase-merge"],
        );
        checkout_dir(s).join(dir).exists()
    }

    fn refused(run: &testkit::Run) {
        assert_eq!(
            (run.code, run.err.lines().count()),
            (1, 1),
            "{} {}",
            run.out,
            run.err
        );
    }

    #[test]
    fn a_rebase_waits_for_staged_fixes_and_follows_their_push() {
        let s = Sandbox::new(PRW);
        s.config(ON);
        let remote = remote(&s);
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        send(&s, &[picture(&remote.head, &json!({}))]);
        assert_eq!(state(&s), "fixing");
        common::gitworld::keep_auto_push(&s, false);
        stage(&s, "fix.txt", "the fix\n");
        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(state(&s), "staged");

        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        check(&s);
        assert_eq!(state(&s), "staged");
        assert_eq!(remote.branch_head(&s), remote.head);
        let server = Server::start(&s, &[]);
        let now = server.press_button(prw_action::action::Button::RebaseNow {
            keys: vec!["orders#167"],
            ask: false,
        });
        assert_eq!(now.code, 400, "{}", now.body);
        assert!(now.json()["message"].as_str().unwrap().contains("staged"));
        server.stop();

        common::gitworld::keep_auto_push(&s, true);
        check(&s);
        let pushed = remote.branch_head(&s);
        open_prs(&s, &[mine(167, (&pushed, BRANCH, "main"), "behind")]);
        check(&s);
        check(&s);
        assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
        assert_eq!(remote.file(&s, "fix.txt"), "the fix");
        assert_eq!(remote.file(&s, "c.txt"), "from main");
        assert_eq!(state(&s), "waits_for_approval");
    }

    pub(crate) fn conflicting(w: &World) -> Remote {
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "b.txt", "main's version\n");
        open_prs(
            &w.s,
            &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
        );
        remote
    }

    fn squashed_world(config: &str, merged: impl Fn(&str) -> String) -> (World, Remote, String) {
        let w = World::new(config);
        let remote = remote(&w.s);
        let OnParent { parent, head } = remote.built_on_parent(&w.s);
        remote.parent_is_squash_merged(&w.s);
        open_prs_with(
            &w.s,
            &[mine(167, (&head, BRANCH, "main"), "conflict")],
            vec![
                merged_by_me(&serde_json::from_str(&merged(&parent)).unwrap()),
                json!({"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}),
            ],
        );
        (w, remote, head)
    }

    fn merged_parent(parent: &str) -> String {
        format!(r#"[{{"number": 166, "headRefOid": "{parent}", "isCrossRepository": false}}]"#)
    }

    fn gh_calls_with(s: &Sandbox, word: &str) -> Vec<String> {
        s.github_seen()
            .into_iter()
            .filter(|call| call.contains(word))
            .collect()
    }

    #[test]
    fn a_conflict_with_no_merged_parent_in_its_history_gets_the_conflict_session() {
        let (w, _, _) = squashed_world(ON, |_| merged_parent(&"0".repeat(40)));
        check(&w.s);
        check(&w.s);
        assert!(w.session(conflict_session()).is_some());
        assert_eq!(
            gh_calls_with(&w.s, "PATCH repos/acme/orders/pulls/"),
            Vec::<String>::new()
        );
    }

    fn moves_off_the_old_head_of_its_merged_parent(base: &str) {
        let w = World::new(ON);
        let s = &w.s;
        let remote = remote(s);
        let OnParent { parent, head } = remote.built_on_parent(s);
        let last = remote.parent_is_rebased(s);
        remote.parent_is_squash_merged(s);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        RebasedFrom::add(&db, "orders#166", &parent).unwrap();
        let merged = json!([{"number": 166, "state": "MERGED", "baseRefName": "main", "headRefOid": last,
            "author": {"login": "me"}, "isCrossRepository": false}]);
        open_prs_with(
            s,
            &[mine(167, (&head, BRANCH, base), "conflict")],
            vec![
                merged_by_me(&merged),
                pr_list(&merged, &[&format!("head={PARENT}")]),
                json!({"call": "PATCH repos/acme/orders/pulls/167", "body": {}}),
                json!({"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}),
            ],
        );
        check(s);
        check(s);
        assert!(w.session(conflict_session()).is_none());
        assert_ne!(remote.branch_head(s), head);
        assert_eq!(remote.commits_over(s, "main", BRANCH), 1);
        assert_eq!(remote.file(s, "b.txt"), "the thing");
        assert_eq!(remote.file(s, "c.txt"), "from main");
    }

    #[test]
    fn a_pr_on_an_old_head_of_a_merged_pr_whose_branch_is_gone_moves_with_no_conflict() {
        moves_off_the_old_head_of_its_merged_parent(PARENT);
    }

    #[test]
    fn a_pr_already_on_main_on_an_old_head_of_a_merged_pr_moves_with_no_conflict() {
        moves_off_the_old_head_of_its_merged_parent("main");
    }

    #[test]
    fn a_conflict_starts_the_conflict_session_and_its_words_finish_the_rebase() {
        let w = World::new(ON);
        let remote = conflicting(&w);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");
        let session = w.session(conflict_session()).expect("the conflict session");
        assert_eq!(session["pr"], "orders#167");
        assert!(rebasing(&w.s), "the rebase stopped in the PR's worktree");
        assert_eq!(remote.branch_head(&w.s), remote.head);
        let again = w.s.prw(&["check", "--once"]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert_eq!(w.sessions().len(), 1, "one conflict session, not two");

        let early = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(early.code, 0, "{}", early.err);
        assert_eq!(early.out.lines().count(), 1, "{}", early.out);
        assert!(early.out.contains("b.txt"), "{}", early.out);
        assert_eq!(state(&w.s), "conflicts_with_main");

        let folder = checkout_dir(&w.s);
        std::fs::write(folder.join("b.txt"), "both\n").unwrap();
        git(&w.s, &folder, &["add", "b.txt"]);
        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "b.txt"), "both");
        assert_eq!(state(&w.s), "waits_for_approval");
        assert!(!rebasing(&w.s));
        let late = w.s.prw(&["conflicts-solved", "orders", "167"]);
        refused(&late);
    }

    #[cfg(unix)]
    fn refuse_pushes(remote: &Remote) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let hooks = remote.dir.join("hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        let hook = hooks.join("pre-receive");
        std::fs::write(&hook, "#!/bin/sh\necho \"hook-denied-77\" >&2\nexit 1\n").unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        hook
    }

    #[cfg(unix)]
    #[test]
    fn a_solved_conflict_whose_push_failed_goes_out_at_the_next_check() {
        let w = World::new(ON);
        let remote = conflicting(&w);
        check(&w.s);
        check(&w.s);
        assert!(rebasing(&w.s));
        let folder = checkout_dir(&w.s);
        std::fs::write(folder.join("b.txt"), "both\n").unwrap();
        git(&w.s, &folder, &["add", "b.txt"]);
        let hook = refuse_pushes(&remote);
        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_ne!(run.code, 0, "{}", run.out);
        assert!(
            run.err.contains("the next check tries again"),
            "{}",
            run.err
        );
        assert_eq!(remote.branch_head(&w.s), remote.head);
        assert_eq!(state(&w.s), "conflicts_with_main");

        std::fs::remove_file(hook).unwrap();
        check(&w.s);
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "b.txt"), "both");
        assert_eq!(state(&w.s), "waits_for_approval");
        assert_eq!(w.sessions().len(), 1, "no second conflict session");
    }

    fn rebase_start(s: &Sandbox) -> Option<String> {
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT value FROM serve WHERE name = 'note:rebase-start:orders#167'",
                [],
                |row| row.get(0),
            )
            .ok()
    }

    fn solved_and_pushed(w: &World) -> (Remote, String) {
        let remote = conflicting(w);
        check(&w.s);
        check(&w.s);
        assert!(rebasing(&w.s));
        let folder = checkout_dir(&w.s);
        std::fs::write(folder.join("b.txt"), "both\n").unwrap();
        git(&w.s, &folder, &["add", "b.txt"]);
        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let pushed = remote.branch_head(&w.s);
        assert_ne!(pushed, remote.head);
        assert_eq!(rebase_start(&w.s), None);
        (remote, pushed)
    }

    #[test]
    fn a_picture_read_before_prw_s_own_push_moves_nothing_and_starts_no_rebase() {
        let w = World::new(ON);
        let (remote, pushed) = solved_and_pushed(&w);

        let old = picture(&remote.head, &json!({"conflicts": true}));
        send(&w.s, &[old]);
        assert_eq!(state(&w.s), "waits_for_approval");
        check(&w.s);
        assert_eq!(state(&w.s), "waits_for_approval");
        assert!(!rebasing(&w.s), "no rebase from the old head");
        assert_eq!(rebase_start(&w.s), None);
        assert_eq!(remote.branch_head(&w.s), pushed);

        send(&w.s, &[picture(&pushed, &json!({"conflicts": true}))]);
        send(&w.s, &[picture(&pushed, &json!({"conflicts": true}))]);
        assert_eq!(state(&w.s), "conflicts_with_main");
    }

    #[test]
    fn the_old_head_long_after_prw_s_push_is_news_again() {
        let w = World::new(ON);
        let (remote, _) = solved_and_pushed(&w);
        let old = json!({"pictures": [picture(&remote.head, &json!({"conflicts": true}))]});
        let later = [("PRW_NOW", "2099-01-01")];
        for _ in 0..2 {
            let run =
                w.s.prw_with(&later, &old.to_string(), &["state", "pictures", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        assert_eq!(state(&w.s), "conflicts_with_main");
    }

    fn on_release(merge: &str, remote: &Remote, w: &World) {
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "release"), merge)]);
    }

    #[test]
    fn a_stale_conflict_read_once_and_gone_at_the_next_check_moves_nothing() {
        let w = World::new(SOLVE_OFF);
        let remote = remote(&w.s);
        on_release("conflict", &remote, &w);
        check(&w.s);
        assert_eq!(state(&w.s), "waits_for_approval", "one read is no move");
        on_release("clean", &remote, &w);
        check(&w.s);
        assert_ne!(state(&w.s), "conflicts_with_main");
    }

    #[test]
    fn a_conflict_on_two_checks_in_a_row_moves_to_conflicts_with_main() {
        let w = World::new(SOLVE_OFF);
        let remote = remote(&w.s);
        on_release("conflict", &remote, &w);
        check(&w.s);
        assert_eq!(state(&w.s), "waits_for_approval");
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");
    }

    #[test]
    fn your_call_sent_by_the_watch_for_a_conflict_leaves_after_two_clean_checks() {
        let w = World::new(SOLVE_OFF);
        let remote = remote(&w.s);
        on_release("conflict", &remote, &w);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");
        let sent =
            w.s.prw(&["watch", "your-call", "orders#167", "which side wins?"]);
        assert_eq!(sent.code, 0, "{}{}", sent.out, sent.err);
        assert_eq!(state(&w.s), "your_call", "{}", sent.out);
        on_release("clean", &remote, &w);
        check(&w.s);
        assert_eq!(state(&w.s), "your_call", "one clean check is not two");
        check(&w.s);
        assert_ne!(state(&w.s), "your_call", "two clean checks free the card");
    }

    #[test]
    fn a_change_asked_after_one_stale_conflict_read_is_no_second_check() {
        let w = World::new(SOLVE_OFF);
        let remote = remote(&w.s);
        on_release("conflict", &remote, &w);
        check(&w.s);
        assert_eq!(state(&w.s), "waits_for_approval");
        let asked = w.s.prw(&["change", "orders", "167", "use the new name"]);
        assert_eq!(asked.code, 0, "{}", asked.err);
        assert_eq!(state(&w.s), "waits_for_approval", "one read is no move");
    }

    #[test]
    fn a_change_asked_after_one_clean_check_does_not_free_a_card_in_your_call() {
        let w = World::new(SOLVE_OFF);
        let remote = remote(&w.s);
        on_release("conflict", &remote, &w);
        check(&w.s);
        check(&w.s);
        let sent =
            w.s.prw(&["watch", "your-call", "orders#167", "which side wins?"]);
        assert_eq!(sent.code, 0, "{}{}", sent.out, sent.err);
        on_release("clean", &remote, &w);
        check(&w.s);
        let asked = w.s.prw(&["change", "orders", "167", "use the new name"]);
        assert_eq!(asked.code, 0, "{}", asked.err);
        assert_eq!(state(&w.s), "your_call", "one clean read is not two");
    }

    #[test]
    fn a_conflict_session_keeps_the_files_that_conflict_and_the_card_lists_them() {
        let w = World::new(ON);
        conflicting(&w);
        check(&w.s);
        check(&w.s);
        let server = Server::start(&w.s, &[]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        assert_eq!(status["myPrs"][0]["conflict"], json!({"files": ["b.txt"]}));
        assert_eq!(status["myPrs"][0]["fork"], false);
        server.stop();
    }

    #[test]
    fn a_conflict_call_says_on_the_card_that_the_conflict_session_could_not_settle_it() {
        let w = World::new(ON);
        conflicting(&w);
        check(&w.s);
        check(&w.s);
        let run =
            w.s.prw(&["conflicts-call", "orders", "167", "Which side wins?"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&w.s, &[]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        let missing = status["myPrs"][0]["ready"]["missing"].clone();
        let point = missing
            .as_array()
            .and_then(|all| all.iter().find(|point| point["kind"] == "sessioncall"))
            .unwrap_or_else(|| panic!("no session call in {missing}"));
        assert_eq!(
            point["say"],
            "The conflict session could not settle the conflict with main"
        );
        assert_eq!(point["words"], "Which side wins?");
    }

    pub(crate) fn rebase_now(s: &Sandbox, ask: bool) -> (u16, Value) {
        let server = Server::start(s, &[]);
        let got = if ask {
            server.rebase_ask(&["orders#167"])
        } else {
            server.press_button(prw_action::action::Button::RebaseNow {
                keys: vec!["orders#167"],
                ask: false,
            })
        };
        server.stop();
        (got.code, got.json())
    }

    pub(crate) const SOLVE_OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "solve_conflicts": {"on": false}}"#;

    pub(crate) fn clashing_and_behind(config: &str) -> (World, Remote) {
        let w = World::new(config);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "behind_main");
        remote.main_moves(&w.s, "b.txt", "main's version\n");
        assert_eq!(w.sessions(), Vec::<Value>::new());
        (w, remote)
    }

    pub(crate) fn stop_a_rebase(w: &World) -> PathBuf {
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = checkout_dir(&w.s);
        let main = "+refs/heads/main:refs/remotes/origin/main";
        git(&w.s, &folder, &["fetch", "-q", "origin", main]);
        let stopped = std::process::Command::new("git")
            .args(["rebase", "-q", "refs/remotes/origin/main"])
            .current_dir(&folder)
            .env("HOME", w.s.home())
            .env_remove("PR_WATCH_DEV_HOME")
            .output()
            .unwrap();
        assert!(!stopped.status.success(), "the rebase stops on b.txt");
        std::fs::write(folder.join("staged.txt"), "staged by the rebase\n").unwrap();
        git(&w.s, &folder, &["add", "staged.txt"]);
        assert!(rebasing(&w.s));
        folder
    }

    #[test]
    fn a_press_that_meets_a_clash_starts_the_conflict_session_though_solve_conflicts_is_off() {
        let (w, remote) = clashing_and_behind(SOLVE_OFF);
        let (code, done) = rebase_now(&w.s, false);
        assert_eq!((code, &done["ok"]), (200, &json!(true)), "{done}");
        assert_eq!(
            done["message"],
            format!(
                "orders #167: the conflict session {} started",
                conflict_session()
            ),
            "{done}"
        );
        assert_eq!(state(&w.s), "conflicts_with_main");
        let session = w.session(conflict_session()).expect("the conflict session");
        assert_eq!(session["pr"], "orders#167");
        assert!(rebasing(&w.s));
        assert_eq!(remote.branch_head(&w.s), remote.head);
    }

    #[test]
    fn a_pr_built_on_a_fix_push_is_moved_onto_its_new_head_from_the_old_one() {
        let s = Sandbox::new(PRW);
        s.config(ON);
        let remote = remote(&s);
        let stack = remote.stacked(&s);
        open_prs(
            &s,
            &[
                mine(167, (&remote.head, BRANCH, "main"), "clean"),
                mine(168, (&stack, STACK, BRANCH), "clean"),
            ],
        );
        send(&s, &[picture(&remote.head, &json!({}))]);
        assert_eq!(state(&s), "fixing");
        stage(&s, "b.txt", "the fixed thing\n");
        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let pushed = remote.branch_head(&s);
        assert_ne!(pushed, remote.head, "the fix push amended the head");

        open_prs(
            &s,
            &[
                mine(167, (&pushed, BRANCH, "main"), "clean"),
                mine(168, (&stack, STACK, BRANCH), "behind"),
            ],
        );
        check(&s);
        check(&s);
        assert_eq!(remote.commits_over(&s, BRANCH, STACK), 1);
        assert_eq!(remote.file_of(&s, STACK, "d.txt"), "the other thing");
        assert_eq!(remote.file_of(&s, STACK, "b.txt"), "the fixed thing");
        assert_eq!(kept(&s, "orders#168")["state"], "waits_for_approval");
    }

    #[test]
    fn the_top_of_three_prs_moves_with_no_conflict_after_you_moved_the_middle_one() {
        let w = World::new(ON);
        let s = &w.s;
        let remote = remote(s);
        let OnParent { parent, .. } = remote.built_on_parent(s);
        let top = remote.stacked(s);
        let middle = remote.parent_is_amended(s, &parent);
        let lowest = remote.head_of(s, PARENT);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        RebasedFrom::add(&db, "orders#166", &parent).unwrap();
        open_prs(
            s,
            &[
                mine(166, (&lowest, PARENT, "main"), "clean"),
                mine(167, (&middle, BRANCH, PARENT), "clean"),
                mine(168, (&top, STACK, BRANCH), "behind"),
            ],
        );
        check(s);
        check(s);
        assert_eq!(w.sessions(), Vec::<Value>::new());
        assert_eq!(remote.branch_head(s), middle);
        assert_eq!(remote.commits_over(s, BRANCH, STACK), 1);
        assert_eq!(remote.file_of(s, STACK, "b.txt"), "the thing");
        assert_eq!(remote.file_of(s, STACK, "d.txt"), "the other thing");
    }
}

mod act_base_change {
    use crate::common;

    use super::pr_rebase::{checkout_dir, conflict_session, rebasing, state};
    use common::ghworld::{mine, open_prs, open_prs_with, pr_list};
    use common::gitworld::{git, kept, remote, BRANCH, STACK};
    use common::{tag_env, World};
    use prw_types::outside::Outside;
    use serde_json::Value;
    use testkit::Sandbox;

    const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

    fn under(author: &str, state: &str, head: &str) -> String {
        format!(
            r#"[{{"number": 167, "state": "{state}", "author": {{"login": "{author}"}}, "headRefOid": "{head}",
        "baseRefName": "main", "isCrossRepository": false}}]"#
        )
    }

    fn conflict_session_168() -> &'static str {
        common::session_id(prw_core::session::Kind::Conflict, "ORD-6", "orders", "168")
    }

    fn kept_picture(s: &Sandbox, key: &str) -> Value {
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let text: String = db
            .rx()
            .query_row(
                "SELECT facts FROM pictures WHERE tbl = 'pr' AND key = ?1",
                [key],
                |row| row.get(0),
            )
            .unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn check_tagged(w: &World, tag: &str) {
        let (args, log) = (w.log(&format!("{tag}-args")), w.log(tag));
        let run = w.run(&tag_env(&args, &log), "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    fn setup_merged_parent_clash(config: &str, merge: &str) -> (World, common::gitworld::Remote) {
        let w = World::new(config);
        let remote = remote(&w.s);
        let stack = remote.stacked(&w.s);
        remote.main_moves(&w.s, "d.txt", "from main\n");
        git(&w.s, &remote.dir, &["branch", "-D", BRANCH]);
        open_prs_with(
            &w.s,
            &[mine(168, (&stack, STACK, BRANCH), merge)],
            vec![
                pr_list(
                    &serde_json::from_str(&under("me", "MERGED", &remote.head)).unwrap(),
                    &[&format!("head={BRANCH}")],
                ),
                serde_json::json!({"call": "PATCH repos/acme/orders/pulls/168", "body": {}}),
                serde_json::json!({"call": "POST repos/acme/orders/issues/168/comments", "body": {"id": 7001}}),
            ],
        );
        (w, remote)
    }

    #[test]
    fn a_conflict_under_a_merged_parent_pr_starts_its_session_on_main() {
        let (w, _) = setup_merged_parent_clash(ON, "behind");
        check_tagged(&w, "conflict");
        check_tagged(&w, "conflict");
        assert_eq!(kept(&w.s, "orders#168")["state"], "conflicts_with_main");
        let folder = w.s.state().join("checkouts").join("orders-168");
        let dir = git(&w.s, &folder, &["rev-parse", "--git-path", "rebase-merge"]);
        assert!(folder.join(dir).exists(), "rebase stopped in worktree");
        let session = w
            .session(conflict_session_168())
            .expect("the conflict session started");
        assert_eq!(session["pr"], "orders#168");
        assert_eq!(kept_picture(&w.s, "orders#168")["base"], "main");
        let launched = w.launched("conflict");
        let prompt = launched["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap_or_default();
        assert!(
            prompt.contains(&format!(
                "PR Watch rebased orders#168 on {} and it stopped",
                Outside::wrap("PR base", None, "main")
            )),
            "{prompt}"
        );
        assert!(!prompt.contains(BRANCH), "{prompt}");
        let log = actions(&w.s);
        assert!(!log.contains("no conflict session"), "{log}");
        let edits: Vec<String> =
            w.s.github_seen()
                .into_iter()
                .filter(|call| call.starts_with("PATCH repos/acme/orders/pulls/168 "))
                .collect();
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert!(edits[0].contains(r#""base":"main""#), "{edits:?}");

        let off = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
        let (w2, _) = setup_merged_parent_clash(off, "conflict");
        check_tagged(&w2, "conflict2");
        check_tagged(&w2, "conflict2");
        assert_eq!(kept(&w2.s, "orders#168")["state"], "conflicts_with_main");
        assert!(
            w2.session(conflict_session_168()).is_some(),
            "direct conflict path starts the session: {}",
            actions(&w2.s)
        );
        assert_eq!(kept_picture(&w2.s, "orders#168")["base"], "main");
        let edits2: Vec<String> =
            w2.s.github_seen()
                .into_iter()
                .filter(|call| call.starts_with("PATCH repos/acme/orders/pulls/168 "))
                .collect();
        assert_eq!(edits2.len(), 1, "{edits2:?}");
        assert!(edits2[0].contains(r#""base":"main""#), "{edits2:?}");
        assert!(!actions(&w2.s).contains("no conflict session"));
    }

    #[test]
    fn a_conflict_session_under_a_merged_parent_pr_finishes_with_one_commit_over_main() {
        let (w, remote) = setup_merged_parent_clash(ON, "behind");
        check_tagged(&w, "solved");
        check_tagged(&w, "solved");
        assert!(w.session(conflict_session_168()).is_some());

        let folder = w.s.state().join("checkouts").join("orders-168");
        std::fs::write(folder.join("d.txt"), "both\n").unwrap();
        git(&w.s, &folder, &["add", "d.txt"]);
        let run = w.s.prw(&["conflicts-solved", "orders", "168"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(remote.commits_over(&w.s, "main", STACK), 1);
        assert_eq!(remote.file_of(&w.s, STACK, "d.txt"), "both");
        assert_eq!(kept_picture(&w.s, "orders#168")["base"], "main");
        assert_eq!(kept(&w.s, "orders#168")["state"], "waits_for_approval");
        let edits: Vec<String> =
            w.s.github_seen()
                .into_iter()
                .filter(|call| call.starts_with("PATCH repos/acme/orders/pulls/168 "))
                .collect();
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert!(edits[0].contains(r#""base":"main""#), "{edits:?}");
    }

    #[test]
    fn a_conflict_under_an_open_parent_pr_still_fetches_its_live_base() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        let stack = remote.stacked(&w.s);
        git(&w.s, &remote.teammate, &["checkout", "-q", BRANCH]);
        std::fs::write(remote.teammate.join("d.txt"), "from branch\n").unwrap();
        git(&w.s, &remote.teammate, &["add", "d.txt"]);
        git(
            &w.s,
            &remote.teammate,
            &["commit", "-q", "-m", "branch moves"],
        );
        git(&w.s, &remote.teammate, &["push", "-q", "origin", BRANCH]);
        let parent_head = remote.branch_head(&w.s);
        open_prs(
            &w.s,
            &[
                mine(167, (&parent_head, BRANCH, "main"), "clean"),
                mine(168, (&stack, STACK, BRANCH), "conflict"),
            ],
        );
        check_tagged(&w, "open-parent");
        check_tagged(&w, "open-parent");
        assert_eq!(kept(&w.s, "orders#168")["state"], "conflicts_with_main");
        assert!(w.session(conflict_session_168()).is_some());
        let launched = w.launched("open-parent");
        let prompt = launched["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap_or_default();
        assert!(
            prompt.contains(&format!(
                "on {} and it stopped",
                Outside::wrap("PR base", None, BRANCH)
            )),
            "{prompt}"
        );
        let edits =
            w.s.github_seen()
                .iter()
                .filter(|call| call.starts_with("PATCH repos/acme/orders/pulls/"))
                .count();
        assert_eq!(edits, 0);
    }

    #[test]
    fn a_conflict_on_main_with_no_merged_pr_under_it_starts_as_before() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "b.txt", "main's version\n");
        open_prs(
            &w.s,
            &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
        );
        check_tagged(&w, "on-main");
        check_tagged(&w, "on-main");
        assert_eq!(state(&w.s), "conflicts_with_main");
        assert!(rebasing(&w.s));
        assert!(w.session(conflict_session()).is_some());
        let launched = w.launched("on-main");
        let prompt = launched["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap_or_default();
        assert!(
            prompt.contains(&format!(
                "PR Watch rebased orders#167 on {} and it stopped",
                Outside::wrap("PR base", None, "main")
            )),
            "{prompt}"
        );
        let folder = checkout_dir(&w.s);
        assert!(folder.exists());
        let edits =
            w.s.github_seen()
                .iter()
                .filter(|call| call.starts_with("PATCH repos/acme/orders/pulls/"))
                .count();
        assert_eq!(edits, 0);
    }
}

mod act_rebase_first_check {
    use crate::common;

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{remote, BRANCH};
    use common::PRW;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

    fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    #[test]
    fn a_pr_behind_main_that_github_calls_clean_is_rebased_and_pushed_at_the_second_check() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        let main = remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);

        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }

        assert_ne!(remote.branch_head(&s), remote.head);
        assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
        assert_eq!(remote.head_of(&s, "main"), main, "main is never moved");
        assert!(actions(&s).contains("orders#167: rebased"));
    }
}

mod act_rebase_guards {
    use crate::common;

    use common::ghworld::{base_tip, mine, open_prs_with};
    use common::gitworld::{git, remote, BRANCH, STACK};
    use common::PRW;
    use prw_adapters::gitcli::GitCli;
    use prw_core::git::Git;
    use prw_push::local::Local;
    use prw_types::settings::Repo;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

    fn behind(s: &Sandbox, more: Vec<serde_json::Value>) -> (common::gitworld::Remote, String) {
        let remote = remote(s);
        remote.main_moves(s, "c.txt", "from main\n");
        let mut answers = more;
        answers.push(base_tip("mainsha1234"));
        open_prs_with(
            s,
            &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
            answers,
        );
        let before = remote.branch_head(s);
        (remote, before)
    }

    fn pushed(s: &Sandbox, remote: &common::gitworld::Remote, before: &str) -> bool {
        for _ in 0..2 {
            let run = s.prw_with(
                &[
                    ("PRW_NOW", "2026-11-02T22:00:00Z"),
                    ("PRW_ZONE_OFFSET_MINUTES", "0"),
                ],
                "",
                &["check", "--once"],
            );
            assert_eq!(run.code, 0, "{}", run.err);
        }
        remote.branch_head(s) != before
    }

    fn result(s: &Sandbox) -> serde_json::Value {
        s.prw(&["cards", "--json"]).json()["cards"][0]["rebase"].clone()
    }

    #[test]
    fn a_skipped_rebase_says_so_on_the_card_and_is_not_tried_again_at_this_head() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let theirs = common::ghworld::api(
            "GET repos/acme/orders/pulls/167/commits?per_page=100",
            &[],
            &json!([{"author": {"login": "me"}, "commit": {"author": {"email": "me@example.test"}}},
            {"author": {"login": "bob"}, "commit": {"author": {"email": "bob@example.test"}}}])
            .to_string(),
        );
        let (remote, before) = behind(&s, vec![theirs]);
        assert!(!pushed(&s, &remote, &before));
        let card = result(&s);
        assert_eq!(card["state"], "skipped", "{card}");
        assert_eq!(card["text"], "not rebased: the branch has commits by bob");
        assert!(!pushed(&s, &remote, &before));
        let reads = s
            .github_seen()
            .iter()
            .filter(|call| call.contains("pulls/167/commits"))
            .count();
        assert_eq!(reads, 1, "the commits were read once");
    }

    fn with_your_checkout(
        s: &Sandbox,
        remote: &common::gitworld::Remote,
        extra: &serde_json::Value,
    ) -> std::path::PathBuf {
        let yours = s.home().join("mine");
        git(
            s,
            &s.home(),
            &[
                "clone",
                "-q",
                remote.dir.to_str().unwrap(),
                yours.to_str().unwrap(),
            ],
        );
        git(s, &yours, &["checkout", "-q", BRANCH]);
        let mut repo = json!({"repo": "acme/orders", "name": "orders", "folder": yours});
        for (name, value) in extra.as_object().into_iter().flatten() {
            repo[name] = value.clone();
        }
        s.config(&json!({"me": "me", "repos": [repo], "auto_rebase": {"on": true}}).to_string());
        yours
    }

    #[test]
    fn unpushed_commits_in_your_own_checkout_stop_the_rebase_and_the_card_says_why() {
        let s = Sandbox::new(PRW);
        let (remote, before) = behind(&s, vec![]);
        let yours = with_your_checkout(&s, &remote, &json!({}));
        std::fs::write(yours.join("local.txt"), "mine\n").unwrap();
        git(&s, &yours, &["add", "local.txt"]);
        git(&s, &yours, &["commit", "-q", "-m", "local work"]);
        assert!(!pushed(&s, &remote, &before));
        let card = result(&s);
        assert_eq!(card["state"], "skipped", "{card}");
        assert!(
            card["text"]
                .as_str()
                .is_some_and(|text| text.starts_with("not rebased: your local branch")
                    && text.contains("has commits not on GitHub")),
            "{card}"
        );
    }

    #[test]
    fn uncommitted_changes_in_your_own_checkout_stop_the_rebase() {
        let s = Sandbox::new(PRW);
        let (remote, before) = behind(&s, vec![]);
        let yours = with_your_checkout(&s, &remote, &json!({}));
        std::fs::write(yours.join("b.txt"), "edited\n").unwrap();
        assert!(!pushed(&s, &remote, &before));
        assert!(result(&s)["text"]
            .as_str()
            .is_some_and(|text| text.contains("uncommitted changes")));
    }

    #[test]
    fn a_branch_inside_the_stack_you_rebase_gets_your_rebased_commit_not_the_pushed_head() {
        const TOP: &str = "feature/z-169";

        let s = Sandbox::new(PRW);
        let remote = remote(&s);
        let before = remote.stacked(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        let yours = with_your_checkout(&s, &remote, &json!({}));
        let real = GitCli::find().unwrap();
        let run = |args: &[&str]| git(&s, &yours, args);
        run(&["config", "user.name", "Me"]);
        run(&["config", "user.email", "me@example.test"]);
        run(&["config", "rebase.updateRefs", "true"]);
        run(&["branch", "-q", STACK, &format!("origin/{STACK}")]);
        run(&["checkout", "-q", "-b", TOP, STACK]);
        std::fs::write(yours.join("c.txt"), "from the top\n").unwrap();
        run(&["add", "c.txt"]);
        run(&["commit", "-q", "-m", "the top"]);
        let stopped = real.rebase_onto(&yours, "origin/main", None);
        assert!(stopped.is_err(), "the rebase stops at c.txt");
        let rebased = run(&["rev-parse", "HEAD"]);

        git(&s, &remote.teammate, &["checkout", "-q", STACK]);
        let fix = ["commit", "-q", "--allow-empty", "-m", "a fix"];
        git(&s, &remote.teammate, &fix);
        git(&s, &remote.teammate, &["push", "-q", "origin", STACK]);
        let new = remote.head_of(&s, STACK).parse().unwrap();
        let repo = Repo {
            repo: "acme/orders".parse().unwrap(),
            name: "orders".parse().unwrap(),
            host: String::new(),
            me: None,
            folder: yours.to_string_lossy().into_owned(),
        };
        let followed = Local::follow(&real, &repo, STACK, &before, &new);

        std::fs::write(yours.join("c.txt"), "both\n").unwrap();
        run(&["add", "c.txt"]);
        let done = real.rebase_continue(&yours);
        let middle = run(&["rev-parse", &format!("refs/heads/{STACK}")]);
        assert_eq!(middle, rebased, "followed: {followed}, git said: {done:?}");
        assert!(!followed);
        assert!(done.is_ok(), "{done:?}");
    }
}

mod act_rebase_once {
    use crate::common;

    use common::ghworld::{mine, open_prs_with};
    use common::gitworld::{kept, remote, BRANCH};
    use common::PRW;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
    const PRIVATE_REVIEW: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}, "auto_review": {"mine": {"on": true}}}"#;

    fn post() -> serde_json::Value {
        serde_json::json!({"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}})
    }

    fn notes(s: &Sandbox) -> usize {
        s.github_seen()
            .iter()
            .filter(|call| call.starts_with("POST repos/acme/orders/issues/167/comments "))
            .count()
    }

    #[test]
    fn a_review_that_ends_after_a_rebase_does_not_send_the_pr_back_to_behind_main() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs_with(
            &s,
            &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
            vec![post()],
        );
        super::pr_rebase::check(&s);
        s.config(PRIVATE_REVIEW);
        super::pr_rebase::check(&s);
        let row = kept(&s, "orders#167");
        assert_eq!(row["state"], "in_review");
        let job = row["job"].as_str().expect("the review's job").to_string();

        let end = s.prw(&[
            "state",
            "done",
            "orders#167",
            "nothing",
            "--job",
            &job,
            "--json",
        ]);
        assert_eq!(end.code, 0, "{}", end.err);
        assert_ne!(kept(&s, "orders#167")["state"], "behind_main");
        assert_eq!(notes(&s), 1);
    }
}

mod act_rebase_patches {
    use crate::common;

    use common::ghworld::{mine, open_prs_with};
    use common::gitworld::{git, kept, remote, Remote, BRANCH, STACK};
    use common::PRW;
    use prw_pr::engine::PrivateHead;
    use testkit::Sandbox;

    const OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const PRIVATE_REVIEW: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"mine": {"on": true}}}"#;
    const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}, "auto_review": {"mine": {"on": true}}}"#;
    const FINDING: &str = "orders-167-f1";

    fn lines(edit: Option<(usize, &str)>) -> String {
        (1..=12)
            .map(|n| match edit {
                Some((at, text)) if at == n => format!("{text}\n"),
                _ => format!("l{n}\n"),
            })
            .collect()
    }

    fn pr_touches_line_8(s: &Sandbox, remote: &mut Remote) {
        git(s, &remote.teammate, &["checkout", "-q", "main"]);
        std::fs::write(remote.teammate.join("a.txt"), lines(None)).unwrap();
        git(
            s,
            &remote.teammate,
            &["commit", "-q", "-am", "twelve lines"],
        );
        git(s, &remote.teammate, &["push", "-q", "origin", "main"]);
        git(s, &remote.teammate, &["checkout", "-q", BRANCH]);
        git(s, &remote.teammate, &["rebase", "-q", "main"]);
        std::fs::write(
            remote.teammate.join("a.txt"),
            lines(Some((8, "l8 by the PR"))),
        )
        .unwrap();
        git(
            s,
            &remote.teammate,
            &["commit", "-q", "-am", "ORD-5 touch line 8"],
        );
        git(s, &remote.teammate, &["push", "-q", "-f", "origin", BRANCH]);
        remote.head = remote.branch_head(s);
    }

    fn behind_with_a_review(edit: Option<(usize, &str)>, top: Option<&str>) -> (Sandbox, Remote) {
        let s = Sandbox::new(PRW);
        s.config(OFF);
        let mut remote = remote(&s);
        pr_touches_line_8(&s, &mut remote);
        let moved = format!(
            "{}{}",
            top.map_or(String::new(), |top| format!("{top}\n")),
            lines(edit)
        );
        remote.main_moves(&s, "a.txt", &moved);
        open_prs_with(
            &s,
            &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
            vec![
                serde_json::json!({"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}),
            ],
        );
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        assert_eq!(kept(&s, "orders#167")["state"], "behind_main");
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let note = |name: &str, value: &str| {
            db.write(|tx| {
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                    [name, value],
                )
            })
            .unwrap();
        };
        note("note:privreviewed:orders#167", &remote.head);
        note(
            &format!("note:finding:orders#167/{FINDING}"),
            r#"{"file": "a.txt", "line": 8, "title": "t", "problem": "p", "severity": "minor"}"#,
        );
        db.write(|tx| {
            tx.exec(
                "INSERT INTO items (pr, item, kind) VALUES ('orders#167', ?1, 'finding')",
                [FINDING],
            )
        })
        .unwrap();
        s.config(ON);
        (s, remote)
    }

    fn note(s: &Sandbox, name: &str) -> Option<String> {
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row("SELECT value FROM serve WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .ok()
    }

    fn comment(s: &Sandbox) -> String {
        let comments: Vec<String> = s
            .github_seen()
            .into_iter()
            .filter(|call| call.starts_with("POST repos/acme/orders/issues/167/comments "))
            .collect();
        assert_eq!(comments.len(), 1, "{comments:?}");
        comments[0].clone()
    }

    #[test]
    fn a_rebase_that_changed_no_patch_says_so_and_keeps_the_private_review() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let new = remote.branch_head(&s);
        assert_ne!(new, remote.head, "the rebase ran");
        assert!(
            comment(&s).contains("The changes are the same; only the base moved."),
            "{}",
            comment(&s)
        );
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(new.as_str())
        );
        let found: serde_json::Value =
            serde_json::from_str(&note(&s, &format!("note:finding:orders#167/{FINDING}")).unwrap())
                .unwrap();
        assert_eq!(found["line"], 9, "{found}");
        let cards = s.prw(&["cards", "--json"]).json();
        assert_eq!(cards["cards"][0]["rebase"]["patches"], true);
        let carried = &cards["cards"][0]["review"]["carried"];
        assert_eq!(carried["from"], remote.head[..7], "{carried}");
        assert_eq!(carried["base"], "main", "{carried}");
        open_prs_with(&s, &[mine(167, (&new, BRANCH, "main"), "clean")], vec![]);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_ne!(
            kept(&s, "orders#167")["state"],
            "in_review",
            "{} {}",
            kept(&s, "orders#167"),
            s.prw(&["cards", "--json"]).out
        );
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(new.as_str())
        );
    }

    fn pushed_by_hand(s: &Sandbox, new: &str) {
        open_prs_with(s, &[mine(167, (new, BRANCH, "main"), "clean")], vec![]);
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
    }

    fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    #[test]
    fn a_hand_rebase_that_changed_no_patch_keeps_the_private_review() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(PRIVATE_REVIEW);
        let new = remote.teammate_rebases(&s, 167, None);
        assert_ne!(new, remote.head);
        pushed_by_hand(&s, &new);
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(new.as_str())
        );
        let found: serde_json::Value =
            serde_json::from_str(&note(&s, &format!("note:finding:orders#167/{FINDING}")).unwrap())
                .unwrap();
        assert_eq!(found["line"], 9, "{found}");
        assert_ne!(kept(&s, "orders#167")["state"], "in_review");
        let cards = s.prw(&["cards", "--json"]).json();
        let carried = &cards["cards"][0]["review"]["carried"];
        assert_eq!(carried["from"], remote.head[..7], "{carried}");
        assert_eq!(carried["base"], "main", "{carried}");
        let said = actions(&s);
        let line = "no patch changed: its private review moved to the new head";
        assert_eq!(said.matches(line).count(), 1, "{said}");
    }

    struct Stack {
        s: Sandbox,
        remote: Remote,
        head: String,
    }

    impl Stack {
        fn reviewed(base_adds: &[&str], stack_adds: &[&str]) -> Self {
            let s = Sandbox::new(PRW);
            s.config(OFF);
            let mut remote = remote(&s);
            git(
                &s,
                &remote.dir,
                &["config", "uploadpack.allowAnySHA1InWant", "true"],
            );
            Self::adds(&s, &remote, BRANCH, base_adds);
            remote.head = remote.branch_head(&s);
            remote.stacked(&s);
            Self::adds(&s, &remote, STACK, stack_adds);
            let head = remote.head_of(&s, STACK);
            let stack = Self { s, remote, head };
            stack.checked(&stack.remote.head, &stack.head);
            let db = prw_store::store::open(&stack.s.state().join("pr-watch.db")).unwrap();
            PrivateHead::set(&db, "orders#168", &stack.head).unwrap();
            stack.s.config(PRIVATE_REVIEW);
            stack
        }

        fn adds(s: &Sandbox, remote: &Remote, branch: &str, names: &[&str]) {
            let t = &remote.teammate;
            git(s, t, &["checkout", "-q", branch]);
            for name in names {
                std::fs::write(t.join(name), format!("{name}\n")).unwrap();
                git(s, t, &["add", name]);
                git(s, t, &["commit", "-q", "-m", name]);
            }
            git(s, t, &["push", "-q", "origin", branch]);
        }

        fn checked(&self, base: &str, head: &str) {
            self.checks(&[
                mine(167, (base, BRANCH, "main"), "clean"),
                mine(168, (head, STACK, BRANCH), "clean"),
            ]);
        }

        fn checks(&self, prs: &[(u32, serde_json::Value)]) {
            open_prs_with(&self.s, prs, vec![]);
            for _ in 0..2 {
                let run = self.s.prw(&["check", "--once"]);
                assert_eq!(run.code, 0, "{}", run.err);
            }
        }

        fn base_is_amended(&self, text: &str) -> String {
            let t = &self.remote.teammate;
            git(&self.s, t, &["checkout", "-q", BRANCH]);
            std::fs::write(t.join("b.txt"), text).unwrap();
            git(&self.s, t, &["commit", "-q", "-a", "--amend", "--no-edit"]);
            git(&self.s, t, &["push", "-q", "--force", "origin", BRANCH]);
            self.remote.branch_head(&self.s)
        }

        fn base_is_squash_merged(&self) {
            let t = &self.remote.teammate;
            git(&self.s, t, &["checkout", "-q", "main"]);
            git(&self.s, t, &["merge", "-q", "--squash", BRANCH]);
            git(&self.s, t, &["commit", "-q", "-m", "167 squashed"]);
            git(&self.s, t, &["push", "-q", "origin", "main"]);
        }

        fn rebased_by_hand(&self, onto: &str, from: &str) {
            let t = &self.remote.teammate;
            git(&self.s, t, &["checkout", "-q", STACK]);
            git(&self.s, t, &["rebase", "-q", "--onto", onto, from]);
        }

        fn pushed(&self) -> String {
            let t = &self.remote.teammate;
            for to in [STACK, "refs/pull/168/head"] {
                let to = format!("HEAD:{to}");
                git(&self.s, t, &["push", "-q", "--force", "origin", &to]);
            }
            self.remote.head_of(&self.s, STACK)
        }

        fn keeps_its_review(&self, new: &str, times: usize) {
            assert_eq!(
                note(&self.s, "note:privreviewed:orders#168").as_deref(),
                Some(new)
            );
            assert_ne!(kept(&self.s, "orders#168")["state"], "in_review");
            let said = actions(&self.s);
            let line = "orders#168: no patch changed: its private review moved to the new head";
            assert_eq!(said.matches(line).count(), times, "{said}");
        }

        fn is_read_again(&self) {
            assert_eq!(
                note(&self.s, "note:privreviewed:orders#168").as_deref(),
                Some(self.head.as_str())
            );
            assert_eq!(kept(&self.s, "orders#168")["state"], "in_review");
        }
    }

    #[test]
    fn a_hand_rebase_onto_the_base_prs_amended_commit_keeps_the_private_review() {
        let stack = Stack::reviewed(&[], &[]);
        let base = stack.base_is_amended("the amended thing\n");
        stack.rebased_by_hand(&base, &stack.remote.head);
        let new = stack.pushed();
        stack.checked(&base, &new);
        stack.keeps_its_review(&new, 1);
    }

    #[test]
    fn a_base_pr_amended_twice_keeps_the_private_review_of_the_pr_on_it_both_times() {
        let stack = Stack::reviewed(&[], &[]);
        let first = stack.base_is_amended("the amended thing\n");
        stack.rebased_by_hand(&first, &stack.remote.head);
        stack.checked(&first, &stack.pushed());
        let second = stack.base_is_amended("the thing amended again\n");
        stack.rebased_by_hand(&second, &first);
        let new = stack.pushed();
        stack.checked(&second, &new);
        stack.keeps_its_review(&new, 2);
    }

    #[test]
    fn a_hand_rebase_onto_the_amended_base_pr_that_changed_a_patch_queues_a_pass() {
        let stack = Stack::reviewed(&[], &[]);
        let base = stack.base_is_amended("the amended thing\n");
        stack.rebased_by_hand(&base, &stack.remote.head);
        let t = &stack.remote.teammate;
        std::fs::write(t.join("d.txt"), "another line\n").unwrap();
        git(&stack.s, t, &["commit", "-q", "-a", "--amend", "--no-edit"]);
        stack.checked(&base, &stack.pushed());
        stack.is_read_again();
    }

    #[test]
    fn a_hand_rebase_onto_main_after_the_base_prs_squash_merge_keeps_the_private_review() {
        let stack = Stack::reviewed(&["e.txt"], &[]);
        stack.base_is_squash_merged();
        stack.rebased_by_hand("main", &stack.remote.head);
        let new = stack.pushed();
        stack.checks(&[mine(168, (&new, STACK, "main"), "clean")]);
        stack.keeps_its_review(&new, 1);
    }

    #[test]
    fn a_hand_rebase_onto_the_amended_base_pr_that_dropped_a_commit_queues_a_pass() {
        let stack = Stack::reviewed(&[], &["f.txt"]);
        let base = stack.base_is_amended("the amended thing\n");
        stack.rebased_by_hand(&base, &stack.remote.head);
        git(
            &stack.s,
            &stack.remote.teammate,
            &["reset", "-q", "--hard", "HEAD~1"],
        );
        stack.checked(&base, &stack.pushed());
        stack.is_read_again();
    }

    #[test]
    fn a_hand_rebase_that_changed_a_patch_queues_a_pass() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(PRIVATE_REVIEW);
        let new = remote.teammate_rebases(&s, 167, Some("the other thing\n"));
        pushed_by_hand(&s, &new);
        assert_eq!(kept(&s, "orders#167")["state"], "in_review");
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(remote.head.as_str())
        );
    }

    #[test]
    fn a_hand_rebase_that_dropped_an_edit_made_in_a_merge_queues_a_pass() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(PRIVATE_REVIEW);
        let t = &remote.teammate;
        git(&s, t, &["checkout", "-q", BRANCH]);
        git(&s, t, &["merge", "-q", "--no-commit", "main"]);
        std::fs::write(t.join("c.txt"), "an edit made in the merge\n").unwrap();
        git(&s, t, &["add", "c.txt"]);
        git(&s, t, &["commit", "-q", "-m", "merge main"]);
        git(&s, t, &["push", "-q", "origin", BRANCH]);
        let read = remote.branch_head(&s);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "UPDATE serve SET value = ?1 WHERE name = 'note:privreviewed:orders#167'",
                [&read],
            )
        })
        .unwrap();
        remote.main_moves(&s, "y.txt", "main moves on\n");
        let new = remote.teammate_rebases(&s, 167, None);
        assert_ne!(new, read);
        pushed_by_hand(&s, &new);
        assert_eq!(kept(&s, "orders#167")["state"], "in_review");
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(read.as_str())
        );
    }

    #[test]
    fn a_push_that_adds_a_commit_queues_a_pass() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(PRIVATE_REVIEW);
        let new = remote.teammate_pushes(&s);
        pushed_by_hand(&s, &new);
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(remote.head.as_str())
        );
        assert!(!actions(&s).contains("its private review moved"));
    }

    #[test]
    fn a_staged_rebase_pushed_by_the_app_that_changed_no_patch_keeps_the_private_review() {
        let s = Sandbox::new(PRW);
        s.config(PRIVATE_REVIEW);
        let mut remote = remote(&s);
        pr_touches_line_8(&s, &mut remote);
        common::gitworld::send(
            &s,
            &[common::gitworld::picture(
                &remote.head,
                &serde_json::json!({}),
            )],
        );
        assert_eq!(kept(&s, "orders#167")["state"], "fixing");
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        let put = |name: &str, value: &str| {
            db.write(|tx| {
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                    [name, value],
                )
            })
            .unwrap();
        };
        put("note:privreviewed:orders#167", &remote.head);
        put(
            &format!("note:finding:orders#167/{FINDING}"),
            r#"{"file": "a.txt", "line": 8, "title": "t", "problem": "p", "severity": "minor"}"#,
        );
        db.write(|tx| {
            tx.exec(
                "INSERT INTO items (pr, item, kind) VALUES ('orders#167', ?1, 'finding')",
                [FINDING],
            )
        })
        .unwrap();
        drop(db);
        let moved = format!("top\n{}", lines(None));
        remote.main_moves(&s, "a.txt", &moved);
        let out = s.prw(&["checkout", "orders", "167"]);
        assert_eq!(out.code, 0, "{}", out.err);
        let folder = std::path::PathBuf::from(out.out.trim());
        git(&s, &folder, &["fetch", "-q", "origin", "main"]);
        git(&s, &folder, &["rebase", "-q", "origin/main"]);
        let staged = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(staged.code, 0, "{}", staged.err);
        assert_eq!(staged.json()["outcome"], "staged", "{}", staged.out);
        common::auto_on(&s, "orders#167");
        open_prs_with(
            &s,
            &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
            vec![],
        );
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let new = remote.branch_head(&s);
        assert_ne!(new, remote.head, "the push ran");
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(new.as_str())
        );
        let found: serde_json::Value =
            serde_json::from_str(&note(&s, &format!("note:finding:orders#167/{FINDING}")).unwrap())
                .unwrap();
        assert_eq!(found["line"], 9, "{found}");
        assert_ne!(kept(&s, "orders#167")["state"], "in_review");
        let passes = s.prw(&["state", "list", "pass", "--json"]).json();
        assert!(
            !passes["states"].as_array().unwrap().iter().any(|row| {
                row["key"] == "orders#167"
                    && matches!(row["state"].as_str(), Some("queued" | "running" | "paused"))
            }),
            "no pass queued: {passes}"
        );
        let cards = s.prw(&["cards", "--json"]).json();
        let carried = &cards["cards"][0]["review"]["carried"];
        assert_eq!(carried["from"], remote.head[..7], "{carried}");
        assert_eq!(carried["base"], "main", "{carried}");
        open_prs_with(&s, &[mine(167, (&new, BRANCH, "main"), "clean")], vec![]);
        let again = s.prw(&["check", "--once"]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert_ne!(kept(&s, "orders#167")["state"], "in_review");
        let said = actions(&s);
        let line = "no patch changed: its private review moved to the new head";
        assert_eq!(said.matches(line).count(), 1, "{said}");
    }

    #[test]
    fn a_failed_fetch_does_not_mark_the_head_tried_and_the_next_check_carries_the_review() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
            "auto_review": {"on": false}}"#,
        );
        let new = remote.teammate_rebases(&s, 167, None);
        assert_ne!(new, remote.head);
        let away = remote.dir.with_extension("away");
        std::fs::rename(&remote.dir, &away).unwrap();
        open_prs_with(&s, &[mine(167, (&new, BRANCH, "main"), "clean")], vec![]);
        let failed = s.prw(&["check", "--once"]);
        assert_eq!(failed.code, 0, "{}", failed.err);
        assert_eq!(
            note(&s, "note:carry-tried:orders#167"),
            None,
            "a failed fetch must not mark the head tried"
        );
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(remote.head.as_str())
        );
        std::fs::rename(&away, &remote.dir).unwrap();
        let ok = s.prw(&["check", "--once"]);
        assert_eq!(ok.code, 0, "{}", ok.err);
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(new.as_str())
        );
        let found: serde_json::Value =
            serde_json::from_str(&note(&s, &format!("note:finding:orders#167/{FINDING}")).unwrap())
                .unwrap();
        assert_eq!(found["line"], 9, "{found}");
    }

    #[test]
    fn a_head_git_cannot_compare_is_tried_once_and_logs_once() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
            "auto_review": {"on": false}}"#,
        );
        git(
            &s,
            &remote.teammate,
            &["checkout", "-q", "--orphan", "lone"],
        );
        git(
            &s,
            &remote.teammate,
            &["commit", "-q", "--allow-empty", "-m", "lone"],
        );
        git(
            &s,
            &remote.teammate,
            &["push", "-q", "--force", "origin", "HEAD:refs/pull/167/head"],
        );
        let lone = git(&s, &remote.teammate, &["rev-parse", "HEAD"])
            .trim()
            .to_string();
        open_prs_with(&s, &[mine(167, (&lone, BRANCH, "main"), "clean")], vec![]);
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        assert_eq!(
            note(&s, "note:carry-tried:orders#167").as_deref(),
            Some(lone.as_str())
        );
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(remote.head.as_str())
        );
        let said = actions(&s);
        assert_eq!(
            said.matches("no carry of its private review").count(),
            1,
            "{said}"
        );
    }

    #[test]
    fn an_offline_check_skips_the_carry_and_the_next_online_check_carries_the_review() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(PRIVATE_REVIEW);
        let new = remote.teammate_rebases(&s, 167, None);
        assert_ne!(new, remote.head);
        open_prs_with(
            &s,
            &[mine(167, (&new, BRANCH, "main"), "clean")],
            vec![serde_json::json!({
                "call": "POST graphql",
                "has": ["owner=acme", "name=orders", "pullRequests(states: [OPEN]"],
                "drop": true
            })],
        );
        let offline = s.prw_with(&[("PRW_TIME_SCALE", "120")], "", &["check", "--once"]);
        assert_eq!(offline.code, 0, "{}", offline.err);
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(remote.head.as_str()),
            "an offline round does not carry"
        );
        assert_eq!(note(&s, "note:carry-tried:orders#167"), None);
        open_prs_with(&s, &[mine(167, (&new, BRANCH, "main"), "clean")], vec![]);
        let online = s.prw(&["check", "--once"]);
        assert_eq!(online.code, 0, "{}", online.err);
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(new.as_str())
        );
    }

    #[test]
    fn a_rebase_that_changed_a_patch_names_its_file_and_leaves_the_review_to_a_new_pass() {
        let (s, remote) = behind_with_a_review(Some((6, "l6 by main")), None);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_ne!(remote.branch_head(&s), remote.head, "the rebase ran");
        let said = comment(&s);
        assert!(
            said.contains("The rebase changed the patches in `a.txt`: worth a second look."),
            "{said}"
        );
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(remote.head.as_str())
        );
        assert_eq!(kept(&s, "orders#167")["state"], "in_review");
    }
}

pub(crate) mod rebase_own_session {
    use crate::common;
    use crate::rebase::pr_rebase::{
        check, checkout_dir, clashing_and_behind, conflict_session, rebasing, state, stop_a_rebase,
        OFF, ON,
    };

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{git, remote, BRANCH, STACK};
    use common::World;
    use serde_json::{json, Value};
    use std::path::{Path, PathBuf};

    fn actions(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    fn fix_session_in(w: &World, pr: u32, folder: &Path) -> String {
        let at = folder.to_str().unwrap();
        let fix = w.start(
            &format!("fix{pr}"),
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                &pr.to_string(),
                "--ticket",
                "ORD-5",
                "--folder",
                at,
            ],
        );
        fix["id"].as_str().unwrap().to_string()
    }

    pub(crate) fn session_of_yours_in(w: &World, folder: &Path) {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .cast_signed();
        let began = now + 3600;
        db.write(|tx| {
            tx.exec(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began, folder)
         VALUES ('by-hand', 'mine', '', '', '', '', '', ?1, 'starting', ?2, ?3)",
        prw_store::store::params![now, began, folder.to_str().unwrap()],
    )
        })
        .unwrap();
    }

    #[test]
    fn the_apps_own_idle_fix_session_never_blocks_the_rebase_and_a_clash_ends_pushed() {
        let (w, remote) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        git(&w.s, &folder, &["rm", "-q", "-f", "staged.txt"]);
        let fix = fix_session_in(&w, 167, &folder);
        assert_eq!(w.event("fix167", &fix, "idle", "").code, 0);
        w.s.config(ON);

        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main", "{}", actions(&w));
        check(&w.s);
        assert!(
            w.session(conflict_session()).is_some(),
            "the conflict session runs: {}",
            actions(&w)
        );
        assert_eq!(w.state_of(&fix), "ended", "the fix session was closed");
        assert!(
            !actions(&w).contains("its owner is working there"),
            "{}",
            actions(&w)
        );

        let folder = checkout_dir(&w.s);
        std::fs::write(folder.join("b.txt"), "both\n").unwrap();
        git(&w.s, &folder, &["add", "b.txt"]);
        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            remote.commits_over(&w.s, "main", BRANCH),
            1,
            "{} {}",
            run.out,
            actions(&w)
        );
        assert_eq!(remote.file(&w.s, "b.txt"), "both");
        assert_eq!(state(&w.s), "waits_for_approval");
        assert!(!rebasing(&w.s));
    }

    fn yours_in_the_folder() -> (World, common::gitworld::Remote) {
        let (w, remote) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        session_of_yours_in(&w, &folder);
        w.s.config(ON);
        (w, remote)
    }

    #[test]
    fn a_session_of_yours_in_the_folder_still_stops_the_rebase() {
        let (w, remote) = yours_in_the_folder();
        check(&w.s);
        assert_eq!(state(&w.s), "behind_main", "{}", actions(&w));
        assert!(rebasing(&w.s), "the stopped rebase is left as it is");
        assert_eq!(remote.branch_head(&w.s), remote.head);
        assert!(
            actions(&w).contains("its owner is working there"),
            "{}",
            actions(&w)
        );
    }

    #[test]
    fn a_rebase_refused_at_two_checks_in_a_row_is_in_health() {
        let (w, _) = yours_in_the_folder();
        let refused = |w: &World| -> Option<Value> {
            let health = w.s.prw(&["health", "--json"]).json();
            let found = health["problems"].as_array().unwrap().iter();
            found
                .clone()
                .find(|problem| problem["id"] == "refused:orders#167")
                .cloned()
        };
        check(&w.s);
        assert_eq!(refused(&w), None, "one refusal is not listed yet");
        check(&w.s);
        let listed = refused(&w).unwrap_or_else(|| panic!("not in Health: {}", actions(&w)));
        let text = listed["text"].as_str().unwrap();
        assert!(text.contains("orders #167"), "{text}");
        assert!(text.contains("its owner is working there"), "{text}");
    }

    #[test]
    fn a_file_the_fix_session_staged_outside_the_clash_keeps_the_stopped_rebase() {
        let (w, remote) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        let fix = fix_session_in(&w, 167, &folder);
        assert_eq!(w.event("fix167", &fix, "idle", "").code, 0);
        w.s.config(ON);

        check(&w.s);
        check(&w.s);
        assert!(rebasing(&w.s), "the rebase is not given up");
        assert_eq!(
            git(
                &w.s,
                &folder,
                &["diff", "--cached", "--name-only", "--diff-filter=A"]
            ),
            "staged.txt",
            "the staged file is kept"
        );
        assert_ne!(w.state_of(&fix), "ended", "the fix session is not closed");
        assert!(w.session(conflict_session()).is_none());
        assert_eq!(remote.branch_head(&w.s), remote.head);
        assert!(
            actions(&w).contains("its owner is working there"),
            "{}",
            actions(&w)
        );
    }

    enum FixWork {
        Clean,
        Staged,
        Unsaved,
    }

    fn follows_under_a_fix_session(work: &FixWork) -> bool {
        let w = World::new(OFF);
        let remote = remote(&w.s);
        let above = remote.stacked(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(
            &w.s,
            &[
                mine(167, (&remote.head, BRANCH, "main"), "behind"),
                mine(168, (&above, STACK, BRANCH), "clean"),
            ],
        );
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "behind_main");
        let run = w.s.prw(&["checkout", "orders", "168"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = PathBuf::from(run.out.trim());
        let fix = fix_session_in(&w, 168, &folder);
        assert_eq!(w.event("fix168", &fix, "idle", "").code, 0);
        let own = "the fix session's own\n";
        match work {
            FixWork::Clean => {}
            FixWork::Staged => {
                std::fs::write(folder.join("own.txt"), own).unwrap();
                git(&w.s, &folder, &["add", "own.txt"]);
            }
            FixWork::Unsaved => std::fs::write(folder.join("d.txt"), own).unwrap(),
        }
        w.s.config(ON);

        check(&w.s);

        assert_ne!(remote.branch_head(&w.s), remote.head, "{}", actions(&w));
        assert_ne!(w.state_of(&fix), "ended", "the fix session goes on");
        match work {
            FixWork::Clean => {}
            FixWork::Staged => {
                assert_eq!(
                    std::fs::read_to_string(folder.join("own.txt")).unwrap(),
                    own
                );
                let staged = git(&w.s, &folder, &["diff", "--cached", "--name-only"]);
                assert_eq!(staged, "own.txt");
            }
            FixWork::Unsaved => {
                assert_eq!(std::fs::read_to_string(folder.join("d.txt")).unwrap(), own);
            }
        }
        remote.head_of(&w.s, STACK) != above
    }

    #[test]
    fn a_pr_on_top_moves_under_a_live_fix_session_with_a_clean_folder() {
        assert!(follows_under_a_fix_session(&FixWork::Clean));
    }

    #[test]
    fn a_pr_on_top_stays_while_its_fix_session_has_a_staged_file() {
        assert!(!follows_under_a_fix_session(&FixWork::Staged));
    }

    #[test]
    fn a_pr_on_top_stays_while_its_fix_session_has_an_unsaved_file() {
        assert!(!follows_under_a_fix_session(&FixWork::Unsaved));
    }

    #[test]
    fn a_hold_of_yours_takes_a_refused_rebase_off_health() {
        let (w, _) = yours_in_the_folder();
        check(&w.s);
        check(&w.s);
        let listed = |w: &World| {
            let health = w.s.prw(&["health", "--json"]).json();
            let found = health["problems"].as_array().unwrap().clone();
            found
                .iter()
                .any(|problem| problem["id"] == "refused:orders#167")
        };
        assert!(listed(&w), "{}", actions(&w));
        let claim = w.s.prw(&["claim-ticket", "ORD-5"]);
        assert_eq!(claim.code, 0, "{}", claim.err);
        check(&w.s);
        assert!(actions(&w).contains("left alone"), "{}", actions(&w));
        assert!(!listed(&w), "your hold is not PR Watch's refusal");
    }

    fn watch(w: &World, word: &str) -> testkit::Run {
        w.s.prw(&["watch", word, "orders#167"])
    }

    fn set_state(w: &World, state: &str) {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "UPDATE states SET state = ?1 WHERE tbl = 'pr' AND key = 'orders#167'",
                [state],
            )
        })
        .unwrap();
    }

    #[test]
    fn the_watch_unblocks_the_idle_fix_session_and_gives_up_the_rebase() {
        let (w, _) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        git(&w.s, &folder, &["rm", "-q", "-f", "staged.txt"]);
        let fix = fix_session_in(&w, 167, &folder);
        assert_eq!(w.event("fix167", &fix, "idle", "").code, 0);

        let freed = watch(&w, "unblock");
        assert_eq!(freed.code, 0, "{}", freed.err);
        assert!(
            freed.out.contains(&format!("closed {fix}")),
            "{}",
            freed.out
        );
        assert_eq!(w.state_of(&fix), "ended", "the fix session was closed");
        let given = watch(&w, "give-up-rebase");
        assert_eq!(given.code, 0, "{}", given.err);
        assert!(given.out.contains("given up"), "{}", given.out);
        assert!(!rebasing(&w.s), "nothing is rebasing");

        let (again, nothing) = (watch(&w, "unblock"), watch(&w, "give-up-rebase"));
        assert!(
            again.out.contains("nothing holds its folder"),
            "{}",
            again.out
        );
        assert!(
            nothing.out.contains("no rebase is stopped there"),
            "{}",
            nothing.out
        );

        w.s.config(ON);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main", "{}", actions(&w));
        assert!(
            actions(&w).contains("orders#167: the watch unblock"),
            "{}",
            actions(&w)
        );
    }

    #[test]
    fn the_watch_unblocks_the_conflict_session_of_a_pr_in_fixing() {
        let (w, _) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        git(&w.s, &folder, &["rm", "-q", "-f", "staged.txt"]);
        let at = folder.to_str().unwrap();
        let conflict = w.start(
            "conflict167",
            "conflict",
            &[
                "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", at,
            ],
        );
        let id = conflict["id"].as_str().unwrap().to_string();
        set_state(&w, "fixing");

        let freed = watch(&w, "unblock");
        assert_eq!(freed.code, 0, "{}", freed.err);
        assert!(freed.out.contains(&format!("closed {id}")), "{}", freed.out);
        assert_eq!(w.state_of(&id), "ended");
    }

    #[test]
    fn the_watch_keeps_the_session_the_state_waits_for() {
        let (w, _) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        git(&w.s, &folder, &["rm", "-q", "-f", "staged.txt"]);
        let fix = fix_session_in(&w, 167, &folder);
        set_state(&w, "fixing");

        let freed = watch(&w, "unblock");
        assert!(freed.out.contains("holds work of its own"), "{}", freed.out);
        assert_ne!(
            w.state_of(&fix),
            "ended",
            "its fix session is the state's job"
        );
    }

    #[test]
    fn unblock_refuses_your_own_session() {
        let (w, _) = yours_in_the_folder();
        let refused = watch(&w, "unblock");
        assert_ne!(refused.code, 0, "{}", refused.out);
        assert!(refused.err.contains("your own session"), "{}", refused.err);
        assert_ne!(w.state_of("by-hand"), "ended", "your session lives");
    }

    fn fix_session_in_a_clean_folder() -> (World, PathBuf, String) {
        let (w, _) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        git(&w.s, &folder, &["rebase", "--abort"]);
        assert!(!rebasing(&w.s));
        let fix = fix_session_in(&w, 167, &folder);
        assert_eq!(w.event("fix167", &fix, "idle", "").code, 0);
        (w, folder, fix)
    }

    #[test]
    fn the_watch_unblocks_a_session_that_holds_a_clean_folder_no_rebase_is_stopped_in() {
        let (w, _, fix) = fix_session_in_a_clean_folder();
        let freed = watch(&w, "unblock");
        assert_eq!(freed.code, 0, "{}", freed.err);
        assert!(
            freed.out.contains(&format!("closed {fix}")),
            "{}",
            freed.out
        );
        assert_eq!(w.state_of(&fix), "ended", "the fix session was closed");
    }

    #[test]
    fn the_watch_keeps_a_session_with_a_staged_file_of_its_own_in_a_clean_folder() {
        let (w, folder, fix) = fix_session_in_a_clean_folder();
        std::fs::write(folder.join("own.txt"), "the session's work\n").unwrap();
        git(&w.s, &folder, &["add", "own.txt"]);
        let kept_run = watch(&w, "unblock");
        assert!(
            kept_run.out.contains("holds work of its own"),
            "{}",
            kept_run.out
        );
        assert_ne!(w.state_of(&fix), "ended", "its staged work is not lost");
    }

    fn behind_and_waiting() -> World {
        let w = World::new(OFF);
        let remote = common::gitworld::remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "behind_main");
        w
    }

    const LATE: &str = "2030-01-01T00:00:00Z";

    fn check_at(w: &World, now: &str) {
        let run = w.s.prw_with(&[("PRW_NOW", now)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn watches(w: &World) -> Vec<Value> {
        w.sessions()
            .into_iter()
            .filter(|one| one["kind"] == "watch" && one["key"] == "orders#167")
            .collect()
    }

    #[test]
    fn a_late_pr_the_read_did_not_move_goes_to_your_call_with_no_watch() {
        let w = behind_and_waiting();
        check_at(&w, LATE);
        assert!(watches(&w).is_empty(), "{:?}", w.sessions());
        assert_eq!(state(&w.s), "your_call", "{}", actions(&w));
    }

    fn looks_used(w: &World) {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
            "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:watchlooks:orders#167', ?1)",
            [json!([1_893_423_200i64, 1_893_433_200i64, 1_893_443_200i64]).to_string()],
        )
        })
        .unwrap();
    }

    const PRIVATE_REVIEW: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"mine": {"on": true}}}"#;

    fn in_review_with_its_review_stopped() -> World {
        let w = World::new(OFF);
        let remote = common::gitworld::remote(&w.s);
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        check(&w.s);
        set_state(&w, "in_review");
        looks_used(&w);
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES ('note:pass-stop-waits:orders#167', ?1)",
                [&remote.head],
            )
        })
        .unwrap();
        w.s.config(PRIVATE_REVIEW);
        w
    }

    #[test]
    fn a_pr_in_review_past_its_limit_that_nobody_moves_goes_to_your_call() {
        let w = in_review_with_its_review_stopped();
        check_at(&w, LATE);
        assert_eq!(state(&w.s), "your_call", "{}", actions(&w));
    }

    #[test]
    fn a_pr_in_review_whose_review_session_began_and_ended_goes_to_your_call_by_the_app_at_its_limit(
    ) {
        let w = in_review_with_its_review_stopped();
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES ('r1', 'review', 'orders#167', 'orders#167', '', '', '', 1, 'ended', 9999999999)",
            [],
        ))
        .unwrap();
        drop(db);
        check_at(&w, LATE);
        assert_eq!(state(&w.s), "your_call", "{}", actions(&w));
        let log = actions(&w);
        assert!(
            log.contains("read again at its limit: no review session lives, GitHub"),
            "{log}"
        );
        assert!(!log.contains("none started"), "{log}");
    }
}

mod rebase_unsaved {
    use crate::common;

    use common::ghworld::{mine, open_prs_with};
    use common::gitworld::{git, kept, remote, BRANCH};
    use common::server::Server;
    use common::PRW;
    use std::path::PathBuf;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
    const WHY: &str = "Unsaved changes left from an earlier session";

    fn dirty_and_behind() -> (Sandbox, PathBuf) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        open_prs_with(
            &s,
            &[mine(167, (&remote.head, BRANCH, "main"), "clean")],
            vec![],
        );
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        let run = s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = PathBuf::from(run.out.trim());
        std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
        let theirs = remote.teammate_pushes(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs_with(
            &s,
            &[mine(167, (&theirs, BRANCH, "main"), "behind")],
            vec![
                serde_json::json!({"call": "POST repos/acme/orders/issues/167/comments", "body": {"id": 7001}}),
            ],
        );
        (s, folder)
    }

    fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    fn warnings(s: &Sandbox) -> usize {
        actions(s).matches(WHY).count()
    }

    #[test]
    fn unsaved_changes_left_in_the_checkout_put_the_rebase_in_your_call_at_once() {
        let (s, _) = dirty_and_behind();
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        let pr = kept(&s, "orders#167");
        assert_eq!(pr["state"], "your_call", "{pr} {}", actions(&s));
        let why = pr["why"].as_str().unwrap();
        assert!(why.contains(WHY), "{why}");
        assert_eq!(warnings(&s), 1, "{}", actions(&s));
    }

    #[test]
    fn the_next_checks_do_not_try_the_same_heads_again() {
        let (s, _) = dirty_and_behind();
        for _ in 0..3 {
            assert_eq!(s.prw(&["check", "--once"]).code, 0);
        }
        assert_eq!(kept(&s, "orders#167")["state"], "your_call");
        assert_eq!(warnings(&s), 1, "{}", actions(&s));
    }

    #[test]
    fn a_throw_away_and_a_move_on_let_the_next_try_run() {
        let (s, folder) = dirty_and_behind();
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(kept(&s, "orders#167")["state"], "your_call");
        let thrown = s.prw(&["checkout-throw", "orders", "167"]);
        assert_eq!(thrown.code, 0, "{}", thrown.err);
        assert_eq!(
            std::fs::read_to_string(folder.join("b.txt")).unwrap(),
            "the thing\n"
        );
        let moved = s.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "review_again",
            "--by",
            "you",
        ]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        let pr = kept(&s, "orders#167");
        assert_ne!(pr["state"], "your_call", "{pr} {}", actions(&s));
        assert_eq!(warnings(&s), 1, "{}", actions(&s));
    }

    #[test]
    fn throw_away_on_that_your_call_sends_the_pr_back_to_behind_main_and_the_next_check_rebases_it()
    {
        let (s, folder) = dirty_and_behind();
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(kept(&s, "orders#167")["state"], "your_call");
        let stale = git(&s, &folder, &["rev-parse", "HEAD"]);
        let server = Server::start(&s, &[]);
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
        assert_ne!(git(&s, &folder, &["rev-parse", "HEAD"]), stale);
        assert_eq!(git(&s, &folder, &["status", "--porcelain"]), "");
        assert_eq!(kept(&s, "orders#167")["state"], "behind_main");
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        let pr = kept(&s, "orders#167");
        assert_ne!(pr["state"], "your_call", "{pr} {}", actions(&s));
        assert_eq!(warnings(&s), 1, "{}", actions(&s));
    }

    #[test]
    fn throw_away_on_a_pr_in_another_state_only_cleans_the_copy() {
        let (s, _) = dirty_and_behind();
        let before = kept(&s, "orders#167")["state"].clone();
        assert_ne!(before, "your_call");
        let server = Server::start(&s, &[]);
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
        assert_eq!(kept(&s, "orders#167")["state"], before);
    }
}

mod checkout_dirty {
    use crate::common;

    use common::gitworld::{git, picture, remote, send, Remote};
    use common::server::Server;
    use common::{World, CONFIG};
    use serde_json::json;
    use std::path::{Path, PathBuf};

    fn behind_and_dirty(w: &World) -> (Remote, PathBuf, String) {
        let remote = remote(&w.s);
        send(&w.s, &[picture(&remote.head, &json!({}))]);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = PathBuf::from(run.out.trim());
        std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
        let theirs = remote.teammate_pushes(&w.s);
        send(&w.s, &[picture(&theirs, &json!({}))]);
        (remote, folder, theirs)
    }

    fn leave_a_new_file(folder: &Path) {
        std::fs::write(folder.join("notes.txt"), "scribbles\n").unwrap();
    }

    #[test]
    fn throw_away_keeps_the_leftovers_in_a_stash_named_for_the_pr() {
        let w = World::new(CONFIG);
        let (_, folder, _) = behind_and_dirty(&w);
        leave_a_new_file(&folder);
        let run = w.s.prw(&["checkout-throw", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");
        let list = git(&w.s, &folder, &["stash", "list"]);
        assert_eq!(list.lines().count(), 1, "{list}");
        assert!(list.contains("pr-watch: orders#167 leftovers 20"), "{list}");
        let kept = git(
            &w.s,
            &folder,
            &["stash", "show", "--include-untracked", "--name-only"],
        );
        assert_eq!(kept, "b.txt\nnotes.txt");
        let back = git(&w.s, &folder, &["show", "stash@{0}:b.txt"]);
        assert_eq!(back, "my fix");
    }

    #[test]
    fn keep_on_a_clean_pr_never_takes_another_prs_stash() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        send(
            &w.s,
            &[
                picture(&remote.head, &json!({"key": "orders#10"})),
                picture(&remote.head, &json!({"key": "orders#20"})),
            ],
        );
        let first = w.s.prw(&["checkout", "orders", "10"]);
        assert_eq!(first.code, 0, "{}", first.err);
        let dirty = PathBuf::from(first.out.trim());
        std::fs::write(dirty.join("other.txt"), "from pr 10\n").unwrap();

        let second = w.s.prw(&["checkout", "orders", "20"]);
        assert_eq!(second.code, 0, "{}", second.err);
        let clean = PathBuf::from(second.out.trim());

        let thrown = w.s.prw(&["checkout-throw", "orders", "10"]);
        assert_eq!(thrown.code, 0, "{}", thrown.err);

        let kept = w.s.prw(&["checkout-keep", "orders", "20"]);
        assert_ne!(kept.code, 0, "keep on a clean folder must refuse");
        assert!(
            kept.err.contains("nothing left to keep"),
            "got: {}",
            kept.err
        );
        assert_eq!(git(&w.s, &clean, &["status", "--porcelain"]), "");
        let stashes = git(&w.s, &dirty, &["stash", "list"]);
        assert!(
            stashes.contains("pr-watch: orders#10 leftovers "),
            "{stashes}"
        );
    }

    #[test]
    fn the_card_names_the_leftover_files_for_the_dialog() {
        let w = World::new(CONFIG);
        let (_, folder, _) = behind_and_dirty(&w);
        leave_a_new_file(&folder);
        let server = Server::start(&w.s, &[]);
        let said = server.api("GET", "/api/status", &json!({}));
        server.stop();
        assert_eq!(said.code, 200, "{}", said.body);
        let state = said.json();
        let card = state["myPrs"]
            .as_array()
            .and_then(|cards| cards.iter().find(|one| one["number"] == 167))
            .unwrap_or_else(|| panic!("no PR 167 in {state:#}"));
        assert_eq!(
            card["thread"]["tell"]["leftovers"],
            json!(["b.txt", "notes.txt"]),
            "{card}"
        );
    }
}

mod trial_fills_base {
    use crate::common;

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{git, remote, BRANCH};
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn card(behind: bool) -> (Value, String, String) {
        let s = Sandbox::new(PRW);
        s.config(OFF);
        let remote = remote(&s);
        let main = if behind {
            remote.main_moves(&s, "c.txt", "from main\n")
        } else {
            remote.head_of(&s, "main")
        };
        let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
        node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["nodes"] = json!([{"context": "Stale main", "state": "SUCCESS", "description": "Checks run on the latest main"}]);
        open_prs(&s, &[(number, node)]);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&s, &[]);
        let cards = server.api("GET", "/api/status", &json!({})).json();
        let card = cards["myPrs"][0].clone();
        let fork = if behind {
            git(
                &s,
                &remote.dir,
                &["rev-parse", "--short=7", &format!("{main}^")],
            )
        } else {
            String::new()
        };
        (card, main, fork)
    }

    #[test]
    fn a_pr_behind_main_with_a_green_stale_main_check_gets_the_base_head_how_far_and_the_fork() {
        let (card, main, fork) = card(true);
        let behind = &card["behindMain"];
        assert_eq!(behind["main"], main[..7], "{card}");
        assert_eq!(behind["behind"], 1, "{card}");
        assert_eq!(behind["forked"], fork, "{card}");
    }

    #[test]
    fn a_pr_not_behind_main_keeps_the_three_empty() {
        let (card, _, _) = card(false);
        assert_eq!(card["behindMain"], Value::Null, "{card}");
    }
}
