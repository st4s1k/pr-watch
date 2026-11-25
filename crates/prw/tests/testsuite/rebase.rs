pub(crate) mod pr_rebase {
    //! What prw does to a PR, part 3 end to end: Behind main and conflicts. `prw` runs as a program with real git on a temp
    //! bare remote, the fake gh and the fake claude. Auto-rebase off is the default and the card's switch; Rebase now asks
    //! first and changes nothing, then rebases; a stacked PR is rebased after its base; a rebase waits for staged fixes
    //! and follows their push; a conflict starts the conflict session, whose words finish the rebase or make it your call;
    //! the trial merge finds a conflict GitHub has not seen.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, mine, open_prs, open_prs_with};
    use common::gitworld::{git, kept, picture, remote, send, stage, Remote, BRANCH, STACK};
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

    /// A line of one word refused: exit 1, one line.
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
    fn behind_main_waits_for_its_switch_and_rebase_now_asks_first() {
        let s = Sandbox::new(PRW);
        s.config(OFF);
        let remote = remote(&s);
        let main = remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);

        // Auto-rebase is off until it is switched on: the PR is Behind main and nothing is pushed
        check(&s);
        check(&s);
        assert_eq!(state(&s), "behind_main");
        assert_eq!(remote.branch_head(&s), remote.head);

        // Rebase now asks first: what it would do, and nothing changes
        let server = Server::start(&s, &[]);
        let ask = |prs: Value| {
            server.api(
                "POST",
                "/api/action",
                &json!({"action": "rebase-now", "prs": prs, "ask": true}),
            )
        };
        let asked = ask(json!(["orders#167"]));
        assert_eq!(asked.code, 200, "{}", asked.body);
        let body = asked.json();
        let one = &body["prs"][0];
        assert_eq!(one["key"], "orders#167");
        assert_eq!(one["branch"], BRANCH);
        assert_eq!(one["head"], remote.head[..7]);
        assert_eq!(one["base"], "main");
        assert_eq!(one["main"], main[..7]);
        assert_eq!(one["behind"], 1);
        assert_eq!(one["follow"], json!([]));
        assert_eq!(remote.branch_head(&s), remote.head, "asking pushes nothing");
        assert_eq!(state(&s), "behind_main");
        let none = ask(json!(["orders#999"]));
        assert_eq!(none.code, 400, "{}", none.body);
        assert!(none.json()["refused"][0]
            .as_str()
            .unwrap()
            .contains("orders #999"));

        // the press rebases whatever the switch says: one commit over the new main, pushed with a lease
        let go = server.api(
            "POST",
            "/api/action",
            &json!({"action": "rebase-now", "prs": ["orders#167"]}),
        );
        assert_eq!(go.code, 200, "{}", go.body);
        assert!(go.json()["message"]
            .as_str()
            .unwrap()
            .contains("orders #167"));
        assert_ne!(remote.branch_head(&s), remote.head);
        assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
        assert_eq!(remote.file(&s, "c.txt"), "from main");
        assert_eq!(remote.file(&s, "b.txt"), "the thing");
        assert_eq!(remote.head_of(&s, "main"), main, "main is as it was");
        assert_eq!(state(&s), "in_review");
        server.stop();
    }

    #[test]
    fn the_word_with_ask_says_what_a_rebase_would_do() {
        let s = Sandbox::new(PRW);
        s.config(OFF);
        let remote = remote(&s);
        let stack = remote.stacked(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        let mut under = mine(167, (&remote.head, BRANCH, "main"), "behind");
        under.1["reviews"] = json!({"nodes": [{"author": {"login": "lena"}, "state": "APPROVED",
            "commit": {"oid": remote.head}, "url": "https://github.com/acme/orders/pull/167"}]});
        open_prs(&s, &[under, mine(168, (&stack, STACK, BRANCH), "clean")]);
        check(&s);
        check(&s);

        let mixed = ["press", "rebase-now", "orders#167", "orders#999", "--ask"];
        let said = s.prw(&mixed);
        assert_eq!(said.code, 0, "{}", said.err);
        assert_eq!(
            said.out,
            format!(
                "would rebase orders #167 · {BRANCH} on main · behind 1 · \
                 may drop the approvals of lena · followed by orders #168\n\
                 orders #999: not one of your open PRs\n"
            )
        );
        let whole = s.prw(&[&mixed[..], &["--json"]].concat());
        assert_eq!(whole.code, 0, "{}", whole.err);
        let body: Value = serde_json::from_str(&whole.out).unwrap();
        assert_eq!(body["prs"][0]["key"], "orders#167", "{body}");
        assert_eq!(
            body["refused"],
            json!(["orders #999: not one of your open PRs"])
        );
        assert_eq!(remote.branch_head(&s), remote.head, "asking pushes nothing");
        assert_eq!(state(&s), "behind_main");
    }

    #[test]
    fn a_stacked_pr_is_rebased_after_its_base() {
        let s = Sandbox::new(PRW);
        s.config(ON);
        let remote = remote(&s);
        let stack = remote.stacked(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(
            &s,
            &[
                mine(167, (&remote.head, BRANCH, "main"), "behind"),
                mine(168, (&stack, STACK, BRANCH), "behind"),
            ],
        );

        // the base's own switch is off: the PR built on it waits for it, whatever its own switch says
        assert_eq!(
            s.prw(&["switch", "orders#167", "auto_rebase", "off"]).code,
            0
        );
        check(&s);
        check(&s);
        assert_eq!(state(&s), "behind_main");
        assert_eq!(kept(&s, "orders#168")["state"], "behind_main");
        assert_eq!(remote.branch_head(&s), remote.head);
        assert_eq!(remote.head_of(&s, STACK), stack);

        // switched on, the base is rebased first and the PR built on it follows: its own commit only
        assert_eq!(
            s.prw(&["switch", "orders#167", "auto_rebase", "on"]).code,
            0
        );
        check(&s);
        assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
        assert_eq!(remote.commits_over(&s, BRANCH, STACK), 1);
        assert_eq!(remote.file_of(&s, STACK, "d.txt"), "the other thing");
        assert_eq!(remote.file_of(&s, STACK, "c.txt"), "from main");
        assert_eq!(kept(&s, "orders#168")["state"], "in_review");
    }

    #[test]
    fn a_rebase_waits_for_staged_fixes_and_follows_their_push() {
        let s = Sandbox::new(PRW);
        s.config(ON);
        let remote = remote(&s);
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(state(&s), "fixing");
        assert_eq!(s.prw(&["switch", "orders#167", "auto_push", "off"]).code, 0);
        stage(&s, "fix.txt", "the fix\n");
        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(state(&s), "staged");

        // main moved: the fixes are staged, so the push comes first and no rebase starts
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        check(&s);
        assert_eq!(state(&s), "staged");
        assert_eq!(remote.branch_head(&s), remote.head);
        let server = Server::start(&s, &[]);
        let now = server.api(
            "POST",
            "/api/action",
            &json!({"action": "rebase-now", "prs": ["orders#167"]}),
        );
        assert_eq!(now.code, 400, "{}", now.body);
        assert!(now.json()["message"].as_str().unwrap().contains("staged"));
        server.stop();

        // Auto-push on: the push goes first (one commit with the fix), then the rebase of that push onto main. GitHub shows the new head, still behind main: Behind main takes two checks of it
        assert_eq!(s.prw(&["switch", "orders#167", "auto_push", "on"]).code, 0);
        check(&s);
        let pushed = remote.branch_head(&s);
        open_prs(&s, &[mine(167, (&pushed, BRANCH, "main"), "behind")]);
        check(&s);
        check(&s);
        assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
        assert_eq!(remote.file(&s, "fix.txt"), "the fix");
        assert_eq!(remote.file(&s, "c.txt"), "from main");
        assert_eq!(state(&s), "in_review");
    }

    /// Main and the PR's branch both add b.txt: a conflict GitHub reports.
    pub(crate) fn conflicting(w: &World) -> Remote {
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "b.txt", "main's version\n");
        open_prs(
            &w.s,
            &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
        );
        remote
    }

    /// orders#167 on main with `parent`, a PR of yours, squash-merged under it: GitHub says CONFLICTING. The fake gh lists
    /// `merged` as the PRs of yours merged into main and takes the comment.
    fn squashed_world(config: &str, merged: impl Fn(&str) -> String) -> (World, Remote, String) {
        let w = World::new(config);
        let remote = remote(&w.s);
        let (parent, head) = remote.squashed_under(&w.s);
        open_prs_with(
            &w.s,
            &[mine(167, (&head, BRANCH, "main"), "conflict")],
            vec![
                answer(&["pr", "list"], &["--state", "merged"], merged(&parent)),
                answer(
                    &["api", "-X", "POST"],
                    &["issues/167/comments"],
                    "{}".into(),
                ),
            ],
        );
        (w, remote, head)
    }

    fn merged_parent(parent: &str) -> String {
        format!(r#"[{{"number": 166, "headRefOid": "{parent}", "isCrossRepository": false}}]"#)
    }

    /// The gh calls that contain `word`.
    fn gh_calls_with(s: &Sandbox, word: &str) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains(word))
            .collect()
    }

    /// Only the PR's own commit moved onto main, one comment says so, and its base was not written.
    fn assert_only_its_own_moved(w: &World, remote: &Remote) {
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "b.txt"), "the thing");
        let comments = gh_calls_with(&w.s, "issues/167/comments");
        assert_eq!(comments.len(), 1, "{comments:?}");
        assert!(
            comments[0].contains("#166 merged; rebased on main"),
            "{comments:?}"
        );
        assert!(gh_calls_with(&w.s, "pr edit").is_empty());
    }

    #[test]
    fn rebase_now_on_a_pr_whose_parent_squash_merged_moves_only_its_own_commits() {
        let (w, remote, _) = squashed_world(SOLVE_OFF, merged_parent);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");
        let (code, asked) = rebase_now(&w.s, true);
        assert_eq!((code, &asked["ok"]), (200, &json!(true)), "{asked}");
        assert_eq!(asked["prs"][0]["key"], "orders#167");
        let (code, done) = rebase_now(&w.s, false);
        assert_eq!(code, 200, "{done}");
        assert_eq!(done["message"], "Rebased orders #167", "{done}");
        assert_only_its_own_moved(&w, &remote);
    }

    #[test]
    fn auto_rebase_moves_a_pr_whose_parent_squash_merged_onto_main() {
        let (w, remote, _) = squashed_world(ON, merged_parent);
        check(&w.s);
        check(&w.s);
        assert_only_its_own_moved(&w, &remote);
        assert!(w.session(conflict_session()).is_none());
    }

    #[test]
    fn a_failed_list_of_merged_prs_is_named_not_called_not_behind_main() {
        let (w, _, _) = squashed_world(SOLVE_OFF, |_| "not json".into());
        check(&w.s);
        check(&w.s);
        let (_, asked) = rebase_now(&w.s, true);
        let message = asked["message"].as_str().unwrap_or_default();
        assert!(message.contains("no answer about merged PRs"), "{asked}");
        assert!(!message.contains("not behind main"), "{asked}");
    }

    #[test]
    fn a_conflict_with_no_merged_parent_in_its_history_gets_the_conflict_session() {
        let (w, _, _) = squashed_world(ON, |_| merged_parent(&"0".repeat(40)));
        check(&w.s);
        check(&w.s);
        assert!(w.session(conflict_session()).is_some());
        assert!(gh_calls_with(&w.s, "pr edit").is_empty());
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

        // a file still in conflict: it says which, and the PR stays as it is
        let early = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(early.code, 0, "{}", early.err);
        assert_eq!(early.out.lines().count(), 1, "{}", early.out);
        assert!(early.out.contains("b.txt"), "{}", early.out);
        assert_eq!(state(&w.s), "conflicts_with_main");

        // solved and staged: the app continues the rebase and pushes with a lease
        let folder = checkout_dir(&w.s);
        std::fs::write(folder.join("b.txt"), "both\n").unwrap();
        git(&w.s, &folder, &["add", "b.txt"]);
        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "b.txt"), "both");
        assert_eq!(state(&w.s), "in_review");
        assert!(!rebasing(&w.s));
        let late = w.s.prw(&["conflicts-solved", "orders", "167"]);
        refused(&late);
    }

    /// The kept `rebase-start` note of orders#167, none once its rebase is over.
    fn rebase_start(s: &Sandbox) -> Option<String> {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT value FROM serve WHERE name = 'note:rebase-start:orders#167'",
            [],
            |row| row.get(0),
        )
        .ok()
    }

    /// orders#167's conflict solved by its session and pushed by PR Watch: the remote and the pushed head.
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

        // a picture read before the push still has the head it replaced, reviewed and in conflict: it moves nothing,
        // and the check that brings it starts no rebase
        let old = picture(&remote.head, json!({"conflicts": true}));
        send(&w.s, vec![old]);
        assert_eq!(state(&w.s), "in_review");
        check(&w.s);
        assert_eq!(state(&w.s), "in_review");
        assert!(!rebasing(&w.s), "no rebase from the old head");
        assert_eq!(rebase_start(&w.s), None);
        assert_eq!(remote.branch_head(&w.s), pushed);

        // the pushed head in conflict is news
        send(&w.s, vec![picture(&pushed, json!({"conflicts": true}))]);
        send(&w.s, vec![picture(&pushed, json!({"conflicts": true}))]);
        assert_eq!(state(&w.s), "conflicts_with_main");
    }

    #[test]
    fn the_old_head_long_after_prw_s_push_is_news_again() {
        let w = World::new(ON);
        let (remote, _) = solved_and_pushed(&w);
        // someone put the branch back: the PR does not wait for ever
        let old = json!({"pictures": [picture(&remote.head, json!({"conflicts": true}))]});
        let later = [("PRW_NOW", "2099-01-01")];
        for _ in 0..2 {
            let run =
                w.s.prw_with(&later, &old.to_string(), &["state", "pictures", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        assert_eq!(state(&w.s), "conflicts_with_main");
    }

    #[test]
    fn a_conflict_can_be_your_call() {
        let w = World::new(ON);
        let remote = conflicting(&w);
        check(&w.s);
        check(&w.s);
        assert!(rebasing(&w.s));
        let run =
            w.s.prw(&["conflicts-call", "orders", "167", "Which side wins?"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        assert_eq!(state(&w.s), "your_call");
        assert!(!rebasing(&w.s), "the stopped rebase is given up");
        assert_eq!(remote.branch_head(&w.s), remote.head);
    }

    /// orders#167 on a branch of its own base, new to prw: the check keeps GitHub's word on conflicts (no trial merge).
    fn on_release(merge: &str, remote: &Remote, w: &World) {
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "release"), merge)]);
    }

    #[test]
    fn a_stale_conflict_read_once_and_gone_at_the_next_check_moves_nothing() {
        let w = World::new(SOLVE_OFF);
        let remote = remote(&w.s);
        on_release("conflict", &remote, &w);
        check(&w.s);
        assert_eq!(state(&w.s), "waits_for_github", "one read is no move");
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
        assert_eq!(state(&w.s), "waits_for_github");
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
        assert_eq!(state(&w.s), "waits_for_github");
        let asked = w.s.prw(&["change", "orders", "167", "use the new name"]);
        assert_eq!(asked.code, 0, "{}", asked.err);
        assert_eq!(state(&w.s), "waits_for_github", "one read is no move");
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
    fn your_call_sent_by_a_limit_for_a_conflict_leaves_after_two_clean_checks() {
        let w = World::new(SOLVE_OFF);
        let remote = remote(&w.s);
        on_release("conflict", &remote, &w);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");
        let late = [("PRW_NOW", "2030-01-01T00:00:00Z")];
        let at = |w: &World| {
            let run = w.s.prw_with(&late, "", &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        at(&w);
        assert_eq!(
            state(&w.s),
            "your_call",
            "no session began: the limit sends it"
        );
        on_release("clean", &remote, &w);
        at(&w);
        assert_eq!(state(&w.s), "your_call", "one clean check is not two");
        at(&w);
        assert_ne!(state(&w.s), "your_call", "two clean checks free the card");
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

    #[test]
    fn the_trial_merge_finds_a_conflict_github_has_not_seen() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        check(&w.s);
        assert_eq!(state(&w.s), "waits_for_github");
        // prw's own clone exists once a worktree was made; main then moves and GitHub has not caught up
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        remote.main_moves(&w.s, "b.txt", "main's version\n");
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");
        assert!(w.session(conflict_session()).is_some());
    }

    /// orders#167 behind main in Your call (Auto-rebase `config`): the call came from the two open comments.
    fn behind_in_your_call(config: &str) -> (World, Remote) {
        let w = World::new(config);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "behind_main");
        let call = w.s.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "your_call",
            "--by",
            "app",
        ]);
        assert_eq!(call.code, 0, "{}", call.err);
        assert_eq!(state(&w.s), "your_call");
        (w, remote)
    }

    pub(crate) fn rebase_now(s: &Sandbox, ask: bool) -> (u16, Value) {
        let server = Server::start(s, &[]);
        let got = server.api(
            "POST",
            "/api/action",
            &json!({"action": "rebase-now", "prs": ["orders#167"], "ask": ask}),
        );
        server.stop();
        (got.code, got.json())
    }

    #[test]
    fn rebase_now_in_your_call_behind_main_asks_then_moves_it_and_rebases() {
        let (w, remote) = behind_in_your_call(OFF);
        let (code, asked) = rebase_now(&w.s, true);
        assert_eq!((code, &asked["ok"]), (200, &json!(true)), "{asked}");
        assert_eq!(asked["prs"][0]["key"], "orders#167");
        assert_eq!(state(&w.s), "your_call", "asking changes nothing");
        let (code, done) = rebase_now(&w.s, false);
        assert_eq!(code, 200, "{done}");
        assert_eq!(done["message"], "Rebased orders #167", "{done}");
        assert_eq!(remote.file(&w.s, "c.txt"), "from main");
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let by: String = db
            .query_row(
                "SELECT \"by\" FROM moves WHERE key = 'orders#167' AND event = 'rebase_again'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(by, "you");
        assert_eq!(
            state(&w.s),
            "in_review",
            "the table picks: the new head is read first"
        );
    }

    #[test]
    fn rebase_now_in_your_call_level_with_main_names_the_state() {
        let (w, remote) = behind_in_your_call(OFF);
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        send(
            &w.s,
            vec![picture(&remote.head, json!({"behind_main": false}))],
        );
        let (code, got) = rebase_now(&w.s, true);
        assert_eq!(code, 400, "{got}");
        assert!(
            got["message"].as_str().unwrap().contains("Your call"),
            "{got}"
        );
        assert_eq!(state(&w.s), "your_call");
    }

    #[test]
    fn rebase_now_in_fixing_behind_main_says_the_card_is_fixing_never_not_behind() {
        let s = Sandbox::new(PRW);
        s.config(OFF);
        let remote = remote(&s);
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(state(&s), "fixing");
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        send(
            &s,
            vec![picture(&remote.head, json!({"behind_main": true}))],
        );
        assert_eq!(state(&s), "fixing");
        let (code, got) = rebase_now(&s, true);
        assert_eq!(code, 400, "{got}");
        let message = got["message"].as_str().unwrap();
        assert!(message.contains("so no rebase can start now"), "{message}");
        assert!(!message.contains("not behind main"), "{message}");
    }

    #[test]
    fn auto_rebase_leaves_a_pr_in_your_call_alone() {
        let (w, remote) = behind_in_your_call(OFF);
        w.s.config(ON);
        check(&w.s);
        assert_eq!(state(&w.s), "your_call");
        assert_eq!(remote.branch_head(&w.s), remote.head);
    }

    pub(crate) const SOLVE_OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "solve_conflicts": {"on": false}}"#;

    /// orders#167 is in Behind main, and main has moved again since that check: it now clashes on b.txt. No session runs.
    pub(crate) fn clashing_and_behind(config: &str) -> (World, Remote) {
        let w = World::new(config);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "behind_main");
        remote.main_moves(&w.s, "b.txt", "main's version\n");
        assert!(w.sessions().is_empty());
        (w, remote)
    }

    /// A rebase stopped by hand in the PR's folder: b.txt in clash, and a file staged as a rebase stages its own.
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
            .output()
            .unwrap();
        assert!(!stopped.status.success(), "the rebase stops on b.txt");
        std::fs::write(folder.join("staged.txt"), "staged by the rebase\n").unwrap();
        git(&w.s, &folder, &["add", "staged.txt"]);
        assert!(rebasing(&w.s));
        folder
    }

    #[test]
    fn a_rebase_stopped_in_the_folder_is_run_again_by_the_press_never_read_as_unsaved_changes() {
        let (w, remote) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);

        let (code, done) = rebase_now(&w.s, false);
        assert_eq!(code, 200, "{done}");
        let message = done["message"].as_str().unwrap();
        assert!(!message.contains("Unsaved changes"), "{message}");
        let pr = kept(&w.s, "orders#167");
        assert_eq!(pr["state"], "conflicts_with_main", "{pr}");
        assert!(
            !pr["why"].as_str().unwrap_or_default().contains("Unsaved"),
            "{pr}"
        );
        assert!(rebasing(&w.s), "the new rebase stopped for the session");
        assert!(
            !folder.join("staged.txt").exists(),
            "the old one was given up"
        );
        assert_eq!(remote.branch_head(&w.s), remote.head);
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
        send(&s, vec![picture(&remote.head, json!({}))]);
        assert_eq!(state(&s), "fixing");
        // the fix rewrites a line the PR's own commit added: replaying the old commit would clash
        stage(&s, "b.txt", "the fixed thing\n");
        let run = s.prw(&["fixes-staged", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let pushed = remote.branch_head(&s);
        assert_ne!(pushed, remote.head, "the fix push amended the head");

        // the next check: 168 still holds the old head under it, GitHub calls it behind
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
        assert_eq!(kept(&s, "orders#168")["state"], "in_review");
    }
}

mod act_base_change {
    //! The base change the old app made (`gh pr edit <n> --base main`, bin/rebase/basemerged.py): a PR of yours built on a
    //! PR of yours that merged into main, with the branch gone, is pointed at main before its own commits are rebased. A
    //! base that is still an open PR, or a merged PR of someone else's, is never changed (the branch may live on after the squash merge). Parity check of 2026-11-03
    //! (dev/specs/rust-parity.md); a write Rust lacks is an ignored test that names the item which builds it.
    use crate::common;

    use common::ghworld::{answer, mine, open_prs_with};
    use common::gitworld::{git, remote, BRANCH, STACK};
    use common::server::Server;
    use common::PRW;
    use testkit::Sandbox;

    const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

    /// The fake gh's list of the PRs from PR 167's branch: `author`'s PR 167, in `state`, with its last head.
    fn under(author: &str, state: &str, head: &str) -> String {
        format!(
            r#"[{{"number": 167, "state": "{state}", "author": {{"login": "{author}"}}, "headRefOid": "{head}",
        "baseRefName": "main", "isCrossRepository": false}}]"#
        )
    }

    /// What the app wrote to GitHub for your PR 168, built on the branch of PR 167 (listed by the fake gh as `listed`,
    /// its branch deleted from origin when `deleted`): the base changes, the comments, and the commits the PR has over main.
    fn writes(
        listed: impl Fn(&str) -> String,
        deleted: bool,
    ) -> (Vec<String>, Vec<String>, String) {
        writes_in(listed, deleted, "behind")
    }

    /// The same for a PR GitHub calls `merge`: `behind` or `conflict` (a deleted base makes GitHub say DIRTY).
    fn writes_in(
        listed: impl Fn(&str) -> String,
        deleted: bool,
        merge: &str,
    ) -> (Vec<String>, Vec<String>, String) {
        let s = Sandbox::new(PRW);
        s.config(ON);
        let remote = remote(&s);
        let stack = remote.stacked(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        if deleted {
            git(&s, &remote.dir, &["branch", "-D", BRANCH]);
        }
        open_prs_with(
            &s,
            &[mine(168, (&stack, STACK, BRANCH), merge)],
            vec![
                answer(&["pr", "list"], &["--head", BRANCH], listed(&remote.head)),
                answer(&["pr", "edit"], &[], String::new()),
                answer(
                    &["api", "-X", "POST"],
                    &["issues/168/comments"],
                    "{}".into(),
                ),
            ],
        );
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        let calls: Vec<String> = s.gh_calls().iter().map(|call| call.join(" ")).collect();
        let with = |word: &str| -> Vec<String> {
            calls
                .iter()
                .filter(|call| call.contains(word))
                .cloned()
                .collect()
        };
        let over = git(
            &s,
            &remote.dir,
            &["rev-list", "--count", &format!("main..{STACK}")],
        );
        (with("pr edit"), with("issues/168/comments"), over)
    }

    #[test]
    fn rebase_now_asking_about_a_pr_on_a_merged_branch_writes_no_base() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        let remote = remote(&s);
        let stack = remote.stacked(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        git(&s, &remote.dir, &["branch", "-D", BRANCH]);
        open_prs_with(
            &s,
            &[mine(168, (&stack, STACK, BRANCH), "conflict")],
            vec![
                answer(
                    &["pr", "list"],
                    &["--head", BRANCH],
                    under("me", "MERGED", &remote.head),
                ),
                answer(&["pr", "edit"], &[], String::new()),
            ],
        );
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        let server = Server::start(&s, &[]);
        server.api(
            "POST",
            "/api/action",
            &serde_json::json!({"action": "rebase-now", "prs": ["orders#168"], "ask": true}),
        );
        server.stop();
        let edits = s
            .gh_calls()
            .iter()
            .filter(|call| call.join(" ").contains("pr edit"))
            .count();
        assert_eq!(edits, 0);
    }

    #[test]
    fn a_pr_on_the_deleted_branch_of_a_merged_pr_of_yours_gets_main_as_its_base() {
        let (edits, comments, over) = writes(|head| under("me", "MERGED", head), true);
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert!(
            edits[0].contains("168") && edits[0].contains("--base main"),
            "{edits:?}"
        );
        // only its own commit moved onto main, and one comment says so
        assert_eq!(over, "1");
        assert_eq!(comments.len(), 1, "{comments:?}");
        assert!(
            comments[0].contains("#167 merged; rebased on main"),
            "{comments:?}"
        );
    }

    #[test]
    fn a_pr_in_conflicts_on_the_deleted_branch_of_a_merged_pr_of_yours_is_moved_onto_main() {
        let (edits, comments, over) =
            writes_in(|head| under("me", "MERGED", head), true, "conflict");
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert!(edits[0].contains("--base main"), "{edits:?}");
        // only its own commit moved onto main, and one comment says so
        assert_eq!(over, "1");
        assert_eq!(comments.len(), 1, "{comments:?}");
        assert!(
            comments[0].contains("#167 merged; rebased on main"),
            "{comments:?}"
        );
    }

    #[test]
    fn a_base_that_is_still_open_someone_elses_is_never_changed() {
        assert!(writes(|head| under("me", "OPEN", head), true).0.is_empty());
        assert!(writes(|head| under("ann", "MERGED", head), true)
            .0
            .is_empty());
    }

    #[test]
    fn a_base_branch_that_survives_the_merge_is_retargeted_too() {
        let (edits, comments, over) = writes(|head| under("me", "MERGED", head), false);
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert!(edits[0].contains("--base main"), "{edits:?}");
        assert_eq!(over, "1");
        assert_eq!(comments.len(), 1, "{comments:?}");
    }

    #[test]
    fn a_rebase_that_is_not_under_a_merged_pr_gets_one_comment_too() {
        let s = Sandbox::new(PRW);
        s.config(ON);
        let remote = remote(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs_with(
            &s,
            &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
            vec![answer(
                &["api", "-X", "POST"],
                &["issues/167/comments"],
                "{}".into(),
            )],
        );
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        let comments: Vec<String> = s
            .gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("issues/167/comments"))
            .collect();
        assert_eq!(comments.len(), 1, "{comments:?}");
        assert!(comments[0].contains("Rebased on main"), "{comments:?}");
        assert_eq!(
            comments[0]
                .matches("🤖 Written by AI. It can be wrong.")
                .count(),
            1,
            "{comments:?}"
        );
    }
}

mod act_old_guard_release {
    //! The first check releases a hold the old Stale-main guard left standing: its change request on a teammate's PR is
    //! dismissed once ("released: the Stale-main guard left pr-watch") and what of PR Watch's own no longer holds is folded
    //! away. Never a finding, never another reviewer's hold, never a hold on top of your own change request or under a
    //! running review. `prw` runs as a program with the fake gh. The old file's tests: tests/test_watcher.py Tidy.
    use crate::common;

    use common::ghworld::{answer, node, open_prs_with};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const STALE: &str = "Checks ran against main@c0c0c0c; main is now b0b0b0b. Rebase on main and push so they run again.";
    const GONE: &str = "released: the Stale-main guard left pr-watch";

    fn review(id: u32, by: &str, state: &str, minute: u32, body: &str) -> Value {
        json!({"id": format!("PRR_{id}"), "databaseId": id, "author": {"login": by}, "state": state,
        "commit": {"oid": "h"}, "url": format!("u/{id}"), "isMinimized": false, "body": body,
        "submittedAt": format!("2026-11-05T10:{minute:02}:00Z")})
    }

    /// The same review as the REST list gives it.
    fn rest(id: u32, by: &str, state: &str, minute: u32, body: &str) -> Value {
        json!({"id": id, "user": {"login": by}, "state": state, "body": body,
        "submitted_at": format!("2026-11-05T10:{minute:02}:00Z")})
    }

    fn nodes(reviews: &[Value]) -> String {
        json!({"data": {"repository": {"pullRequest": {"reviews": {"nodes": reviews},
        "comments": {"nodes": []}}}}})
        .to_string()
    }

    fn listed(number: u32, reviews: &[Value]) -> Value {
        let path = format!("repos/acme/orders/pulls/{number}/reviews?per_page=100");
        answer(&["api", &path], &[], json!(reviews).to_string())
    }

    fn dismissed(id: u32) -> Value {
        let path = format!("repos/acme/orders/pulls/80/reviews/{id}/dismissals");
        answer(&["api", &path], &[], "{}".into())
    }

    fn sweeping(nodes: String) -> Value {
        answer(
            &["api", "graphql"],
            &["databaseId state isMinimized"],
            nodes,
        )
    }

    fn folding() -> Value {
        answer(
            &["api", "graphql"],
            &["minimizeComment"],
            json!({"data": {"minimizeComment": {"minimizedComment": {"isMinimized": true}}}})
                .to_string(),
        )
    }

    /// PR `number` of `by`, with these reviews on it.
    fn pr(number: u32, by: &str, reviews: &[Value]) -> (u32, Value) {
        (
            number,
            node(
                number,
                by,
                "ORD-9 A thing",
                json!({"reviews": {"nodes": reviews}}),
            ),
        )
    }

    fn check(s: &Sandbox) {
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn sandbox(prs: &[(u32, Value)], more: Vec<Value>) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.unswept();
        open_prs_with(&s, prs, more);
        s
    }

    fn calls_with(s: &Sandbox, text: &str) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains(text))
            .collect()
    }

    fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    #[test]
    fn the_first_check_releases_a_standing_hold_folds_it_away_and_does_it_once() {
        let hold = review(8002, "me", "CHANGES_REQUESTED", 1, STALE);
        let s = sandbox(
            &[pr(80, "ann", &[hold])],
            vec![
                listed(80, &[rest(8002, "me", "CHANGES_REQUESTED", 1, STALE)]),
                dismissed(8002),
                sweeping(nodes(&[review(8002, "me", "DISMISSED", 1, STALE)])),
                folding(),
            ],
        );
        check(&s);
        let puts = calls_with(&s, "/dismissals");
        assert_eq!(puts.len(), 1, "{puts:?}");
        assert!(
            puts[0].contains("reviews/8002/dismissals") && puts[0].contains(GONE),
            "{puts:?}"
        );
        assert_eq!(calls_with(&s, "minimizeComment").len(), 1);
        assert!(calls_with(&s, "minimizeComment")[0].contains("id=PRR_8002"));
        let said = actions(&s);
        assert!(
            said.contains(
                "orders PR 80: released from the update (the Stale-main guard left pr-watch): 8002"
            ),
            "{said}"
        );
        assert!(
            said.contains("orders PR 80: folded away 1 released hold"),
            "{said}"
        );
        check(&s);
        assert_eq!(
            calls_with(&s, "/dismissals").len(),
            1,
            "the second check sweeps nothing"
        );
    }

    #[test]
    fn it_dismisses_only_the_guards_own_standing_hold() {
        let hold = |id, by: &str| review(id, by, "CHANGES_REQUESTED", 1, STALE);
        let finding = review(
            8501,
            "me",
            "CHANGES_REQUESTED",
            1,
            "The total is wrong. Please add a test.",
        );
        let on_top = review(8302, "me", "CHANGES_REQUESTED", 2, STALE);
        let own_finding = review(
            8301,
            "me",
            "CHANGES_REQUESTED",
            1,
            "The total is wrong. Please add a test.",
        );
        let lock = review(8402, "me", "CHANGES_REQUESTED", 2, "reviewing: starting.");
        let prs = [
            pr(80, "ann", &[hold(8001, "me")]),
            pr(82, "ann", &[hold(8201, "bob")]),
            pr(83, "ann", &[own_finding, on_top]),
            pr(84, "ann", &[hold(8401, "me"), lock]),
            pr(85, "ann", std::slice::from_ref(&finding)),
        ];
        let rest_of = |reviews: &[(u32, &str, &str, u32, &str)]| {
            reviews
                .iter()
                .map(|r| rest(r.0, r.1, r.2, r.3, r.4))
                .collect::<Vec<_>>()
        };
        let asking = "CHANGES_REQUESTED";
        let finding_words = "The total is wrong. Please add a test.";
        let s = sandbox(
            &prs,
            vec![
                listed(80, &rest_of(&[(8001, "me", asking, 1, STALE)])),
                listed(
                    83,
                    &rest_of(&[
                        (8301, "me", asking, 1, finding_words),
                        (8302, "me", asking, 2, STALE),
                    ]),
                ),
                listed(
                    84,
                    &rest_of(&[
                        (8401, "me", asking, 1, STALE),
                        (8402, "me", asking, 2, "reviewing: starting."),
                    ]),
                ),
                listed(85, &rest_of(&[(8501, "me", asking, 1, finding_words)])),
                dismissed(8001),
                sweeping(nodes(&[])),
            ],
        );
        check(&s);
        let puts = calls_with(&s, "/dismissals");
        assert_eq!(
            puts.len(),
            1,
            "only the standing hold of the guard: {puts:?}"
        );
        assert!(
            puts[0].contains("pulls/80/reviews/8001/dismissals"),
            "{puts:?}"
        );
    }
}

mod act_rebase_first_check {
    //! The rebase at a PR's first check: GitHub says CLEAN (its answer is lazy), the trial merge in prw's own clone says the
    //! PR is behind main, so the check rebases it and pushes it with a lease on the head it read, as the old app did. A
    //! teammate's push after prw read the head refuses the push and changes nothing.
    use crate::common;

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{git, remote, BRANCH};
    use common::PRW;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

    fn refs(s: &Sandbox, dir: &std::path::Path) -> String {
        git(
            s,
            dir,
            &["for-each-ref", "--format=%(refname) %(objectname)"],
        )
    }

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

        // the trial merge finds main ahead at the first check; Behind main moves the card at the second
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }

        assert_ne!(remote.branch_head(&s), remote.head);
        assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
        assert_eq!(remote.head_of(&s, "main"), main, "main is never moved");
        assert!(actions(&s).contains("orders#167: rebased"));
    }

    #[test]
    fn a_teammates_push_after_prw_read_the_head_refuses_the_first_checks_rebase() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        let theirs = remote.teammate_pushes(&s);
        let before = refs(&s, &remote.dir);

        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }

        assert_eq!(
            remote.branch_head(&s),
            theirs,
            "their commit is still the head"
        );
        assert_eq!(refs(&s, &remote.dir), before, "nothing was pushed");
        let log = actions(&s);
        assert!(log.contains("orders#167: rebase lease lost"), "{log}");
        assert!(!log.contains("orders#167: rebased"), "{log}");
    }
}

mod act_rebase_guards {
    //! The guards the old app put round an automatic rebase and its force push, run against `prw` with real git on a temp
    //! bare remote: a branch with someone else's commits, a check outside the working hours, gh logged in as someone else,
    //! unpushed or unsaved work in your own checkout, and the repo's check command. Parity check of 2026-11-03
    //! (dev/specs/rust-parity.md).
    use crate::common;

    use common::ghworld::{answer, mine, open_prs_with};
    use common::gitworld::{git, remote, BRANCH};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

    /// A PR of yours behind main, whose remote branch is `remote.head`; `more` are extra answers of the fake gh. Returns
    /// the remote and the refs before the check.
    fn behind(s: &Sandbox, more: Vec<serde_json::Value>) -> (common::gitworld::Remote, String) {
        let remote = remote(s);
        remote.main_moves(s, "c.txt", "from main\n");
        let mut answers = more;
        // the head of main as GitHub says it: a skip is tried again only when it or the PR's head moves
        answers.push(answer(
            &["api", "repos/acme/orders/branches/main"],
            &[],
            "mainsha1234\n".into(),
        ));
        open_prs_with(
            s,
            &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
            answers,
        );
        let before = remote.branch_head(s);
        (remote, before)
    }

    /// Whether two checks (Behind main moves the card at the second) pushed a rebase.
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

    #[test]
    fn a_branch_with_someone_elses_commits_is_not_rebased() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let theirs = answer(
            &["api", "repos/acme/orders/pulls/167/commits?per_page=100"],
            &[],
            json!([{"author": {"login": "me"}, "commit": {"author": {"email": "me@example.test"}}},
            {"author": {"login": "bob"}, "commit": {"author": {"email": "bob@example.test"}}}])
            .to_string(),
        );
        let (remote, before) = behind(&s, vec![theirs]);
        assert!(!pushed(&s, &remote, &before));
    }

    #[test]
    fn nothing_is_rebased_outside_the_working_hours() {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_rebase": {"on": true},
        "working_hours": {"on": true, "from": "08:00", "to": "19:00"}}"#,
    );
        let (remote, before) = behind(&s, vec![]);
        assert!(!pushed(&s, &remote, &before));
    }

    #[test]
    fn nothing_is_pushed_while_gh_is_logged_in_as_someone_else() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let other = answer(&["api", "user"], &[], "mallory\n".into());
        let (remote, before) = behind(&s, vec![other]);
        assert!(!pushed(&s, &remote, &before));
    }

    /// The cards of `prw cards --json`: the first one's rebase result.
    fn result(s: &Sandbox) -> serde_json::Value {
        s.prw(&["cards", "--json"]).json()["cards"][0]["rebase"].clone()
    }

    #[test]
    fn a_skipped_rebase_says_so_on_the_card_and_is_not_tried_again_at_this_head() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let theirs = answer(
            &["api", "repos/acme/orders/pulls/167/commits?per_page=100"],
            &[],
            json!([{"author": {"login": "me"}, "commit": {"author": {"email": "me@example.test"}}},
            {"author": {"login": "bob"}, "commit": {"author": {"email": "bob@example.test"}}}])
            .to_string(),
        );
        let (remote, before) = behind(&s, vec![theirs]);
        assert!(!pushed(&s, &remote, &before));
        let card = result(&s);
        assert_eq!(card["state"], "skipped", "{card}");
        assert_eq!(card["text"], "not rebased: the branch has commits by bob");
        // main and the head are the same: the commits are not read again
        assert!(!pushed(&s, &remote, &before));
        let reads = s
            .gh_calls()
            .iter()
            .filter(|call| call.join(" ").contains("pulls/167/commits"))
            .count();
        assert_eq!(reads, 1, "the commits were read once");
    }

    #[test]
    fn inside_the_working_hours_it_is_rebased() {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_rebase": {"on": true},
        "working_hours": {"on": true, "from": "08:00", "to": "23:00"}}"#,
    );
        let (remote, before) = behind(&s, vec![]);
        assert!(pushed(&s, &remote, &before));
    }

    /// Your own clone of the remote with the PR's branch checked out, as `repos[].folder`, and `extra` for the repo.
    fn with_your_checkout(
        s: &Sandbox,
        remote: &common::gitworld::Remote,
        extra: serde_json::Value,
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
        let yours = with_your_checkout(&s, &remote, json!({}));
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
        let yours = with_your_checkout(&s, &remote, json!({}));
        std::fs::write(yours.join("b.txt"), "edited\n").unwrap();
        assert!(!pushed(&s, &remote, &before));
        assert!(result(&s)["text"]
            .as_str()
            .is_some_and(|text| text.contains("uncommitted changes")));
    }

    #[test]
    fn a_clean_checkout_of_yours_does_not_stop_the_rebase_and_follows_it() {
        let s = Sandbox::new(PRW);
        let (remote, before) = behind(&s, vec![]);
        let yours = with_your_checkout(&s, &remote, json!({}));
        assert!(pushed(&s, &remote, &before));
        assert_eq!(
            git(&s, &yours, &["rev-parse", "HEAD"]),
            remote.branch_head(&s)
        );
    }

    #[test]
    fn a_failing_check_command_stops_the_push_and_keeps_its_last_lines() {
        let s = Sandbox::new(PRW);
        let (remote, before) = behind(&s, vec![]);
        with_your_checkout(
            &s,
            &remote,
            json!({"auto_rebase": {"check": "echo the tests broke >&2; exit 3"}}),
        );
        assert!(!pushed(&s, &remote, &before));
        let card = result(&s);
        assert_eq!(card["state"], "skipped", "{card}");
        assert!(
            card["text"]
                .as_str()
                .is_some_and(|text| text.contains("the check failed (echo the tests broke")),
            "{card}"
        );
        assert!(
            card["detail"]
                .as_str()
                .is_some_and(|lines| lines.contains("the tests broke")),
            "{card}"
        );
    }

    #[test]
    fn a_passing_check_command_runs_in_the_worktree_and_lets_the_push_go() {
        let s = Sandbox::new(PRW);
        let (remote, before) = behind(&s, vec![]);
        // it sees the rebased branch: main's file is there
        with_your_checkout(
            &s,
            &remote,
            json!({"auto_rebase": {"check": "test -f c.txt"}}),
        );
        assert!(pushed(&s, &remote, &before));
    }
}

mod act_rebase_lease {
    //! The act of a rebase's force push, on its own: `prw` run as a program with real git on a temp bare remote. After main
    //! moves, the rebased branch is pushed with a lease on the head prw read, and so is a solved conflict's continued
    //! rebase; a teammate's push after prw read the head refuses it, leaves the remote as it was and does not mark the PR
    //! rebased.
    use crate::common;

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{git, kept, remote, BRANCH, STACK};
    use common::{World, PRW};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

    fn refs(s: &Sandbox, dir: &std::path::Path) -> String {
        git(
            s,
            dir,
            &["for-each-ref", "--format=%(refname) %(objectname)"],
        )
    }

    fn check(s: &Sandbox) {
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    #[test]
    fn a_rebase_is_pushed_with_a_lease_on_the_head_its_owner_read() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        let main = remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        let before = refs(&s, &remote.dir);

        check(&s);
        check(&s);

        // only the PR's branch moved: one commit over main, which is as it was
        assert_ne!(remote.branch_head(&s), remote.head);
        assert_eq!(remote.commits_over(&s, "main", BRANCH), 1);
        assert_eq!(remote.head_of(&s, "main"), main);
        let after = refs(&s, &remote.dir);
        let moved: Vec<&str> = before
            .lines()
            .filter(|line| !after.contains(line))
            .collect();
        assert_eq!(moved.len(), 1, "{moved:?}");
        assert!(moved[0].contains(BRANCH), "{moved:?}");
        assert_eq!(kept(&s, "orders#167")["state"], "in_review");
    }

    #[test]
    fn a_teammates_push_after_prw_read_the_head_refuses_the_rebase() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs(&s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        let theirs = remote.teammate_pushes(&s);
        let before = refs(&s, &remote.dir);

        check(&s);
        check(&s);

        assert_eq!(
            remote.branch_head(&s),
            theirs,
            "the teammate's commit is still the head"
        );
        assert_eq!(refs(&s, &remote.dir), before, "nothing else was pushed");
        assert_eq!(kept(&s, "orders#167")["state"], "in_review");
        let log = actions(&s);
        assert!(log.contains("orders#167: rebase lease lost"), "{log}");
        assert!(!log.contains("orders#167: rebased"), "{log}");
    }

    /// Main and the PR's branch both add b.txt, and the conflict session's words solve it in the worktree.
    fn solved(w: &World) -> (common::gitworld::Remote, std::path::PathBuf) {
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "b.txt", "main's version\n");
        open_prs(
            &w.s,
            &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
        );
        check(&w.s);
        check(&w.s);
        assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
        let folder = w.s.state().join("checkouts").join("orders-167");
        std::fs::write(folder.join("b.txt"), "both\n").unwrap();
        git(&w.s, &folder, &["add", "b.txt"]);
        (remote, folder)
    }

    #[test]
    fn a_solved_conflicts_continued_rebase_is_pushed_with_a_lease() {
        let w = World::new(CONFIG);
        let (remote, _) = solved(&w);
        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_ne!(remote.branch_head(&w.s), remote.head);
        assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
        assert_eq!(remote.file(&w.s, "b.txt"), "both");
        assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
    }

    #[test]
    fn a_teammates_push_after_prw_read_the_head_refuses_the_solved_conflict() {
        let w = World::new(CONFIG);
        let (remote, _) = solved(&w);
        let theirs = remote.teammate_pushes(&w.s);
        let before = refs(&w.s, &remote.dir);

        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);

        assert_eq!(remote.branch_head(&w.s), theirs);
        assert_eq!(refs(&w.s, &remote.dir), before, "nothing else was pushed");
        assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
        let log = actions(&w.s);
        assert!(log.contains("orders#167: conflict lease lost"), "{log}");
        assert!(!log.contains("orders#167: solved"), "{log}");
    }

    /// The conflict session works for minutes. The check refreshes the PR's picture meanwhile, so the head it reads is
    /// not the head the rebase started from.
    fn refreshed(w: &World, (head, base): (&str, &str)) {
        open_prs(&w.s, &[mine(167, (head, BRANCH, base), "conflict")]);
        check(&w.s);
        assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
    }

    #[test]
    fn a_push_to_the_branch_while_the_conflict_was_solved_is_not_overwritten() {
        let w = World::new(CONFIG);
        let (remote, _) = solved(&w);
        let theirs = remote.teammate_pushes(&w.s);
        refreshed(&w, (&theirs, "main"));
        let before = refs(&w.s, &remote.dir);

        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);

        assert_eq!(
            remote.branch_head(&w.s),
            theirs,
            "their commit is still the head"
        );
        assert_eq!(refs(&w.s, &remote.dir), before, "nothing was pushed");
        assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
        assert!(actions(&w.s).contains("orders#167: conflict lease lost"));
    }

    #[test]
    fn a_conflict_solved_after_main_moved_pushes_nothing() {
        let w = World::new(CONFIG);
        let (remote, _) = solved(&w);
        remote.main_moves(&w.s, "c.txt", "from main again\n");
        refreshed(&w, (&remote.head, "main"));
        let before = refs(&w.s, &remote.dir);

        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);

        assert_eq!(refs(&w.s, &remote.dir), before, "nothing was pushed");
        assert!(run.out.contains("the base moved"), "{}", run.out);
        assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
        let log = actions(&w.s);
        assert!(
            log.contains("the base moved while the conflict was solved"),
            "{log}"
        );
        assert!(!log.contains("orders#167: solved"), "{log}");
    }

    #[test]
    fn a_conflict_job_kept_before_the_start_head_was_kept_pushes_nothing() {
        let w = World::new(CONFIG);
        let (remote, _) = solved(&w);
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let gone = db
            .execute(
                "DELETE FROM serve WHERE name = 'note:rebase-start:orders#167'",
                [],
            )
            .unwrap();
        assert_eq!(gone, 1, "the start head was kept with the job");
        let before = refs(&w.s, &remote.dir);

        let run = w.s.prw(&["conflicts-solved", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);

        assert_eq!(refs(&w.s, &remote.dir), before, "nothing was pushed");
        assert!(run.out.contains("start head"), "{}", run.out);
        assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");
    }

    #[test]
    fn a_conflict_solved_after_the_pr_below_moved_pushes_nothing() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let stack = remote.stacked(&w.s);
        remote.main_moves(&w.s, "d.txt", "main's version\n");
        let prs = |below: &str, merge: &str| {
            open_prs(
                &w.s,
                &[
                    mine(167, (below, BRANCH, "main"), "behind"),
                    mine(168, (&stack, STACK, BRANCH), merge),
                ],
            )
        };
        prs(&remote.head, "conflict");
        check(&w.s);
        check(&w.s);
        assert_eq!(kept(&w.s, "orders#168")["state"], "conflicts_with_main");
        let folder = w.s.state().join("checkouts").join("orders-168");
        std::fs::write(folder.join("d.txt"), "both\n").unwrap();
        git(&w.s, &folder, &["add", "d.txt"]);

        // the maintainer pushes the PR below while the conflict is being solved
        let mate = &remote.teammate;
        git(&w.s, mate, &["fetch", "-q", "origin"]);
        git(
            &w.s,
            mate,
            &["reset", "-q", "--hard", &format!("origin/{BRANCH}")],
        );
        let below = remote.teammate_pushes(&w.s);
        prs(&below, "conflict");
        let before = refs(&w.s, &remote.dir);

        let run = w.s.prw(&["conflicts-solved", "orders", "168"]);
        assert_eq!(run.code, 0, "{}", run.err);

        assert_eq!(refs(&w.s, &remote.dir), before, "nothing was pushed");
        assert_eq!(remote.head_of(&w.s, STACK), stack);
        assert!(run.out.contains("the base moved"), "{}", run.out);
    }
}

mod act_rebase_once {
    //! A rebase says so once. The push of a rebase leaves the kept picture level with main, so a review that ends right
    //! after it does not send the PR back to Behind main for a second rebase; and a rebase that replays nothing (the head
    //! does not move) pushes nothing and posts nothing.
    use crate::common;

    use common::ghworld::{answer, mine, open_prs_with};
    use common::gitworld::{kept, remote, BRANCH};
    use common::PRW;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;

    fn post() -> serde_json::Value {
        answer(&["api"], &["issues/167/comments"], "{}".into())
    }

    fn notes(s: &Sandbox) -> usize {
        s.gh_calls()
            .iter()
            .filter(|call| call.join(" ").contains("issues/167/comments"))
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
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        let row = kept(&s, "orders#167");
        assert_eq!(row["state"], "in_review");
        let job = row["job"].as_str().expect("the review's job").to_string();

        // the review ends before the next check reads GitHub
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

    #[test]
    fn a_rebase_that_replays_nothing_pushes_nothing_and_says_nothing() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        // GitHub still says behind, but the branch already sits on main's head
        open_prs_with(
            &s,
            &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
            vec![post()],
        );
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(remote.branch_head(&s), remote.head);
        assert_eq!(notes(&s), 0);
        let log =
            std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default();
        assert!(!log.contains("orders#167: rebased"), "{log}");
        assert_ne!(kept(&s, "orders#167")["state"], "behind_main");
    }

    #[test]
    fn the_rebase_note_carries_the_hidden_marker_line_and_nothing_else_of_pr_watch() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let remote = remote(&s);
        remote.main_moves(&s, "c.txt", "from main\n");
        open_prs_with(
            &s,
            &[mine(167, (&remote.head, BRANCH, "main"), "behind")],
            vec![post()],
        );
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        let note: Vec<String> = s
            .gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("issues/167/comments"))
            .collect();
        assert_eq!(note.len(), 1, "{note:?}");
        assert!(
            note[0].contains("body=<!-- pr-watch:rebase -->\nRebased on main"),
            "{note:?}"
        );
        assert!(!note[0].to_lowercase().contains("pr watch"), "{note:?}");
    }
}

mod act_rebase_patches {
    //! What a rebase says about the PR's patches, run against `prw` with real git on a temp remote: its one comment names
    //! whether the changes moved, and a rebase that changed no patch keeps the private review (the head it read moves to
    //! the new head, its findings follow main's changes), one that changed a patch leaves the review to a new pass.
    use crate::common;

    use common::ghworld::{answer, mine, open_prs_with};
    use common::gitworld::{git, kept, remote, Remote, BRANCH};
    use common::PRW;
    use testkit::Sandbox;

    const OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
    const FINDING: &str = "orders-167-f1";

    /// `a.txt` with twelve lines, `l1` to `l12`, and `edit` applied to them (`(line, text)`: a line replaced).
    fn lines(edit: Option<(usize, &str)>) -> String {
        (1..=12)
            .map(|n| match edit {
                Some((at, text)) if at == n => format!("{text}\n"),
                _ => format!("l{n}\n"),
            })
            .collect()
    }

    /// The PR's branch has changed line 8 of `a.txt` (a second commit over the first); the remote's head is the new one.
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

    /// Main changes `a.txt` (the lines as `edit` makes them, `top` first when given): the PR is behind. The private review
    /// read the PR's head with a finding at `a.txt:8`; the check has seen the PR behind, the rebase is yet to run.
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
            vec![answer(&["api"], &["issues/167/comments"], "{}".into())],
        );
        for _ in 0..2 {
            let run = s.prw(&["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        assert_eq!(kept(&s, "orders#167")["state"], "behind_main");
        // the private review read this head and found something at line 8
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let note = |name: &str, value: &str| {
            db.execute(
                "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                [name, value],
            )
            .unwrap();
        };
        note("note:privreviewed:orders#167", &remote.head);
        note(
            &format!("note:finding:orders#167/{FINDING}"),
            r#"{"file": "a.txt", "line": 8, "title": "t", "problem": "p", "severity": "minor"}"#,
        );
        db.execute(
            "INSERT INTO items (pr, item, kind) VALUES ('orders#167', ?1, 'finding')",
            [FINDING],
        )
        .unwrap();
        s.config(ON);
        (s, remote)
    }

    fn note(s: &Sandbox, name: &str) -> Option<String> {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.query_row("SELECT value FROM serve WHERE name = ?1", [name], |row| {
            row.get(0)
        })
        .ok()
    }

    fn comment(s: &Sandbox) -> String {
        let comments: Vec<String> = s
            .gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("issues/167/comments"))
            .collect();
        assert_eq!(comments.len(), 1, "{comments:?}");
        comments[0].clone()
    }

    #[test]
    fn a_rebase_that_changed_no_patch_says_so_and_keeps_the_private_review() {
        // main puts a line on top: the PR's lines move down by one, its patches stay the same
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
        // the review moved to the new head: no pass is queued for it, and its finding followed main's change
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
        // the card says the review was carried over from the old head
        let carried = &cards["cards"][0]["review"]["carried"];
        assert_eq!(carried["from"], remote.head[..7], "{carried}");
        assert_eq!(carried["base"], "main", "{carried}");
        // GitHub shows the new head; its review is the private one that moved, so the PR does not wait for a pass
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

    /// GitHub shows `new` as the PR's head, pushed outside PR Watch; two checks run with Auto-rebase off.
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
        s.config(OFF);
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

    #[test]
    fn a_hand_rebase_that_changed_a_patch_queues_a_pass() {
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(OFF);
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
        // the head the review read has main's X merged in with an extra edit (c.txt); main moves on (Y), and a plain
        // rebase onto it drops the merge, and the edit with it. `git range-diff` skips merges, so it sees the same patch
        let (s, remote) = behind_with_a_review(None, Some("top"));
        s.config(OFF);
        let t = &remote.teammate;
        git(&s, t, &["checkout", "-q", BRANCH]);
        git(&s, t, &["merge", "-q", "--no-commit", "main"]);
        std::fs::write(t.join("c.txt"), "an edit made in the merge\n").unwrap();
        git(&s, t, &["add", "c.txt"]);
        git(&s, t, &["commit", "-q", "-m", "merge main"]);
        git(&s, t, &["push", "-q", "origin", BRANCH]);
        let read = remote.branch_head(&s);
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "UPDATE serve SET value = ?1 WHERE name = 'note:privreviewed:orders#167'",
            [&read],
        )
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
        s.config(OFF);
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
        s.config(OFF);
        let mut remote = remote(&s);
        pr_touches_line_8(&s, &mut remote);
        common::gitworld::send(
            &s,
            vec![common::gitworld::picture(
                &remote.head,
                serde_json::json!({}),
            )],
        );
        assert_eq!(kept(&s, "orders#167")["state"], "fixing");
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let put = |name: &str, value: &str| {
            db.execute(
                "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                [name, value],
            )
            .unwrap();
        };
        put("note:privreviewed:orders#167", &remote.head);
        put(
            &format!("note:finding:orders#167/{FINDING}"),
            r#"{"file": "a.txt", "line": 8, "title": "t", "problem": "p", "severity": "minor"}"#,
        );
        db.execute(
            "INSERT INTO items (pr, item, kind) VALUES ('orders#167', ?1, 'finding')",
            [FINDING],
        )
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
        // The check runs Push (moves the kept picture to the pushed head) and then Reviews in the same round.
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
        // a head with no history in common with main: `git merge-base` never answers for it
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
        s.config(
            r#"{"me": "me", "repos": [
                {"repo": "acme/orders", "name": "orders"},
                {"repo": "acme/billing", "name": "billing"}
            ], "auto_review": {"on": false}}"#,
        );
        let new = remote.teammate_rebases(&s, 167, None);
        assert_ne!(new, remote.head);
        open_prs_with(
            &s,
            &[mine(167, (&new, BRANCH, "main"), "clean")],
            vec![serde_json::json!({
                "args": ["api", "repos/acme/billing/pulls?state=open&per_page=100"],
                "has": [],
                "code": 1,
                "stderr": "dial tcp: connection refused"
            })],
        );
        let offline = s.prw(&["check", "--once"]);
        assert_eq!(offline.code, 0, "{}", offline.err);
        assert_eq!(
            note(&s, "note:privreviewed:orders#167").as_deref(),
            Some(remote.head.as_str()),
            "an offline round does not carry"
        );
        assert_eq!(note(&s, "note:carry-tried:orders#167"), None);
        s.config(OFF);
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
        // main changes line 6, two above the PR's line 8: the rebase is clean, but the PR's hunk now has other context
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
    //! PR Watch's own fix session in a PR's folder never stops PR Watch's rebase or its conflict session, while a session
    //! of yours there still does. A rebase stopped in the folder is Conflicts with main, whatever a merge of the tips
    //! says. A refused press names who holds the PR, and a rebase refused at two checks in a row is in Health. `prw` as
    //! a program with real git on a temp remote, the fake gh and the fake claude.
    use crate::common;
    use crate::rebase::pr_rebase::{
        check, checkout_dir, clashing_and_behind, conflict_session, conflicting, rebase_now,
        rebasing, state, stop_a_rebase, OFF, ON, SOLVE_OFF,
    };

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{git, BRANCH};
    use common::server::Server;
    use common::World;
    use serde_json::{json, Value};
    use std::path::{Path, PathBuf};

    fn actions(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    /// PR Watch's own fix session of orders#167, live in `folder`: its id.
    fn fix_session_in(w: &World, folder: &Path) -> String {
        let at = folder.to_str().unwrap();
        let fix = w.start(
            "fix167",
            "fix",
            &[
                "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", at,
            ],
        );
        fix["id"].as_str().unwrap().to_string()
    }

    /// A session of yours, live in `folder`: a row of kind mine, as PR Watch keeps one.
    pub(crate) fn session_of_yours_in(w: &World, folder: &Path) {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        // a start an hour ahead: the row stays live however long the test takes
        let began = now + 3600;
        db.execute(
        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began, folder)
         VALUES ('by-hand', 'mine', '', '', '', '', '', ?1, 'starting', ?2, ?3)",
        rusqlite::params![now, began, folder.to_str().unwrap()],
    )
    .unwrap();
    }

    /// The rows of the card of orders#167 that say what is missing, as `GET /api/status` gives them.
    fn missing(s: &testkit::Sandbox) -> Vec<Value> {
        let server = Server::start(s, &[]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        let card = status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == 167)
            .unwrap_or_else(|| panic!("no card 167 in {status:#}"));
        card["ready"]["missing"].as_array().unwrap().clone()
    }

    fn of_kind<'a>(rows: &'a [Value], kind: &str) -> Option<&'a Value> {
        rows.iter().find(|row| row["kind"] == kind)
    }

    #[test]
    fn the_apps_own_idle_fix_session_never_blocks_the_rebase_and_a_clash_ends_pushed() {
        let (w, remote) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        // only the rebase's own files are in the folder: nothing of the session's to keep
        git(&w.s, &folder, &["rm", "-q", "-f", "staged.txt"]);
        let fix = fix_session_in(&w, &folder);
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
        assert_eq!(state(&w.s), "in_review");
        assert!(!rebasing(&w.s));
    }

    /// orders#167 behind main with Auto-rebase on, a rebase stopped in its folder and a session of yours live there.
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
    fn a_stopped_rebase_keeps_the_pr_in_conflicts_with_main_when_main_moves() {
        let w = World::new(ON);
        let remote = conflicting(&w);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");
        assert!(rebasing(&w.s));

        // main takes the PR's own words: a merge of the two tips is clean now, and the rebase is still stopped
        remote.main_moves(&w.s, "b.txt", "the thing\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main", "{}", actions(&w));
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let moved: i64 = db
            .query_row(
                "SELECT count(*) FROM moves WHERE key = 'orders#167' AND event = 'main_moved'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(moved, 0, "no move to Behind main");

        let rows = missing(&w.s);
        let row =
            of_kind(&rows, "conflict").unwrap_or_else(|| panic!("no conflict row in {rows:?}"));
        assert!(of_kind(&rows, "behind").is_none(), "{rows:?}");
        assert!(row["act"].is_null(), "no Rebase now on it: {row}");
    }

    #[test]
    fn a_press_refused_in_conflicts_with_main_names_who_holds_the_pr() {
        let (w, _) = clashing_and_behind(SOLVE_OFF);
        let moved = w.s.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "conflicts",
            "--by",
            "app",
        ]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        assert_eq!(state(&w.s), "conflicts_with_main");
        let folder = stop_a_rebase(&w);
        // the check reads the stopped rebase into the picture; with Solve conflicts off it starts nothing
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");

        let refusal = "orders #167: its card is Conflicts with main, so no rebase can start now: ";
        let (code, got) = rebase_now(&w.s, false);
        assert_eq!(code, 400, "{got}");
        assert_eq!(
            got["message"],
            format!("{refusal}no conflict session runs, Solve starts one"),
        );
        let rows = missing(&w.s);
        let row =
            of_kind(&rows, "conflict").unwrap_or_else(|| panic!("no conflict row in {rows:?}"));
        assert!(row["act"].is_null(), "no Rebase now on it: {row}");

        let fix = fix_session_in(&w, &folder);
        let (code, got) = rebase_now(&w.s, false);
        assert_eq!(code, 400, "{got}");
        assert_eq!(got["message"], format!("{refusal}{fix} holds it"));
    }

    #[test]
    fn a_file_the_fix_session_staged_outside_the_clash_keeps_the_stopped_rebase() {
        let (w, remote) = clashing_and_behind(OFF);
        // staged.txt is no file of the commit the rebase replays: it is the session's own work
        let folder = stop_a_rebase(&w);
        let fix = fix_session_in(&w, &folder);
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

    #[test]
    fn a_stopped_rebase_of_an_older_head_does_not_keep_the_pr_in_conflicts_with_main() {
        let w = World::new(ON);
        let remote = conflicting(&w);
        check(&w.s);
        check(&w.s);
        assert_eq!(state(&w.s), "conflicts_with_main");
        assert!(rebasing(&w.s));

        // main takes the PR's own words and a teammate pushes: the stopped rebase is of the head before that push
        remote.main_moves(&w.s, "b.txt", "the thing\n");
        let theirs = remote.teammate_pushes(&w.s);
        open_prs(&w.s, &[mine(167, (&theirs, BRANCH, "main"), "behind")]);
        check(&w.s);
        check(&w.s);
        assert_ne!(state(&w.s), "conflicts_with_main", "{}", actions(&w));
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

    /// Whether the kept picture of orders#167 says it clashes with main.
    fn clash_in_the_picture(w: &World) -> bool {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let facts: String = db
            .query_row(
                "SELECT facts FROM pictures WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        serde_json::from_str::<Value>(&facts).unwrap()["conflicts"] == true
    }

    #[test]
    fn a_rebase_that_still_runs_in_the_folder_is_no_clash_to_a_check() {
        let (w, remote) = clashing_and_behind(OFF);
        stop_a_rebase(&w);
        // main takes the PR's own words: a merge of the two tips is clean, only the folder's rebase says clash
        remote.main_moves(&w.s, "b.txt", "the thing\n");

        // a rebase holds its turn while it runs: a check that comes meanwhile reads no clash from its folder
        let turn = std::fs::File::create(w.s.state().join("rebase.lock")).unwrap();
        turn.lock().unwrap();
        check(&w.s);
        assert!(!clash_in_the_picture(&w), "{}", actions(&w));

        // the turn is free and the rebase is still in the folder: it stopped
        drop(turn);
        check(&w.s);
        assert!(clash_in_the_picture(&w), "{}", actions(&w));
    }

    /// `prw watch <word> orders#167`.
    fn watch(w: &World, word: &str) -> testkit::Run {
        w.s.prw(&["watch", word, "orders#167"])
    }

    fn set_state(w: &World, state: &str) {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "UPDATE states SET state = ?1 WHERE tbl = 'pr' AND key = 'orders#167'",
            [state],
        )
        .unwrap();
    }

    #[test]
    fn the_watch_unblocks_the_idle_fix_session_and_gives_up_the_rebase() {
        let (w, _) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        git(&w.s, &folder, &["rm", "-q", "-f", "staged.txt"]);
        let fix = fix_session_in(&w, &folder);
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
        let fix = fix_session_in(&w, &folder);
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

    /// orders#167 behind main, its rebase given up so the folder is clean, and an idle fix session in it.
    fn fix_session_in_a_clean_folder() -> (World, PathBuf, String) {
        let (w, _) = clashing_and_behind(OFF);
        let folder = stop_a_rebase(&w);
        git(&w.s, &folder, &["rebase", "--abort"]);
        assert!(!rebasing(&w.s));
        let fix = fix_session_in(&w, &folder);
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

    /// orders#167 behind main with Auto-rebase off: nothing runs, and the PR waits.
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

    /// Past Behind main's 25 minutes, long after the state began.
    const LATE: &str = "2030-01-01T00:00:00Z";

    fn check_at(w: &World, now: &str) {
        let run = w.s.prw_with(&[("PRW_NOW", now)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    /// The watch sessions that look at PR 167.
    fn watches(w: &World) -> Vec<Value> {
        w.sessions()
            .into_iter()
            .filter(|one| one["kind"] == "watch" && one["key"] == "orders#167")
            .collect()
    }

    #[test]
    fn a_late_pr_the_read_did_not_move_gets_one_look_by_the_watch() {
        let w = behind_and_waiting();
        check_at(&w, LATE);
        assert_eq!(watches(&w).len(), 1, "{:?}", w.sessions());
        check_at(&w, LATE);
        check_at(&w, LATE);
        assert_eq!(watches(&w).len(), 1, "one look a stay: {:?}", w.sessions());
        assert_eq!(state(&w.s), "behind_main", "the watch moves nothing itself");
    }

    /// How many looks the note of orders#167 holds.
    fn looks_of_167(w: &World) -> usize {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let kept: String = db
            .query_row(
                "SELECT value FROM serve WHERE name = 'note:watchlooks:orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap_or_else(|_| "[]".into());
        serde_json::from_str::<Vec<i64>>(&kept).unwrap().len()
    }

    #[test]
    fn a_look_that_moved_nothing_is_followed_by_another_when_it_is_over() {
        let w = behind_and_waiting();
        check_at(&w, LATE);
        assert_eq!(looks_of_167(&w), 1, "{:?}", w.sessions());
        check_at(&w, LATE);
        assert_eq!(looks_of_167(&w), 1, "no second look while one runs");
        let id = watches(&w)[0]["id"].as_str().unwrap().to_string();
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute("UPDATE sessions SET state = 'ended' WHERE id = ?1", [&id])
            .unwrap();
        drop(db);
        check_at(&w, LATE);
        assert_eq!(
            looks_of_167(&w),
            2,
            "the stay is read again: {}",
            actions(&w)
        );
        assert_eq!(state(&w.s), "behind_main");
    }

    #[test]
    fn a_note_by_the_watch_leaves_the_stay_alone_and_no_look_follows() {
        let w = behind_and_waiting();
        check_at(&w, LATE);
        let id = watches(&w)[0]["id"].as_str().unwrap().to_string();
        let noted =
            w.s.prw(&["watch", "note", "orders#167", "it", "ends", "by", "itself"]);
        assert_eq!(noted.code, 0, "{}", noted.err);
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute("UPDATE sessions SET state = 'ended' WHERE id = ?1", [&id])
            .unwrap();
        drop(db);
        check_at(&w, LATE);
        check_at(&w, LATE);
        assert_eq!(looks_of_167(&w), 1, "no look after a note: {}", actions(&w));
        assert_eq!(state(&w.s), "behind_main");
    }

    /// The key's 3 looks of the last 12 hours are used, so the next read at the limit sends the PR to Your call.
    fn looks_used(w: &World) {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:watchlooks:orders#167', ?1)",
            [json!([1_893_423_200i64, 1_893_433_200i64, 1_893_443_200i64]).to_string()],
        )
        .unwrap();
    }

    #[test]
    fn the_fourth_look_in_12_hours_sends_the_pr_to_your_call() {
        let w = behind_and_waiting();
        looks_used(&w);
        check_at(&w, LATE);
        assert!(watches(&w).is_empty(), "{:?}", w.sessions());
        assert_eq!(state(&w.s), "your_call", "{}", actions(&w));
    }

    /// orders#167 clean on GitHub and kept in `state_id`, with its looks used.
    fn clean_in(state_id: &str) -> World {
        let w = World::new(OFF);
        let remote = common::gitworld::remote(&w.s);
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        check(&w.s);
        set_state(&w, state_id);
        looks_used(&w);
        w
    }

    #[test]
    fn a_pr_in_review_past_its_limit_that_nobody_moves_goes_to_your_call() {
        let w = clean_in("in_review");
        check_at(&w, LATE);
        assert_eq!(state(&w.s), "your_call", "{}", actions(&w));
    }

    #[test]
    fn a_pr_in_review_whose_review_session_began_and_ended_goes_to_your_call_by_the_app_after_the_looks(
    ) {
        let w = clean_in("in_review");
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        // a review session that began after the state and ended: the world read finds it began, so only the call is left
        db.execute(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES ('r1', 'review', 'orders#167', 'orders#167', '', '', '', 1, 'ended', 9999999999)",
            [],
        )
        .unwrap();
        drop(db);
        check_at(&w, LATE);
        assert_eq!(state(&w.s), "your_call", "{}", actions(&w));
        let log = actions(&w);
        assert!(
            log.contains("read before Your call: no review session lives, GitHub"),
            "{log}"
        );
        assert!(!log.contains("none started"), "{log}");
    }
}

pub(crate) mod rebase_unsaved {
    //! A rebase whose checkout holds unsaved changes left from an earlier session stops at once: the PR is in Your call
    //! with the reason (Keep or Throw away is on its card), one line in the actions log, and no second try for the same
    //! heads. `prw` as a program with real git on a temp remote.
    use crate::common;

    use common::ghworld::{answer, mine, open_prs_with};
    use common::gitworld::{git, kept, remote, BRANCH};
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use std::path::PathBuf;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true}}"#;
    const WHY: &str = "Unsaved changes left from an earlier session";

    /// PR 167 behind main, its checkout behind the PR's head with an unsaved file; one check has run.
    pub fn dirty_and_behind() -> (Sandbox, PathBuf) {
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
            vec![answer(&["api"], &["issues/167/comments"], "{}".into())],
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
        let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "throw"});
        let said = server.api("POST", "/api/action", &body).json();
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
        let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "throw"});
        let said = server.api("POST", "/api/action", &body).json();
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(kept(&s, "orders#167")["state"], before);
    }

    #[test]
    fn rebase_now_on_real_leftover_files_refuses_at_its_question_and_its_press_and_moves_nothing() {
        let (s, folder) = dirty_and_behind();
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(kept(&s, "orders#167")["state"], "your_call");
        let server = Server::start(&s, &[]);
        for ask in [true, false] {
            let body = json!({"action": "rebase-now", "prs": ["orders#167"], "ask": ask});
            let got = server.api("POST", "/api/action", &body);
            let said = got.json();
            assert_eq!((got.code, &said["ok"]), (400, &json!(false)), "{said}");
            assert_eq!(
                said["message"],
                "orders #167: Leftover files block the rebase: Set aside or Keep, in the ⋯ menu"
            );
        }
        server.stop();
        assert_eq!(kept(&s, "orders#167")["state"], "your_call");
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        let lifted: i64 = db
            .query_row(
                "SELECT count(*) FROM moves WHERE key = 'orders#167' AND event = 'rebase_again'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(lifted, 0, "the PR never went to Behind main and back");
        assert_eq!(
            std::fs::read_to_string(folder.join("b.txt")).unwrap(),
            "my fix\n"
        );
    }
}

mod checkout_dirty {
    //! A PR's checkout with unsaved changes, behind the PR's head: with a live session in it the session's owner is working
    //! there; with none the changes are left from an earlier session, and Keep or Throw away moves it to the head.
    //! `prw` as a program with real git on a temp remote and the fake claude.
    use crate::common;

    use common::gitworld::{git, picture, remote, send, Remote};
    use common::server::Server;
    use common::{wait, World, CONFIG};
    use serde_json::json;
    use std::path::{Path, PathBuf};

    /// The checkout at the PR's head with `b.txt` edited, then a teammate's push: the checkout is behind and dirty.
    fn behind_and_dirty(w: &World) -> (Remote, PathBuf, String) {
        let remote = remote(&w.s);
        send(&w.s, vec![picture(&remote.head, json!({}))]);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = PathBuf::from(run.out.trim());
        std::fs::write(folder.join("b.txt"), "my fix\n").unwrap();
        let theirs = remote.teammate_pushes(&w.s);
        send(&w.s, vec![picture(&theirs, json!({}))]);
        (remote, folder, theirs)
    }

    #[test]
    fn a_dirty_checkout_with_no_session_says_the_changes_are_left_from_an_earlier_session() {
        let w = World::new(CONFIG);
        behind_and_dirty(&w);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_ne!(run.code, 0);
        assert!(
            run.err
                .contains("Unsaved changes left from an earlier session"),
            "{}",
            run.err
        );
        assert!(
            !run.err.contains("its owner is working there"),
            "{}",
            run.err
        );
    }

    #[test]
    fn a_dirty_checkout_with_a_live_session_keeps_its_owner_is_working_there() {
        let w = World::new(CONFIG);
        let (_, folder, _) = behind_and_dirty(&w);
        w.start(
            "fix167",
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "PRJ-1",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        let run = w.s.prw(&["checkout", "orders", "167"]);
        assert_ne!(run.code, 0);
        assert!(
            run.err.contains("its owner is working there"),
            "{}",
            run.err
        );
    }

    #[test]
    fn keep_moves_a_change_that_does_not_clash_onto_the_head_staged() {
        let w = World::new(CONFIG);
        let (_, folder, theirs) = behind_and_dirty(&w);
        let run = w.s.prw(&["checkout-keep", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), theirs);
        assert_eq!(
            git(&w.s, &folder, &["diff", "--cached", "--name-only"]),
            "b.txt"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("b.txt")).unwrap(),
            "my fix\n"
        );
    }

    #[test]
    fn keep_that_clashes_with_the_head_says_so_and_leaves_the_checkout_as_it_is() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        send(&w.s, vec![picture(&remote.head, json!({}))]);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        let folder = PathBuf::from(run.out.trim());
        let before = remote.head.clone();
        std::fs::write(folder.join("mate.txt"), "mine\n").unwrap();
        let theirs = remote.teammate_pushes(&w.s);
        send(&w.s, vec![picture(&theirs, json!({}))]);
        let run = w.s.prw(&["checkout-keep", "orders", "167"]);
        assert_ne!(run.code, 0);
        assert!(run.err.contains("clash"), "{}", run.err);
        assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), before);
        assert_eq!(
            std::fs::read_to_string(folder.join("mate.txt")).unwrap(),
            "mine\n"
        );
    }

    #[test]
    fn throw_away_leaves_a_clean_checkout_at_the_head() {
        let w = World::new(CONFIG);
        let (_, folder, theirs) = behind_and_dirty(&w);
        let run = w.s.prw(&["checkout-throw", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), theirs);
        assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");
        assert_eq!(
            std::fs::read_to_string(folder.join("b.txt")).unwrap(),
            "the thing\n"
        );
    }

    /// A new file beside the edit: both are left over.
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
    fn throw_away_on_a_clean_checkout_makes_no_stash() {
        let w = World::new(CONFIG);
        let (_, folder, _) = behind_and_dirty(&w);
        git(&w.s, &folder, &["checkout", "--", "b.txt"]);
        let run = w.s.prw(&["checkout-throw", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(git(&w.s, &folder, &["stash", "list"]), "");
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

    /// Reading the card runs `git status` in the checkout; it must not take the index lock to save refreshed file data,
    /// or a press of Throw away at the same time fails with "could not write index".
    #[test]
    fn reading_the_card_leaves_the_checkouts_index_as_it_is() {
        let w = World::new(CONFIG);
        let (_, folder, _) = behind_and_dirty(&w);
        let ahead = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
        std::fs::File::options()
            .write(true)
            .open(folder.join("a.txt"))
            .unwrap()
            .set_modified(ahead)
            .unwrap();
        let index = git(
            &w.s,
            &folder,
            &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        );
        let before = std::fs::read(&index).unwrap();
        let server = Server::start(&w.s, &[]);
        let said = server.api("GET", "/api/status", &json!({}));
        server.stop();
        assert_eq!(said.code, 200, "{}", said.body);
        assert!(
            std::fs::read(&index).unwrap() == before,
            "the index changed"
        );
    }

    /// The card's button as the page sends it.
    fn press(server: &Server, what: &str) -> serde_json::Value {
        let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": what});
        server.api("POST", "/api/action", &body).json()
    }

    #[test]
    fn the_keep_button_moves_the_changes_onto_the_head_and_starts_a_fix_session_there() {
        let w = World::new(CONFIG);
        let (_, folder, theirs) = behind_and_dirty(&w);
        let server = Server::start(&w.s, &[]);
        let said = press(&server, "keep");
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), theirs);
        assert_eq!(
            git(&w.s, &folder, &["diff", "--cached", "--name-only"]),
            "b.txt"
        );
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
    fn the_keep_button_that_clashes_says_so_and_starts_no_session() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        send(&w.s, vec![picture(&remote.head, json!({}))]);
        let run = w.s.prw(&["checkout", "orders", "167"]);
        let folder = PathBuf::from(run.out.trim());
        std::fs::write(folder.join("mate.txt"), "mine\n").unwrap();
        let theirs = remote.teammate_pushes(&w.s);
        send(&w.s, vec![picture(&theirs, json!({}))]);
        let server = Server::start(&w.s, &[]);
        let said = press(&server, "keep");
        server.stop();
        assert_eq!(said["ok"], false, "{said}");
        assert!(
            said["message"].as_str().unwrap().contains("clash"),
            "{said}"
        );
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        assert_eq!(
            std::fs::read_to_string(folder.join("mate.txt")).unwrap(),
            "mine\n"
        );
    }

    #[test]
    fn the_throw_away_button_leaves_a_clean_checkout_at_the_head() {
        let w = World::new(CONFIG);
        let (_, folder, theirs) = behind_and_dirty(&w);
        let server = Server::start(&w.s, &[]);
        let said = press(&server, "throw");
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(git(&w.s, &folder, &["rev-parse", "HEAD"]), theirs);
        assert_eq!(git(&w.s, &folder, &["status", "--porcelain"]), "");
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    }
}

mod trial_fills_base {
    //! The trial merge fills the picture's base head, how far behind and the fork point, so a PR behind main is drawn with
    //! Rebase now even when the repo's Stale main check is green (the old red-check read was the only one to fill them).
    use crate::common;

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{git, remote, BRANCH};
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    /// The card of #167 after one check, its Stale main check green.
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

mod rebase_error_words {
    #[test]
    fn the_rebase_errors_keep_their_words() {
        use prw_core::wire::refused;
        use prw_rebase::Error;
        assert_eq!(Error::Git("git said".into()).to_string(), "git said");
        assert_eq!(
            Error::Sessions(prw_sessions::Error::NotKept("s1".into())).to_string(),
            "s1 is not kept"
        );
        assert_eq!(
            Error::Held("api#1 is yours".into()).to_string(),
            "api#1 is yours"
        );
        assert_eq!(Error::from(refused("kept")).to_string(), "kept");
        let held = Error::HeldBy {
            id: "fix-1".into(),
            key: "api#1".into(),
        };
        assert_eq!(held.to_string(), "fix-1 holds api#1");
        assert_eq!(Error::NotFetched.to_string(), "its head is not fetched");
        assert_eq!(Error::NotEnded.to_string(), "the rebase did not end");
        let pushed = Error::from(prw_push::Error::Refused("rejected".into()));
        assert_eq!(pushed.to_string(), "rejected");
        let none = Error::NoConflictSession {
            nice: "api#1".into(),
            why: Box::new(Error::NotEnded),
        };
        assert_eq!(
            none.to_string(),
            "api#1 conflicts with main, and its conflict session did not start: the rebase did not end"
        );
        let none = Error::NoSession {
            key: "api#1".into(),
            why: Box::new(Error::NotEnded),
        };
        assert_eq!(
            none.to_string(),
            "api#1: no conflict session: the rebase did not end"
        );
    }
}
