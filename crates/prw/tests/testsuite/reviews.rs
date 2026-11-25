//! The reviews of prw: passes on others' PRs, the private review of your own PR, the threads of your PR, the review
//! fields on the cards, and review news. Settled by running prw with the fake gh and the fake claude.

mod cards {
    //! Parity check, part 2, the reviews group, part d: what the page reads of the review fields on the cards (Part D of
    //! dev/specs/rust-parity.md): `prw serve` is run and the status field is read; the test shows what the field holds.
    use crate::common;
    use crate::common::fixworld::{at, my_card, told, B};
    use crate::common::privateworld as private;
    use crate::common::reviewsworld::{bash, card, running, serve, status};
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::reviewsworld::{check, github, CONFIG as REVIEWS, T1, T1_5};
    use common::{wait, World};
    use serde_json::json;
    use testkit::Sandbox;

    const RULED: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "rules": [{"author": "bob", "review_level": "none"}],
    "auto_review": {"on": true, "max_lines": 100, "at_once": {"prs": 1, "mine": 1}}}"#;

    fn others_world(w: &World) {
        let prs = [
            (201, node(201, "ann", "Fix a thing", json!({}))),
            (202, node(202, "bob", "Fix a thing", json!({}))),
        ];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "201\n202\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    #[test]
    fn a_card_of_anothers_pr_has_its_level_and_why_the_rule_gave_it() {
        let w = World::new(RULED);
        others_world(&w);
        check(&w, T1);
        let server = serve(&w, T1_5);
        let bob = card(&status(&server), 202);
        server.stop();
        assert_eq!(
            bob["level"], "none",
            "level {} levelWhy {}",
            bob["level"], bob["levelWhy"]
        );
        assert_eq!(bob["levelWhy"], "bob", "levelWhy {}", bob["levelWhy"]);
    }

    #[test]
    fn the_private_review_object_names_its_head_its_fixed_and_its_ticket() {
        let (w, remote) = private::world();
        let (_, file) = private::begin(&w, T1);
        let found = json!([private::finding("A thing", json!({}))]);
        assert_eq!(
            private::finish(
                &w,
                &file,
                &remote.head,
                json!({"findings": found, "summary": "one"})
            )
            .code,
            0
        );
        let review = private::card(&w, T1_5)["review"].clone();
        assert_eq!(review["head"], remote.head.as_str(), "{review}");
        assert_eq!(review["ticket"], "ORD-5", "{review}");
        assert!(review["fixed"].is_array(), "{review}");
        assert!(review["reviewedAt"].is_string(), "{review}");
    }

    #[test]
    fn a_finding_that_went_to_you_is_a_call_and_its_debate_is_in_settle() {
        let w = told();
        assert_eq!(
            at(
                &w,
                B,
                &[
                    "settled",
                    "orders",
                    "167",
                    "f1",
                    "no-change",
                    "Is it needed?"
                ]
            )
            .code,
            0
        );
        let debating = my_card(&w, B)["settle"].clone();
        let job = common::gitworld::kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let call = [
            "state",
            "item",
            "orders#167",
            "f1",
            "your_call",
            "--by",
            "you",
            "--job",
            &job,
        ];
        assert_eq!(at(&w, B, &call).code, 0);
        let mine = my_card(&w, B);
        assert!(debating.is_object(), "settle while debating: {debating}");
        assert_eq!(
            mine["calls"].as_array().map(Vec::len),
            Some(1),
            "calls {}",
            mine["calls"]
        );
    }

    #[test]
    fn a_teammates_thread_keeps_what_your_session_said_of_it() {
        let w = told();
        let said = [
            "settled",
            "orders",
            "167",
            "t-1",
            "no-change",
            "outside the ticket",
            "--reply",
            "Not in this PR.",
        ];
        assert_eq!(at(&w, B, &said).code, 0);
        let thread = my_card(&w, B)["fromReviewers"]["threads"][0].clone();
        assert_eq!(thread["said"]["state"], "not changed", "{thread}");
    }

    #[test]
    fn a_pass_cut_off_by_the_network_drop_is_paused() {
        let w = World::new(REVIEWS);
        github(&w);
        check(&w, T1);
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "201")]);
        w.s.prw(&[
            "send",
            session_id(Kind::Review, "", "orders", "201"),
            "API Error: Unable to connect to API (ConnectionRefused)",
        ]);
        std::thread::sleep(std::time::Duration::from_millis(500));
        w.s.world(&json!({"answers": [{"args": [], "stderr": "error connecting to api.github.com", "code": 1}]}).to_string());
        *w.now.borrow_mut() = T1_5.into();
        let _ = w.run(
            &[("PRW_ZONE_OFFSET_MINUTES", "0")],
            "",
            &["check", "--once"],
        );
        let server = serve(&w, T1_5);
        let paused = card(&status(&server), 201)["background"]["paused"].clone();
        assert!(
            paused.is_string(),
            "the pass is paused by the drop: {paused}"
        );
        // GitHub answers again: the next check lets it go on first, in its own session.
        github(&w);
        check(&w, T1_5);
        let goes_on = card(&status(&server), 201)["background"].clone();
        server.stop();
        assert!(goes_on["paused"].is_null(), "it goes on: {goes_on}");
        assert_eq!(
            running(&w),
            [session_id(Kind::Review, "", "orders", "201")],
            "in its own session"
        );
    }

    #[test]
    fn a_queued_pass_starts_from_the_serving_program_alone() {
        let w = World::new(&REVIEWS.replace("\"check_interval\": 0", "\"check_interval\": 60"));
        github(&w);
        let server = serve(&w, T1);
        assert!(
            wait(|| running(&w) == [session_id(Kind::Review, "", "orders", "201")]),
            "serve ticks the passes: {:?}",
            running(&w)
        );
        server.stop();
    }

    #[test]
    fn a_step_refused_to_a_background_session_is_in_the_errors_panel() {
        let s = Sandbox::new(common::PRW);
        let run = bash(&s, "gh pr merge 12");
        assert_eq!(run.code, 2, "{}", run.err);
        let errors = s.prw(&["errors", "--json"]);
        assert!(
            errors.out.contains("refused") || errors.out.contains("gh pr merge"),
            "{} {}",
            errors.out,
            errors.err
        );
    }
}
mod news {
    //! Review news, end to end (dev/specs/rust-parity.md): what others say or do after your pass began is news once. A pass
    //! that read the PR is for the next word only; the pass for news is not refused as a duplicate of the head.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::gitworld::{remote, BRANCH};
    use common::reviewsworld::{check, pass_201, CONFIG, T1, T1_10, T1_5};
    use common::ticketworld::prompt;
    use common::World;
    use serde_json::{json, Value};

    fn session_name() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }

    /// GitHub's world: PR 201 of ann, as `extra` changes it, and what a pass on it reads and posts.
    fn world(w: &World, extra: Value) {
        let prs = [(201, node(201, "ann", "Fix a thing", extra))];
        let mut answers = vec![
            answer(
                &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
                &[],
                "201\n".into(),
            ),
            answer(
                &["api", "graphql"],
                &["name=orders"],
                world_for(&prs).to_string(),
            ),
        ];
        answers.extend(pass_201());
        w.s.world(&json!({ "answers": answers }).to_string());
    }

    /// The state of PR 201 in prw's table.
    fn state(w: &World) -> String {
        let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
        let row = list["states"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["key"] == "orders#201")
            .cloned();
        row.expect("orders#201 kept")["state"]
            .as_str()
            .unwrap()
            .into()
    }

    fn said(at: &str) -> Value {
        json!({"comments": {"nodes": [{"id": "c1", "url": "https://github.com/acme/orders/pull/201#c1", "createdAt": at,
        "body": "I changed it, please look again.", "isMinimized": false,
        "author": {"login": "ann", "__typename": "User", "name": "Ann"}}]}})
    }

    fn as_session(w: &World, now: &str, words: &[&str]) -> testkit::Run {
        *w.now.borrow_mut() = now.into();
        w.run(
            &[
                ("PR_WATCH_BACKGROUND", session_name()),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
            "",
            words,
        )
    }

    /// The pass on 201 as its session runs it: start, then end at the head with a comment verdict.
    fn run_pass(w: &World, now: &str) {
        start_pass(w, now);
        end_pass(w, now);
    }

    fn start_pass(w: &World, now: &str) -> String {
        let start = as_session(w, now, &["review", "start-pass", "orders", "201"]);
        assert_eq!(start.code, 0, "start-pass: {}", start.err);
        start.out
    }

    fn end_pass(w: &World, now: &str) {
        end_pass_at(w, now, "h201");
    }

    fn end_pass_at(w: &World, now: &str, head: &str) {
        as_session(
            w,
            now,
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        let end = as_session(
            w,
            now,
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                head,
                "--verdict",
                "comment",
            ],
        );
        assert_eq!(end.code, 0, "end-pass: {}", end.err);
    }

    fn log(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    /// `n` comments of ann, one minute apart from 10:01.
    fn many(n: usize) -> Value {
        let nodes: Vec<Value> = (0..n)
            .map(|i| json!({"id": format!("c{i}"), "url": format!("https://github.com/acme/orders/pull/201#c{i}"),
            "createdAt": format!("2026-11-02T10:{:02}:00Z", i + 1), "body": "again", "isMinimized": false,
            "author": {"login": "ann", "__typename": "User", "name": "Ann"}}))
            .collect();
        json!({"comments": {"nodes": nodes}})
    }

    /// A thread `by` opened and resolved, as GitHub lists it.
    fn resolved_thread(by: &str) -> Value {
        json!({"reviewThreads": {"nodes": [{"id": "t1", "isResolved": true, "resolvedBy": {"login": by},
            "isOutdated": false, "path": "src/a.rs", "line": 4,
            "comments": {"nodes": [{"databaseId": 1, "author": {"login": by}, "body": "Rename it.",
                "url": "https://github.com/acme/orders/pull/201#discussion_r1"}]}}]}})
    }

    #[test]
    fn a_thread_another_reviewer_resolved_starts_one_pass_naming_them() {
        let w = World::new(CONFIG);
        world(&w, json!({}));
        check(&w, T1);
        run_pass(&w, T1);
        world(&w, resolved_thread("roman"));
        check(&w, T1_5);
        assert_eq!(state(&w), "in_review", "a pass for the resolved thread");
        let out = start_pass(&w, T1_5);
        assert!(
            out.contains("new: roman, resolved thread, \"Rename it.\""),
            "{out}"
        );
        end_pass(&w, T1_5);
        check(&w, T1_10);
        assert_eq!(state(&w), "waits_for_github", "once per resolved thread");
    }

    /// Guard: an approval with no text is no news.
    #[test]
    fn a_bare_approval_after_the_pass_queues_nothing() {
        let w = World::new(CONFIG);
        world(&w, json!({}));
        check(&w, T1);
        run_pass(&w, T1);
        let approval = json!({"reviews": {"nodes": [{"id": "r1", "state": "APPROVED", "body": "",
            "submittedAt": "2026-11-02T10:03:00Z", "createdAt": "2026-11-02T10:03:00Z",
            "url": "https://github.com/acme/orders/pull/201#pullrequestreview-1",
            "author": {"login": "bo"}, "commit": {"oid": "h201"}}]}});
        world(&w, approval);
        check(&w, T1_5);
        assert_eq!(state(&w), "waits_for_github");
    }

    /// A first pass that read the PR, then ann's words: the next check queues a pass for them.
    fn news_queued(w: &World, words: Value) {
        world(w, json!({}));
        check(w, T1);
        run_pass(w, T1);
        world(w, words);
        check(w, T1_5);
        assert_eq!(state(w), "in_review", "a pass for what came since");
    }

    #[test]
    fn a_word_after_the_pass_began_starts_one_pass_for_it_and_the_same_word_no_second() {
        let w = World::new(CONFIG);
        world(&w, json!({}));
        check(&w, T1);
        run_pass(&w, T1);
        check(&w, T1_5);
        assert_eq!(
            state(&w),
            "waits_for_github",
            "the head is reviewed, nothing came since"
        );

        // ann answers at 10:03: news for the next pass
        world(&w, said("2026-11-02T10:03:00Z"));
        check(&w, T1_5);
        assert_eq!(state(&w), "in_review", "a pass for what came since");
        let words = prompt(&w, "rev", 1);
        assert!(
            words.contains("It is for what came since your review of h201: ann"),
            "{words}"
        );
        // it takes the head its earlier pass reviewed, without --full
        run_pass(&w, T1_5);

        // the same word is not news again: it came before this pass began (10:05)
        check(&w, T1_10);
        assert_eq!(state(&w), "waits_for_github", "once per news line");
    }

    #[test]
    fn a_reply_while_a_pass_runs_starts_the_next_pass() {
        let w = World::new(CONFIG);
        world(&w, json!({}));
        check(&w, T1);
        start_pass(&w, T1);
        // ann answers at 10:03, while the pass runs; the pass ends at 10:05 without having read it
        world(&w, said("2026-11-02T10:03:00Z"));
        end_pass(&w, T1_5);
        check(&w, T1_10);
        assert_eq!(state(&w), "in_review", "the reply is news after the pass");
    }

    #[test]
    fn a_pass_for_news_prints_since_and_the_new_word_with_its_link() {
        let w = World::new(CONFIG);
        news_queued(&w, said("2026-11-02T10:03:00Z"));
        let out = start_pass(&w, T1_5);
        assert!(
            out.contains("since: h201 reviewed at 2026-11-02T10:00:00Z\n"),
            "{out}"
        );
        assert!(
            out.contains(
                "new: ann, comment, 2026-11-02T10:03:00Z, https://github.com/acme/orders/pull/201#c1\n"
            ),
            "{out}"
        );
    }

    #[test]
    fn twelve_new_words_print_as_ten_and_2_more() {
        let w = World::new(CONFIG);
        news_queued(&w, many(12));
        let out = start_pass(&w, T1_5);
        assert_eq!(out.matches("\nnew: ann, comment").count(), 10, "{out}");
        assert!(out.ends_with("and 2 more\n"), "{out}");
    }

    #[test]
    fn a_pass_queued_for_news_logs_who_when_and_the_mark() {
        let w = World::new(CONFIG);
        news_queued(&w, said("2026-11-02T10:03:00Z"));
        assert!(
            log(&w).contains(
                "orders#201 queued for news, ann 2026-11-02T10:03:00Z, mark 2026-11-02T10:00:00Z"
            ),
            "{}",
            log(&w)
        );
    }

    /// PR 201 of ann at the remote's `head`, a branch of the temp remote.
    fn world_at(w: &World, head: &str) {
        world_at_with(w, head, "MERGEABLE");
    }

    /// `world_at`, with GitHub's `mergeable` answer for the PR.
    fn world_at_with(w: &World, head: &str, mergeable: &str) {
        let fields = json!({"headRefOid": head, "headRefName": BRANCH, "mergeable": mergeable});
        let prs = [(201, node(201, "ann", "Fix a thing", fields))];
        let mut answers = vec![
            answer(
                &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
                &[],
                "201\n".into(),
            ),
            answer(
                &["api", "graphql"],
                &["name=orders"],
                world_for(&prs).to_string(),
            ),
            answer(
                &["api", "repos/acme/orders/pulls/201"],
                &[],
                format!("open\t{head}\tann\tmain\n"),
            ),
        ];
        answers.extend(pass_201().into_iter().skip(1));
        w.s.world(&json!({ "answers": answers }).to_string());
    }

    /// A pass read the PR at its first head; a teammate then rebased the branch (b.txt amended when `amend`); the second
    /// pass's start words.
    fn after_a_rebase(amend: Option<&str>) -> String {
        let w = World::new(CONFIG);
        let r = remote(&w.s);
        world_at(&w, &r.head);
        check(&w, T1);
        start_pass(&w, T1);
        end_pass_at(&w, T1, &r.head);
        r.main_moves(&w.s, "c.txt", "main moves\n");
        let new = r.teammate_rebases(&w.s, 201, amend);
        world_at(&w, &new);
        check(&w, T1_5);
        assert_eq!(state(&w), "in_review", "a pass for the new head");
        start_pass(&w, T1_5)
    }

    /// Guard (green before its commit): a pass ended on the old head, which then conflicted with main; the teammate's
    /// rebase clears the conflict and pushes a new head: a pass queues for it.
    #[test]
    fn a_rebase_that_clears_a_conflict_starts_a_pass() {
        let w = World::new(CONFIG);
        let r = remote(&w.s);
        world_at(&w, &r.head);
        check(&w, T1);
        start_pass(&w, T1);
        end_pass_at(&w, T1, &r.head);
        world_at_with(&w, &r.head, "CONFLICTING");
        check(&w, T1_5);
        assert_eq!(state(&w), "waits_for_github", "the old head was reviewed");
        r.main_moves(&w.s, "c.txt", "main moves\n");
        let new = r.teammate_rebases(&w.s, 201, None);
        world_at_with(&w, &new, "MERGEABLE");
        check(&w, T1_10);
        assert_eq!(state(&w), "in_review", "a pass for the new head");
        assert!(
            start_pass(&w, T1_10).contains("after the rebase:"),
            "the pass reads the rebase"
        );
    }

    #[test]
    fn a_rebase_with_no_patch_change_prints_the_range_diff_line() {
        let out = after_a_rebase(None);
        assert!(
            out.contains("after the rebase: no patch changed\n"),
            "{out}"
        );
        assert!(out.contains(" = "), "{out}");
    }

    #[test]
    fn a_rebase_that_changes_a_patch_prints_the_changed_pair() {
        let out = after_a_rebase(Some("the other thing\n"));
        assert!(
            out.contains("after the rebase: these patches changed\n"),
            "{out}"
        );
        assert!(out.contains(" ! "), "{out}");
    }
}
mod passes {
    //! Parity check, part 2 (dev/specs/rust-parity.md): the unsure lines of the reviews group, settled by running prw. This
    //! file: the review passes of other people's PRs (queue, holds, news, limits, tools). One small test per behaviour of
    //! the old app; a test that fails is ignored and names the item that un-ignores it.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{
        bash, card, check, github, reviewed_pr, running, serve, status, CONFIG, T1, T1_5,
    };
    use common::{wait, World};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    #[test]
    fn a_pr_held_by_the_switch_is_taken_again_when_the_switch_goes_on() {
        let w = World::new(CONFIG);
        github(&w);
        w.s.config(&CONFIG.replace(
            "\"on\": true, \"max_lines\"",
            "\"on\": false, \"max_lines\"",
        ));
        check(&w, T1);
        assert!(running(&w).is_empty(), "Automatic review is off");
        // the switch goes on: the same PR, with no new event, is taken at the next check
        w.s.config(CONFIG);
        check(&w, T1_5);
        assert_eq!(
            running(&w),
            [session_id(Kind::Review, "", "orders", "201")],
            "taken again"
        );
    }

    #[test]
    fn a_pr_held_by_the_size_limit_is_taken_again_when_the_limit_is_raised() {
        let w = World::new(CONFIG);
        github(&w);
        w.s.config(&CONFIG.replace("\"max_lines\": 100", "\"max_lines\": 10"));
        check(&w, T1);
        assert!(running(&w).is_empty(), "12 lines are over the limit of 10");
        w.s.config(CONFIG);
        check(&w, T1_5);
        assert_eq!(
            running(&w),
            [session_id(Kind::Review, "", "orders", "201")],
            "taken again"
        );
    }

    fn turn_of_205(w: &World) -> String {
        let server = serve(w, T1_5);
        let turn = card(&status(&server), 205)["turn"]
            .as_str()
            .unwrap()
            .to_string();
        server.stop();
        turn
    }

    #[test]
    fn a_head_reviewed_with_nothing_new_since_is_not_taken_again() {
        let w = World::new(CONFIG);
        reviewed_pr(&w, json!({}));
        check(&w, T1);
        assert!(running(&w).is_empty(), "no pass for a reviewed head");
        // as the old app reads it: no pass of its own ended here (it keeps a mark per PR), so the PR is still new to it
        assert_eq!(
            turn_of_205(&w),
            "me",
            "no pass ended on it: the old app calls it new"
        );
    }

    #[test]
    fn a_review_may_read_and_search_but_not_browse_or_run_a_command_through_find() {
        let s = Sandbox::new(common::PRW);
        assert_eq!(bash(&s, "gh pr view 12").code, 0);
        assert_eq!(bash(&s, "grep -rn total .").code, 0);
        assert_eq!(bash(&s, "find . -name a.txt").code, 0);
        for refused in [
            "gh browse",
            "find . -delete",
            "find . -name a -exec rm {} +",
        ] {
            let run = bash(&s, refused);
            assert_eq!(run.code, 2, "{refused}: {}", run.err);
        }
    }

    #[test]
    fn a_review_may_read_dev_null_but_no_other_device() {
        let s = Sandbox::new(common::PRW);
        let run = bash(&s, "grep -n x /dev/null");
        assert_eq!(run.code, 0, "{}", run.err);
        let run = bash(&s, "cat /dev/disk0");
        assert_eq!(run.code, 2, "{}", run.err);
    }

    #[test]
    fn a_review_may_not_open_a_page_in_your_browser_with_web() {
        let s = Sandbox::new(common::PRW);
        for refused in [
            "gh pr view 12 --web",
            "gh pr view 12 -w",
            "gh run view 5 --web",
        ] {
            let run = bash(&s, refused);
            assert_eq!(run.code, 2, "{refused} opens a page: {}", run.err);
        }
    }

    #[test]
    fn a_review_session_is_started_in_dont_ask_mode() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let args = w.launched("rev")["args"].clone();
        assert_eq!(
            common::flag(args.as_array().unwrap(), "--permission-mode"),
            "dontAsk"
        );
    }

    /// The permission rules a review session is started with (its `--settings`).
    fn allowed(w: &World) -> Vec<String> {
        let args = w.launched("rev")["args"].clone();
        let settings = common::flag(args.as_array().unwrap(), "--settings");
        let settings: Value = serde_json::from_str(settings).unwrap();
        settings["permissions"]["allow"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| rule.as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_review_is_started_with_the_skill_and_the_gh_and_git_reads() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let rules = allowed(&w);
        for rule in [
            "Skill(prw-pr-review)",
            "Bash(gh pr view:*)",
            "Bash(git diff:*)",
        ] {
            assert!(rules.contains(&rule.to_string()), "{rule}: {rules:?}");
        }
    }

    #[test]
    fn a_review_may_read_the_public_spec_pages() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let rules = allowed(&w);
        for site in ["swagger.io", "spec.openapis.org"] {
            let rule = format!("WebFetch(domain:{site})");
            assert!(rules.contains(&rule), "{rule}: {rules:?}");
        }
    }

    #[test]
    fn a_pass_that_meets_the_plan_limit_stops_and_waits_for_the_reset() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "201")]);
        // the session's screen shows Claude Code's own answer
        w.s.prw(&[
            "send",
            session_id(Kind::Review, "", "orders", "201"),
            "You've hit your session limit · resets 9pm (Europe/Chisinau)",
        ]);
        std::thread::sleep(std::time::Duration::from_millis(500));
        check(&w, T1_5);
        assert!(
            wait(|| w.state_of(session_id(Kind::Review, "", "orders", "201")) == "ended"),
            "the pass stops, goes back in its queue and waits for the reset; it is {}",
            w.state_of(session_id(Kind::Review, "", "orders", "201"))
        );
        let server = serve(&w, T1_5);
        let queued = card(&status(&server), 201)["queued"].clone();
        server.stop();
        assert!(queued["planUntil"].is_string(), "{queued}");
        assert_eq!(queued["held"]["reason"], "plan", "{queued}");
    }
}
mod private {
    //! Parity check, part 2, the reviews group, part b: the private review of your own PR (what its session writes and is
    //! told, when it goes out of date, who hears its report). `prw` runs as a program with real git on a temp remote, the
    //! fake gh and the fake claude.
    use crate::common;

    use common::gitworld::TITLE;
    use common::privateworld::*;
    use common::wait;
    use serde_json::json;

    #[test]
    fn a_private_review_of_your_own_draft_pauses_and_resumes() {
        let (w, remote) = world();
        begin(&w, T1);
        github_with(&w, &remote.head, TITLE, json!({"isDraft": true}));
        check(&w, T2);
        let server = serve(&w, T2);
        let word = |action: &str| json!({"action": action, "repo": "orders", "pr": 167});
        let press = |action: &str| server.api("POST", "/api/action", &word(action)).json();
        let paused = || {
            let status = server.api("GET", "/api/status", &json!({})).json();
            status["myPrs"][0]["background"]["paused"].is_string()
        };
        let (pause, in_pause) = (press("review-pause"), paused());
        let (resume, after_resume) = (press("review-resume"), paused());
        server.stop();
        assert_eq!(pause["ok"], true, "{pause}");
        assert!(in_pause, "its review is paused");
        assert_eq!(resume["ok"], true, "{resume}");
        assert!(!after_resume, "its review goes on");
    }

    #[test]
    fn the_private_review_keeps_the_ticket_criterion_by_criterion() {
        let (w, remote) = world();
        let (_, file) = begin(&w, T1);
        let acs = json!([
        {"ac": "1", "says": "A cap is refused", "verdict": "met", "file": "b.txt", "line": 1},
        {"ac": "2", "says": "The empty cap too", "verdict": "partly", "file": "b.txt", "line": 2}]);
        let found = json!([finding(
            "AC 2 not met: the empty cap is accepted",
            json!({"ac": "2"})
        )]);
        let end = finish(
            &w,
            &file,
            &remote.head,
            json!({"acs": acs, "findings": found}),
        );
        assert_eq!(end.code, 0, "{}", end.err);
        let review = card(&w, T2)["review"].clone();
        assert_eq!(
            review["acs"].as_array().map(Vec::len),
            Some(2),
            "the card's review holds the criteria: {review}"
        );
        assert_eq!(
            review["findings"][0]["ac"], "2",
            "the finding names its criterion"
        );
        assert_eq!(review["findings"][0]["severity"], "critical");
    }

    #[test]
    fn a_title_of_twelve_words_is_kept_whole_and_findings_get_the_next_ids() {
        let (w, remote) = world();
        let (start, file) = begin(&w, T1);
        assert!(start.contains("earlier findings: none"), "{start}");
        let long = "The retry never stops on a bad request and the queue grows without any end";
        let found = json!([
            finding(long, json!({})),
            finding(
                "Drop the dead line",
                json!({"line": 2, "severity": "minor"})
            ),
            finding("A third thing", json!({"line": 3})),
        ]);
        assert_eq!(
            finish(&w, &file, &remote.head, json!({"findings": found})).code,
            0
        );
        let shown = card(&w, T2)["review"]["findings"].clone();
        let ids: Vec<&str> = shown
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            ["orders-167-f1", "orders-167-f2", "orders-167-f3"],
            "{shown}"
        );
        assert_eq!(
            shown[0]["title"], long,
            "not cut to 8 words, as the old app"
        );
    }

    #[test]
    fn a_finding_whose_fix_only_narrows_the_problem_is_refused() {
        let (w, remote) = world();
        let (_, file) = begin(&w, T1);
        let found = json!([finding("Narrow fix", json!({"closes": false}))]);
        let end = finish(&w, &file, &remote.head, json!({"findings": found}));
        assert_eq!(end.code, 1, "refused with why: {} {}", end.out, end.err);
        assert!(end.err.contains("narrows"), "{}", end.err);
    }

    #[test]
    fn a_recheck_is_told_what_changed_since_the_last_review() {
        let (w, remote) = world();
        let (_, file) = begin(&w, T1);
        assert_eq!(finish(&w, &file, &remote.head, json!({})).code, 0);
        session_ends(&w);
        let pushed = remote.teammate_pushes(&w.s);
        github(&w, &pushed, TITLE);
        check(&w, T2);
        let (start, _) = begin(&w, T3);
        assert!(
            start.contains(&remote.head[..7]),
            "a recheck is told the head it reads since ({}): {start}",
            &remote.head[..7]
        );
    }

    #[test]
    fn a_report_of_a_private_review_reaches_the_story_s_session() {
        let (w, _) = world();
        let (_, _) = begin(&w, T1);
        let folder = w.folder("plan");
        let plan = w.start(
            "plan-b",
            "plan",
            &[
                "--repo",
                "orders",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        let id = plan["id"].as_str().unwrap().to_string();
        let run = session(
            &w,
            &[
                "report",
                "the refused command broke the review",
                "--pr",
                "orders",
                "167",
            ],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let heard = || std::fs::read_to_string(w.log("plan-b")).unwrap_or_default();
        assert!(
            wait(|| heard().contains("reported")),
            "{id} hears one line: ORD-5 review of #167 reported: ...; it heard {:?}",
            heard()
        );
    }
}
mod threads {
    //! Parity check, part 2, the reviews group, part c: the threads of your PR (who is told, who answers, the rounds of a
    //! debate), sessions and the network. `prw` runs as a program with the fake gh and the fake claude.
    use crate::common;

    use common::fixworld::*;
    use common::ghworld::{answer, node, world_for};
    use common::{wait, World};
    use serde_json::json;
    use testkit::Sandbox;

    #[test]
    fn the_review_has_no_word_to_answer_a_handed_change_and_the_fix_session_has() {
        let s = Sandbox::new(common::PRW);
        let folder = s.home().join("work");
        std::fs::create_dir_all(&folder).unwrap();
        let call = |kind: &str, command: &str| {
            let limits =
                json!({"kind": kind, "folders": [folder.to_str().unwrap()], "jira_keys": []})
                    .to_string();
            let hook = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder.to_str().unwrap()});
            s.prw_with(&[], &hook.to_string(), &["guard", &limits]).code
        };
        for command in [
            "prw settled orders 167 h1 fixed done",
            "prw ack orders 167 h1",
            "prw your-call orders 167 t-1 why",
        ] {
            assert_eq!(call("review", command), 2, "{command}");
            assert_eq!(call("fix", command), 0, "{command}");
        }
    }

    #[test]
    fn a_session_that_has_not_answered_in_ten_minutes_is_reminded_once() {
        let w = told();
        let before = told_lines(&w);
        assert!(before >= 1, "the work was told");
        assert_eq!(at(&w, LATE, &["check", "--once"]).code, 0);
        assert!(
            told_lines(&w) > before,
            "no reminder after 12 minutes: {} lines",
            told_lines(&w)
        );
        let reminded = told_lines(&w);
        assert_eq!(at(&w, STUCK, &["check", "--once"]).code, 0);
        assert_eq!(told_lines(&w), reminded, "a second reminder was sent");
        let owner = my_card(&w, STUCK)["thread"]["owners"]["c1"].clone();
        assert_eq!(
            (owner["kind"].as_str(), owner["nudged"].as_str()),
            (Some("stuck"), Some(LATE)),
            "{owner}"
        );
    }

    #[test]
    fn a_session_held_by_a_prompt_waits_for_you_and_is_not_called_stuck() {
        let w = told();
        let run = w.event("fix", fix_id(), "approval", "{}");
        assert_eq!(run.code, 0, "{}", run.err);
        let owner = my_card(&w, STUCK)["thread"]["owners"]["c1"].clone();
        assert_eq!(owner["kind"], "approval", "{owner}");
    }

    #[test]
    fn two_checks_at_the_same_moment_tell_the_session_once() {
        let w = World::new(FIXING);
        common::auto_on(&w.s, "orders#167");
        mine_github(&w);
        let folder = w.folder("fix");
        w.start(
            "fix",
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| w.s.prw_with(&[("PRW_NOW", A)], "", &["check", "--once"]));
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(500));
        let text = std::fs::read_to_string(w.log("fix")).unwrap_or_default();
        assert_eq!(
            text.lines().filter(|line| line.contains("t-1")).count(),
            1,
            "{text}"
        );
    }

    #[test]
    fn each_fix_session_hears_only_its_own_pr() {
        let w = World::new(FIXING);
        common::auto_on(&w.s, "orders#167");
        common::auto_on(&w.s, "orders#168");
        let a = node(
            167,
            "me",
            "ORD-5 Add the thing",
            json!({"reviewThreads": {"nodes": [thread("t-a", "ann", "why167?")]}}),
        );
        let b = node(
            168,
            "me",
            "ORD-6 Add the other",
            json!({"reviewThreads": {"nodes": [thread("t-b", "ann", "why168?")]}}),
        );
        w.s.world(&json!({"answers": [
        answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n168\n".into()),
        answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, a), (168, b)]).to_string())]}).to_string());
        for (tag, pr, ticket) in [("fa", "167", "ORD-5"), ("fb", "168", "ORD-6")] {
            let folder = w.folder(tag);
            w.start(
                tag,
                "fix",
                &[
                    "--repo",
                    "orders",
                    "--pr",
                    pr,
                    "--ticket",
                    ticket,
                    "--folder",
                    folder.to_str().unwrap(),
                ],
            );
        }
        assert_eq!(at(&w, A, &["check", "--once"]).code, 0);
        let heard = |tag: &str| std::fs::read_to_string(w.log(tag)).unwrap_or_default();
        assert!(
            wait(|| heard("fa").contains("why167") && heard("fb").contains("why168")),
            "{} | {}",
            heard("fa"),
            heard("fb")
        );
        assert!(!heard("fa").contains("why168") && !heard("fb").contains("why167"));
    }
}

mod reviews_background_off {
    //! With `auto_review.background` off no review session starts by itself, as the old app did, end to end: `prw` runs as a
    //! program with the fake gh and the fake claude. The check queues the passes and starts none; a press on Review now
    //! still starts one.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, prw, CONFIG, T1};
    use common::World;

    #[test]
    fn background_off_queues_the_passes_and_starts_none_but_review_now_still_starts_one() {
        let w = World::new(&CONFIG.replace(
            "\"auto_review\": {\"on\": true",
            "\"auto_review\": {\"on\": true, \"background\": false",
        ));
        github(&w);
        check(&w, T1);
        check(&w, T1);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
        assert!(
            list["states"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["state"] == "in_review"),
            "the passes wait queued: {list}"
        );

        let asked = prw(&w, T1, &["review-now", "orders", "201"]);
        assert_eq!(asked.code, 0, "{}", asked.err);
        check(&w, T1);
        let live: Vec<_> = w
            .sessions()
            .iter()
            .map(|one| one["id"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            live,
            [session_id(Kind::Review, "", "orders", "201")],
            "only the asked pass starts"
        );
    }
}

mod reviews_ended_head_reviewed {
    //! A head whose pass already ended counts as reviewed, end to end: `prw` run as a program with the fake gh. A pass
    //! that posted nothing leaves another's PR in Waits for GitHub over every later check; a new head is read again.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{node, open_prs};
    use common::reviewsworld::{check, github, T1};
    use common::World;
    use serde_json::{json, Value};

    fn session_name() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }

    fn pr_row(w: &World) -> Value {
        let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
        let row = list["states"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["key"] == "orders#201")
            .cloned();
        row.expect("orders#201 kept")
    }

    fn as_session(w: &World, words: &[&str]) -> testkit::Run {
        *w.now.borrow_mut() = T1.into();
        w.run(
            &[
                ("PR_WATCH_BACKGROUND", session_name()),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
            "",
            words,
        )
    }

    #[test]
    fn a_head_whose_pass_ended_with_nothing_posted_stays_waits_for_github() {
        let w = World::new(common::reviewsworld::CONFIG);
        github(&w);
        check(&w, T1);
        assert_eq!(pr_row(&w)["state"], "in_review");
        let start = as_session(&w, &["review", "start-pass", "orders", "201"]);
        assert_eq!(start.code, 0, "{}", start.err);
        as_session(
            &w,
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        let end = as_session(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "h201",
                "--verdict",
                "comment",
            ],
        );
        assert_eq!(end.code, 0, "{}", end.err);
        let ended = pr_row(&w);
        assert_eq!(ended["state"], "waits_for_github", "{ended}");

        check(&w, T1);
        check(&w, T1);
        let after = pr_row(&w);
        assert_eq!(after["state"], "waits_for_github", "{after}");
        assert_eq!(
            after["version"], ended["version"],
            "no state change: {after}"
        );

        // a new head is read again
        open_prs(
            &w.s,
            &[(
                201,
                node(201, "ann", "Fix a thing", json!({"headRefOid": "hnew"})),
            )],
        );
        check(&w, T1);
        assert_eq!(pr_row(&w)["state"], "in_review");
    }

    #[test]
    fn a_pass_cannot_end_marking_a_head_it_did_not_read() {
        let w = World::new(common::reviewsworld::CONFIG);
        github(&w);
        check(&w, T1);
        let start = as_session(&w, &["review", "start-pass", "orders", "201"]);
        assert_eq!(start.code, 0, "{}", start.err);
        as_session(
            &w,
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        let end = as_session(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "hpushed",
                "--verdict",
                "comment",
            ],
        );
        assert_ne!(end.code, 0, "{}", end.out);
        assert!(end.err.contains("read h201, not hpushed"), "{}", end.err);
        // the head it read still ends the pass
        as_session(
            &w,
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        let end = as_session(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "h201",
                "--verdict",
                "comment",
            ],
        );
        assert_eq!(end.code, 0, "{}", end.err);
    }
}

mod reviews_first_look {
    //! A repo's first look starts no review, end to end: `prw check --once` runs as a program with the fake gh and the fake
    //! claude. A repo added with open PRs of others starts and queues no pass; each card says "from the next push (repo
    //! just added)"; a push to one of them (a new head) is read by the rules as ever, and the others keep waiting.
    use crate::common;

    use common::ghworld::{answer, node, world_for};
    use common::reviewsworld::{check, CONFIG, T1, T1_5};
    use common::World;
    use serde_json::{json, Value};

    /// GitHub's world: PRs 201 and 202 of others; `head` is 201's.
    fn github(w: &World, head: &str) {
        let pr =
            |number: u32, by: &str, extra: Value| (number, node(number, by, "Fix a thing", extra));
        let prs = [
            pr(201, "ann", json!({"headRefOid": head})),
            pr(202, "bob", json!({})),
        ];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "201\n202\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    fn card(w: &World, key: &str) -> Value {
        let cards = w.s.prw(&["cards", "--json"]).json();
        let found = cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["key"] == key)
            .cloned();
        found.unwrap_or_else(|| panic!("no card {key}"))
    }

    fn reviews(w: &World) -> usize {
        w.sessions()
            .iter()
            .filter(|one| one["kind"] == "review")
            .count()
    }

    #[test]
    fn a_repos_first_look_starts_no_review_until_the_next_push() {
        let w = World::new(CONFIG);
        w.s.first_look();
        github(&w, "h201");

        // the first check: no session, nothing in line, and the cards say why
        check(&w, T1);
        assert_eq!(reviews(&w), 0);
        for key in ["orders#201", "orders#202"] {
            let card = card(&w, key);
            assert!(card["queued"].is_null(), "{key} queued: {card}");
            assert_eq!(card["notStarted"], "from the next push (repo just added)");
        }

        // nothing new on the second check: still waiting
        check(&w, T1_5);
        assert_eq!(reviews(&w), 0);

        // a push to 201: it follows the rules now; 202 still waits
        github(&w, "h201b");
        check(&w, "2026-11-02T10:10:00Z");
        assert_eq!(reviews(&w), 1);
        assert!(card(&w, "orders#201")["notStarted"].is_null());
        assert_eq!(
            card(&w, "orders#202")["notStarted"],
            "from the next push (repo just added)"
        );
    }
}

mod reviews_fold_old {
    //! A new review pass folds our older reviews on the PR away as outdated, right after its own lock is up: the earlier
    //! locks and our earlier change requests that carry the AI footer and are dismissed or no longer counted. The new lock,
    //! approvals, finding reviews, a review with no footer and a person's review stay. `prw` runs with the fake gh.
    use crate::common;

    use common::ghworld::answer;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
    const HEAD: &str = "206fde1000000000000000000000000000000000";
    const SHORT: &str = "<sub>🤖 Written by AI. It can be wrong.</sub>";

    fn review(id: u64, by: &str, state: &str, ours: bool, hidden: bool) -> Value {
        let body = if ours {
            format!("Reviewed.\n\n{SHORT}")
        } else {
            "Reviewed.".to_string()
        };
        json!({"id": format!("PRR_{id}"), "databaseId": id, "state": state, "body": body,
        "isMinimized": hidden, "author": {"login": by}})
    }

    /// A world where the new lock goes up (as 9001) when `lock` says so, and GitHub lists `reviews`.
    fn world(lock: bool, reviews: Vec<Value>) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let mut answers = vec![
            answer(
                &["api", "repos/acme/orders/pulls/301"],
                &[],
                format!("open\t{HEAD}\tann\tmain\n"),
            ),
            answer(
                &["api", "graphql"],
                &["reviews(last: 100)"],
                json!({"data": {"repository": {"pullRequest": {"reviews": {"nodes": reviews}}}}})
                    .to_string(),
            ),
            answer(&["api", "graphql"], &["minimizeComment"], "{}".into()),
        ];
        if lock {
            answers.insert(
                1,
                answer(
                    &["api", REVIEWS],
                    &["event=REQUEST_CHANGES"],
                    "9001\n".into(),
                ),
            );
        }
        s.world(&json!({ "answers": answers }).to_string());
        s
    }

    fn start(s: &Sandbox) {
        let run = s.prw_with(
            &[
                ("PR_WATCH_BACKGROUND", "s1"),
                ("PRW_NOW", "2026-11-05T10:00:00Z"),
            ],
            "",
            &["review", "start-pass", "orders", "301"],
        );
        let _ = run;
    }

    fn hidden(s: &Sandbox) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("minimizeComment"))
            .map(|call| call.rsplit("id=").next().unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn a_new_pass_folds_the_earlier_locks_and_dismissed_requests_and_nothing_else() {
        let s = world(
            true,
            vec![
                review(50620, "me", "DISMISSED", true, false),
                review(50621, "me", "COMMENTED", true, false),
                review(50622, "me", "DISMISSED", true, false),
                review(50634, "me", "DISMISSED", true, false),
                review(50635, "me", "APPROVED", true, false),
                review(9001, "me", "CHANGES_REQUESTED", true, false),
            ],
        );
        start(&s);
        assert_eq!(hidden(&s), ["PRR_50620", "PRR_50622", "PRR_50634"]);
    }

    #[test]
    fn an_older_request_that_github_no_longer_counts_is_folded_and_the_rest_stay() {
        let s = world(
            true,
            vec![
                review(100, "me", "CHANGES_REQUESTED", true, false),
                review(101, "me", "CHANGES_REQUESTED", false, false),
                review(102, "ann", "DISMISSED", true, false),
                review(103, "me", "DISMISSED", true, true),
                review(9001, "me", "CHANGES_REQUESTED", true, false),
            ],
        );
        start(&s);
        // 101 has no footer, 102 is a person's, 103 is folded already, 9001 is the new lock
        assert_eq!(hidden(&s), ["PRR_100"]);
    }

    #[test]
    fn nothing_is_folded_when_the_new_lock_did_not_go_up() {
        let s = world(false, vec![review(50620, "me", "DISMISSED", true, false)]);
        start(&s);
        assert!(hidden(&s).is_empty(), "{:?}", s.gh_calls());
    }
}

mod reviews_hung_pass {
    //! A pass that hangs ends by itself, end to end: `prw` run as a program with the fake gh and the fake claude. A pass
    //! whose session went idle, or that ran past `auto_review.session_minutes`, ends and frees its worker. The first stop at
    //! the time limit tries the pass once more; a second one, or a Stop you press, does not.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, prompted, prw, watch_looked, CONFIG, T1};
    use common::World;
    use serde_json::Value;

    use crate::common::reviewsworld::{card, running, serve, status};

    fn the_id() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }
    const MIN_31: &str = "2026-11-02T10:31:00Z";
    const MIN_62: &str = "2026-11-02T11:02:00Z";
    const MIN_5: &str = "2026-11-02T10:05:00Z";

    fn pass_state(w: &World) -> String {
        let list: Value = w.s.prw(&["state", "list", "pass", "--json"]).json();
        list["states"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["key"] == "orders#201")
            .map_or("none".into(), |k| k["state"].as_str().unwrap().into())
    }

    fn config() -> String {
        CONFIG.replace("\"max_per_day\": 2", "\"max_per_day\": null")
    }

    #[test]
    fn a_pass_whose_session_went_idle_ends_and_frees_its_worker() {
        let w = World::new(&config());
        github(&w);
        check(&w, T1);
        assert_eq!(running(&w), [the_id()]);
        assert_eq!(pass_state(&w), "running");
        prompted(&w, the_id());
        let idle = w.s.prw(&["event", the_id(), "idle"]);
        assert_eq!(idle.code, 0, "{}", idle.err);
        assert!(
            common::wait(|| w.state_of(the_id()) == "idle"),
            "the session is idle: {}",
            w.state_of(the_id())
        );
        // the watch told it and looked: it is left to the pass's own end
        watch_looked(&w, the_id());
        check(&w, MIN_5);
        assert_eq!(pass_state(&w), "ended");
        // the next PR in line has the worker
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "202")]);
    }

    /// The watch alone says what an idle session with work open becomes (`prw serve`'s watch, not a timer): until it
    /// told and looked, its pass is not ended idle, however long the session sits.
    #[test]
    fn a_running_pass_whose_idle_session_may_still_hear_is_not_ended() {
        let w = World::new(&config());
        github(&w);
        check(&w, T1);
        prompted(&w, the_id());
        let idle = w.s.prw(&["event", the_id(), "idle"]);
        assert_eq!(idle.code, 0, "{}", idle.err);
        assert!(
            common::wait(|| w.state_of(the_id()) == "idle"),
            "the session is idle: {}",
            w.state_of(the_id())
        );
        check(&w, "2026-11-02T10:03:00Z");
        assert_eq!(
            pass_state(&w),
            "running",
            "3 minutes idle: a message may come"
        );
        check(&w, "2026-11-02T10:20:00Z");
        assert_eq!(pass_state(&w), "running", "the watch has not looked yet");
        watch_looked(&w, the_id());
        check(&w, "2026-11-02T10:21:00Z");
        assert_eq!(pass_state(&w), "ended", "the watch looked: its pass ends");
    }

    #[test]
    fn a_pass_past_its_time_limit_ends_even_with_no_events_and_is_tried_once_more() {
        let w = World::new(&config());
        github(&w);
        check(&w, T1);
        assert_eq!(pass_state(&w), "running");
        check(&w, MIN_31);
        // the first stop at the limit: tried once more, but last in line; 202 has the worker
        assert_eq!(pass_state(&w), "queued", "tried once more");
        let server = serve(&w, MIN_31);
        let queued = card(&status(&server), 201)["queued"].clone();
        server.stop();
        assert_eq!(queued["retried"], true, "{queued}");
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "202")]);
        // 202 and 204 are done with: the retry gets its turn
        for number in ["202", "204"] {
            let stop = prw(&w, MIN_31, &["review-stop", "orders", number]);
            assert_eq!(stop.code, 0, "{}", stop.err);
        }
        check(&w, MIN_31);
        assert_eq!(pass_state(&w), "running", "the retry runs");
        // the second stop at the limit: ended, no third try
        check(&w, MIN_62);
        assert_eq!(pass_state(&w), "ended");
        check(&w, "2026-11-02T11:10:00Z");
        assert_eq!(pass_state(&w), "ended", "no automatic third try");
    }

    /// A running pass has one number: Health's Late line and the end both come at `auto_review.session_minutes`.
    #[test]
    fn a_running_pass_is_late_and_ended_at_the_settings_minutes() {
        let twenty = config().replace(
            "\"auto_review\": {",
            "\"auto_review\": {\"session_minutes\": 20,",
        );
        let w = World::new(&twenty);
        github(&w);
        check(&w, T1);
        // wait for the session to leave Starting, or End::reap closes it after 10 minutes at 10:19
        prompted(&w, the_id());
        let late = |now: &str| {
            let found = prw(&w, now, &["health", "--json"]).json();
            found["checks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|one| one["id"] == "late:pass:orders#201")
        };
        check(&w, "2026-11-02T10:19:00Z");
        assert_eq!(pass_state(&w), "running", "19 of 20 minutes");
        assert!(!late("2026-11-02T10:19:00Z"), "not late at 19 minutes");
        assert!(late("2026-11-02T10:21:00Z"), "late at 21 minutes");
        check(&w, "2026-11-02T10:21:00Z");
        assert_ne!(pass_state(&w), "running", "ended at 21 minutes");
    }

    #[test]
    fn a_stop_you_press_is_no_try() {
        let w = World::new(&config());
        github(&w);
        check(&w, T1);
        let stop = prw(&w, T1, &["review-stop", "orders", "201"]);
        assert_eq!(stop.code, 0, "{}", stop.err);
        check(&w, MIN_31);
        assert_eq!(pass_state(&w), "ended");
    }

    #[test]
    fn a_stop_ends_a_pass_whose_pr_was_merged_meanwhile() {
        let w = World::new(&config());
        github(&w);
        check(&w, T1);
        w.s.world(
        &serde_json::json!({"answers": [
            common::ghworld::answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "202\n".into()),
        ]})
        .to_string(),
    );
        check(&w, MIN_5);
        let stop = prw(&w, MIN_5, &["review-stop", "orders", "201"]);
        assert!(!stop.out.contains("not an open PR"), "{}", stop.out);
        assert_eq!(pass_state(&w), "ended");
    }
}

mod reviews_idle_holds {
    //! An idle session of another kind whose job has ended no longer holds a PR from its review: the review closes it, as
    //! it does an older review, and starts. A working one, one that waits for an approval, one that waits for an answer
    //! and one with a terminal open still hold it, and the queued card names the holder and when it was last heard.
    //! `prw` runs as a program with the fake gh and the fake claude.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::reviewsworld::{check, CONFIG, T1, T1_10, T1_5};
    use common::server::Server;
    use common::{tag_env, World};
    use serde_json::{json, Value};

    const T1_17: &str = "2026-11-02T10:17:00Z";
    fn fix_id() -> &'static str {
        session_id(Kind::Fix, "", "orders", "201")
    }

    fn config() -> String {
        CONFIG
            .replace("\"prs\": 1", "\"prs\": 2")
            .replace("\"max_per_day\": 2", "\"max_per_day\": 9")
    }

    fn github(w: &World) {
        let prs = [(
            201,
            node(
                201,
                "ann",
                "Fix a thing",
                json!({"additions": 12, "deletions": 0, "headRefOid": "h201"}),
            ),
        )];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "201\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    fn fix_session(w: &World) -> String {
        let at = w.folder("fix");
        let said = w.start(
            "fix",
            "fix",
            &[
                "--repo",
                "orders",
                "--folder",
                at.to_str().unwrap(),
                "--pr",
                "201",
            ],
        );
        assert_eq!(said["result"], "started", "{said}");
        said["id"].as_str().unwrap().to_string()
    }

    fn log(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    fn queued(w: &World, now: &str) -> Value {
        let (args, log) = (w.log("rev-args"), w.log("rev"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let server = Server::start(&w.s, &env);
        let state = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        state["repos"][0]["prs"][0]["queued"].clone()
    }

    fn review_live(w: &World) -> bool {
        w.sessions().iter().any(|one| {
            one["id"]
                .as_str()
                .unwrap()
                .starts_with(session_id(Kind::Review, "", "orders", "201"))
        })
    }

    #[test]
    fn an_idle_fix_session_whose_job_ended_does_not_hold_the_review() {
        let w = World::new(&config());
        github(&w);
        let fix = fix_session(&w);
        assert_eq!(fix, fix_id());
        assert_eq!(w.event("idle", &fix, "stop", "{}").code, 0);
        check(&w, T1);
        assert!(review_live(&w), "the review started: {}", log(&w));
        assert_eq!(w.state_of(&fix), "ended", "the fix session closed for it");
        assert!(
            log(&w).contains(&format!(
                "orders#201: {fix} closed: its job ended, the review starts"
            )),
            "{}",
            log(&w)
        );
        assert!(!log(&w).contains("the review did not start"), "{}", log(&w));
    }

    #[test]
    fn a_working_fix_session_holds_the_review_and_the_card_names_it() {
        let w = World::new(&config());
        github(&w);
        let fix = fix_session(&w);
        *w.now.borrow_mut() = T1.into();
        let tool = r#"{"tool_name": "Read", "tool_input": {}}"#;
        assert_eq!(w.event("idle", &fix, "tool", tool).code, 0);
        check(&w, T1_5);
        assert!(!review_live(&w));
        assert_eq!(w.state_of(&fix), "working");
        assert!(
            log(&w).contains(&format!(
                "orders#201: the review did not start: {fix} holds orders#201"
            )),
            "{}",
            log(&w)
        );
        let held = queued(&w, T1_5)["blockedBy"].clone();
        assert_eq!(held["session"], fix_id(), "{held}");
        assert_eq!(held["state"], "working");
        assert_eq!(held["at"], T1, "when it was last heard");

        // a hold is no fault: queued past 10 minutes, the pass makes no record in Errors
        check(&w, "2026-11-02T10:16:00Z");
        let errors = w.s.prw(&["errors", "--json"]).json()["errors"].to_string();
        assert!(!errors.contains("review-start:"), "{errors}");

        // it stops: the next check closes it and starts the review, and the card's line is gone
        *w.now.borrow_mut() = T1_17.into();
        assert_eq!(w.event("idle", &fix, "stop", "{}").code, 0);
        check(&w, T1_17);
        assert!(review_live(&w), "{}", log(&w));
    }

    #[test]
    fn a_fix_session_that_waits_for_approval_or_for_an_answer_holds_the_review() {
        let w = World::new(&config());
        github(&w);
        let fix = fix_session(&w);
        *w.now.borrow_mut() = T1.into();
        assert_eq!(w.event("idle", &fix, "approval", "{}").code, 0);
        check(&w, T1_5);
        assert!(!review_live(&w));
        assert_eq!(queued(&w, T1_5)["blockedBy"]["state"], "waits_for_approval");

        // idle, but it said it waits for the maintainer
        assert_eq!(w.event("idle", &fix, "stop", "{}").code, 0);
        *w.now.borrow_mut() = T1_5.into();
        let said = w.run(
            &[
                ("PR_WATCH_BACKGROUND", &fix),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
            "",
            &[
                "now",
                "orders",
                "201",
                "Asked a question",
                "--waits",
                "an answer",
                "--on",
                "you",
            ],
        );
        assert_eq!(said.code, 0, "{}{}", said.out, said.err);
        check(&w, T1_10);
        assert!(!review_live(&w), "{}", log(&w));
        assert_eq!(w.state_of(&fix), "idle");
        assert_eq!(queued(&w, T1_10)["blockedBy"]["state"], "waits_for_answer");
    }
}

mod reviews_lock_note {
    //! The review's note on the PR, end to end: `prw` runs as a program with the fake gh. The lock says its result in
    //! words, the time in UTC and the reader's own zone, the stepper, what the review checked and the open list of the six
    //! steps, while it runs and once it ended. The finished note is compared with `shapes/review_note_2026_10_29.md`
    //! (DECISIONS: the review lock shows its six steps as rows).
    use crate::common;

    use common::ghworld::{answer, no_threads};
    use common::PRW;
    use serde_json::json;
    use testkit::{Run, Sandbox};

    const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
    const HEAD: &str = "206fde1000000000000000000000000000000000";
    const SHORT: &str = "<sub>🤖 Written by AI. It can be wrong.</sub>";
    const BAR: &str = "\\color{#8c959f}{\\rule{72px}{6px}}";

    fn sandbox() -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls/301"], &[], format!("open\t{HEAD}\tann\tmain\n")),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
            no_threads(),
        ]})
        .to_string(),
    );
        s
    }

    /// A `prw review` word of session `s1`, at 2026-10-29 15:09 UTC in a zone two hours ahead.
    fn prw(s: &Sandbox, words: &[&str]) -> Run {
        let env = [
            ("PR_WATCH_BACKGROUND", "s1"),
            ("PRW_NOW", "2026-10-29T15:09:00Z"),
            ("PRW_ZONE_OFFSET_MINUTES", "120"),
        ];
        let mut all = vec!["review"];
        all.extend(words);
        s.prw_with(&env, "", &all)
    }

    fn ok(run: &Run) -> String {
        assert_eq!(run.code, 0, "{}", run.err);
        run.out.trim().to_string()
    }

    /// The last body written to the lock (review 9001) and the body of the first call that created it.
    fn bodies(s: &Sandbox) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| {
                call.contains("reviews/9001 -X PUT") || call.contains("event=REQUEST_CHANGES")
            })
            .map(|call| {
                let rest = &call[call.find("body=").expect("a body") + 5..];
                rest.split(" -f ").next().unwrap().to_string()
            })
            .collect()
    }

    fn last_body(s: &Sandbox) -> String {
        bodies(s).pop().expect("a lock body")
    }

    #[test]
    fn at_the_verdict_step_the_heartbeat_prints_the_installed_checklist() {
        let s = sandbox();
        let references = s.home().join(".claude/skills/prw-pr-review/references");
        std::fs::create_dir_all(&references).unwrap();
        std::fs::write(
            references.join("checklist.md"),
            "- [ ] Never approve while an ask is open\n",
        )
        .unwrap();
        ok(&prw(&s, &["start-pass", "orders", "301"]));

        let code = ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "3"]));
        assert!(!code.contains("Never approve"), "{code}");
        let verdict = ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "6"]));
        assert!(
            verdict.ends_with("lock at step 6 of 6\n- [ ] Never approve while an ask is open"),
            "{verdict}"
        );
    }

    #[test]
    fn with_no_installed_checklist_the_verdict_heartbeat_says_only_its_step() {
        let s = sandbox();
        ok(&prw(&s, &["start-pass", "orders", "301"]));
        let verdict = ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "6"]));
        assert!(verdict.ends_with("lock at step 6 of 6"), "{verdict}");
        assert_eq!(verdict.lines().count(), 1, "{verdict}");
    }

    #[test]
    fn the_finished_note_comes_back_whole_as_rows() {
        let s = sandbox();
        ok(&prw(&s, &["start-pass", "orders", "301"]));
        ok(&prw(
            &s,
            &[
                "heartbeat",
                "orders",
                "301",
                "--step",
                "3",
                "--skip",
                "2=no ticket",
                "--skip",
                "4=nothing found",
            ],
        ));
        ok(&prw(
            &s,
            &[
                "ask",
                "orders",
                "301",
                "AC 1",
                "Does it keep the months ahead?",
            ],
        ));
        ok(&prw(
            &s,
            &[
                "answer",
                "orders",
                "301",
                "1",
                "yes",
                "Yes: 2 months ahead.",
            ],
        ));
        ok(&prw(
            &s,
            &[
                "searched",
                "orders",
                "301",
                "16",
                "503",
                "0",
                "No earlier comment touches these.",
            ],
        ));
        ok(&prw(
            &s,
            &[
                "limit",
                "orders",
                "301",
                "The `test` check was still running.",
            ],
        ));
        ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "6"]));
        ok(&prw(
            &s,
            &[
                "end-pass",
                "orders",
                "301",
                "--head",
                HEAD,
                "--verdict",
                "none",
            ],
        ));

        let gold = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/testsuite/shapes/review_note_2026_10_29.md"),
        )
        .unwrap();
        let body = last_body(&s);
        let rest = body
            .strip_prefix(gold.trim_end())
            .unwrap_or_else(|| panic!("not the golden note:\n{body}"));
        assert_eq!(rest.trim(), SHORT, "only the footer follows the note");
    }

    #[test]
    fn while_it_runs_the_note_has_its_words_the_bar_the_questions_and_the_time_in_two_zones() {
        let s = sandbox();
        ok(&prw(&s, &["start-pass", "orders", "301"]));
        let first = last_body(&s);
        assert!(
            first.starts_with(
                "**Reviewing** · step 1 of 6 · under 1 min\n\n$`\\begin{array}{llllll}"
            ),
            "{first}"
        );
        assert!(
            !first.contains("What the review"),
            "no question yet, no fold:\n{first}"
        );
        assert!(
            first.contains("Updated 15:09 UTC (17:09 GMT+2)."),
            "{first}"
        );

        ok(&prw(&s, &["ask", "orders", "301", "AC 1", "Does it lock?"]));
        ok(&prw(
            &s,
            &[
                "ask",
                "orders",
                "301",
                "ticket, Logs",
                "Does it log List<Order> for $5?",
            ],
        ));
        ok(&prw(
            &s,
            &[
                "heartbeat",
                "orders",
                "301",
                "--step",
                "2",
                "--detail",
                "reading the code, 1 of 2 files",
                "--skip",
                "2=no ticket",
            ],
        ));
        let body = last_body(&s);
        assert!(
        body.starts_with(
            "**Reviewing** · step 3 of 6 · reading the code, 1 of 2 files · under 1 min · Ticket skipped (no ticket)\n\n$`\\begin{array}{llllll}"
        ),
        "a skipped step counts as the next one:\n{body}"
    );
        assert_eq!(
            body.matches(BAR).count(),
            4,
            "Ticket skipped and three to come:\n{body}"
        );
        assert!(
            body.contains(
                "<summary><b>What the review is checking</b> · 2 questions so far</summary>"
            ),
            "{body}"
        );
        assert!(
            body.contains("⏳ **Does it lock?** · AC 1 · checking now"),
            "{body}"
        );
        assert!(
            body.contains("⏳ **Does it log List&lt;Order&gt; for &#36;5?** · ticket, Logs"),
            "{body}"
        );

        ok(&prw(
            &s,
            &[
                "answer",
                "orders",
                "301",
                "1",
                "no",
                "No: @Transactional is missing.",
                "https://github.example/o/r/pull/97#discussion_r1",
            ],
        ));
        ok(&prw(&s, &["heartbeat", "orders", "301"]));
        let body = last_body(&s);
        assert!(
            body.contains(
                "⏳ **Does it log List&lt;Order&gt; for &#36;5?** · ticket, Logs · checking now"
            ),
            "the next open one:\n{body}"
        );
        assert!(
        body.contains("❌ **Does it lock?** · AC 1\nNo: @\u{2060}Transactional is missing. [See the comment](https://github.example/o/r/pull/97#discussion_r1)."),
        "{body}"
    );
    }

    #[test]
    fn a_step_that_waits_for_someone_is_amber_with_what_it_waits_for() {
        let s = sandbox();
        ok(&prw(&s, &["start-pass", "orders", "301"]));
        ok(&prw(
            &s,
            &[
                "heartbeat",
                "orders",
                "301",
                "--step",
                "3",
                "--detail",
                "starting",
                "--waiting",
                "the ticket",
            ],
        ));
        let body = last_body(&s);
        assert!(
        body.starts_with("**Reviewing** · step 3 of 6 · starting · under 1 min  \n⏳ **Waiting for:** the ticket\n\n$`"),
        "{body}"
    );
        assert!(
            body.contains("\\color{#bf8700}{\\textsf{Code}}") && !body.contains("\\color{#0969da}"),
            "{body}"
        );
    }

    #[test]
    fn a_finding_posted_in_the_review_body_is_not_nothing_to_fix() {
        let s = sandbox();
        ok(&prw(&s, &["start-pass", "orders", "301"]));
        let file = s.home().join("findings.json");
        std::fs::write(
            &file,
            json!({"body": "The retry loop never stops.", "comments": []}).to_string(),
        )
        .unwrap();
        ok(&prw(&s, &["post", "orders", "301", file.to_str().unwrap()]));
        ok(&prw(
            &s,
            &["limit", "orders", "301", "checked nothing more"],
        ));
        ok(&prw(
            &s,
            &[
                "end-pass",
                "orders",
                "301",
                "--head",
                HEAD,
                "--verdict",
                "comment",
            ],
        ));
        let body = last_body(&s);
        assert!(!body.contains("nothing to fix"), "{body}");
        assert!(
            body.starts_with("**Reviewed** 206fde1 · 1 comment"),
            "{body}"
        );
    }

    #[test]
    fn a_comments_only_pass_says_no_approval_in_its_reviewed_line() {
        let s = sandbox();
        ok(&prw(&s, &["start-pass", "orders", "301"]));
        ok(&prw(
            &s,
            &["limit", "orders", "301", "checked nothing more"],
        ));
        ok(&prw(
            &s,
            &[
                "end-pass",
                "orders",
                "301",
                "--head",
                HEAD,
                "--verdict",
                "comment",
            ],
        ));
        let body = last_body(&s);
        assert!(
            body.starts_with(
                "**Reviewed** 206fde1 · nothing to fix · 1 step skipped · Comments only: no approval · finished"
            ),
            "{body}"
        );
    }

    #[test]
    fn the_plan_words_refuse_what_does_not_fit() {
        let s = sandbox();
        ok(&prw(&s, &["start-pass", "orders", "301"]));
        ok(&prw(&s, &["ask", "orders", "301", "AC 1", "Does it lock?"]));
        let words: [&[&str]; 4] = [
            &["answer", "orders", "301", "9", "yes", "x"],
            &["answer", "orders", "301", "1", "maybe", "x"],
            &["searched", "orders", "301", "3", "32", "2", "1"],
            &["limit", "orders", "301"],
        ];
        for word in words {
            let run = prw(&s, word);
            assert_eq!(
                (run.code, run.err.lines().count()),
                (2, 1),
                "{word:?}: {} {}",
                run.out,
                run.err
            );
        }
        ok(&prw(
            &s,
            &[
                "searched",
                "orders",
                "301",
                "3",
                "32",
                "2",
                "both earlier comments fixed",
            ],
        ));
        ok(&prw(&s, &["searched", "orders", "301", "3", "32", "0"]));
        ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "3"]));
        let body = last_body(&s);
        assert!(
            body.contains(
                "✅ Read all 3 changed files, 32 lines, for anything else, and found nothing new."
            ),
            "{body}"
        );
        assert!(
            !body.contains("both earlier"),
            "with no earlier line, no second line:\n{body}"
        );
    }

    const GREEN: &str = "#2da44e";

    /// A pass at step 3 whose lock body is the last one written after `end` ran.
    fn ended_early(end: &[&str]) -> String {
        let s = sandbox();
        ok(&prw(&s, &["start-pass", "orders", "301"]));
        ok(&prw(&s, &["heartbeat", "orders", "301", "--step", "3"]));
        ok(&prw(&s, end));
        last_body(&s)
    }

    fn assert_stopped_at_three(body: &str) {
        assert!(
            body.starts_with("**Stopped at step 3 · not reviewed**"),
            "{body}"
        );
        assert!(!body.contains("Reviewed"), "{body}");
        assert!(!body.contains("nothing to fix"), "{body}");
        assert!(
            body.contains("**Comments** · posts one comment") && !body.contains("nothing posted"),
            "steps after the stop are to come, not skipped:\n{body}"
        );
        assert_eq!(
            body.matches(GREEN).count() / 2,
            2,
            "only Lock and Ticket are green (a bar and a name each):\n{body}"
        );
    }

    #[test]
    fn a_pass_ended_with_no_mark_says_where_it_stopped_and_is_not_reviewed() {
        assert_stopped_at_three(&ended_early(&[
            "end-pass",
            "orders",
            "301",
            "--head",
            HEAD,
            "--no-mark",
        ]));
    }

    #[test]
    fn a_released_pass_says_where_it_stopped_and_is_not_reviewed() {
        assert_stopped_at_three(&ended_early(&["release", "orders", "301"]));
    }
}

mod reviews_one_row {
    //! A PR has one row: rows under a repo's old long name (`acme/orders#202`) end at the next check, so one PR is never
    //! reviewed twice. `prw` runs as a program with the fake gh and the fake claude.
    use crate::common;

    use common::reviewsworld::{check, github, CONFIG, T1, T1_10, T1_5};
    use common::World;
    use rusqlite::Connection;

    const OLD: &str = "acme/orders#202";
    const SHORT: &str = "orders#202";

    fn db(w: &World) -> Connection {
        Connection::open(w.s.state().join("pr-watch.db")).unwrap()
    }

    /// The old name's row: a copy of the short one's state and picture, its queued pass, a mark.
    fn seed_old_row(w: &World) {
        let db = db(w);
        db.execute("INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job) SELECT tbl, ?2, state, version, since, \"by\", why, owner_job FROM states WHERE tbl = 'pr' AND key = ?1", [SHORT, OLD]).unwrap();
        db.execute("INSERT INTO pictures SELECT tbl, ?2, at, facts FROM pictures WHERE tbl = 'pr' AND key = ?1", [SHORT, OLD]).unwrap();
        db.execute("INSERT INTO states (tbl, key, state, version, since, \"by\", why, owner_job) SELECT tbl, ?2, state, version, since, \"by\", why, owner_job FROM states WHERE tbl = 'pass' AND key = ?1", [SHORT, OLD]).unwrap();
        db.execute("INSERT INTO serve SELECT 'note:queue:' || ?2, value FROM serve WHERE name = 'note:queue:' || ?1", [SHORT, OLD]).unwrap();
        db.execute("INSERT INTO switches VALUES (?1, 'auto_push', 1)", [OLD])
            .unwrap();
    }

    fn count(w: &World, sql: &str) -> i64 {
        db(w).query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn rows_named(w: &World, key: &str) -> i64 {
        count(
            w,
            &format!("SELECT COUNT(*) FROM states WHERE key = '{key}'"),
        )
    }

    fn queued(w: &World) -> Vec<String> {
        let db = db(w);
        let mut ask = db
            .prepare("SELECT key FROM states WHERE tbl = 'pass' AND state = 'queued' ORDER BY key")
            .unwrap();
        ask.query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    #[test]
    fn a_row_under_the_old_long_name_ends_and_the_pass_is_queued_once() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        assert_eq!(queued(&w), ["orders#202", "orders#204"]);
        seed_old_row(&w);
        assert_eq!(rows_named(&w, OLD), 2);

        check(&w, T1_5);
        assert_eq!(rows_named(&w, OLD), 0, "the old pr and pass rows end");
        assert_eq!(rows_named(&w, SHORT), 2);
        assert_eq!(queued(&w), ["orders#202", "orders#204"]);
        assert_eq!(
            count(
                &w,
                "SELECT COUNT(*) FROM serve WHERE name LIKE 'note:%acme/orders#%'"
            ),
            0
        );
        // its mark went to the short row, which had none
        assert_eq!(
            count(
                &w,
                "SELECT COUNT(*) FROM switches WHERE key = 'orders#202' AND name = 'auto_push'"
            ),
            1
        );

        let before = count(&w, "SELECT COUNT(*) FROM moves");
        check(&w, T1_10);
        assert_eq!(queued(&w), ["orders#202", "orders#204"]);
        assert_eq!(rows_named(&w, OLD), 0);
        assert_eq!(
            count(&w, "SELECT COUNT(*) FROM switches WHERE key LIKE 'acme/%'"),
            0
        );
        let _ = before;
    }

    #[test]
    fn only_the_old_row_exists_and_it_moves_to_the_short_name() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        seed_old_row(&w);
        let db1 = db(&w);
        for table in ["states", "pictures"] {
            db1.execute(&format!("DELETE FROM {table} WHERE key = ?1"), [SHORT])
                .unwrap();
        }
        db1.execute("DELETE FROM switches WHERE key = ?1", [SHORT])
            .unwrap();
        drop(db1);

        check(&w, T1_5);
        assert_eq!(rows_named(&w, OLD), 0);
        assert_eq!(
            count(
                &w,
                "SELECT COUNT(*) FROM states WHERE tbl = 'pr' AND key = 'orders#202'"
            ),
            1
        );
        assert_eq!(queued(&w), ["orders#202", "orders#204"]);
        assert_eq!(
            count(
                &w,
                "SELECT COUNT(*) FROM switches WHERE key = 'orders#202' AND name = 'auto_push'"
            ),
            1
        );
    }
}

mod reviews_out_of_date {
    //! Reviews in prw: the private review of your own PR goes out of date as before. `prw` runs as a program with real git
    //! on a temp bare remote, the fake gh, the fake claude and a fake Jira. Two scenarios: (1) the review's session reads
    //! the ticket; a check that finds it unchanged marks nothing; once the ticket is edited in Jira the next check says
    //! "ORD-5 edited" on the card and the head is not reviewed any more; the recheck is told what changed and, when it
    //! ends, the mark is gone; (2) the review's session reads a file in a reference repo; when that file changes on the
    //! reference repo, the next check says "architecture changed" on the card and un-reviews the head; the recheck is told
    //! the `prw read refs diff` command and, when it ends, the mark is gone; (3) the title or the description alone is
    //! edited at the head that was reviewed: the card says "title or description edited" and the next pass is a short pass
    //! on the text, which keeps the code's findings and refuses a finding with a file; (4) with the private review of your
    //! PRs on, an edit of the text or the ticket on a PR already reviewed starts its pass at the next check.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::gitworld::{remote, BRANCH, TITLE};
    use common::jiraworld::{page, start, SEARCH};
    use common::server::Server;
    use common::{tag_env, wait, World};
    use serde_json::{json, Value};
    use testkit::{FakeJira, Run};

    const T0: &str = "2026-11-02T10:00:00Z";
    const T1: &str = "2026-11-02T10:01:00Z";
    const T2: &str = "2026-11-02T10:02:00Z";
    const T3: &str = "2026-11-02T10:03:00Z";
    const T4: &str = "2026-11-02T10:04:00Z";
    const T5: &str = "2026-11-02T10:05:00Z";
    fn review_id() -> &'static str {
        session_id(Kind::Review, "ORD-5", "orders", "167")
    }

    fn config(site: &str) -> String {
        json!({"me": "me", "check_interval": 0, "jira_site": site,
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}})
        .to_string()
    }

    /// A Jira whose ticket ORD-5 is called `summary` and has `comments` comments.
    fn jira(summary: &str, comments: u32) -> FakeJira {
        let one = |n: u32| json!({"id": format!("c{n}"), "updated": "2026-11-02T09:00:00.000+0000", "body": "hello"});
        let list: Vec<Value> = (0..comments).map(one).collect();
        let issue = json!({"key": "ORD-5", "fields": {"summary": summary, "description": null,
        "issuetype": {"name": "Story", "subtask": false},
        "comment": {"comments": list, "total": comments}}});
        start(&[
            (
                "GET /rest/api/3/myself".into(),
                r#"{"accountId": "me-id", "displayName": "Me"}"#.into(),
            ),
            (SEARCH.into(), page(&[issue])),
        ])
    }

    fn github(w: &World, head: &str) {
        github_text(w, head, (TITLE, ""));
    }

    /// The same PR with `title` and `body` as its text.
    fn github_text(w: &World, head: &str, (title, body): (&str, &str)) {
        let fields = json!({"headRefOid": head, "headRefName": BRANCH, "body": body});
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", title, fields))]).to_string()),
        ]})
        .to_string(),
    );
    }

    fn prw(w: &World, now: &str, words: &[&str]) -> Run {
        *w.now.borrow_mut() = now.into();
        let (args, log) = (w.log("ood-args"), w.log("ood"));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
        w.run(&env, "", words)
    }

    fn session(w: &World, words: &[&str]) -> Run {
        w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", words)
    }

    fn check(w: &World, now: &str) {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn state(w: &World) -> String {
        common::gitworld::kept(&w.s, "orders#167")["state"]
            .as_str()
            .unwrap()
            .into()
    }

    fn card(w: &World, now: &'static str) -> Value {
        let (args, log) = (w.log("ood-args"), w.log("ood"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let server = Server::start(&w.s, &env);
        let found = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
        server.stop();
        found
    }

    /// Review now, the session's start and its end with no findings; returns the start's words.
    fn review(w: &World, head: &str, now: &'static str) -> String {
        review_with(w, head, now, &json!([]), None)
    }

    /// Review now and the session's start; its end writes `findings`. With `refused` the end is run once with those
    /// findings first and must refuse them, naming that word; returns the start's words.
    fn review_with(
        w: &World,
        head: &str,
        now: &'static str,
        findings: &Value,
        refused: Option<(&Value, &str)>,
    ) -> String {
        let (args, log) = (w.log("ood-args"), w.log("ood"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let server = Server::start(&w.s, &env);
        let said = server
            .api(
                "POST",
                "/api/action",
                &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
            )
            .json();
        assert_eq!(said["ok"], true, "{said}");
        server.stop();
        let start = session(w, &["review", "self-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        let file = start
            .out
            .lines()
            .find_map(|line| line.strip_prefix("findings file: "))
            .unwrap()
            .to_string();
        if let Some((bad, word)) = refused {
            std::fs::write(
                &file,
                json!({"head": head, "summary": "fine", "findings": bad}).to_string(),
            )
            .unwrap();
            let no = session(w, &["review", "self-end", "orders", "167", "--file", &file]);
            assert_ne!(no.code, 0, "{}", no.out);
            assert!(no.err.contains(word), "{}", no.err);
        }
        std::fs::write(
            &file,
            json!({"head": head, "summary": "fine", "findings": findings}).to_string(),
        )
        .unwrap();
        let end = session(w, &["review", "self-end", "orders", "167", "--file", &file]);
        assert_eq!(end.code, 0, "{}", end.err);
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
        start.out
    }

    #[test]
    fn a_private_review_goes_out_of_date_when_its_ticket_is_edited() {
        let w = World::new(&config("http://unused.test"));
        w.s.jira_login();
        let remote = remote(&w.s);
        github(&w, &remote.head);
        let before = jira("Add the thing", 0);
        w.s.config(&config(&before.url));

        // the review reads the ticket; a check that finds it as it was marks nothing
        check(&w, T0);
        let first = review(&w, &remote.head, T1);
        assert!(!first.contains("changed since"), "{first}");
        check(&w, T2);
        let card_now = card(&w, T2);
        assert_eq!(card_now["changedSince"], Value::Null, "{card_now}");
        assert_eq!(card_now["current"], true);
        assert_eq!(state(&w), "waits_for_github");

        // a new comment of PR Watch's own kind is not a change; an edit of the title is
        let after = jira("Add the thing, with a flag", 0);
        w.s.config(&config(&after.url));
        check(&w, T3);
        let card_now = card(&w, T3);
        assert_eq!(card_now["changedSince"], "ORD-5 edited", "{card_now}");
        assert_eq!(
            card_now["current"], false,
            "the head is not reviewed any more"
        );
        check(&w, T4);
        // Private review is off: nothing starts by itself, the PR waits for Review now
        assert_eq!(state(&w), "waits_for_github");
        assert_eq!(
            card(&w, T4)["changedSince"],
            "ORD-5 edited",
            "one mark, kept until the recheck"
        );

        // the recheck is told what changed, takes a new print and drops the mark
        let again = review(&w, &remote.head, T5);
        assert!(
            again.contains("ticket: changed since the last review (ORD-5 edited)"),
            "{again}"
        );
        assert_eq!(card(&w, T5)["changedSince"], Value::Null);
        check(&w, T5);
        assert_eq!(
            card(&w, T5)["changedSince"],
            Value::Null,
            "the new print matches Jira"
        );
    }

    #[test]
    fn a_full_review_after_a_ticket_edit_with_earlier_findings_is_not_the_first() {
        let w = World::new(&config("http://unused.test"));
        w.s.jira_login();
        let remote = remote(&w.s);
        github(&w, &remote.head);
        let before = jira("Add the thing", 0);
        w.s.config(&config(&before.url));

        check(&w, T0);
        let finding = json!({"file": "a.txt", "line": 1, "title": "Code point", "problem": "p", "fix": "f", "severity": "minor"});
        let first = review_with(&w, &remote.head, T1, &json!([finding]), None);
        assert!(first.contains("the first private review"), "{first}");

        // the ticket is edited: the mark takes the reviewed head away
        let after = jira("Add the thing, with a flag", 0);
        w.s.config(&config(&after.url));
        check(&w, T3);
        assert_eq!(card(&w, T3)["changedSince"], "ORD-5 edited");

        let again = review(&w, &remote.head, T5);
        assert!(!again.contains("the first private review"), "{again}");
        assert!(again.contains("pass: a full review again"), "{again}");
        assert!(again.contains("Code point"), "{again}");
    }

    #[test]
    fn a_full_review_after_a_ticket_edit_with_no_earlier_findings_is_not_the_first() {
        let w = World::new(&config("http://unused.test"));
        w.s.jira_login();
        let remote = remote(&w.s);
        github(&w, &remote.head);
        let before = jira("Add the thing", 0);
        w.s.config(&config(&before.url));

        check(&w, T0);
        let first = review(&w, &remote.head, T1);
        assert!(first.contains("the first private review"), "{first}");

        let after = jira("Add the thing, with a flag", 0);
        w.s.config(&config(&after.url));
        check(&w, T3);
        assert_eq!(card(&w, T3)["changedSince"], "ORD-5 edited");

        let again = review(&w, &remote.head, T5);
        assert!(!again.contains("the first private review"), "{again}");
        assert!(again.contains("pass: a full review again"), "{again}");
    }

    fn git_in(dir: &std::path::Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn reference_repo(w: &World) -> (std::path::PathBuf, std::path::PathBuf) {
        let bare = w.s.home().join("architecture.git");
        let writer = w.s.home().join("architecture-writer");
        let clone = w.s.home().join("architecture");
        git_in(
            &w.s.home(),
            &[
                "init",
                "--bare",
                "--quiet",
                "--initial-branch=main",
                bare.to_str().unwrap(),
            ],
        );
        git_in(
            &w.s.home(),
            &[
                "clone",
                "--quiet",
                bare.to_str().unwrap(),
                writer.to_str().unwrap(),
            ],
        );
        git_in(&writer, &["config", "user.email", "arch@example.test"]);
        git_in(&writer, &["config", "user.name", "Arch"]);
        std::fs::create_dir_all(writer.join("docs")).unwrap();
        std::fs::write(writer.join("docs/adr.md"), "Status: proposed\n").unwrap();
        std::fs::write(writer.join("docs/other.md"), "Other\n").unwrap();
        git_in(&writer, &["add", "."]);
        git_in(&writer, &["commit", "--quiet", "-m", "initial"]);
        git_in(&writer, &["push", "--quiet", "origin", "HEAD:main"]);
        git_in(
            &w.s.home(),
            &[
                "clone",
                "--quiet",
                bare.to_str().unwrap(),
                clone.to_str().unwrap(),
            ],
        );
        (writer, clone)
    }

    fn push_ref(writer: &std::path::Path, path: &str, text: &str) {
        std::fs::write(writer.join(path), text).unwrap();
        git_in(writer, &["add", path]);
        git_in(writer, &["commit", "--quiet", "-m", path]);
        git_in(writer, &["push", "--quiet", "origin", "HEAD:main"]);
    }

    #[test]
    fn a_private_review_goes_out_of_date_when_a_reference_file_it_read_changes() {
        let w = World::new(&config("http://unused.test"));
        let remote = remote(&w.s);
        github(&w, &remote.head);
        let (writer, arch) = reference_repo(&w);
        w.s.config(
            &json!({"me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "reference_repos": [arch.to_string_lossy()],
            "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}})
            .to_string(),
        );

        goes_out_of_date(&w, &remote.head, "architecture", &|path, text| {
            push_ref(&writer, path, text)
        });
    }

    #[test]
    fn a_private_review_goes_out_of_date_when_a_docs_folder_file_it_read_changes() {
        let w = World::new(&config("http://unused.test"));
        let remote = remote(&w.s);
        github(&w, &remote.head);
        let notes = w.s.home().join("team-notes");
        std::fs::create_dir_all(notes.join("docs")).unwrap();
        std::fs::write(notes.join("docs/adr.md"), "Status: proposed\n").unwrap();
        std::fs::write(notes.join("docs/other.md"), "Other\n").unwrap();
        w.s.config(
            &json!({"me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "reference_repos": [notes.to_string_lossy()],
            "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}})
            .to_string(),
        );
        goes_out_of_date(&w, &remote.head, "team-notes", &|path, text| {
            std::fs::write(notes.join(path), text).unwrap()
        });
    }

    /// The scenario both kinds of reference folder share: the review reads `docs/adr.md` of `name`, a change to another
    /// file marks nothing, `change` of `docs/adr.md` marks the review out of date and the short pass names only that file.
    fn goes_out_of_date(w: &World, remote_head: &str, name: &str, change: &dyn Fn(&str, &str)) {
        // the review syncs and reads docs/adr.md, and leaves one finding
        check(w, T0);
        let (args, log) = (w.log("ood-args"), w.log("ood"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", T1), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let server = Server::start(&w.s, &env);
        assert_eq!(
            server
                .api(
                    "POST",
                    "/api/action",
                    &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
                )
                .json()["ok"],
            true
        );
        server.stop();
        let start = session(w, &["review", "self-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        assert_eq!(session(w, &["read", "refs", "sync"]).code, 0);
        assert_eq!(
            session(w, &["read", "refs", "show", name, "docs/adr.md"]).out,
            "Status: proposed\n"
        );
        let file = start
            .out
            .lines()
            .find_map(|line| line.strip_prefix("findings file: "))
            .unwrap()
            .to_string();
        std::fs::write(
            &file,
            json!({"head": remote_head, "summary": "Initial summary", "findings": []}).to_string(),
        )
        .unwrap();
        assert_eq!(
            session(w, &["review", "self-end", "orders", "167", "--file", &file]).code,
            0
        );
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

        // an unchanged repo or a change to another file marks nothing
        check(w, T2);
        assert_eq!(card(w, T2)["changedSince"], Value::Null);
        change("docs/other.md", "Other changed\n");
        check(w, T2);
        assert_eq!(card(w, T2)["changedSince"], Value::Null);
        assert_eq!(card(w, T2)["current"], true);
        assert_eq!(state(w), "waits_for_github");

        // a change to docs/adr.md marks the review out of date
        change("docs/adr.md", "Status: accepted\n");
        check(w, T3);
        let card_now = card(w, T3);
        assert_eq!(
            card_now["changedSince"],
            format!("{name} changed").as_str(),
            "{card_now}"
        );
        assert_eq!(card_now["current"], false);
        check(w, T4);
        // Private review is off: nothing starts by itself, the PR waits for Review now
        assert_eq!(state(w), "waits_for_github");
        assert_eq!(
            card(w, T4)["changedSince"],
            format!("{name} changed").as_str(),
            "one mark, kept until the short pass"
        );

        // the short pass checks only the changed file and drops the mark
        let again = review(w, remote_head, T5);
        assert!(
            again.contains(&format!(
                "pass: a short pass: only {name} changed since the last review"
            )),
            "{again}"
        );
        assert!(
            again.contains(&format!("prw read refs diff {name} "))
                && again.contains("-- docs/adr.md"),
            "{again}"
        );
        assert!(!again.contains("docs/other.md"), "{again}");
        assert!(
            again.contains("earlier findings: 0 stay as they are"),
            "{again}"
        );
        let after = card(w, T5);
        assert_eq!(after["changedSince"], Value::Null);
        assert_eq!(after["current"], true);
        check(w, T5);
        assert_eq!(
            card(w, T5)["changedSince"],
            Value::Null,
            "the read file moved to the new commit"
        );
    }

    fn open_findings(w: &World, now: &'static str) -> Vec<String> {
        card(w, now)["review"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["state"] == "open")
            .map(|f| {
                format!(
                    "{} {}",
                    f["where"].as_str().unwrap_or_default(),
                    f["title"].as_str().unwrap_or_default()
                )
            })
            .collect()
    }

    #[test]
    fn an_edit_of_only_the_title_or_description_gets_a_short_pass_on_the_text() {
        let w = World::new(&config("http://unused.test"));
        let remote = remote(&w.s);
        github_text(
            &w,
            &remote.head,
            (TITLE, "Adds the thing. Tests: none yet."),
        );

        // the first review reads the code and leaves one finding about it and one about the description
        check(&w, T0);
        let code = json!({"file": "a.txt", "line": 1, "title": "Code point", "problem": "p", "fix": "f", "severity": "minor"});
        let text = json!({"where": "description", "title": "Claims tests", "problem": "p", "fix": "f", "severity": "minor"});
        let first = review_with(&w, &remote.head, T1, &json!([code, text]), None);
        assert!(!first.contains("short pass"), "{first}");
        check(&w, T2);
        assert_eq!(card(&w, T2)["changedSince"], Value::Null);
        assert_eq!(card(&w, T2)["current"], true);

        // the same text read again marks nothing; the description edited does, and the head is no longer reviewed
        github_text(
            &w,
            &remote.head,
            (TITLE, "Adds the thing. Tests: in a_test."),
        );
        check(&w, T3);
        let edited = card(&w, T3);
        assert_eq!(
            edited["changedSince"], "title or description edited",
            "{edited}"
        );
        assert_eq!(edited["current"], false);
        check(&w, T4);
        assert_eq!(
            card(&w, T4)["changedSince"],
            "title or description edited",
            "one mark, kept"
        );

        // the short pass prints the new text and the code's finding for reference, and refuses a finding with a file
        let fixed = json!({"where": "description", "title": "Tests named", "problem": "p", "fix": "f", "severity": "minor"});
        let again = review_with(
            &w,
            &remote.head,
            T5,
            &json!([fixed]),
            Some((&json!([code]), "title and description")),
        );
        assert!(
            again.contains("pass: a short pass on the title and description"),
            "{again}"
        );
        assert!(
            again.contains("title: ORD-5 Add the thing") && again.contains("Tests: in a_test."),
            "{again}"
        );
        assert!(
            again.contains("the code, reviewed at") && again.contains("Code point"),
            "{again}"
        );
        assert!(!again.contains("ticket: changed since"), "{again}");
        let after = card(&w, T5);
        assert_eq!(after["changedSince"], Value::Null);
        assert_eq!(after["current"], true);
        let kept = open_findings(&w, T5);
        assert!(
            kept.iter().any(|f| f.contains("Code point")),
            "the code's finding stays: {kept:?}"
        );
        assert!(kept.iter().any(|f| f.contains("Tests named")), "{kept:?}");
        assert!(
            !kept.iter().any(|f| f.contains("Claims tests")),
            "the text finding the edit fixed is gone: {kept:?}"
        );

        // the new text is the print: the next check marks nothing
        check(&w, T5);
        assert_eq!(card(&w, T5)["changedSince"], Value::Null);
    }

    /// The world of `config`, with the private review of your PRs on: a pass starts by itself.
    fn config_mine(site: &str) -> String {
        json!({"me": "me", "check_interval": 0, "jira_site": site,
        "repos": [{"repo": "acme/orders", "name": "orders"}],
        "auto_review": {"on": true, "mine": {"on": true}, "quiet_minutes": 0, "at_once": {"prs": 1, "mine": 1}}})
    .to_string()
    }

    /// The pass that starts by itself reviews the head and finds nothing; its session quits and the PR waits for GitHub.
    fn reviewed_by_itself(w: &World, head: &str) {
        check(w, T0);
        check(w, T1);
        assert!(
            wait(|| w.state_of(review_id()) == "working"),
            "the second look starts the review: {}",
            w.state_of(review_id())
        );
        let start = session(w, &["review", "self-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        let file = start
            .out
            .lines()
            .find_map(|line| line.strip_prefix("findings file: "))
            .unwrap()
            .to_string();
        let text = json!({"head": head, "summary": "fine", "findings": []});
        std::fs::write(&file, text.to_string()).unwrap();
        let end = session(w, &["review", "self-end", "orders", "167", "--file", &file]);
        assert_eq!(end.code, 0, "{}", end.err);
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
        check(w, T2);
        assert_eq!(state(w), "waits_for_github");
        assert!(w.sessions().is_empty(), "the head is reviewed: no pass");
    }

    /// A PR of yours at Waits for GitHub, its head already reviewed: an edit of the description queues the short pass on
    /// the text at the next check, though the head did not move.
    #[test]
    fn a_text_edit_on_a_reviewed_pr_of_yours_gets_a_pass_at_the_next_check() {
        let w = World::new(&config_mine("http://unused.test"));
        let remote = remote(&w.s);
        github_text(&w, &remote.head, (TITLE, "Adds the thing."));
        reviewed_by_itself(&w, &remote.head);

        github_text(
            &w,
            &remote.head,
            (TITLE, "Adds the thing. Tests: in a_test."),
        );
        check(&w, T3);
        assert!(
            wait(|| w.state_of(review_id()) == "working"),
            "the edit starts the short pass: {}",
            w.state_of(review_id())
        );
        let start = session(&w, &["review", "self-start", "orders", "167"]);
        assert!(
            start
                .out
                .contains("pass: a short pass on the title and description"),
            "{}",
            start.out
        );
    }

    /// The same for an edit of the ticket in Jira: the next check starts the pass. Refs are left out: a reference repo
    /// needs a world of its own, and the mark is read in the same line of `discover` as the ticket's.
    #[test]
    fn a_ticket_edit_on_a_reviewed_pr_of_yours_gets_a_pass_at_the_next_check() {
        let w = World::new(&config_mine("http://unused.test"));
        w.s.jira_login();
        let remote = remote(&w.s);
        github(&w, &remote.head);
        let before = jira("Add the thing", 0);
        w.s.config(&config_mine(&before.url));
        reviewed_by_itself(&w, &remote.head);

        let after = jira("Add the thing, with a flag", 0);
        w.s.config(&config_mine(&after.url));
        check(&w, T3);
        assert_eq!(card(&w, T3)["changedSince"], "ORD-5 edited");
        assert!(
            wait(|| w.state_of(review_id()) == "working"),
            "the edit starts the pass: {}",
            w.state_of(review_id())
        );
    }
}

mod reviews_pass_moves_pr {
    //! A review that ended moves its PR on, end to end: `prw` run as a program with the fake gh and the fake claude. A pass
    //! for a teammate's PR ends done with its comments posted: the PR leaves In review (its review job is over) and is
    //! not parked there.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, T1};
    use common::World;
    use serde_json::{json, Value};

    fn session_name() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }

    fn pr_row(w: &World) -> Value {
        let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
        let row = list["states"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["key"] == "orders#201")
            .cloned();
        row.expect("orders#201 kept")
    }

    fn as_session(w: &World, words: &[&str]) -> testkit::Run {
        *w.now.borrow_mut() = T1.into();
        w.run(
            &[
                ("PR_WATCH_BACKGROUND", session_name()),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
            "",
            words,
        )
    }

    #[test]
    fn a_pass_that_ended_done_moves_its_pr_out_of_in_review() {
        let w = World::new(common::reviewsworld::CONFIG);
        github(&w);
        check(&w, T1);
        assert_eq!(pr_row(&w)["state"], "in_review");

        let file = w.s.home().join("findings.json");
        let review = json!({"body": "", "comments": [{"path": "src/a.rs", "line": 4, "body": "Rename this."}]});
        std::fs::write(&file, review.to_string()).unwrap();
        let start = as_session(&w, &["review", "start-pass", "orders", "201"]);
        assert_eq!(start.code, 0, "{}", start.err);
        let post = as_session(
            &w,
            &["review", "post", "orders", "201", file.to_str().unwrap()],
        );
        assert_eq!(post.code, 0, "{}", post.err);
        as_session(
            &w,
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        let end = as_session(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "h201",
                "--verdict",
                "comment",
            ],
        );
        assert_eq!(end.code, 0, "{}", end.err);

        let row = pr_row(&w);
        assert_eq!(row["state"], "waits_for_github", "{row}");
        assert_eq!(row["parked"], false, "{row}");
    }
}

mod reviews_paused_stays {
    //! A review you paused keeps its session, end to end: `prw` runs as a program with the fake gh and the fake claude,
    //! the clock is `PRW_NOW`. Its session is idle with no terminal on it, far past `stay_open_minutes`: it is still
    //! live, the pass is Paused, and Resume types "continue" into it. A paused pass whose host died is dropped at the
    //! next check. (A pass that ended closes its idle session at that time: `reviews_private_closes.rs`.)
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, prw, running, serve, CONFIG, T1};
    use common::{wait, World};
    use serde_json::{json, Value};

    fn review_id() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }
    /// 45 minutes after the pause, past the 30 of `stay_open_minutes`, and five hours after it.
    const T1_45: &str = "2026-11-02T10:45:00Z";
    const T1_300: &str = "2026-11-02T15:00:00Z";

    fn press(w: &World, now: &str, action: &str) -> Value {
        let server = serve(w, now);
        let body = json!({"action": action, "repo": "orders", "pr": 201});
        let said = server.api("POST", "/api/action", &body).json();
        server.stop();
        said
    }

    fn pass(w: &World) -> String {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT state FROM states WHERE tbl = 'pass' AND key = 'orders#201'",
            [],
            |row| row.get(0),
        )
        .unwrap()
    }

    /// A world with workers to spare, the pass of PR 201 paused at T1 and its session idle, as Claude's hook says a
    /// minute after the Esc.
    fn paused() -> World {
        let w = World::new(
            &CONFIG
                .replace("\"prs\": 1", "\"prs\": 4")
                .replace("\"max_per_day\": 2", "\"max_per_day\": 9"),
        );
        github(&w);
        check(&w, T1);
        assert!(running(&w).contains(&review_id().to_string()));
        let said = press(&w, T1, "review-pause");
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(w.event("rev", review_id(), "idle", "").code, 0);
        assert_eq!(w.session(review_id()).unwrap()["state"], "idle");
        w
    }

    #[test]
    fn a_paused_review_keeps_its_session_past_the_stay_open_time_and_resume_reaches_it() {
        let w = paused();
        let host = w.session(review_id()).unwrap()["pid"].clone();

        check(&w, T1_45);
        check(&w, T1_300);
        let session = w.session(review_id()).expect("the paused review's session");
        assert_eq!(session["attached"], false, "no terminal holds it open");
        assert_eq!(session["pid"], host, "the same host, not a new one");
        assert_eq!(pass(&w), "paused");

        let said = press(&w, T1_300, "review-resume");
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(pass(&w), "running");
        let typed = || std::fs::read_to_string(w.log("rev")).unwrap_or_default();
        assert!(wait(|| typed().contains("continue")), "{}", typed());
    }

    #[test]
    fn the_word_pauses_the_pass_as_the_button_does() {
        let w = World::new(
            &CONFIG
                .replace("\"prs\": 1", "\"prs\": 4")
                .replace("\"max_per_day\": 2", "\"max_per_day\": 9"),
        );
        github(&w);
        check(&w, T1);
        assert!(running(&w).contains(&review_id().to_string()));
        let said = prw(&w, T1, &["press", "review-pause", "orders", "201"]);
        assert_eq!(said.code, 0, "{}", said.err);
        assert!(said.out.contains("paused"), "{}", said.out);
        assert_eq!(pass(&w), "paused");
        let again = prw(&w, T1, &["press", "review-pause", "orders", "201"]);
        assert_eq!(again.code, 1, "{}", again.out);
        assert!(
            again.err.contains("no review runs to pause"),
            "{}",
            again.err
        );
        assert_eq!(pass(&w), "paused", "the pass stays paused");
    }

    #[test]
    fn the_busy_word_refuses_a_way_it_does_not_know_before_it_keeps_anything() {
        let w = World::new(
            &CONFIG
                .replace("\"prs\": 1", "\"prs\": 4")
                .replace("\"max_per_day\": 2", "\"max_per_day\": 9"),
        );
        github(&w);
        check(&w, T1);
        let kept = || {
            let text = std::fs::read_to_string(w.s.state().join("config.json")).unwrap();
            serde_json::from_str::<Value>(&text).unwrap()["auto_review"]["when_busy"].clone()
        };
        assert!(kept().is_null());
        let typo = prw(
            &w,
            T1,
            &["press", "review-busy", "orders", "201", "puase", "--always"],
        );
        assert_eq!(typo.code, 1, "{}", typo.out);
        assert!(typo.err.contains("puase is not a way"), "{}", typo.err);
        assert!(kept().is_null(), "the typo was kept: {}", kept());
    }

    #[test]
    fn a_paused_review_whose_host_is_gone_is_dropped_at_the_next_check() {
        let w = paused();
        let host = w.session(review_id()).unwrap()["pid"].to_string();
        let killed = std::process::Command::new("kill")
            .args(["-9", &host])
            .status()
            .unwrap();
        assert!(killed.success());
        assert!(
            wait(|| w.session(review_id()).is_none()),
            "the host is gone"
        );

        check(&w, T1);
        assert_eq!(pass(&w), "ended");
        assert_eq!(w.state_of(review_id()), "ended");
    }
}

mod reviews_plan_limit {
    //! The Claude plan's limit, end to end: `prw` run as a program with the fake gh and the fake claude. A pass that met it
    //! says so once in Errors, holds every start (also Review now) until the reset and goes on after it.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, prw, CONFIG, T1, T1_5};
    use common::{wait, World};

    const LIMIT: &str = "You've hit your session limit · resets 9pm (Europe/Chisinau)";
    const AFTER_RESET: &str = "2026-11-02T21:30:00Z";

    /// The Errors lines of the plan's limit, as `prw errors --all --json` lists them.
    fn lines(w: &World) -> Vec<serde_json::Value> {
        w.s.prw(&["errors", "--all", "--json"]).json()["errors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|line| line["source"] == "plan-limit")
            .cloned()
            .collect()
    }

    #[test]
    fn the_plan_limit_is_said_once_per_reset_holds_review_now_and_lets_go_at_the_reset() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        w.s.prw(&["send", session_id(Kind::Review, "", "orders", "201"), LIMIT]);
        std::thread::sleep(std::time::Duration::from_millis(500));
        check(&w, T1_5);
        assert!(wait(|| w.state_of(session_id(
            Kind::Review,
            "",
            "orders",
            "201"
        )) == "ended"));

        // the next check reads the same answer nowhere: one line, not two
        check(&w, T1_5);
        let said = lines(&w);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0]["recoveredAt"].is_null(), "{said:?}");

        // Review now waits for the reset too
        let asked = prw(&w, T1_5, &["review-now", "orders", "201"]);
        assert_eq!(asked.code, 0, "{}", asked.err);
        assert!(asked.out.contains("held by plan"), "{}", asked.out);

        // at the reset the hold goes and the line is marked recovered
        check(&w, AFTER_RESET);
        assert!(!lines(&w)[0]["recoveredAt"].is_null(), "{:?}", lines(&w));
    }

    #[test]
    fn the_fable_limit_holds_no_start_and_leaves_the_plan_alone() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        w.s.prw(&[
            "send",
            session_id(Kind::Review, "", "orders", "201"),
            "You've reached your Fable limit",
        ]);
        std::thread::sleep(std::time::Duration::from_millis(500));
        check(&w, T1_5);
        assert!(wait(|| w.state_of(session_id(
            Kind::Review,
            "",
            "orders",
            "201"
        )) == "ended"));

        // no plan line in Errors, and Review now is not held by the plan
        check(&w, T1_5);
        assert!(lines(&w).is_empty(), "{:?}", lines(&w));
        let asked = prw(&w, T1_5, &["review-now", "orders", "201"]);
        assert!(!asked.out.contains("held by plan"), "{}", asked.out);
    }
}

mod reviews_private {
    //! Reviews in prw, part 3 end to end: the private review of your own PR. `prw` runs as a program with real git on a
    //! temp bare remote, the fake gh and the fake claude. One scenario: with Private review off only Review now starts a
    //! review of your PR, its session reads the earlier findings and writes its own, which show on the card and are kept
    //! as items; your marks move them; the staged fixes of the fix session are read before the push (a "fixes staged"
    //! word handed after its push asks the review nothing); with Private review on a new head starts one by itself; and
    //! the fake gh sees no write at all.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::gitworld::{kept, remote, stage, BRANCH, TITLE};
    use common::server::Server;
    use common::{tag_env, wait, World};
    use serde_json::{json, Value};
    use testkit::Run;

    const T0: &str = "2026-11-02T10:00:00Z";
    const T1: &str = "2026-11-02T10:01:00Z";
    const T2: &str = "2026-11-02T10:02:00Z";
    const T3: &str = "2026-11-02T10:03:00Z";
    const T4: &str = "2026-11-02T10:04:00Z";
    const T5: &str = "2026-11-02T10:05:00Z";
    const T6: &str = "2026-11-02T10:06:00Z";
    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "quiet_minutes": 0, "at_once": {"prs": 1, "mine": 1}}}"#;
    fn review_id() -> &'static str {
        session_id(Kind::Review, "ORD-5", "orders", "167")
    }
    const F1: &str = "orders-167-f1";
    const F2: &str = "orders-167-f2";

    /// GitHub's world: your PR 167 at `head`; nothing else, and nothing posted.
    fn github(w: &World, head: &str) {
        let fields = json!({"headRefOid": head, "headRefName": BRANCH});
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
    }

    fn prw(w: &World, now: &str, words: &[&str]) -> Run {
        *w.now.borrow_mut() = now.into();
        let (args, log) = (w.log("priv-args"), w.log("priv"));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
        w.run(&env, "", words)
    }

    /// A word of the review session, as its Claude runs it.
    fn session(w: &World, words: &[&str]) -> Run {
        w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", words)
    }

    fn check(w: &World, now: &str) {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn one_line(run: &Run) -> String {
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        run.out.trim().to_string()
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

    fn state(w: &World) -> String {
        kept(&w.s, "orders#167")["state"].as_str().unwrap().into()
    }

    fn status(server: &Server) -> Value {
        server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone()
    }

    fn findings(server: &Server) -> Vec<Value> {
        status(server)["review"]["findings"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn mark(server: &Server, id: &str, mark: &str) -> (u16, Value) {
        let reply = server.api(
            "POST",
            "/api/action",
            &json!({"action": "mark-finding", "repo": "orders", "pr": 167, "id": id, "mark": mark}),
        );
        (reply.code, reply.json())
    }

    fn press(server: &Server, action: &str) -> (u16, Value) {
        let reply = server.api(
            "POST",
            "/api/action",
            &json!({"action": action, "repo": "orders", "pr": 167}),
        );
        (reply.code, reply.json())
    }

    fn serve(w: &World, now: &'static str) -> Server {
        let (args, log) = (w.log("priv-args"), w.log("priv"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        Server::start(&w.s, &env)
    }

    /// The writes the fake gh saw: a POST, a body, a delete or a GraphQL mutation.
    fn writes(w: &World) -> Vec<String> {
        w.s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| {
                call.contains("event=")
                    || call.contains("body=")
                    || call.contains("DELETE")
                    || call.contains("mutation")
            })
            .collect()
    }

    /// The findings file the session's start named.
    fn file_of(start: &Run) -> String {
        let line = start
            .out
            .lines()
            .find_map(|line| line.strip_prefix("findings file: "))
            .unwrap_or_else(|| panic!("no findings file: {}", start.out));
        line.to_string()
    }

    fn write_findings(file: &str, head: &str, found: Value, fixed: Value) {
        let text =
            json!({"head": head, "summary": "two things", "findings": found, "fixed": fixed});
        std::fs::write(file, text.to_string()).unwrap();
    }

    /// The session ends by itself once its review is done; its record is ended before the next check.
    fn session_ends(w: &World) {
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(wait(|| w.sessions().is_empty()), "the host ended");
    }

    #[test]
    fn review_by_the_watch_asks_one_pass_and_a_second_asks_nothing() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        check(&w, T0);
        let asked = prw(&w, T1, &["watch", "review", "orders#167"]);
        assert_eq!(asked.code, 0, "{}", asked.err);
        assert!(
            wait(|| w.session(review_id()).is_some()),
            "one review session"
        );
        let again = prw(&w, T2, &["watch", "review", "orders#167"]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert!(
            again.out.contains("a review is asked for already"),
            "{}",
            again.out
        );
        let reviews = w
            .sessions()
            .into_iter()
            .filter(|one| one["kind"] == "review");
        assert_eq!(reviews.count(), 1, "the second word started nothing");
    }

    #[test]
    fn a_review_the_watch_cannot_ask_for_sends_the_pr_to_your_call_with_the_reason() {
        let w = World::new(&CONFIG.replace("\"on\": true,", "\"on\": true, \"max_lines\": 5,"));
        let remote = remote(&w.s);
        // a teammate's open comment keeps the PR in Fixing, where no fix session runs
        let comment = json!({"id": "t-1", "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 3,
            "comments": {"nodes": [{"author": {"login": "cy", "name": "CY"}, "body": "why?",
            "url": "https://github.com/acme/orders/pull/167#t-1", "createdAt": "2026-11-02T09:00:00Z"}]}});
        let fields = json!({"headRefOid": remote.head, "headRefName": BRANCH, "reviewThreads": {"nodes": [comment]}});
        w.s.world(
            &json!({"answers": [
                answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
                answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
            ]})
            .to_string(),
        );
        check(&w, T0);
        assert_eq!(state(&w), "fixing");
        let asked = prw(&w, T1, &["watch", "review", "orders#167"]);
        assert_eq!(asked.code, 0, "{} {}", asked.out, asked.err);
        assert!(w.sessions().is_empty(), "no pass was allowed");
        let pr = kept(&w.s, "orders#167");
        assert_eq!(pr["state"], "your_call", "{pr}");
        assert!(
            pr["why"]
                .as_str()
                .unwrap_or_default()
                .contains("asked for a review again"),
            "{pr}"
        );
    }

    #[test]
    fn reviews_part_three_the_private_review_of_your_own_pr() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);

        // Private review off: your PR waits In review and no session starts by itself
        check(&w, T0);
        check(&w, T1);
        assert_eq!(state(&w), "in_review");
        assert!(w.sessions().is_empty(), "Private review is off");

        // Review now starts the private review, at once
        let server = serve(&w, T2);
        let (code, said) = press(&server, "review-mine");
        assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
        assert!(
            wait(|| w.session(review_id()).is_some()),
            "one review session"
        );
        let started = w.session(review_id()).expect("one review session");
        assert_eq!(started["pr"], "orders#167");
        let prompt = w.launched("priv")["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .to_string();
        assert!(prompt.contains("self-start"), "{prompt}");
        assert!(
            prompt.contains("not a git repo") && prompt.contains("prw read code"),
            "{prompt}"
        );
        // a file only the PR has, and the pages of a long diff
        assert!(
            prompt.contains("`prw read pr orders 167 file <path>`")
                && prompt.contains("`prw read pr orders 167 diff <line>`"),
            "{prompt}"
        );

        // its words: self-start names the head and the file; self-end keeps the findings as items
        let start = session(&w, &["review", "self-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        assert!(
            start.out.contains(&format!("head: {}", remote.head)),
            "{}",
            start.out
        );
        assert!(start.out.contains("staged work: none"), "{}", start.out);
        let file = file_of(&start);
        refused(&session(
            &w,
            &[
                "review",
                "self-end",
                "orders",
                "167",
                "--file",
                "/nowhere.json",
            ],
        ));
        write_findings(&file, "not-the-head", json!([]), json!([]));
        let stale = refused(&session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file],
        ));
        assert!(stale.contains("head"), "{stale}");
        write_findings(
            &file,
            &remote.head,
            json!([
                {"file": "b.txt", "line": 1, "title": "Rename the thing", "problem": "The name lies.",
                 "fix": "let total = 1;", "severity": "critical"},
                {"file": "b.txt", "line": 2, "title": "Drop the dead line", "problem": "Nothing reads it.",
                 "fix": "", "severity": "minor"},
            ]),
            json!([]),
        );
        one_line(&session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file],
        ));
        assert_eq!(state(&w), "fixing", "findings make Fixing");
        let shown = findings(&server);
        assert_eq!(shown.len(), 2, "{shown:?}");
        assert_eq!(shown[0]["id"], F1);
        assert_eq!(shown[0]["title"], "Rename the thing");
        assert_eq!(shown[0]["file"], "b.txt");
        assert_eq!(shown[0]["severity"], "critical");
        assert_eq!(shown[0]["mark"], "");
        assert_eq!(status(&server)["current"], true, "the head is reviewed");

        // the pass is kept as a run for the picker: private, its findings counted, the steps a private review skips said
        let runs = server
            .api("GET", "/api/runs?repo=orders&pr=167", &json!({}))
            .json();
        let run = &runs["runs"][0];
        assert_eq!(
            (
                run["kind"].as_str(),
                run["findings"].as_u64(),
                run["outcome"].as_str(),
                run["tone"].as_str()
            ),
            (Some("private"), Some(2), Some("2 findings"), Some("amber")),
            "{runs}"
        );
        let path = format!(
            "/api/runs?repo=orders&pr=167&at={}",
            run["at"].as_str().unwrap()
        );
        let one = server.api("GET", &path, &json!({})).json();
        assert_eq!(one["run"]["title"], "3 steps done, 3 skipped", "{one}");
        assert_eq!(
            one["run"]["steps"][0]["why"],
            "a private review: no lock on GitHub"
        );

        // your marks, as the page sends them: not relevant, open again, a pick of a fix, done; a wrong one is refused
        let (_, said) = mark(&server, F2, "not relevant");
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(findings(&server)[1]["mark"], "not relevant");
        let (_, said) = mark(&server, F2, "");
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(findings(&server)[1]["mark"], "");
        one_line(&prw(
            &w,
            T3,
            &[
                "state",
                "item",
                "orders#167",
                F2,
                "your_call",
                "--by",
                "you",
            ],
        ));
        let (_, said) = mark(&server, F2, "pick:session");
        assert_eq!(said["ok"], true, "{said}");
        let (_, said) = mark(&server, F2, "done");
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(findings(&server)[1]["mark"], "done");
        let (code, said) = mark(&server, F2, "bogus");
        assert_eq!((code, &said["ok"]), (400, &json!(false)), "{said}");
        let line = said["message"].as_str().unwrap();
        for known in ["done", "not relevant", "left as is", "pick:review"] {
            assert!(line.contains(&format!("{known:?}")), "{line}");
        }
        let (code, said) = mark(&server, "orders-167-f9", "done");
        assert_eq!((code, &said["ok"]), (400, &json!(false)), "{said}");
        server.stop();

        // the stop of the session ends its pass; the head is reviewed, so nothing starts by itself again
        session_ends(&w);
        check(&w, T3);
        assert!(
            wait(|| w.state_of(review_id()) == "ended"),
            "{}",
            w.state_of(review_id())
        );

        // the fix session fixes in its folder and stages; with Auto-push off the fixes wait: Review now reads them first
        one_line(&prw(&w, T3, &["switch", "orders#167", "auto_push", "off"]));
        let folder = stage(&w.s, "fix.txt", "fixed it\n");
        let folder = folder.to_str().unwrap();
        one_line(&prw(
            &w,
            T3,
            &[
                "settled", "orders", "167", F1, "fixed", "Renamed.", "--folder", folder,
            ],
        ));
        let staged = prw(&w, T3, &["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(staged.code, 0, "{}", staged.err);
        assert_eq!(staged.json()["outcome"], "staged");
        assert_eq!(state(&w), "staged");
        let server = serve(&w, T4);
        let (code, said) = press(&server, "review-mine");
        assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
        assert_eq!(
            state(&w),
            "in_review",
            "Review now on staged fixes reviews them"
        );
        let start = session(&w, &["review", "self-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        assert!(
            start.out.contains("fix.txt") && start.out.contains("+fixed it"),
            "the review reads the staged change: {}",
            start.out
        );
        assert!(
            start.out.contains(F1),
            "the earlier findings are listed: {}",
            start.out
        );
        let file = file_of(&start);
        write_findings(&file, &remote.head, json!([]), json!([]));
        one_line(&session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file],
        ));
        assert_eq!(
            state(&w),
            "staged",
            "nothing new: the fixes still wait for the push"
        );
        server.stop();
        session_ends(&w);

        // Private review on, Auto-push on: the push carries the fixes, and the new head starts a review by itself
        one_line(&prw(&w, T5, &["mine-review-on"]));
        one_line(&prw(&w, T5, &["switch", "orders#167", "auto_push", "on"]));
        check(&w, T5);
        assert_eq!(
            state(&w),
            "waits_for_github",
            "the push carried the fixes the review already read: the new head counts as reviewed"
        );
        assert_ne!(remote.branch_head(&w.s), remote.head);
        github(&w, &remote.branch_head(&w.s));
        check(&w, T6);
        assert_eq!(w.sessions().len(), 0, "no second review of the same change");
        let server = serve(&w, T6);
        let (code, said) = press(&server, "review-mine");
        assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
        server.stop();
        assert_eq!(state(&w), "in_review", "Review now starts a review by hand");

        // a "fixes staged" word handed after its push asks the review nothing
        let late = refused(&prw(&w, T6, &["fixes-staged", "orders", "167"]));
        assert!(late.contains("167"), "{late}");
        let start = session(&w, &["review", "self-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        assert!(
            start.out.contains("staged work: none"),
            "the push carried them: {}",
            start.out
        );
        assert!(start.out.contains(F1), "{}", start.out);
        let file = file_of(&start);
        write_findings(
            &file,
            &remote.branch_head(&w.s),
            json!([{"file": "b.txt", "line": 1, "title": "A new thing", "problem": "Check it.",
                "fix": "", "severity": "minor"}]),
            json!([F1]),
        );
        one_line(&session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file],
        ));
        let items = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
        let of = |id: &str| {
            items["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["item"] == id)
                .unwrap_or_else(|| panic!("no {id}"))["state"]
                .clone()
        };
        assert_eq!(of(F1), "done", "the push carried it and the review read it");
        assert_eq!(of("orders-167-f3"), "open");
        assert_eq!(state(&w), "fixing");
        assert_eq!(
            prw(&w, T6, &["queue-order"]).out,
            "",
            "nothing waits for a pass"
        );
        session_ends(&w);

        // the thread with the fix session that holds the PR: Send reaches it, Stop telling holds it back, Tell again lifts that
        let fix = w.start(
            "fix5",
            "fix",
            &[
                "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", folder,
            ],
        );
        let holder = fix["id"].as_str().unwrap().to_string();
        let server = serve(&w, T6);
        let tell = |what: &str| {
            let body = json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": what, "session": holder});
            server.api("POST", "/api/action", &body).json()
        };
        let send = || press(&server, "thread-send").1;
        assert_eq!(send()["ok"], true);
        assert_eq!(tell("stop")["ok"], true);
        let held = send();
        assert_eq!(held["ok"], false, "{held}");
        assert!(
            held["message"].as_str().unwrap().contains("Tell again"),
            "{held}"
        );
        assert_eq!(tell("again")["ok"], true);
        assert_eq!(send()["ok"], true);
        server.stop();

        // the whole way, GitHub saw no write
        assert!(writes(&w).is_empty(), "{:?}", writes(&w));
    }

    #[test]
    fn a_review_word_takes_the_short_name_the_full_name_and_owner_slash_name() {
        let w = World::new(
            r#"{"me": "me", "repos": [{"repo": "acme/team-orders", "name": "orders"}]}"#,
        );
        for name in ["orders", "team-orders", "acme/team-orders"] {
            let run = session(&w, &["review", "status", name, "171"]);
            assert_eq!(
                (run.code, run.out.trim()),
                (0, "free"),
                "{name}: {}",
                run.err
            );
        }
        let said = refused(&session(&w, &["review", "status", "orders", "171"]));
        assert!(said.contains("is not a repo prw watches"), "{said}");
    }

    #[test]
    fn review_now_moves_nothing_while_a_fix_session_works_and_the_start_moves_the_pr() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        check(&w, T0);
        check(&w, T1);
        let server = serve(&w, T2);
        assert_eq!(press(&server, "review-mine").1["ok"], true);
        let start = session(&w, &["review", "self-start", "orders", "167"]);
        let file = file_of(&start);
        write_findings(
            &file,
            &remote.head,
            json!([{"file": "b.txt", "line": 1, "title": "Rename the thing", "problem": "The name lies.",
                "fix": "let total = 1;", "severity": "critical"}]),
            json!([]),
        );
        one_line(&session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file],
        ));
        session_ends(&w);
        assert_eq!(state(&w), "fixing", "findings make Fixing");

        // the fix session works the PR: Review now queues the pass and the PR stays Fixing, owned by that session
        let folder = w.folder("fix");
        let fix = w.start(
            "fix",
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        let holder = fix["id"].as_str().unwrap().to_string();
        let (code, said) = press(&server, "review-mine");
        assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
        assert_eq!(
            said["message"],
            format!("orders #167: queued, waits for {holder} to close"),
            "{said}"
        );
        assert!(said["busy"].is_null(), "{said}");
        assert_eq!(state(&w), "fixing", "the press moves nothing");
        let cards = w.s.prw(&["cards", "--json"]).json();
        let card = cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["key"] == "orders#167")
            .cloned()
            .expect("the card");
        assert!(card["queued"].is_object(), "its pass is queued: {card}");

        // the fix session closes: the review really starts, and only then the PR is In review
        w.s.prw(&["send", &holder, "quit"]);
        assert!(
            wait(|| w.session(&holder).is_none()),
            "the fix session ended"
        );
        check(&w, T3);
        assert!(w.session(review_id()).is_some(), "the review started");
        assert_eq!(state(&w), "in_review", "the start moved it");
        server.stop();
    }
}

mod reviews_private_closes {
    //! A private review with nothing left to answer gives its place back, end to end: `prw` runs as a program with the
    //! fake gh and the fake claude, the clock is `PRW_NOW`. A clean pass closes within a minute; one with findings is open
    //! at 29 minutes and closes at the last mark at once; a later message starts its time again; an open terminal holds
    //! it. Each close puts its reason in the action log.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::gitworld::{remote, BRANCH, TITLE};
    use common::server::Server;
    use common::{tag_env, wait, World};
    use portable_pty::{native_pty_system, Child, CommandBuilder, PtySize};
    use serde_json::{json, Value};
    use std::io::Read;
    use std::path::Path;

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;
    fn review_id() -> &'static str {
        session_id(Kind::Review, "ORD-5", "orders", "167")
    }
    const PRW: &str = env!("CARGO_BIN_EXE_prw");

    /// Minute `min` of the test's day as the clock says it (it starts at 10:00).
    fn at(min: i64) -> &'static str {
        let text = format!("2026-11-02T{:02}:{:02}:00Z", 10 + min / 60, min % 60);
        Box::leak(text.into_boxed_str())
    }

    fn github(w: &World, head: &str) {
        let fields = json!({"headRefOid": head, "headRefName": BRANCH});
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
    }

    fn prw(w: &World, now: &str, words: &[&str]) -> testkit::Run {
        *w.now.borrow_mut() = now.into();
        let (args, log) = (w.log("closes-args"), w.log("closes"));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
        w.run(&env, "", words)
    }

    fn check(w: &World, min: i64) {
        let run = prw(w, at(min), &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn serve(w: &World, min: i64) -> Server {
        let (args, log) = (w.log("closes-args"), w.log("closes"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", at(min)), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        Server::start(&w.s, &env)
    }

    fn press(server: &Server) {
        let body = json!({"action": "review-mine", "repo": "orders", "pr": 167});
        assert_eq!(server.api("POST", "/api/action", &body).json()["ok"], true);
    }

    fn mark(server: &Server, id: &str) {
        let body = json!({"action": "mark-finding", "repo": "orders", "pr": 167, "id": id, "mark": "done"});
        assert_eq!(server.api("POST", "/api/action", &body).json()["ok"], true);
    }

    /// One private pass at minute `min`: Review now, then the session's start and its end with `found`.
    fn pass(w: &World, head: &str, min: i64, found: Value) -> String {
        check(w, min);
        let server = serve(w, min);
        press(&server);
        server.stop();
        let words = |word: &str, extra: &[&str]| {
            let mut all = vec!["review", word, "orders", "167"];
            all.extend(extra);
            *w.now.borrow_mut() = at(min).into();
            w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", &all)
        };
        let start = words("self-start", &[]);
        assert_eq!(start.code, 0, "{}", start.err);
        let file = start
            .out
            .lines()
            .find_map(|line| line.strip_prefix("findings file: "))
            .unwrap()
            .to_string();
        let text = json!({"head": head, "summary": "done", "findings": found, "fixed": []});
        std::fs::write(&file, text.to_string()).unwrap();
        let end = words("self-end", &["--file", &file]);
        assert_eq!(end.code, 0, "{}", end.err);
        end.out
    }

    fn finding(title: &str, earlier: &str) -> Value {
        json!({"file": "b.txt", "line": 1, "title": title, "problem": "Check it.", "fix": "",
           "severity": "minor", "earlier": earlier})
    }

    fn alive(w: &World) -> bool {
        w.session(review_id()).is_some()
    }

    fn gone(w: &World) -> bool {
        wait(|| !alive(w))
    }

    fn actions(w: &World) -> String {
        let all = std::fs::read_to_string(w.s.state().join("logs").join("actions.log"))
            .unwrap_or_default();
        all.lines()
            .filter(|line| line.contains("review") && !line.contains("no reviewer"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn stop(w: &World, min: i64) {
        *w.now.borrow_mut() = at(min).into();
        let run = w.event("closes", review_id(), "stop", "");
        assert_eq!(run.code, 0, "{}", run.err);
    }

    /// Your own terminal on the session: `prw attach` in a pty.
    fn attach(w: &World) -> Box<dyn Child + Send + Sync> {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let from = w.s.command(Path::new(PRW));
        let mut command = CommandBuilder::new(PRW);
        command.args(["attach", review_id()]);
        for (key, value) in from.get_envs() {
            match value {
                Some(value) => command.env(key, value),
                None => command.env_remove(key),
            }
        }
        let mut child = pair.slave.spawn_command(command).unwrap();
        // the screen is drawn to a reader nobody looks at, but someone must read it
        let mut reader = pair.master.try_clone_reader().unwrap();
        let drawn = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let keep = drawn.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            while let Ok(n @ 1..) = reader.read(&mut chunk) {
                keep.lock().unwrap().extend_from_slice(&chunk[..n]);
            }
        });
        std::mem::forget(pair.master);
        let attached = || {
            w.session(review_id())
                .is_some_and(|one| one["attached"] == true)
        };
        assert!(
            wait(attached),
            "attached: {:?} {}",
            child.try_wait(),
            String::from_utf8_lossy(&drawn.lock().unwrap())
        );
        child
    }

    #[test]
    fn a_private_review_with_nothing_left_to_answer_closes_its_session() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        let head = remote.head.clone();

        // no fix session takes the place a review gives back
        check(&w, 0);
        assert_eq!(
            prw(&w, at(0), &["switch", "orders#167", "auto_fix", "off"]).code,
            0
        );

        // a clean pass: its session is gone within a minute, with its reason in the action log
        pass(&w, &head, 0, json!([]));
        assert!(alive(&w), "the pass ended, the check has not run yet");
        check(&w, 1);
        assert!(gone(&w), "a clean pass gives its place back");
        assert!(
            actions(&w).contains("closed: nothing to answer"),
            "{}",
            actions(&w)
        );

        // two findings: open at 29 minutes; the last mark on the card closes it at once
        pass(
            &w,
            &head,
            5,
            json!([finding("Rename it", ""), finding("Drop it", "")]),
        );
        stop(&w, 5);
        check(&w, 34);
        assert!(alive(&w), "open at 29 minutes");
        let server = serve(&w, 35);
        mark(&server, "orders-167-f1");
        assert!(alive(&w), "one finding is still open");
        mark(&server, "orders-167-f2");
        server.stop();
        assert!(gone(&w), "the last mark closes it at once");

        // a finding left open: a later message of your session starts the time again, then it closes
        pass(&w, &head, 40, json!([finding("Check it", "")]));
        stop(&w, 40);
        *w.now.borrow_mut() = at(60).into();
        let tool = r#"{"tool_name": "Bash", "tool_input": {"command": "ls"}}"#;
        assert_eq!(w.event("closes", review_id(), "tool", tool).code, 0);
        stop(&w, 61);
        check(&w, 85);
        assert!(alive(&w), "24 minutes after the last message");
        check(&w, 92);
        assert!(gone(&w), "closed at stay_open_minutes");

        // an open terminal holds it, however long
        pass(
            &w,
            &head,
            100,
            json!([finding("Check it", "orders-167-f3")]),
        );
        stop(&w, 100);
        let mut terminal = attach(&w);
        check(&w, 200);
        assert!(alive(&w), "its terminal is open");
        terminal.kill().unwrap();
        assert!(
            wait(|| w
                .session(review_id())
                .is_none_or(|one| one["attached"] == false)),
            "detached"
        );
        check(&w, 201);
        assert!(gone(&w), "the terminal closed, the time is up");
        assert!(
            actions(&w).contains("closed: idle too long"),
            "{}",
            actions(&w)
        );
    }

    /// A check moved the PR to Fixing while the private review ran: self-end still loads the findings file.
    #[test]
    fn a_private_review_ends_when_its_pr_moved_to_fixing_meanwhile() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        check(&w, 0);
        let server = serve(&w, 0);
        press(&server);
        server.stop();
        let run = |word: &str, extra: &[&str]| {
            let mut all = vec!["review", word, "orders", "167"];
            all.extend(extra);
            *w.now.borrow_mut() = at(0).into();
            w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", &all)
        };
        let start = run("self-start", &[]);
        assert_eq!(start.code, 0, "{}", start.err);
        let file = start
            .out
            .lines()
            .find_map(|line| line.strip_prefix("findings file: "))
            .unwrap()
            .to_string();
        let text = json!({"head": remote.head, "summary": "done", "findings": [finding("Rename it", "")], "fixed": []});
        std::fs::write(&file, text.to_string()).unwrap();

        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let moved = db
        .execute(
            "UPDATE states SET state = 'fixing', owner_job = 'fix-ORD-5-orders-167' WHERE tbl = 'pr' AND key = 'orders#167'",
            [],
        )
        .unwrap();
        assert_eq!(moved, 1, "the PR's row");
        drop(db);

        let end = run("self-end", &["--file", &file]);
        assert_eq!(end.code, 0, "{}", end.err);
        assert!(end.out.contains("1 open finding"), "{}", end.out);
    }

    /// `self-end` ends the pass as `end-pass` does, whatever its session does after: the pass is Ended, the card leaves
    /// Reviewing, and the next check queues nothing for that head.
    #[test]
    fn a_private_review_pass_ends_with_self_end_while_its_session_is_open() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        pass(&w, &remote.head, 0, json!([finding("Rename it", "")]));
        assert!(alive(&w), "the session is still open");

        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let state: String = db
            .query_row(
                "SELECT state FROM states WHERE tbl = 'pass' AND key = 'orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(state, "ended");

        let server = serve(&w, 1);
        let status = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        assert!(status["myPrs"][0]["background"].is_null(), "{status}");

        check(&w, 2);
        let queued: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM states WHERE tbl = 'pass' AND key = 'orders#167' AND state = 'queued'",
            [],
            |row| row.get(0),
        )
        .unwrap();
        assert_eq!(queued, 0, "the pass does not start again for this head");
        assert!(alive(&w), "the session stays as it is");
    }

    /// A finding settled as agreed before a pass, and not found by that pass, is fixed: the pass ends with none open.
    #[test]
    fn a_later_pass_that_finds_nothing_closes_an_agreed_finding() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        pass(&w, &remote.head, 0, json!([finding("Rename it", "")]));

        let settle = |min: i64| {
            *w.now.borrow_mut() = at(min).into();
            w.run(
                &[("PR_WATCH_BACKGROUND", review_id())],
                "",
                &[
                    "review",
                    "settle",
                    "orders",
                    "167",
                    "orders-167-f1",
                    "agreed",
                    "fix the description",
                ],
            )
        };
        let settled = settle(1);
        assert_eq!(settled.code, 0, "{}{}", settled.out, settled.err);

        pass(&w, &remote.head, 5, json!([]));
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let state: String = db
            .query_row(
                "SELECT state FROM states WHERE tbl = 'item' AND key LIKE '%orders-167-f1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(state, "done");
    }

    /// A pass found f1, it was agreed, and the session fixed it in its worktree: f1 is "fixed locally".
    fn fixed_locally(w: &World, head: &str) {
        pass(w, head, 0, json!([finding("Rename it", "")]));
        let settled = w.run(
            &[("PR_WATCH_BACKGROUND", review_id())],
            "",
            &[
                "review",
                "settle",
                "orders",
                "167",
                "orders-167-f1",
                "agreed",
                "fix the description",
            ],
        );
        assert_eq!(settled.code, 0, "{}{}", settled.out, settled.err);
        let job = common::gitworld::kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let by = format!("session:{job}");
        let call = [
            "state",
            "item",
            "orders#167",
            "orders-167-f1",
            "fixed",
            "--by",
            &by,
            "--job",
            &job,
        ];
        let moved = w.s.prw(&call);
        assert_eq!(moved.code, 0, "{}{}", moved.out, moved.err);
    }

    fn state_of_f1(w: &World) -> String {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT state FROM states WHERE tbl = 'item' AND key LIKE '%orders-167-f1'",
            [],
            |row| row.get(0),
        )
        .unwrap()
    }

    /// A finding fixed locally that a later pass no longer names, with nothing staged, is fixed: someone pushed it.
    #[test]
    fn a_later_pass_that_finds_nothing_closes_a_finding_fixed_locally_with_nothing_staged() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        fixed_locally(&w, &remote.head);
        assert_eq!(state_of_f1(&w), "fixed_locally");

        let out = pass(&w, &remote.head, 5, json!([]));
        assert_eq!(state_of_f1(&w), "done");
        assert!(out.contains("0 open finding(s)"), "{out}");
    }

    #[test]
    fn a_later_pass_keeps_a_finding_fixed_locally_while_a_fix_is_staged() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        fixed_locally(&w, &remote.head);
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO staged (key, folder, head, at) VALUES ('orders#167', '/x', 'h', 1)",
            [],
        )
        .unwrap();

        pass(&w, &remote.head, 5, json!([]));
        assert_eq!(state_of_f1(&w), "fixed_locally");
    }

    /// A session still starting, so the sweep of dead hosts leaves it be.
    fn live_session(w: &World, kind: &str) {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES ('s1', ?1, 'ORD-5', 'orders#167', '', '', '', 1, 'starting', 9999999999)",
            [kind],
        )
        .unwrap();
    }

    #[test]
    fn a_later_pass_keeps_a_finding_fixed_locally_while_a_fix_session_works_on_the_pr() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        fixed_locally(&w, &remote.head);
        live_session(&w, "fix");

        pass(&w, &remote.head, 5, json!([]));
        assert_eq!(state_of_f1(&w), "fixed_locally");
    }

    #[test]
    fn a_later_pass_closes_a_finding_fixed_locally_while_only_your_own_session_lives_on_the_pr() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        fixed_locally(&w, &remote.head);
        live_session(&w, "mine");

        pass(&w, &remote.head, 5, json!([]));
        assert_eq!(state_of_f1(&w), "done");
    }

    fn wrong_lines(w: &World) -> Vec<String> {
        std::fs::read_to_string(w.s.state().join("wrong-findings.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.contains("\"how\":\"seed\""))
            .map(String::from)
            .collect()
    }

    /// A finding the review drops as "not a problem" is a wrong one: one line with its text, the PR and the head. A finding
    /// that stands adds none, and a verdict refused a second time adds none.
    #[test]
    fn a_finding_that_ends_wrong_adds_one_line_and_one_that_stands_adds_none() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        pass(
            &w,
            &remote.head,
            0,
            json!([finding("Rename it", ""), finding("Split it", "")]),
        );
        assert!(
            wrong_lines(&w).is_empty(),
            "a finding that stands adds none"
        );

        let settle = |id: &str, word: &str| {
            w.run(
                &[("PR_WATCH_BACKGROUND", review_id())],
                "",
                &["review", "settle", "orders", "167", id, word, "it is fine"],
            )
        };
        assert_eq!(settle("orders-167-f1", "not a problem").code, 0);
        assert_ne!(settle("orders-167-f1", "not a problem").code, 0);
        let lines = wrong_lines(&w);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let line: Value = serde_json::from_str(&lines[0]).unwrap();
        assert_eq!(line["pr"], "orders#167");
        assert_eq!(line["head"], remote.head);
        assert!(line["finding"].as_str().unwrap().contains("Rename it"));
        assert_eq!(line["how"], "not a problem");
    }
}

mod reviews_private_ticket_reads {
    //! My tickets in prw, part 8, end to end: what the private review of your PR reads of its ticket. `prw` runs as a
    //! program with the fake gh, the fake claude and a fake Jira. Two scenarios: (1) the review's start names your rules of
    //! the repo the ticket's session worked in (never a rule for another repo) and the story's decisions with their whole
    //! text, and a decision added after the review makes it out of date; (2) a review's "against" verdict is asked of the
    //! architect on the ticket once, blocks the card, and the architect's answer is a decision that settles the old one,
    //! which the next review no longer reads. Then a subtask's PR, whose decisions are its story's: (3) a read of Jira that
    //! comes back empty, or without the story, marks no decision change; (4) a new decision marks the review, and its pass
    //! is a recheck at the same head that keeps the criteria and the findings.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::jiraworld::{base, page, start, SEARCH};
    use common::ticketworld::{
        check, github, post, row, row_in, save_tickets, say, serve, setup_with_remote, sub, ticket,
        world_of, T0,
    };
    use common::wait;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    fn review_id() -> &'static str {
        session_id(Kind::Review, "ORD-5", "orders", "167")
    }
    fn sub_review_id() -> &'static str {
        session_id(Kind::Review, "ORD-6", "orders", "167")
    }
    const LINK: &str = "https://chat.example.test/thread/7";
    const ADR: &str = "https://arch.example.test/adr/7";
    const FLAG: &str = "Ship the thing behind a flag.\nA flag per tenant.";
    const T1: &str = "2026-11-02T09:05:00Z";
    const T2: &str = "2026-11-02T09:10:00Z";

    /// Your rules: one for every repo, one for ops only.
    fn rules(w: &common::World) {
        let dir = w.s.state().join("instructions");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("list.json"),
            r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "titles"},
            {"id": 2, "where": "ops", "kind": "text", "value": "ops-only"}]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("titles.md"),
            "Titles are [KEY] then the Jira title\n",
        )
        .unwrap();
        std::fs::write(dir.join("ops-only.md"), "Ops runs a canary first\n").unwrap();
    }

    /// Review now, the session's start and its end with these verdicts on the decisions; returns the start's words.
    fn round(w: &common::World, server: &common::server::Server, verdicts: Value) -> String {
        round_of(w, server, review_id(), json!({"decisions": verdicts}))
    }

    /// The same for the review session `id`, whose findings file holds `more` too.
    fn round_of(
        w: &common::World,
        server: &common::server::Server,
        id: &str,
        more: Value,
    ) -> String {
        let said = post(
            server,
            "/api/action",
            &json!({"action": "review-mine", "repo": "orders", "pr": 167}),
        );
        assert_eq!(said["ok"], true, "{said}");
        let start = say(w, (id, "rev"), &["review", "self-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        let line = |name: &str| {
            start
                .out
                .lines()
                .find_map(|line| line.strip_prefix(name))
                .unwrap_or_else(|| panic!("{name} in {}", start.out))
                .to_string()
        };
        let (file, head) = (line("findings file: "), line("head: "));
        let mut written = json!({"head": head, "summary": "fine", "findings": []});
        for (name, value) in more.as_object().expect("more") {
            written[name] = value.clone();
        }
        std::fs::write(&file, written.to_string()).unwrap();
        let end = say(
            w,
            (id, "rev"),
            &["review", "self-end", "orders", "167", "--file", &file],
        );
        assert_eq!(end.code, 0, "{}", end.err);
        w.s.prw(&["send", id, "quit"]);
        assert!(wait(|| w.session(id).is_none()), "the review's host ended");
        start.out
    }

    /// The ticket ORD-5 started in orders, and your PR 167 of it open.
    fn world() -> (common::World, common::server::Server) {
        let (w, _jira, _remote) = setup_with_remote(&[ticket("ORD-5", "Add the thing to orders")]);
        rules(&w);
        let server = serve(&w, "rev");
        let started = post(&server, "/api/tickets/start", &json!({"key": "ORD-5"}));
        assert_eq!(started["ok"], true, "{started}");
        github(&w, &[(167, "ORD-5", "open")]);
        check(&w, T1);
        (w, server)
    }

    fn decide(server: &common::server::Server, text: &str) -> Value {
        let added = post(
            server,
            "/api/tickets/decision",
            &json!({"key": "ORD-5", "text": text, "link": LINK}),
        );
        assert_eq!(added["ok"], true, "{added}");
        added
    }

    fn card(server: &common::server::Server) -> Value {
        server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone()
    }

    fn questions(server: &common::server::Server) -> Vec<Value> {
        let tab = server
            .get(&format!("/api/tickets?t={}", server.token))
            .json();
        tab["questions"].as_array().unwrap().clone()
    }

    #[test]
    fn the_private_review_reads_your_rules_and_the_storys_decisions_and_goes_out_of_date_on_a_new_one(
    ) {
        let (w, server) = world();

        // no decision yet: the rules of every repo are read, one for another repo is not, there is no decisions block
        let first = round(&w, &server, json!([]));
        assert!(
            first.contains("ticket's rules:")
                && first.contains("Titles are [KEY] then the Jira title"),
            "{first}"
        );
        assert!(!first.contains("Ops runs a canary first"), "{first}");
        assert!(!first.contains("the story's decisions:"), "{first}");

        // a decision of the story: read with its date, link and whole text
        decide(&server, FLAG);
        let second = round(&w, &server, json!([{"id": "d1", "verdict": "agree"}]));
        assert!(second.contains("the story's decisions:"), "{second}");
        assert!(
            second.contains("decision d1 of 2026-") && second.contains(LINK),
            "{second}"
        );
        assert!(
            second.contains("  A flag per tenant."),
            "the whole text: {second}"
        );
        check(&w, T2);
        assert_eq!(
            card(&server)["changedSince"],
            Value::Null,
            "{}",
            card(&server)
        );

        // one added after the review is read: the review is out of date until the next one
        decide(&server, "Tenants opt in");
        check(&w, T2);
        let now = card(&server);
        assert_eq!(now["changedSince"], "ORD-5's decisions changed", "{now}");
        assert_eq!(now["current"], false, "the head is not reviewed any more");
        let third = round(&w, &server, json!([]));
        assert!(
            third.contains("decision d2") && third.contains("Tenants opt in"),
            "{third}"
        );
        assert_eq!(card(&server)["changedSince"], Value::Null);
        server.stop();
    }

    #[test]
    fn an_against_verdict_is_asked_of_the_architect_once_and_the_answer_settles_the_decision() {
        let (w, server) = world();
        decide(&server, FLAG);
        let against = json!([{"id": "d1", "verdict": "against",
        "says": "The architecture removed the flag. Tenants all share it.", "link": ADR}]);

        // an agree asks nobody; an against asks the architect, on the ticket, and holds the merge
        round(&w, &server, json!([{"id": "d1", "verdict": "agree"}]));
        assert!(questions(&server).is_empty());
        round(&w, &server, against.clone());
        let asked = questions(&server);
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0]["for"], "architect");
        assert_eq!(asked[0]["key"], "ORD-5");
        assert_eq!(asked[0]["decision"], "d1");
        assert_eq!(asked[0]["pr"], "orders#167");
        assert_eq!(asked[0]["parts"]["rules"][0]["link"], ADR);
        assert!(
            asked[0]["parts"]["title"]
                .as_str()
                .unwrap()
                .starts_with("Architecture now says The architecture removed the flag"),
            "{asked:?}"
        );
        let points = card(&server)["review"].to_string() + &card(&server)["ready"].to_string();
        assert!(points.contains("Waits for a decision"), "{points}");

        // the same verdict again asks nothing more
        round(&w, &server, against.clone());
        assert_eq!(questions(&server).len(), 1);

        // the architect's answer is a decision that settles d1: the next review reads it alone
        let answered = post(
            &server,
            "/api/tickets/question",
            &json!({"key": "ORD-5", "id": "q1", "text": "The architecture holds: no flag", "link": ADR}),
        );
        assert_eq!(answered["ok"], true, "{answered}");
        let kept = row_in(&answered["answer"], "ORD-5")["side"]["decisions"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(kept.len(), 1, "d1 no longer stands: {kept:?}");
        assert_eq!(kept[0]["text"], "The architecture holds: no flag");
        assert_eq!(kept[0]["settles"], "d1");
        let next = round(&w, &server, json!([]));
        assert!(
            next.contains("decision d2") && !next.contains("A flag per tenant."),
            "{next}"
        );
        server.stop();
    }

    fn story() -> Value {
        ticket("ORD-5", "Add the thing to orders")
    }

    fn part() -> Value {
        sub("ORD-6", ("In Progress", "indeterminate"), "ORD-5")
    }

    /// A Jira whose read of your tickets answers `mine` and `family`, at every check.
    fn jira_reading(mine: &[Value], family: &[Value]) -> FakeJira {
        let mut routes = base(&[]);
        routes.extend([
            (format!("{SEARCH} ~assignee = currentUser()"), page(mine)),
            (format!("{SEARCH} ~parent in ("), page(family)),
            (format!("{SEARCH} ~key in ("), page(&[story(), part()])),
        ]);
        start(&routes)
    }

    type SubtaskWorld = (
        common::World,
        common::server::Server,
        FakeJira,
        common::gitworld::Remote,
    );

    /// Your PR 167 of the subtask ORD-6, whose story ORD-5 has the decision d1: reviewed, with one criterion and one finding.
    fn subtask_world() -> SubtaskWorld {
        let jira = jira_reading(&[story(), part()], &[part()]);
        let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
        let remote = common::gitworld::remote(&w.s);
        check(&w, T0);
        let server = serve(&w, "rev");
        github(&w, &[(167, "ORD-6", "open")]);
        check(&w, T1);
        decide(&server, FLAG);
        let finding = json!({"file": "b.txt", "line": 1, "title": "Wrong name", "problem": "The name lies.",
        "fix": "let total = 1;", "severity": "minor"});
        let first = json!({"findings": [finding],
        "acs": [{"ac": "1", "says": "A cap is refused", "verdict": "met"}]});
        let said = round_of(&w, &server, sub_review_id(), first);
        assert!(said.contains("the first private review"), "{said}");
        assert!(said.contains("decision d1"), "the story's: {said}");
        check(&w, T2);
        let reviewed = card(&server);
        assert_eq!(reviewed["changedSince"], Value::Null, "{reviewed}");
        assert_eq!(reviewed["current"], true, "{reviewed}");
        (w, server, jira, remote)
    }

    /// One check reads `mine` and `family` from Jira, the next reads the tickets as before: nothing marks the review.
    fn nothing_is_marked_by_a_read_of(mine: &[Value], family: &[Value]) -> common::World {
        let (w, server, jira, _remote) = subtask_world();
        let odd = jira_reading(mine, family);
        for read in [&odd, &jira] {
            save_tickets(&w, read, json!({}), None);
            check(&w, T2);
            let now = card(&server);
            assert_eq!(now["changedSince"], Value::Null, "{now}");
            assert_eq!(now["current"], true, "the head stays reviewed: {now}");
            assert!(w.session(sub_review_id()).is_none(), "no pass starts");
        }
        server.stop();
        w
    }

    #[test]
    fn an_empty_answer_from_jira_keeps_the_tickets_and_marks_no_decision_change() {
        let (w, server, jira, _remote) = subtask_world();
        let empty = jira_reading(&[], &[]);
        save_tickets(&w, &empty, json!({}), None);
        let said = check(&w, T2);
        assert!(
            said.to_string().contains("Jira answered with no tickets"),
            "the read failed: {said}"
        );
        // the tab shows a read only under the site it came from
        save_tickets(&w, &jira, json!({}), None);
        assert_eq!(row(&w, "ORD-6")["key"], "ORD-6", "the tickets are kept");
        server.stop();
    }

    #[test]
    fn an_empty_answer_from_jira_then_the_tickets_back_marks_no_review() {
        nothing_is_marked_by_a_read_of(&[], &[]);
    }

    #[test]
    fn a_review_whose_story_is_not_in_the_read_marks_no_decision_change() {
        nothing_is_marked_by_a_read_of(&[ticket("ORD-9", "Another story")], &[]);
    }

    #[test]
    fn a_new_decision_on_the_story_marks_the_review_and_its_pass_is_a_recheck_that_keeps_the_criteria(
    ) {
        let (w, server, _jira, _remote) = subtask_world();
        decide(&server, "Tenants opt in");
        check(&w, T2);
        let now = card(&server);
        assert_eq!(now["changedSince"], "ORD-5's decisions changed", "{now}");

        let said = round_of(&w, &server, sub_review_id(), json!({}));
        assert!(said.contains("pass: a recheck at "), "{said}");
        assert!(!said.contains("the first private review"), "{said}");
        assert!(said.contains("AC 1 met A cap is refused"), "{said}");
        assert!(said.contains("Wrong name"), "the earlier finding: {said}");
        assert!(said.contains("decision d2"), "{said}");

        check(&w, T2);
        let after = card(&server);
        assert_eq!(after["changedSince"], Value::Null, "marked once: {after}");
        assert_eq!(after["current"], true, "{after}");
        server.stop();
    }
}

mod reviews_queue {
    //! Reviews in prw, part 1 end to end: when passes start and in what order. `prw` runs as a program with the fake gh and
    //! the fake claude. One scenario: a PR with a head not reviewed starts one pass inside the working hours and none
    //! outside; one over the size limit says why; with one worker at once the second PR waits, in the automatic order or
    //! yours; Stop frees the worker and is no try; the daily limit and the hours hold a pass, the one that ends last is
    //! named on the card; Review now starts at any hour; the page's presses (Pause, Resume, the busy question, how many at
    //! once, Stop) do the same.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, prw, CONFIG, T1, T1_10, T1_5, T2, T3};
    use common::server::Server;
    use common::{tag_env, World};
    use serde_json::{json, Value};
    use testkit::Run;

    fn one_line(run: &Run) -> String {
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
        run.out.trim().to_string()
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

    fn card(w: &World, key: &str) -> Value {
        let cards = w.s.prw(&["cards", "--json"]).json();
        let found = cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["key"] == key)
            .cloned();
        found.unwrap_or_else(|| panic!("no card {key}"))
    }

    /// The ids of the review sessions that run.
    fn running(w: &World) -> Vec<String> {
        let mut ids: Vec<String> = w
            .sessions()
            .iter()
            .filter(|one| one["kind"] == "review")
            .map(|one| one["id"].as_str().unwrap().to_string())
            .collect();
        ids.sort();
        ids
    }

    fn at_once(w: &World) -> Value {
        let text = std::fs::read_to_string(w.s.state().join("config.json")).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["auto_review"]["at_once"]["prs"].clone()
    }

    fn press(server: &Server, body: Value) -> (u16, Value) {
        let reply = server.api("POST", "/api/action", &body);
        (reply.code, reply.json())
    }

    #[test]
    fn reviews_part_one_when_passes_start_and_in_what_order() {
        let w = World::new(CONFIG);
        github(&w);

        // inside the hours the smallest PR starts; the next waits; the one over the limit says why
        check(&w, T1);
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "201")]);
        assert_eq!(card(&w, "orders#201")["background"]["phase"], "reviewing");
        let waiting = card(&w, "orders#202");
        assert_eq!(waiting["queued"]["place"], 1);
        assert_eq!(waiting["queued"]["why"], "auto");
        assert_eq!(card(&w, "orders#204")["queued"]["place"], 2);
        let big = card(&w, "orders#203");
        assert!(big["queued"].is_null());
        let said = big["notStarted"].as_str().unwrap();
        assert!(said.contains("500") && said.contains("100"), "{said}");
        let over = refused(&prw(&w, T1, &["review-now", "orders", "203"]));
        assert!(over.contains("500") && over.contains("100"), "{over}");

        // your order wins; back to the automatic one
        one_line(&prw(&w, T1, &["queue-order", "orders#204", "orders#202"]));
        assert_eq!(card(&w, "orders#204")["queued"]["place"], 1);
        assert_eq!(card(&w, "orders#202")["queued"]["place"], 2);
        assert_eq!(
            prw(&w, T1, &["queue-order"]).out,
            "orders#204\norders#202\n"
        );
        one_line(&prw(&w, T1, &["queue-order", "--auto"]));
        assert_eq!(card(&w, "orders#202")["queued"]["place"], 1);
        one_line(&prw(&w, T1, &["queue-order", "orders#204", "orders#202"]));

        // Stop ends the pass and frees its worker; the stopped head does not start again by itself
        one_line(&prw(&w, T1, &["review-stop", "orders", "201"]));
        assert_eq!(
            w.state_of(session_id(Kind::Review, "", "orders", "201")),
            "ended"
        );
        assert!(card(&w, "orders#201")["background"].is_null());
        check(&w, T1_5);
        assert_eq!(
            running(&w),
            [session_id(Kind::Review, "", "orders", "204")],
            "yours first, 201 not again"
        );

        // the daily limit holds the third pass
        check(&w, T1_10);
        let held = &card(&w, "orders#202")["queued"]["held"];
        assert_eq!(held["reason"], "limit");
        assert_eq!(held["until"], "2026-11-03T00:00:00Z");
        one_line(&prw(&w, T1_10, &["review-stop", "orders", "204"]));

        // outside the hours two holds end at different times; the one that ends last is named
        check(&w, T2);
        assert!(running(&w).is_empty(), "20:00 is outside the hours");
        let queued = &card(&w, "orders#202")["queued"];
        assert_eq!(queued["held"]["reason"], "hours");
        assert_eq!(queued["held"]["until"], "2026-11-03T09:00:00Z");
        let reasons: Vec<&str> = queued["holds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hold| hold["reason"].as_str().unwrap())
            .collect();
        assert_eq!(reasons, ["hours", "limit"]);

        // a new day resets the limit; the hours still hold; Review now ignores the hours
        check(&w, T3);
        assert!(running(&w).is_empty());
        let queued = &card(&w, "orders#202")["queued"];
        assert_eq!(queued["held"]["reason"], "hours");
        assert_eq!(queued["held"]["until"], "2026-11-03T09:00:00Z");
        one_line(&prw(&w, T3, &["review-now", "orders", "202"]));
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "202")]);

        // the page's presses
        let (args, log) = (w.log("rev-args"), w.log("rev"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", T3), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let server = Server::start(&w.s, &env);
        let target = json!({"repo": "orders", "pr": 202});
        let with = |action: &str, more: Value| {
            let mut body = target.clone();
            body["action"] = json!(action);
            for (name, value) in more.as_object().unwrap() {
                body[name] = value.clone();
            }
            body
        };
        let (code, paused) = press(&server, with("review-pause", json!({})));
        assert_eq!((code, &paused["ok"]), (200, &json!(true)), "{paused}");
        let paused = card(&w, "orders#202");
        assert_eq!(
            paused["background"]["phase"], "reviewing",
            "a pause is a reviewing pass that is paused"
        );
        assert!(paused["background"]["paused"].is_string(), "{paused}");
        // Review now on a paused pass is refused: the line is also given without the PR's name, for its card
        let (code, again) = press(&server, with("review-now", json!({})));
        assert_eq!((code, &again["ok"]), (400, &json!(false)), "{again}");
        assert_eq!(
            again["message"], "orders #202: its review is paused: Resume it",
            "{again}"
        );
        assert_eq!(again["line"], "its review is paused: Resume it", "{again}");
        let (code, resumed) = press(&server, with("review-resume", json!({})));
        assert_eq!((code, &resumed["ok"]), (200, &json!(true)), "{resumed}");
        assert_eq!(card(&w, "orders#202")["background"]["phase"], "reviewing");

        // a higher number asks first; a yes keeps it; a lower one asks nothing
        let (_, ask) = press(
            &server,
            json!({"action": "at-once", "queue": "prs", "n": 2}),
        );
        assert!(ask["ask"].is_object(), "{ask}");
        assert_eq!(at_once(&w), json!(1));
        let (_, kept) = press(
            &server,
            json!({"action": "at-once", "queue": "prs", "n": 2, "ack": true}),
        );
        assert_eq!(kept["ok"], true, "{kept}");
        assert_eq!(at_once(&w), json!(2));
        let (_, lower) = press(
            &server,
            json!({"action": "at-once", "queue": "prs", "n": 1}),
        );
        assert_eq!(lower["ok"], true, "{lower}");
        assert_eq!(at_once(&w), json!(1));

        // the busy question: a PR sent to the front of a full queue asks how; Pause frees the worker and starts it
        let (code, busy) = press(
            &server,
            json!({"action": "review-now", "repo": "orders", "pr": 204}),
        );
        assert_eq!((code, &busy["ok"]), (200, &json!(true)), "{busy}");
        // the fields the page reads (dashboard/ui/busyask/busyask.js): the title and sub, and each answer's title and text
        let asked = &busy["busy"];
        assert_eq!(asked["title"], "The PR-review worker is busy", "{busy}");
        assert_eq!(asked["sub"], "Start orders #204 now?", "{busy}");
        assert_eq!(asked["queue"], "prs", "{busy}");
        assert_eq!(asked["key"], "orders#204", "{busy}");
        assert_eq!(
            asked["pause"]["title"], "Pause orders #202 and start it",
            "{busy}"
        );
        assert!(
            asked["pause"]["text"]
                .as_str()
                .unwrap()
                .contains("orders #202, the one you asked for first, started at 07:00"),
            "{busy}"
        );
        assert_eq!(asked["add"]["title"], "Add another worker and start it");
        assert_eq!(
            asked["add"]["text"],
            "2 reviews at the same time: more of your usage at once."
        );
        assert_eq!(asked["wait"]["title"], "Wait at the front");
        assert_eq!(asked["wait"]["text"], "It starts when a worker is free.");
        assert!(asked["kept"].is_null(), "{busy}");
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "202")]);
        let (_, how) = press(
            &server,
            json!({"action": "review-busy", "repo": "orders", "pr": 204, "how": "pause"}),
        );
        assert_eq!(how["ok"], true, "{how}");
        assert!(card(&w, "orders#202")["background"]["paused"].is_string());
        assert_eq!(card(&w, "orders#204")["background"]["phase"], "reviewing");

        // Stop from the page; the paused pass goes on first at the next free worker
        let (_, stopped) = press(
            &server,
            json!({"action": "review-stop", "repo": "orders", "pr": 204}),
        );
        assert_eq!(stopped["ok"], true, "{stopped}");
        check(&w, T3);
        assert_eq!(card(&w, "orders#202")["background"]["phase"], "reviewing");
        let (code, order) = press(
            &server,
            json!({"action": "queue-order", "order": ["orders#999"]}),
        );
        assert_eq!((code, &order["ok"]), (400, &json!(false)), "{order}");
        server.stop();

        // Review now also runs on a PR reviewed at its head with nothing new since, and counts toward the day's limit
        refused(&prw(&w, T3, &["review-now", "orders", "205"]));
        w.s.config(&CONFIG.replace("\"max_per_day\": 2", "\"max_per_day\": 5"));
        one_line(&prw(&w, T3, &["review-stop", "orders", "202"]));
        one_line(&prw(&w, T3, &["review-now", "orders", "205"]));
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "205")]);
    }

    #[test]
    fn a_pr_held_by_its_fix_session_waits_and_asks_nothing_while_a_worker_is_free() {
        let w = World::new(
            &CONFIG
                .replace("\"prs\": 1", "\"prs\": 4")
                .replace("\"max_per_day\": 2", "\"max_per_day\": 9"),
        );
        github(&w);
        let folder = w.folder("fix");
        w.start(
            "fix",
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                "202",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        let fix = w
            .sessions()
            .iter()
            .find(|one| one["kind"] == "fix")
            .map(|one| one["id"].as_str().unwrap().to_string())
            .expect("the fix session");
        check(&w, T1);
        assert_eq!(
            running(&w),
            [
                session_id(Kind::Review, "", "orders", "201"),
                session_id(Kind::Review, "", "orders", "204")
            ]
        );
        let (args, log) = (w.log("rev-args"), w.log("rev"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", T1), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let server = Server::start(&w.s, &env);
        // 4 workers: two reviews and the fix session hold three, one is free: no question
        let (code, said) = press(
            &server,
            json!({"action": "review-now", "repo": "orders", "pr": 202}),
        );
        assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
        assert!(
            said["busy"].is_null(),
            "no question with a worker free: {said}"
        );
        assert_eq!(
            said["message"],
            format!("orders #202: queued, waits for {fix} to close"),
            "{said}"
        );
        server.stop();
    }
}

mod reviews_queue_lines {
    //! The lines the queue and the running review show, end to end: `prw` run as a program with the fake gh and the fake claude.
    //! A PR that waited long for a worker says since when; a running pass says when its time limit would stop it.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, CONFIG, T1};
    use common::World;

    use crate::common::reviewsworld::{card, running, serve, status};

    const MIN_16: &str = "2026-11-02T10:16:00Z";

    #[test]
    fn a_pr_that_waited_long_says_since_when_and_a_running_pass_says_when_its_limit_stops_it() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        assert_eq!(
            running(&w),
            [session_id(Kind::Review, "", "orders", "201")],
            "one worker: 202 waits"
        );
        check(&w, MIN_16);
        let server = serve(&w, MIN_16);
        let state = status(&server);
        server.stop();
        let waiting = &card(&state, 202)["queued"];
        assert_eq!(waiting["waitingSince"], "2026-11-02T10:00:00Z", "{waiting}");
        assert_eq!(waiting["waitsForWorker"], true, "{waiting}");
        // 30 minutes after it began (the time limit's default)
        let running = &card(&state, 201)["background"];
        assert_eq!(running["endsAt"], "2026-11-02T10:30:00Z", "{running}");
        // a PR that did not wait long says nothing of it
        assert!(card(&state, 204)["queued"]["retried"].is_null());
    }
}

mod reviews_quiet_teammate_pr {
    //! A teammate's PR that no rule reviews waits quietly, end to end: `prw` run as a program with the fake gh. With Auto
    //! review off, no pass is queued, so the PR stays in Waits for GitHub (never In review, never parked).
    use crate::common;

    use common::reviewsworld::{check, github, CONFIG, T1};
    use common::World;

    #[test]
    fn a_teammates_pr_with_auto_review_off_waits_for_github_not_in_review() {
        let w = World::new(&CONFIG.replace(
            "\"auto_review\": {\"on\": true",
            "\"auto_review\": {\"on\": false",
        ));
        github(&w);
        check(&w, T1);
        check(&w, T1);

        let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
        let rows = list["states"].as_array().unwrap();
        assert!(rows.iter().any(|row| row["key"] == "orders#201"), "{list}");
        for row in rows {
            assert_eq!(row["state"], "waits_for_github", "{row}");
            assert_eq!(row["parked"], false, "{row}");
        }
    }
}

mod reviews_quiet_wait {
    //! The wait for the author, end to end: `prw` run as a program with the fake gh. A pass for a PR where some of your threads
    //! wait for an answer waits while the author works (`auto_review.quiet_minutes`); a PR with none, a pass you asked for
    //! and 0 minutes wait for nothing. The queue note says until when, and since when a PR waited its turn.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::reviewsworld::{check, CONFIG, T1, T1_5};
    use common::World;
    use serde_json::{json, Value};

    use crate::common::reviewsworld::{card, running, serve, status};

    /// GitHub's world: PR 206 of eve, reviewed by you at an older head with one thread of yours, last answered by
    /// `last` (you: nobody answered; eve: she did).
    fn world(w: &World, last: &str) {
        let thread = json!({"id": "PRRT_1", "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": [{"author": {"login": "me", "name": "me"}, "body": "rename it",
            "url": "https://github.com/acme/orders/pull/206#PRRT_1", "createdAt": "2026-11-02T08:00:00Z"}]},
        "last": {"nodes": [{"author": {"login": last}}]}});
        let prs = [(
            206,
            node(
                206,
                "eve",
                "Fix a thing",
                json!({"additions": 8, "deletions": 0, "reviewThreads": {"nodes": [thread]},
                "reviews": {"nodes": [{"id": "r1", "state": "COMMENTED", "body": "Rename it.",
                    "submittedAt": "2026-11-02T08:00:00Z", "author": {"login": "me"}, "commit": {"oid": "old"}}]}}),
            ),
        )];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "206\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    fn queued(w: &World, now: &str) -> Value {
        let server = serve(w, now);
        let queued = card(&status(&server), 206)["queued"].clone();
        server.stop();
        queued
    }

    #[test]
    fn a_pass_waits_while_the_author_works_through_your_open_threads_and_then_starts() {
        let w = World::new(CONFIG);
        world(&w, "me");
        check(&w, T1);
        assert!(running(&w).is_empty(), "the author may still be answering");
        let note = queued(&w, T1);
        assert_eq!(note["held"]["reason"], "quiet", "{note}");
        assert_eq!(
            note["quietUntil"], "2026-11-02T10:05:00Z",
            "5 minutes after the push"
        );
        assert_eq!(note["pushes"], false, "{note}");
        // quiet for the 5 minutes: it starts
        check(&w, T1_5);
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "206")]);
    }

    #[test]
    fn a_pass_with_every_thread_answered_or_zero_minutes_or_asked_for_waits_for_nothing() {
        let w = World::new(CONFIG);
        world(&w, "eve");
        check(&w, T1);
        assert_eq!(
            running(&w),
            [session_id(Kind::Review, "", "orders", "206")],
            "eve answered every thread"
        );

        let w = World::new(&CONFIG.replace(
            "\"max_per_day\": 2,",
            "\"max_per_day\": 2, \"quiet_minutes\": 0,",
        ));
        world(&w, "me");
        check(&w, T1);
        assert_eq!(
            running(&w),
            [session_id(Kind::Review, "", "orders", "206")],
            "0 minutes: no wait"
        );

        let w = World::new(CONFIG);
        world(&w, "me");
        check(&w, T1);
        assert!(running(&w).is_empty());
        let asked = common::reviewsworld::prw(&w, T1, &["review-now", "orders", "206"]);
        assert_eq!(asked.code, 0, "{}", asked.err);
        assert_eq!(
            running(&w),
            [session_id(Kind::Review, "", "orders", "206")],
            "Review now does not wait"
        );
    }
}

mod reviews_second_pass_words {
    //! A review pass is always a new session, which hears what to do: the head, a new pass (`prw review start-pass`) and `--full` for
    //! Review now, so a Not reviewed PR or a head reviewed before is no refusal. Automatic review queues another person's
    //! PR only when the level that wins for it is Full review or Comments only; a repo's switch off counts as Only when
    //! you ask, the lowest rule. `prw` runs as a program with the fake gh and the fake claude.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::reviewsworld::{check, prw, T1};
    use common::World;
    use serde_json::{json, Value};

    fn config(more: &str) -> String {
        format!(
            r#"{{"me": "me", "check_interval": 0, "auto_review": {{"on": true, "at_once": {{"prs": 1}}}}, "repos": [{{"repo": "acme/orders", "name": "orders"{}"#,
            more
        )
    }

    /// 201 by ann, 202 by bob, 204 by dee (not reviewed yet), 205 by eve (reviewed by you at its head).
    fn github(w: &World) {
        let plain = |number: u32, by: &str| (number, node(number, by, "Fix a thing", json!({})));
        let prs = [
            plain(201, "ann"),
            plain(202, "bob"),
            plain(204, "dee"),
            (
                205,
                node(
                    205,
                    "eve",
                    "Fix a thing",
                    json!({"reviews": {"nodes": [
                    {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h205"}}]}}),
                ),
            ),
        ];
        let mut answers = vec![
            answer(
                &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
                &[],
                "201\n202\n204\n205\n".into(),
            ),
            answer(
                &["api", "graphql"],
                &["name=orders"],
                world_for(&prs).to_string(),
            ),
        ];
        for (number, by) in [(201, "ann"), (205, "eve")] {
            answers.push(answer(
                &["api", &format!("repos/acme/orders/pulls/{number}")],
                &[],
                format!("open\th{number}\t{by}\tmain\n"),
            ));
            answers.push(answer(
                &["api", &format!("repos/acme/orders/pulls/{number}/reviews")],
                &["event=REQUEST_CHANGES"],
                "9001\n".into(),
            ));
            answers.push(answer(
                &[
                    "api",
                    &format!("repos/acme/orders/issues/{number}/comments"),
                ],
                &[],
                "7001\n".into(),
            ));
        }
        w.s.world(&json!({ "answers": answers }).to_string());
    }

    fn running(w: &World) -> Vec<String> {
        let mut ids: Vec<String> = w
            .sessions()
            .iter()
            .map(|one| one["id"].as_str().unwrap().to_string())
            .collect();
        ids.sort();
        ids
    }

    /// The last word of a launch: the prompt a session is typed.
    fn prompt(launch: &Value) -> String {
        launch["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap()
            .to_string()
    }

    fn start_pass(w: &World, number: &str, full: bool) -> testkit::Run {
        let session = session_id(Kind::Review, "", "orders", number);
        let mut words = vec!["review", "start-pass", "orders", number];
        if full {
            words.push("--full");
        }
        w.run(&[("PR_WATCH_BACKGROUND", session)], "", &words)
    }

    fn world(more: &str, workers: u32) -> World {
        let w = World::new(&config(more).replace("\"prs\": 1", &format!("\"prs\": {workers}")));
        github(&w);
        w
    }

    #[test]
    fn review_now_starts_a_new_session_with_the_whole_prompt_and_full() {
        let w = world(
            r#"}], "rules": [{"author": "bob", "review_level": "none"}, {"author": "dee", "review_level": "none"}]}"#,
            1,
        );

        // the first pass: a new session, the opening line and the words, without --full
        check(&w, T1);
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "201")]);
        let first = prompt(&w.launches("rev", 1)[0]);
        assert!(first.contains("Use the prw-pr-review skill"), "{first}");
        assert!(first.contains("at head h201"), "{first}");
        assert!(
            first.contains("`prw review start-pass orders 201`"),
            "{first}"
        );
        let run = start_pass(&w, "201", false);
        assert_eq!(run.code, 0, "{}", run.err);

        // Stop, then Review now: a new session under a new id, with the whole first prompt and --full; the old one stays
        let first_launch = w.launches("rev", 1).remove(0);
        let first_claude = common::flag(first_launch["args"].as_array().unwrap(), "--session-id");
        let stop = prw(&w, T1, &["review-stop", "orders", "201"]);
        assert_eq!(stop.code, 0, "{}", stop.err);
        let now = prw(&w, T1, &["review-now", "orders", "201"]);
        assert_eq!(now.code, 0, "{}", now.err);
        let second = w.launches("rev", 2).remove(1);
        let args = second["args"].as_array().unwrap();
        assert!(!args.iter().any(|arg| arg == "--resume"), "{args:?}");
        let new_claude = common::flag(args, "--session-id");
        assert!(
            !new_claude.is_empty() && new_claude != first_claude,
            "{args:?}"
        );
        assert_eq!(
            common::flag(args, "--name"),
            format!("{}-2", session_id(Kind::Review, "", "orders", "201"))
        );
        assert_eq!(
            w.state_of(session_id(Kind::Review, "", "orders", "201")),
            "ended"
        );
        let heard = prompt(&second);
        assert!(heard.contains("Use the prw-pr-review skill"), "{heard}");
        assert!(
            heard.contains("`prw review start-pass orders 201 --full`"),
            "{heard}"
        );
        let run = w.run(
            &[(
                "PR_WATCH_BACKGROUND",
                &format!("{}-2", session_id(Kind::Review, "", "orders", "201")),
            )],
            "",
            &["review", "start-pass", "orders", "201", "--full"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn review_now_on_a_not_reviewed_pr_and_on_a_head_reviewed_before_ends_in_a_review() {
        let w = world(
            r#", "auto_review": false}], "rules": [{"author": "ann", "review_level": "none"}]}"#,
            1,
        );
        check(&w, T1);
        assert!(running(&w).is_empty(), "nothing by itself");

        // Not reviewed: only Review now reviews it, as Comments only
        let now = prw(&w, T1, &["review-now", "orders", "201"]);
        assert_eq!(now.code, 0, "{}", now.err);
        let heard = prompt(&w.launches("rev", 1)[0]);
        assert!(
            heard.contains("`prw review start-pass orders 201 --full`"),
            "{heard}"
        );
        let refused = start_pass(&w, "201", false);
        assert_eq!(refused.code, 1);
        assert!(
            refused.err.contains("only Review now reviews it"),
            "{}",
            refused.err
        );
        let run = start_pass(&w, "201", true);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(run.out.contains("review level: none"), "{}", run.out);
        assert!(run.out.contains("Comments only"), "{}", run.out);

        // a head reviewed before
        let stop = prw(&w, T1, &["review-stop", "orders", "201"]);
        assert_eq!(stop.code, 0, "{}", stop.err);
        let now = prw(&w, T1, &["review-now", "orders", "205"]);
        assert_eq!(now.code, 0, "{}", now.err);
        let heard = prompt(&w.launches("rev", 2)[1]);
        assert!(
            heard.contains("`prw review start-pass orders 205 --full`"),
            "{heard}"
        );
        let run = start_pass(&w, "205", true);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn automatic_review_queues_only_what_the_winning_level_starts() {
        // a repo's switch off: nothing is queued, no session starts
        let w = world(r#", "auto_review": false}]}"#, 4);
        check(&w, T1);
        assert!(running(&w).is_empty());
        let cards = w.s.prw(&["cards", "--json"]).json();
        assert!(
            cards["cards"]
                .as_array()
                .unwrap()
                .iter()
                .all(|card| card["queued"].is_null()),
            "{cards}"
        );

        // the switch on, a rule Not reviewed for bob and Only when you ask for dee: only ann (and eve's reviewed head waits)
        let w = world(
            r#"}], "rules": [{"author": "bob", "review_level": "none"}, {"author": "dee", "review_level": "ask"}]}"#,
            4,
        );
        check(&w, T1);
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "201")]);

        // a rule Full review over the switched-off repo queues its PRs
        let w = world(
            r#", "auto_review": false}], "rules": [{"author": "bob", "review_level": "full"}]}"#,
            4,
        );
        check(&w, T1);
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "202")]);
    }

    #[test]
    fn a_not_reviewed_pr_never_starts_without_review_now() {
        // a pass queued before the PR became Not reviewed is dropped when a worker frees up, never started without --full
        let w = world(r#"}]}"#, 1);
        check(&w, T1);
        assert_eq!(running(&w), [session_id(Kind::Review, "", "orders", "201")]);
        assert_eq!(w.launches("rev", 1).len(), 1);
        w.s.config(&config(
        r#", "review_level": "comments", "auto_review": false}], "groups": {"Core": ["bob", "dee"]}, "rules": [{"group": "Core", "review_level": "none"}]}"#,
    ));
        let stop = prw(&w, T1, &["review-stop", "orders", "201"]);
        assert_eq!(stop.code, 0, "{}", stop.err);
        assert!(
            running(&w).is_empty(),
            "queued Not reviewed passes are dropped, not started without --full"
        );

        // a check queues no pass for a Not reviewed PR; Review now starts it with --full
        check(&w, T1);
        assert!(running(&w).is_empty());
        let now = prw(&w, T1, &["review-now", "orders", "202"]);
        assert_eq!(now.code, 0, "{}", now.err);
        let heard = prompt(&w.launches("rev", 2)[1]);
        assert!(
            heard.contains("`prw review start-pass orders 202 --full`"),
            "{heard}"
        );
    }
}

mod reviews_stale_picture_after_pass {
    //! A pass of your own PR that ends after a stale picture sent the PR to Behind main leaves it nowhere to stay, end to
    //! end: `prw` run as a program with the fake gh. The pass ended "nothing" at head H, GitHub still said behind main,
    //! the rebase is done "rebased" and the head is still H, which was reviewed: the PR does not go back to In review, and
    //! when it did (a pass queued meanwhile) the next check finds the head reviewed, no pass queued and no pass running,
    //! so the PR leaves In review (never parks there).
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::gitworld::{BRANCH, TITLE};
    use common::{tag_env, World};
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;
    fn review_id() -> &'static str {
        session_id(Kind::Review, "ORD-5", "orders", "167")
    }
    const NOW: &str = "2026-11-02T10:00:00Z";

    /// GitHub's world: your PR 167 at head h1, and GitHub still says it is behind main.
    fn github(w: &World) {
        let fields = json!({"headRefOid": "h1", "headRefName": BRANCH, "baseRefName": "main",
        "mergeable": "MERGEABLE", "mergeStateStatus": "BEHIND"});
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
    }

    fn prw(w: &World, words: &[&str]) -> testkit::Run {
        *w.now.borrow_mut() = NOW.into();
        let (args, log) = (w.log("stale-args"), w.log("stale"));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
        let run = w.run(&env, "", words);
        assert_eq!(run.code, 0, "{}", run.err);
        run
    }

    fn row(w: &World) -> Value {
        let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
        let rows = list["states"].as_array().unwrap();
        rows.iter()
            .find(|k| k["key"] == "orders#167")
            .cloned()
            .expect("orders#167 kept")
    }

    fn job(w: &World) -> String {
        row(w)["job"].as_str().expect("a job").to_string()
    }

    fn passes(w: &World, state: &str) -> i64 {
        let sql = format!("SELECT COUNT(*) FROM states WHERE tbl = 'pass' AND key = 'orders#167' AND state = '{state}'");
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.query_row(&sql, [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn a_pr_of_yours_left_in_review_by_a_stale_picture_leaves_it_at_the_next_check() {
        let w = World::new(CONFIG);
        github(&w);
        prw(&w, &["check", "--once"]);
        prw(&w, &["check", "--once"]);
        assert_eq!(row(&w)["state"], "behind_main");

        // the rebase is done, the head is the same; the kept picture still says behind main
        let rebase = job(&w);
        prw(
            &w,
            &["state", "done", "orders#167", "rebased", "--job", &rebase],
        );
        assert_eq!(row(&w)["state"], "in_review");

        // a pass of the head, ended with nothing
        prw(&w, &["review-mine", "orders", "167"]);
        let start = w.run(
            &[("PR_WATCH_BACKGROUND", review_id())],
            "",
            &["review", "self-start", "orders", "167"],
        );
        assert_eq!(start.code, 0, "{}", start.err);
        let file = start
            .out
            .lines()
            .find_map(|line| line.strip_prefix("findings file: "))
            .unwrap()
            .to_string();
        let text = json!({"head": "h1", "summary": "done", "findings": [], "fixed": []});
        std::fs::write(&file, text.to_string()).unwrap();
        let end = w.run(
            &[("PR_WATCH_BACKGROUND", review_id())],
            "",
            &["review", "self-end", "orders", "167", "--file", &file],
        );
        assert_eq!(end.code, 0, "{}", end.err);
        assert_eq!(row(&w)["state"], "behind_main", "the stale picture wins");

        // the second rebase changes nothing
        let again = job(&w);
        prw(
            &w,
            &["state", "done", "orders#167", "rebased", "--job", &again],
        );
        // the head is the one the pass read: a rebase that moved nothing sends the PR nowhere to wait for a pass
        assert_ne!(row(&w)["state"], "behind_main");

        prw(&w, &["check", "--once"]);
        let after = row(&w);
        assert_ne!(after["state"], "in_review", "{after}");
        assert_eq!(after["parked"], false, "{after}");
        assert_eq!(passes(&w, "queued") + passes(&w, "running"), 0);
    }
}

mod reviews_start_fault {
    //! A queued pass that nothing holds and whose session cannot start (here: `pr-watch-session` is not next to `prw`)
    //! makes one record in Errors once it has been queued 10 minutes, not at each check. `prw` runs as a program with the
    //! fake gh.
    use crate::common::reviewsworld::{check, github, CONFIG, T1, T1_5};
    use crate::common::World;
    use serde_json::Value;

    const T1_9: &str = "2026-11-02T10:09:00Z";
    const T1_11: &str = "2026-11-02T10:11:00Z";
    const T1_13: &str = "2026-11-02T10:13:00Z";

    fn records(w: &World) -> Vec<Value> {
        let errors = w.s.prw(&["errors", "--json"]).json();
        errors["errors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["source"] == "review-start:orders#201")
            .cloned()
            .collect()
    }

    #[test]
    fn a_pass_whose_session_cannot_start_makes_one_record_after_ten_minutes() {
        let w = World::alone(CONFIG);
        github(&w);
        check(&w, T1);
        check(&w, T1_5);
        check(&w, T1_9);
        assert!(records(&w).is_empty(), "{:?}", records(&w));
        check(&w, T1_11);
        let found = records(&w);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]["detail"]
                .to_string()
                .contains("is not next to prw"),
            "{found:?}"
        );
        check(&w, T1_13);
        let again = records(&w);
        assert_eq!(again.len(), 1, "{again:?}");
        assert_eq!(again[0]["count"], 1, "{again:?}");
    }
}

mod reviews_words {
    //! Reviews in prw, part 2 end to end: the review session's words. `prw` runs as a program with the fake gh. A pass
    //! claims a PR and locks it, refreshes the lock, posts its findings and ends: the verdict and the triage note go up,
    //! the lock is dismissed with its final body, the head is marked and the claim is released. A failed post is exit 1 and
    //! one line, marks nothing and still frees the claim; a lock left on is taken off at the next tidy; end-pass answers
    //! before its posting is done.
    use crate::common;

    use common::ghworld::answer;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{Run, Sandbox};

    const SHORT: &str = "<sub>🤖 Written by AI. It can be wrong.</sub>";
    const LONG: &str =
    "<sub>🤖 Written by AI. If this comment is wrong or you disagree with it, resolve the thread.</sub>";
    const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";

    fn world(s: &Sandbox, more: Vec<Value>) {
        let mut answers = more;
        answers.extend([
        answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
        answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
        answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
        answer(&["api", REVIEWS], &["event=APPROVE"], "9003\n".into()),
        answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
        answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
        answer(&["api", "repos/acme/orders/issues/301/comments"], &[], "7001\n".into()),
        answer(&["api", "repos/acme/orders/issues/comments/7001"], &[], String::new()),
        answer(&["api", &format!("{REVIEWS}/9002")], &[], "NODE9002\n".into()),
        answer(&["api", "graphql"], &["resolveReviewThread"], "{}".into()),
        answer(&["api", "graphql"], &["comments(first: 1)", "id=t-1"], starter("me")),
        answer(&["api", "graphql"], &["comments(first: 1)", "id=t-3"], starter("vic")),
        answer(&["api", "graphql"], &["minimizeComment"], "{}".into()),
        answer(
            &["api", "graphql"],
            &["reviewThreads"],
            json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
                {"id": "t-1", "isResolved": false, "isOutdated": false, "path": "src/a.rs", "line": 4,
                 "comments": {"nodes": [{"author": {"login": "me"}, "body": "Rename it."},
                    {"author": {"login": "vic"}, "body": "Done, see 15978.\nSecond line."}]}},
                {"id": "t-2", "isResolved": true, "resolvedBy": {"login": "ann"}, "isOutdated": false,
                 "path": "src/b.rs", "line": 9,
                 "comments": {"nodes": [{"author": {"login": "me"}, "body": "Drop it."}]}},
            ]}}}}})
            .to_string(),
        ),
    ]);
        s.world(&json!({ "answers": answers }).to_string());
    }

    /// GitHub's answer for a thread whose first comment `login` wrote.
    fn starter(login: &str) -> String {
        json!({"data": {"node": {"comments": {"nodes": [{"author": {"login": login}}]}}}})
            .to_string()
    }

    fn prw(s: &Sandbox, session: &str, words: &[&str]) -> Run {
        s.prw_with(&[("PR_WATCH_BACKGROUND", session)], "", words)
    }

    fn calls(s: &Sandbox) -> Vec<String> {
        s.gh_calls().iter().map(|call| call.join(" ")).collect()
    }

    /// The calls that wrote to GitHub: a POST or an edit, a dismissal, a delete or a GraphQL mutation.
    fn writes(s: &Sandbox) -> Vec<String> {
        calls(s)
            .into_iter()
            .filter(|call| {
                call.contains("event=")
                    || call.contains("body=")
                    || call.contains("DELETE")
                    || call.contains("mutation")
            })
            .collect()
    }

    fn with<'a>(list: &'a [String], text: &str) -> Vec<&'a String> {
        list.iter().filter(|call| call.contains(text)).collect()
    }

    /// The body one call carried: the text after `body=` up to the call's next flag.
    fn body_of(call: &str) -> String {
        let at = call.find("body=").expect("a body");
        let rest = &call[at + 5..];
        rest.split(" -f ").next().unwrap().to_string()
    }

    fn one_line(run: &Run) -> String {
        assert_eq!(run.code, 0, "{}", run.err);
        run.out.trim().to_string()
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

    fn footers(body: &str) -> usize {
        body.matches("🤖 Written by AI.").count()
    }

    fn note(s: &Sandbox, text: &str) -> String {
        let file = s.home().join("note.md");
        std::fs::write(&file, text).unwrap();
        file.to_str().unwrap().to_string()
    }

    fn findings(s: &Sandbox) -> String {
        let file = s.home().join("findings.json");
        let review = json!({"body": "", "comments": [
            {"path": "src/a.rs", "line": 4, "body": "Rename this.\n\n```rust\nlet total = 1;\n```"},
            {"path": "src/b.rs", "line": 9, "body": "Drop this."},
        ]});
        std::fs::write(&file, review.to_string()).unwrap();
        file.to_str().unwrap().to_string()
    }

    /// A thread another reviewer began is not the session's to close (errors record 1f4c381a90c9): refused, saying
    /// whose it is, and no resolve goes to GitHub.
    #[test]
    fn resolve_refuses_a_thread_another_reviewer_began() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        let run = prw(&s, "s1", &["review", "resolve", "orders", "t-3"]);
        assert_eq!(run.code, 1, "{} {}", run.out, run.err);
        assert!(run.err.contains("begun by vic"), "{}", run.err);
        assert!(with(&calls(&s), "resolveReviewThread").is_empty());
    }

    /// The threads are read from GitHub on every call, never kept: a reply posted after one read shows in the next.
    /// This passed before the item (the read already was live); it pins that, and the three-reply thread.
    #[test]
    fn a_reply_posted_after_the_last_threads_read_shows_in_the_next_read() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        let before = prw(&s, "s1", &["review", "threads", "orders", "301"]);
        assert!(!before.out.contains("roman"), "{}", before.out);

        let thread = |replies: Vec<Value>| {
            let mut comments = vec![json!({"author": {"login": "me"}, "body": "Rename it."})];
            comments.extend(replies);
            answer(
                &["api", "graphql"],
                &["reviewThreads"],
                json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": [
                    {"id": "t-1", "isResolved": false, "isOutdated": false, "path": "src/a.rs", "line": 4,
                     "comments": {"nodes": comments}}]}}}}})
                .to_string(),
            )
        };
        let reply = |who: &str, body: &str| json!({"author": {"login": who}, "body": body});
        world(
            &s,
            vec![thread(vec![
                reply("vic", "Done."),
                reply("roman", "Not yet."),
            ])],
        );
        let after = prw(&s, "s1", &["review", "threads", "orders", "301"]);
        assert!(
            after.out.contains("\n  vic: Done.\n  roman: Not yet.\n"),
            "a reply is missing: {}",
            after.out
        );
    }

    #[test]
    fn a_pass_claims_locks_posts_and_ends_with_one_lock_one_verdict_and_one_note() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);

        // the claim and the lock: one change request, "Reviewing · step 1 of 6", the fold of how it works, one footer
        let start = prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        let said = start.out.clone();
        assert_eq!(start.code, 0, "{}", start.err);
        assert!(
            said.contains("head: h301") && said.contains("lock: 9001"),
            "{said}"
        );
        assert!(said.contains("review level: comments"), "{said}");
        assert!(
            said.contains("mergeable: unknown\nbase PR: unknown\n"),
            "{said}"
        );
        let lock = calls(&s);
        let locks = with(&lock, "event=REQUEST_CHANGES");
        assert_eq!(locks.len(), 1, "{lock:?}");
        let body = body_of(locks[0]);
        assert!(body.contains("**Reviewing** · step 1 of 6"), "{body}");
        assert!(
            !body.contains("What the review"),
            "no question yet, no fold: {body}"
        );
        assert!(
            body.trim_end().ends_with(SHORT) && footers(&body) == 1,
            "{body}"
        );

        // a second session cannot take the same PR
        let second = prw(&s, "s2", &["review", "start-pass", "orders", "301"]);
        assert!(refused(&second).contains("s1"), "{}", second.err);
        assert_eq!(
            with(&calls(&s), "event=REQUEST_CHANGES").len(),
            1,
            "no second lock"
        );

        // the heartbeat edits the lock's body: the step, still one footer
        one_line(&prw(
            &s,
            "s1",
            &[
                "review",
                "heartbeat",
                "orders",
                "301",
                "--step",
                "3",
                "--detail",
                "reading the code",
            ],
        ));
        let beat = calls(&s);
        let edits = with(&beat, "reviews/9001 -X PUT");
        // the start edited the lock once at once (step 1), the heartbeat is the second edit
        assert_eq!(edits.len(), 2, "{beat:?}");
        let body = body_of(edits[1]);
        assert!(
            body.contains("step 3 of 6") && body.contains("reading the code"),
            "{body}"
        );
        assert_eq!(footers(&body), 1, "{body}");

        // the threads, a resolve and a hide
        let threads = prw(&s, "s1", &["review", "threads", "orders", "301"]);
        assert_eq!(threads.code, 0, "{}", threads.err);
        assert!(
            threads.out.contains("t-1") && threads.out.contains("open"),
            "{}",
            threads.out
        );
        assert!(threads.out.contains("resolved by ann"), "{}", threads.out);
        assert!(
            threads.out.contains("\n  vic: Done, see 15978.\n"),
            "a reply is missing: {}",
            threads.out
        );
        assert!(
            threads.out.contains("src/a.rs:4 me: Rename it.\n"),
            "who began it is missing: {}",
            threads.out
        );
        one_line(&prw(&s, "s1", &["review", "resolve", "orders", "t-1"]));
        one_line(&prw(&s, "s1", &["review", "hide", "orders", "301", "9002"]));

        // the findings go up as one comments review, each comment with the long footer
        one_line(&prw(
            &s,
            "s1",
            &["review", "post", "orders", "301", &findings(&s)],
        ));
        let posted = calls(&s);
        let review = with(&posted, "event=COMMENT");
        assert_eq!(review.len(), 1, "{posted:?}");
        assert_eq!(review[0].matches(LONG).count(), 2, "{}", review[0]);
        assert_eq!(footers(review[0]), 2, "{}", review[0]);

        // the end: final body, dismissal, then the note, in this order; marked and released
        let before = writes(&s).len();
        let file = note(&s, "Nothing outstanding.");
        prw(
            &s,
            "s1",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        let end = prw(
            &s,
            "s1",
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                &file,
            ],
        );
        one_line(&end);
        let all = writes(&s);
        let after: Vec<&String> = all.iter().skip(before).collect();
        assert!(
            after[0].contains("reviews/9001 -X PUT") && body_of(after[0]).contains("Reviewed"),
            "{after:?}"
        );
        assert!(
            after[1].contains("reviews/9001/dismissals") && after[1].contains("event=DISMISS"),
            "{after:?}"
        );
        // one post: a COMMENT review whose body is the framed triage text, and no separate note
        let reviews: Vec<&&String> = after
            .iter()
            .filter(|call| call.contains("event=COMMENT"))
            .collect();
        assert_eq!(reviews.len(), 1, "{after:?}");
        let note_body = body_of(reviews[0]);
        assert!(
            note_body.starts_with("**Triage: head `h301`.**")
                && note_body.contains("Nothing outstanding.")
                && note_body.trim_end().ends_with(SHORT)
                && !note_body.contains("Reviewed:"),
            "{note_body}"
        );
        assert_eq!(footers(&note_body), 1, "{note_body}");
        assert!(
            after
                .iter()
                .all(|call| !call.contains("issues/301/comments")),
            "{after:?}"
        );
        let everything = calls(&s);
        assert!(
            with(&everything, "event=APPROVE").is_empty()
                && with(&everything, "event=REQUEST_CHANGES").len() == 1,
            "{everything:?}"
        );

        // the head is marked: no new pass for it; the claim is free: a pass on a new head can take it
        let again = prw(&s, "s3", &["review", "start-pass", "orders", "301"]);
        assert!(refused(&again).contains("reviewed"), "{}", again.err);
        one_line(&prw(
            &s,
            "s3",
            &["review", "claim", "orders", "301", "--head", "h302"],
        ));
        one_line(&prw(&s, "s3", &["review", "release", "orders", "301"]));

        // the next pass's triage replaces the last one: the review that carried it is hidden after the new one is up
        let second_note = note(&s, "One thing is open.");
        world(
            &s,
            vec![answer(
                &["api", REVIEWS],
                &["event=COMMENT"],
                "9003\n".into(),
            )],
        );
        prw(
            &s,
            "s4",
            &[
                "review", "claim", "orders", "301", "--head", "h301", "--full",
            ],
        );
        let before = calls(&s).len();
        one_line(&end_comment(&s, "s4", &second_note));
        let last: Vec<String> = calls(&s).into_iter().skip(before).collect();
        let up = last
            .iter()
            .position(|call| call.contains("event=COMMENT"))
            .expect("a review");
        let hidden = last
            .iter()
            .position(|call| call.contains("minimizeComment"))
            .expect("a hide");
        assert!(up < hidden, "{last:?}");
        assert!(
            last.iter().any(|call| call.contains("reviews/9002")),
            "{last:?}"
        );
        assert!(with(&last, "DELETE").is_empty(), "{last:?}");
    }

    fn end_comment(s: &Sandbox, session: &str, file: &str) -> Run {
        prw(
            s,
            session,
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        prw(
            s,
            session,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                file,
            ],
        )
    }

    #[test]
    fn a_triage_note_from_an_earlier_pass_is_deleted_when_a_comment_review_carries_the_next() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        one_line(&prw(
            &s,
            "s1",
            &[
                "review", "claim", "orders", "301", "--head", "h301", "--full",
            ],
        ));
        // a pass with no verdict posts the triage note as before
        let first = note(&s, "Nothing outstanding.");
        one_line(&prw(
            &s,
            "s1",
            &["review", "limit", "orders", "301", "checked nothing more"],
        ));
        one_line(&prw(
            &s,
            "s1",
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "none",
                "--note",
                &first,
            ],
        ));
        let calls1 = calls(&s);
        assert_eq!(with(&calls1, "issues/301/comments").len(), 1, "{calls1:?}");
        assert!(with(&calls1, "event=COMMENT").is_empty(), "{calls1:?}");
        // the next pass ends with a comment verdict: one review, and the note is deleted
        one_line(&prw(
            &s,
            "s2",
            &[
                "review", "claim", "orders", "301", "--head", "h301", "--full",
            ],
        ));
        let second = note(&s, "Still fine.");
        one_line(&end_comment(&s, "s2", &second));
        let all = calls(&s);
        assert_eq!(with(&all, "event=COMMENT").len(), 1, "{all:?}");
        assert_eq!(
            with(&all, "issues/301/comments").len(),
            1,
            "no second note: {all:?}"
        );
        assert_eq!(
            with(&all, "issues/comments/7001 -X DELETE").len(),
            1,
            "{all:?}"
        );
    }

    #[test]
    fn a_post_gh_refuses_is_exit_one_with_one_line_and_marks_nothing_and_the_lock_goes_at_the_next_tidy(
    ) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        // GitHub refuses the final body
        let mut refusing = vec![
            json!({"args": ["api", &format!("{REVIEWS}/9001")], "stdout": "", "stderr": "422 Could not edit", "code": 1}),
        ];
        refusing.push(json!({"args": ["api", "repos/acme/orders/pulls/301"], "stdout": "open\th301\tann\tmain\n"}));
        s.world(&json!({"answers": refusing}).to_string());
        let file = note(&s, "Nothing outstanding.");
        prw(
            &s,
            "s1",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        let end = prw(
            &s,
            "s1",
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                &file,
            ],
        );
        let line = refused(&end);
        assert!(
            line.contains("422") && !line.to_lowercase().contains("pushed"),
            "{line}"
        );
        let seen = calls(&s);
        assert!(
            with(&seen, "issues/301/comments").is_empty() && with(&seen, "dismissals").is_empty(),
            "{seen:?}"
        );

        // marks nothing, and the claim stays with s1 (it can end again): another session cannot take it
        let other = prw(
            &s,
            "s2",
            &["review", "claim", "orders", "301", "--head", "h301"],
        );
        assert!(refused(&other).contains("s1"), "the claim stays with s1");
        // s1 gives it up: GitHub still refuses the lock's final body, so the lock stays for the tidy
        refused(&prw(&s, "s1", &["review", "release", "orders", "301"]));

        // GitHub is back: the next tidy takes the lock off with its final body
        world(&s, vec![]);
        let before = writes(&s).len();
        one_line(&prw(&s, "s9", &["review", "tidy"]));
        let all = writes(&s);
        let after: Vec<&String> = all.iter().skip(before).collect();
        assert!(
            after[0].contains("reviews/9001 -X PUT")
                && body_of(after[0]).contains("Stopped at step 1 · not reviewed"),
            "{after:?}"
        );
        assert!(after[1].contains("reviews/9001/dismissals"), "{after:?}");
        one_line(&prw(&s, "s9", &["review", "tidy"]));
        assert_eq!(
            writes(&s).len(),
            before + 2,
            "a second tidy has nothing to do"
        );
    }

    /// The lock review as the list of the PR's reviews shows it, left by `me` at `h301`.
    fn lock_in_the_list(id: u64) -> Value {
        answer(
            &["api", &format!("{REVIEWS}?per_page=100")],
            &[],
            json!([
                {"id": id, "user": {"login": "me"}, "state": "CHANGES_REQUESTED", "commit_id": "h301",
                 "body": "**Reviewing** · step 1 of 6 · under 1 min"},
                {"id": 8000, "user": {"login": "bob"}, "state": "CHANGES_REQUESTED", "commit_id": "h301",
                 "body": "**Reviewing** · step 1 of 6 · not mine"},
            ])
            .to_string(),
        )
    }

    /// A pass whose lock post takes longer than gh may: the start says no, and the lock may have landed.
    fn start_whose_lock_post_times_out(s: &Sandbox) {
        s.config(CONFIG);
        world(
            s,
            vec![
                json!({"args": ["api", REVIEWS], "has": ["event=REQUEST_CHANGES"], "stdout": "9001\n", "sleep_ms": 3000}),
            ],
        );
        let start = s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_GH_LIMIT_MS", "300")],
            "",
            &["review", "start-pass", "orders", "301"],
        );
        refused(&start);
    }

    #[test]
    fn a_lock_post_that_times_out_but_lands_is_taken_off_at_the_next_sweep() {
        let s = Sandbox::new(PRW);
        start_whose_lock_post_times_out(&s);
        world(&s, vec![lock_in_the_list(9001)]);
        assert_eq!(
            one_line(&prw(&s, "s9", &["review", "tidy"])),
            "tidy: 1 lock taken off"
        );
        let all = writes(&s);
        assert!(
            with(&all, "reviews/9001 -X PUT").len() == 1
                && with(&all, "reviews/9001/dismissals").len() == 1,
            "{all:?}"
        );
        assert!(with(&all, "reviews/8000").is_empty(), "{all:?}");
    }

    #[test]
    fn a_lock_with_no_id_and_no_review_of_it_on_the_pr_is_dropped_and_nothing_is_dismissed() {
        let s = Sandbox::new(PRW);
        start_whose_lock_post_times_out(&s);
        // the post never landed: the list holds no lock of ours
        world(
            &s,
            vec![answer(
                &["api", &format!("{REVIEWS}?per_page=100")],
                &[],
                "[]".into(),
            )],
        );
        let before = writes(&s).len();
        one_line(&prw(&s, "s9", &["review", "tidy"]));
        assert_eq!(writes(&s).len(), before, "nothing is written to GitHub");
        // the record is gone: a second tidy has nothing to read
        let reads = calls(&s).len();
        one_line(&prw(&s, "s9", &["review", "tidy"]));
        assert_eq!(calls(&s).len(), reads, "no record is left to look for");
    }

    #[test]
    fn two_posters_of_one_end_post_the_verdict_once() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        prw(
            &s,
            "s1",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        // the first poster's verdict POST waits until the test lets it go
        world(
            &s,
            vec![
                json!({"args": ["api", REVIEWS], "has": ["event=COMMENT"], "stdout": "9002\n", "until": "go"}),
            ],
        );
        let file = note(&s, "Nothing outstanding.");
        let end = s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_ANSWER_MS", "300")],
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                &file,
            ],
        );
        assert_eq!(end.code, 0, "{}", end.err);
        assert!(common::wait(
            || !with(&calls(&s), "event=COMMENT").is_empty()
        ));
        // a second poster comes while the first posts: it does nothing
        let second = prw(&s, "s1", &["review", "finish", "orders", "301"]);
        assert_eq!(second.code, 0, "{}", second.err);
        std::fs::write(s.root().join("go"), "").unwrap();
        assert!(common::wait(|| prw(
            &s,
            "s3",
            &["review", "status", "orders", "301"]
        )
        .out
        .contains("reviewed h301")));
        assert_eq!(
            with(&calls(&s), "event=COMMENT").len(),
            1,
            "{:?}",
            calls(&s)
        );
    }

    #[test]
    fn an_end_that_failed_after_its_verdict_posts_only_the_note_and_the_mark() {
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "review_level": "full", "auto_approve": {"on": true},
            "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
        );
        world(&s, vec![]);
        prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        prw(
            &s,
            "s1",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        // the approval goes up, the triage note is refused
        world(
            &s,
            vec![
                json!({"args": ["api", "repos/acme/orders/issues/301/comments"], "stdout": "", "stderr": "422 no", "code": 1}),
            ],
        );
        let file = note(&s, "Nothing outstanding.");
        let words = [
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "approve",
            "--note",
            &file,
        ];
        let end = prw(&s, "s1", &words);
        assert!(refused(&end).contains("422"), "{}{}", end.out, end.err);
        let status = prw(&s, "s3", &["review", "status", "orders", "301"]).out;
        assert!(!status.contains("reviewed h301"), "{status}");
        // GitHub is back and the session ends again: no second lock-off, and the note and the mark go
        world(&s, vec![]);
        let again = prw(&s, "s1", &words);
        assert_eq!(again.code, 0, "{}", again.err);
        let all = calls(&s);
        assert_eq!(with(&all, "reviews/9001/dismissals").len(), 1, "{all:?}");
        assert_eq!(with(&all, "issues/301/comments").len(), 2, "{all:?}");
        assert_eq!(with(&all, "event=APPROVE").len(), 1, "{all:?}");
        assert!(prw(&s, "s3", &["review", "status", "orders", "301"])
            .out
            .contains("reviewed h301"));
    }

    #[test]
    fn a_new_ask_after_a_failed_end_posts_its_own_verdict() {
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "review_level": "full", "auto_approve": {"on": true},
            "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
        );
        world(&s, vec![]);
        prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        prw(
            &s,
            "s1",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        world(
            &s,
            vec![
                json!({"args": ["api", "repos/acme/orders/issues/301/comments"], "stdout": "", "stderr": "422 no", "code": 1}),
            ],
        );
        let file = note(&s, "Nothing outstanding.");
        let first = [
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "approve",
            "--note",
            &file,
        ];
        assert!(refused(&prw(&s, "s1", &first)).contains("422"));
        // the session ends again, now with a comment: its verdict goes up, the approval's receipt does not count
        world(&s, vec![]);
        let second = [
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "comment",
            "--note",
            &file,
        ];
        let again = prw(&s, "s1", &second);
        assert_eq!(again.code, 0, "{}", again.err);
        assert_eq!(
            with(&calls(&s), "event=COMMENT").len(),
            1,
            "{:?}",
            calls(&s)
        );
    }

    #[test]
    fn a_comment_review_that_timed_out_but_landed_is_found_and_not_posted_twice() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        prw(
            &s,
            "s1",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        world(
            &s,
            vec![
                json!({"args": ["api", REVIEWS], "has": ["event=COMMENT"], "stdout": "9002\n", "sleep_ms": 3000}),
                answer(
                    &["api", &format!("{REVIEWS}?per_page=100")],
                    &[],
                    json!([{"id": 9002, "user": {"login": "me"}, "state": "COMMENTED", "commit_id": "h301",
                            "body": "**Triage: head `h301`.** Nothing outstanding.\n\nFine."}])
                    .to_string(),
                ),
            ],
        );
        let file = note(&s, "Fine.");
        let end = s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_GH_LIMIT_MS", "300")],
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                &file,
            ],
        );
        assert_eq!(end.code, 0, "{}", end.err);
        assert!(prw(&s, "s3", &["review", "status", "orders", "301"])
            .out
            .contains("reviewed h301"));
        assert_eq!(
            with(&calls(&s), "event=COMMENT").len(),
            1,
            "{:?}",
            calls(&s)
        );
    }

    #[test]
    fn a_deleted_old_triage_note_does_not_fail_the_end() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        prw(
            &s,
            "s1",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        let file = note(&s, "First.");
        let words = [
            "review",
            "end-pass",
            "orders",
            "301",
            "--head",
            "h301",
            "--verdict",
            "comment",
            "--note",
            &file,
        ];
        // the first end's triage is the comment review 9002
        one_line(&prw(&s, "s1", &words));
        // a person deleted that review by hand (its read says 404); the next triage is 9003
        world(
            &s,
            vec![
                json!({"args": ["api", &format!("{REVIEWS}/9002")], "stdout": "", "stderr": "HTTP 404: Not Found", "code": 1}),
                answer(&["api", REVIEWS], &["event=COMMENT"], "9003\n".into()),
            ],
        );
        one_line(&prw(
            &s,
            "s1",
            &[
                "review", "claim", "orders", "301", "--head", "h301", "--full",
            ],
        ));
        let second = prw(&s, "s1", &words);
        assert_eq!(second.code, 0, "{}", second.err);
        assert!(prw(&s, "s3", &["review", "status", "orders", "301"])
            .out
            .contains("reviewed h301"));
    }

    #[test]
    fn gh_going_past_its_limit_marks_nothing_and_frees_the_claim() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        world(
            &s,
            vec![
                json!({"args": ["api", &format!("{REVIEWS}/9001")], "stdout": "{}", "sleep_ms": 3000}),
            ],
        );
        let file = note(&s, "Nothing outstanding.");
        s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_GH_LIMIT_MS", "300")],
            "",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        let end = s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_GH_LIMIT_MS", "300")],
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                &file,
            ],
        );
        refused(&end);
        world(&s, vec![]);
        one_line(&prw(&s, "s1", &["review", "release", "orders", "301"]));
        one_line(&prw(
            &s,
            "s2",
            &["review", "claim", "orders", "301", "--head", "h301"],
        ));
        let again = prw(&s, "s3", &["review", "start-pass", "orders", "301"]);
        assert!(
            refused(&again).contains("s2"),
            "the head is not marked: only the claim stops it"
        );
    }

    #[test]
    fn end_pass_answers_before_a_slow_posting_is_done_and_the_posting_goes_on() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![]);
        prw(&s, "s1", &["review", "start-pass", "orders", "301"]);
        // the posting's first call hangs until the test lets it go, so no clock decides what the status check sees
        world(
            &s,
            vec![json!({
                "args": ["api", format!("{REVIEWS}/9001")],
                "stdout": "7001\n",
                "until": "go",
            })],
        );
        let file = note(&s, "Nothing outstanding.");
        s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_ANSWER_MS", "1500")],
            "",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        let end = s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1"), ("PRW_ANSWER_MS", "1500")],
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                &file,
            ],
        );
        assert_eq!(end.code, 0, "{}", end.err);
        // the answer is in while the posting waits
        assert!(
            !prw(&s, "s3", &["review", "status", "orders", "301"])
                .out
                .contains("reviewed h301"),
            "the answer waited for the posting"
        );
        std::fs::write(s.root().join("go"), "").unwrap();
        assert!(end.out.contains("goes on"), "{}", end.out);
        let done = common::wait(|| {
            !with(&calls(&s), "event=COMMENT").is_empty()
                && prw(&s, "s3", &["review", "status", "orders", "301"])
                    .out
                    .contains("reviewed h301")
        });
        assert!(done, "{:?}", calls(&s));
    }
}

mod reviews_workers {
    //! A worker is one PR's whole review flow, end to end: `prw` runs as a program with the fake gh and the fake claude.
    //! Idle sessions and ticket sessions hold no worker and no count of live sessions holds a review back; a PR whose fix
    //! session works holds the worker and the queued review of another PR says it waits; a new push closes the PR's older
    //! review session first, unless a message reached it; the page's presses answer with the state; End session closes a
    //! finished review's session of a merged PR.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::reviewsworld::{check, prw, CONFIG, T1, T1_10, T1_5};
    use common::server::Server;
    use common::{tag_env, wait, World};
    use serde_json::{json, Value};

    fn config(workers: u32) -> String {
        CONFIG
            .replace("\"prs\": 1", &format!("\"prs\": {workers}"))
            .replace("\"max_per_day\": 2", "\"max_per_day\": 9")
    }

    /// GitHub's world: orders 201 (head `head`) and 202 of others; 201 is gone from the open list when `merged`.
    fn github(w: &World, head: &str, merged: bool) {
        let prs = [
            (
                201,
                node(
                    201,
                    "ann",
                    "Fix a thing",
                    json!({"additions": 12, "deletions": 0, "headRefOid": head, "merged": merged}),
                ),
            ),
            (
                202,
                node(
                    202,
                    "bob",
                    "Fix a thing",
                    json!({"additions": 20, "deletions": 0}),
                ),
            ),
        ];
        let open = if merged { "202\n" } else { "201\n202\n" };
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], open.into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
            answer(&["api", "repos/acme/orders/pulls/201"], &[], format!("open\t{head}\tann\tmain\n")),
            answer(&["api", "repos/acme/orders/pulls/201/reviews"], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", "repos/acme/orders/pulls/201/reviews"], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", "repos/acme/orders/pulls/201/reviews/9001"], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/pulls/201/reviews/9001/dismissals"], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/issues/201/comments"], &[], "7001\n".into()),
        ]})
        .to_string(),
    );
    }

    fn serve(w: &World, now: &str) -> Server {
        let (args, log) = (w.log("rev-args"), w.log("rev"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        Server::start(&w.s, &env)
    }

    fn status(server: &Server) -> Value {
        server.api("GET", "/api/status", &json!({})).json()
    }

    fn reason(state: &Value, number: u64) -> String {
        let found = state["repos"][0]["prs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == number)
            .cloned()
            .unwrap_or_else(|| panic!("no PR {number}"));
        found["reason"].as_str().unwrap_or_default().to_string()
    }

    fn log(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    fn ids(w: &World) -> Vec<String> {
        let mut ids: Vec<String> = w
            .sessions()
            .iter()
            .map(|one| one["id"].as_str().unwrap().to_string())
            .collect();
        ids.sort();
        ids
    }

    fn start(w: &World, tag: &str, kind: &str, flags: &[&str]) -> String {
        let at = w.folder(tag);
        let mut all = vec!["--repo", "orders", "--folder", at.to_str().unwrap()];
        all.extend_from_slice(flags);
        let said = w.start(tag, kind, &all);
        assert_eq!(said["result"], "started", "{tag}: {said}");
        said["id"].as_str().unwrap().to_string()
    }

    #[test]
    fn idle_sessions_and_a_ticket_session_hold_no_worker_and_nothing_closes() {
        let w = World::new(&config(1));
        github(&w, "h201", false);
        // the fix session of one PR, the plan session of a ticket and the review session of another PR: all idle
        let idle = [
            start(&w, "fix", "fix", &["--pr", "202"]),
            start(&w, "plan", "plan", &["--ticket", "PRJ-1934"]),
            start(&w, "old", "review", &["--pr", "203"]),
        ];
        for id in &idle {
            assert_eq!(w.event("idle", id, "stop", "{}").code, 0);
        }
        check(&w, T1);
        // the review of 201 starts at once; none of the four sessions closes
        let live = ids(&w);
        assert_eq!(live.len(), 4, "{live:?}");
        assert!(
            live.contains(&session_id(Kind::Review, "", "orders", "201").to_string()),
            "{live:?}"
        );
        for id in &idle {
            assert!(live.contains(id), "{id} stays: {live:?}");
        }
        let server = serve(&w, T1);
        let state = status(&server);
        assert_eq!(
            state["background"]["runs"],
            json!({"prs": ["orders#201"], "mine": []})
        );
        server.stop();
    }

    #[test]
    fn a_working_fix_session_holds_the_worker_and_the_queued_review_says_it_waits() {
        let w = World::new(&config(1));
        github(&w, "h201", false);
        let fix = start(&w, "fix", "fix", &["--pr", "202"]);
        check(&w, T1);
        let server = serve(&w, T1);
        let state = status(&server);
        assert_eq!(
            state["background"]["runs"],
            json!({"prs": ["orders#202"], "mine": []}),
            "the PR counts once, whatever its sessions"
        );
        // the old app's words win: a new PR reads "New PR by <name>" while it waits too (the parity run of 2026-11-06)
        assert_eq!(reason(&state, 201), "New PR by Name of ann");
        // 202 holds the worker already: it needs no other, so its card does not say it waits
        assert_eq!(reason(&state, 202), "New PR by Name of bob");
        assert!(!ids(&w).contains(&session_id(Kind::Review, "", "orders", "201").to_string()));

        // the fix session ends: the worker is free and the review starts at the next check
        w.s.prw(&["send", &fix, "quit"]);
        assert!(wait(|| w.session(&fix).is_none()));
        check(&w, T1_5);
        assert!(ids(&w).contains(&session_id(Kind::Review, "", "orders", "201").to_string()));
        server.stop();
    }

    #[test]
    fn a_new_push_closes_the_older_review_session_unless_a_message_reached_it() {
        let w = World::new(&config(2));
        github(&w, "h201", false);
        check(&w, T1);
        let as_session = |now: &str, words: &[&str]| {
            *w.now.borrow_mut() = now.into();
            let run = w.run(
                &[
                    (
                        "PR_WATCH_BACKGROUND",
                        session_id(Kind::Review, "", "orders", "201"),
                    ),
                    ("PRW_ZONE_OFFSET_MINUTES", "0"),
                ],
                "",
                words,
            );
            assert_eq!(run.code, 0, "{}", run.err);
        };
        as_session(T1, &["review", "start-pass", "orders", "201"]);
        as_session(
            T1,
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        as_session(
            T1,
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "h201",
                "--verdict",
                "comment",
            ],
        );
        assert_eq!(
            w.event(
                "idle",
                session_id(Kind::Review, "", "orders", "201"),
                "stop",
                "{}"
            )
            .code,
            0
        );

        // a new push; a message reached the session since its pass ended: it stays and the review waits
        github(&w, "h201b", false);
        let tool = r#"{"tool_name": "Read", "tool_input": {}}"#;
        *w.now.borrow_mut() = T1_5.into();
        assert_eq!(
            w.event(
                "idle",
                session_id(Kind::Review, "", "orders", "201"),
                "tool",
                tool
            )
            .code,
            0
        );
        check(&w, T1_10);
        assert!(
            log(&w).contains(&format!(
                "orders#201: the review did not start: {} holds orders#201",
                session_id(Kind::Review, "", "orders", "201")
            )),
            "{}",
            log(&w)
        );
        assert_eq!(
            w.state_of(session_id(Kind::Review, "", "orders", "201")),
            "working"
        );

        // idle again: the next check closes it and starts the new review
        *w.now.borrow_mut() = T1_10.into();
        assert_eq!(
            w.event(
                "idle",
                session_id(Kind::Review, "", "orders", "201"),
                "stop",
                "{}"
            )
            .code,
            0
        );
        check(&w, T1_10);
        assert!(
            log(&w).contains(&format!(
                "orders#201: {} closed: replaced by a newer review",
                session_id(Kind::Review, "", "orders", "201")
            )),
            "{}",
            log(&w)
        );
        assert_eq!(
            w.state_of(session_id(Kind::Review, "", "orders", "201")),
            "ended"
        );
        let live = ids(&w);
        assert_eq!(live.len(), 2, "{live:?}");
        assert!(
            live[0].starts_with(&format!(
                "{}-",
                session_id(Kind::Review, "", "orders", "201")
            )),
            "{live:?}"
        );
        assert_eq!(live[1], session_id(Kind::Review, "", "orders", "202"));
    }

    #[test]
    fn a_review_session_just_started_for_the_pass_is_not_closed_as_replaced_by_it() {
        // a second start of the same pass finds the first one's session still starting: it holds the PR, nothing closes
        let w = World::new(&config(2));
        github(&w, "h201", false);
        let first = start(&w, "first", "review", &["--pr", "201"]);
        assert_eq!(first, session_id(Kind::Review, "", "orders", "201"));
        check(&w, T1);
        assert_eq!(w.state_of(&first), "working");
        assert!(
            !log(&w).contains("closed: replaced by a newer review"),
            "{}",
            log(&w)
        );
        let live: Vec<String> = ids(&w)
            .into_iter()
            .filter(|id| id.contains("201"))
            .collect();
        assert_eq!(live, [first], "one session for the pass: {live:?}");
    }

    #[test]
    fn the_presses_answer_with_the_state_and_end_session_closes_a_merged_prs_session() {
        let w = World::new(&config(1));
        github(&w, "h201", false);
        check(&w, T1);
        let as_session = |words: &[&str]| {
            *w.now.borrow_mut() = T1.into();
            let run = w.run(
                &[
                    (
                        "PR_WATCH_BACKGROUND",
                        session_id(Kind::Review, "", "orders", "201"),
                    ),
                    ("PRW_ZONE_OFFSET_MINUTES", "0"),
                ],
                "",
                words,
            );
            assert_eq!(run.code, 0, "{}", run.err);
        };
        as_session(&["review", "start-pass", "orders", "201"]);
        as_session(&["review", "limit", "orders", "201", "checked nothing more"]);
        as_session(&[
            "review",
            "end-pass",
            "orders",
            "201",
            "--head",
            "h201",
            "--verdict",
            "comment",
        ]);
        assert_eq!(
            w.event(
                "idle",
                session_id(Kind::Review, "", "orders", "201"),
                "stop",
                "{}"
            )
            .code,
            0
        );
        // the PR merged: it is not open any more
        github(&w, "h201", true);
        let _ = prw(&w, T1_5, &["check", "--once"]);

        let server = serve(&w, T1_5);
        let press = |body: Value| server.api("POST", "/api/action", &body).json();
        let closed = press(json!({"action": "review-close", "repo": "orders", "pr": 201}));
        assert_eq!(closed["ok"], true, "{closed}");
        assert_eq!(closed["message"], "orders #201: its session is closed");
        assert_eq!(
            w.state_of(session_id(Kind::Review, "", "orders", "201")),
            "ended"
        );
        let stop = press(json!({"action": "review-stop", "repo": "orders", "pr": 201}));
        assert_eq!(stop["ok"], false);
        assert_eq!(stop["message"], "orders #201: no review to stop");
        assert!(
            stop["status"]["background"].is_object(),
            "a refusal carries the state too"
        );

        // the plus button keeps the number pressed; the raise asks with its words
        let ask = press(json!({"action": "at-once", "queue": "prs", "n": 2}));
        assert_eq!(ask["ask"]["title"], "Add another PR-review worker?");
        assert_eq!(
            ask["ask"]["sub"],
            "2 reviews would run at the same time, each using your Claude usage."
        );
        let two = press(json!({"action": "at-once", "queue": "prs", "n": 2, "ack": true}));
        assert_eq!(two["status"]["background"]["atOnce"]["prs"], 2, "{two}");
        let three = press(json!({"action": "at-once", "queue": "prs", "n": 3, "ack": true}));
        assert_eq!(three["status"]["background"]["atOnce"]["prs"], 3, "{three}");
        server.stop();
    }
}

mod review_bands {
    //! The bands of another's PR that nothing is new on (dev/specs/review-states.md): Approved and a clean Comments-only pass
    //! are Quiet, a PR a rule leaves out is Not reviewed. `prw` run as a program with the fake gh.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::reviewsworld::{map_of, pass_answers, prw, T1, T1_10, T1_5};
    use common::World;
    use serde_json::{json, Value};

    use crate::common::reviewsworld::{card, serve, status};

    fn session_name() -> &'static str {
        session_id(Kind::Review, "", "acme-orders", "171")
    }
    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/acme-orders", "name": "acme-orders"}],
    "auto_review": {"on": true, "max_lines": 100, "max_per_day": 2, "at_once": {"prs": 1, "mine": 1}}}"#;

    /// GitHub's world: PR 171 of dana at `head`, as `extra` changes it, and what a pass on it reads and posts.
    fn world(w: &World, head: &str, extra: Value) {
        let mut fields = json!({"headRefOid": head, "additions": 8, "deletions": 0});
        for (name, value) in extra.as_object().expect("extra") {
            fields[name] = value.clone();
        }
        let prs = [(171, node(171, "dana", "Fix a thing", fields))];
        let mut answers = vec![
            answer(
                &[
                    "api",
                    "repos/acme/acme-orders/pulls?state=open&per_page=100",
                ],
                &[],
                "171\n".into(),
            ),
            answer(
                &["api", "graphql"],
                &["name=acme-orders"],
                world_for(&prs).to_string(),
            ),
        ];
        answers.extend(pass_answers("acme-orders", 171, "dana"));
        w.s.world(&json!({ "answers": answers }).to_string());
    }

    fn review(who: &str, state: &str, head: &str) -> Value {
        json!({"id": format!("r-{who}-{state}"), "state": state, "body": "ok", "submittedAt": "2026-11-02T09:00:00Z",
        "createdAt": "2026-11-02T09:00:00Z", "url": format!("https://github.com/acme/acme-orders/pull/171#pullrequestreview-{state}"), "author": {"login": who}, "commit": {"oid": head}})
    }

    fn as_session(w: &World, words: &[&str]) {
        *w.now.borrow_mut() = T1.into();
        let run = w.run(
            &[
                ("PR_WATCH_BACKGROUND", session_name()),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
            "",
            words,
        );
        assert_eq!(run.code, 0, "{}: {}", words.join(" "), run.err);
    }

    /// The pass on 171 as its session runs it: start, then end at `head` with a comment verdict.
    fn run_pass(w: &World, head: &str) {
        as_session(w, &["review", "start-pass", "acme-orders", "171"]);
        as_session(
            w,
            &[
                "review",
                "limit",
                "acme-orders",
                "171",
                "checked nothing more",
            ],
        );
        as_session(
            w,
            &[
                "review",
                "end-pass",
                "acme-orders",
                "171",
                "--head",
                head,
                "--verdict",
                "comment",
            ],
        );
    }

    /// A check at `now`, then the card of 171 as the page reads it, and its Stages map.
    fn read_with_map(w: &World, now: &str) -> (Value, Value) {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = serve(w, now);
        let state = status(&server);
        (card(&state, 171), map_of(&server, "acme-orders", 171))
    }

    /// A check at `now`, then the card of 171 as the page reads it.
    fn read(w: &World, now: &str) -> Value {
        read_with_map(w, now).0
    }

    /// The world with a pass started and ended at h171, so the head counts as reviewed.
    fn reviewed(w: &World, extra: Value) {
        world(w, "h171", extra);
        // the check queues nothing (Auto review is off), the pass is the session's own
        let run = prw(w, T1, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        run_pass(w, "h171");
    }

    fn approved() -> Value {
        json!({"reviews": {"nodes": [review("erin", "APPROVED", "h171")]}})
    }

    /// The config with the Full level, so a comment-verdict pass offers the head for your approval.
    fn full() -> String {
        CONFIG.replace(
            "\"me\": \"me\",",
            "\"me\": \"me\", \"review_level\": \"full\",",
        )
    }

    fn stale_context(state: &str) -> Value {
        json!({"__typename": "StatusContext", "context": "Stale main", "state": state,
        "description": "Base moved: update the branch", "createdAt": "2026-11-02T08:00:00Z", "isRequired": true})
    }

    fn contexts(nodes: Vec<Value>) -> Value {
        json!({"commits": {"totalCount": 1, "nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": nodes}}}}]}})
    }

    /// The head's checks: only Stale main, in `state`.
    fn stale(state: &str) -> Value {
        contexts(vec![stale_context(state)])
    }

    /// A red Stale main with a failing required check beside it.
    fn stale_red_and_failing() -> Value {
        contexts(vec![
            stale_context("FAILURE"),
            json!({"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE",
            "isRequired": true, "detailsUrl": "https://example.test/test", "completedAt": "2026-11-02T08:00:00Z"}),
        ])
    }

    /// The pass offered h171 to you, then the world answers with `checks`; the card as the page reads it.
    fn offered_then(checks: Value) -> (World, Value) {
        let w = World::new(&full());
        reviewed(&w, json!({}));
        world(&w, "h171", checks);
        let one = read(&w, T1_5);
        (w, one)
    }

    #[test]
    fn a_red_stale_main_puts_a_ready_pr_in_authors_turn() {
        let w = World::new(&full());
        reviewed(&w, json!({}));
        world(&w, "h171", stale("FAILURE"));
        let (one, map) = read_with_map(&w, T1_5);
        assert_eq!(one["turn"], "author", "{one}");
        assert_eq!(one["reason"], "Author must update the branch", "{one}");
        assert_eq!(one["staleMain"]["state"], "red", "{one}");
        assert_eq!(map["now"]["state"], "Author's turn", "{map}");
    }

    #[test]
    fn a_green_stale_main_leaves_it_ready() {
        let (_w, one) = offered_then(stale("SUCCESS"));
        assert_eq!(one["turn"], "ready", "{one}");
        assert_eq!(
            one["reason"], "Reviewed at h171: nothing outstanding, ready for your approval",
            "{one}"
        );
    }

    #[test]
    fn red_then_green_goes_author_then_ready_with_no_new_pass() {
        let (w, one) = offered_then(stale("FAILURE"));
        assert_eq!(one["turn"], "author", "{one}");
        world(&w, "h171", stale("SUCCESS"));
        let one = read(&w, T1_10);
        assert_eq!(one["turn"], "ready", "{one}");
        assert!(one["queued"].is_null(), "{one}");
        assert_eq!(one["waitingForReview"], false, "{one}");
    }

    #[test]
    fn a_pending_stale_main_stays_ready() {
        let (_w, one) = offered_then(stale("PENDING"));
        assert_eq!(one["turn"], "ready", "{one}");
    }

    #[test]
    fn a_failing_check_says_its_own_words_over_the_branch_line() {
        // Auto review is off after the pass: a failing check would start its own review session
        let w = World::new(&full());
        reviewed(&w, json!({}));
        w.s.config(&full().replace("\"on\": true", "\"on\": false"));
        world(&w, "h171", stale_red_and_failing());
        let one = read(&w, T1_5);
        assert_eq!(one["turn"], "author", "{one}");
        assert_eq!(one["reason"], one["stateName"], "{one}");
        assert_ne!(one["reason"], "Author must update the branch", "{one}");
    }

    #[test]
    fn an_approved_teammate_pr_with_nothing_new_is_quiet() {
        let w = World::new(CONFIG);
        reviewed(&w, approved());
        let one = read(&w, T1_5);
        assert_eq!(one["turn"], "done", "{one}");
        assert_eq!(one["reason"], "Approved", "{one}");
    }

    #[test]
    fn an_approved_pr_goes_back_to_your_turn_after_a_push() {
        let w = World::new(CONFIG);
        reviewed(&w, approved());
        world(&w, "h172", approved());
        let one = read(&w, T1_5);
        // Auto review takes the new head at once, so the pass may already run: it is still your turn
        assert_eq!(one["waitingForReview"], true, "{one}");
        assert_ne!(one["turn"], "done", "{one}");
    }

    #[test]
    fn a_clean_comments_only_pass_is_quiet() {
        let w = World::new(CONFIG);
        reviewed(&w, json!({}));
        let one = read(&w, T1_5);
        assert_eq!(one["turn"], "done", "{one}");
        assert_eq!(
            one["reason"], "Reviewed · comments only · nothing open",
            "{one}"
        );
    }

    #[test]
    fn a_teammates_comment_after_the_clean_pass_is_your_turn() {
        let w = World::new(CONFIG);
        reviewed(&w, json!({}));
        world(
            &w,
            "h171",
            json!({"comments": {"nodes": [{"id": "c1", "url": "https://github.com/acme/acme-orders/pull/171#c1",
            "createdAt": "2026-11-02T10:03:00Z", "body": "One more thing.", "isMinimized": false,
            "author": {"login": "erin", "__typename": "User", "name": "Erin"}}]}}),
        );
        let one = read(&w, T1_5);
        assert_eq!(one["waitingForReview"], true, "{one}");
        assert_ne!(one["turn"], "done", "{one}");
    }

    #[test]
    fn a_pr_at_level_none_is_not_reviewed() {
        let w = World::new(CONFIG);
        w.s.config(&CONFIG.replace(
            "\"repos\"",
            "\"rules\": [{\"author\": \"dana\", \"review_level\": \"none\"}], \"repos\"",
        ));
        world(&w, "h171", json!({}));
        let one = read(&w, T1_5);
        assert_eq!(one["turn"], "skipped", "{one}");
        assert!(
            one["reason"].as_str().unwrap().starts_with("Not reviewed"),
            "{one}"
        );
        assert_eq!(one["waitingForReview"], false, "{one}");
        let server = serve(&w, T1_5);
        let summary = server.api("GET", "/api/summary", &json!({})).json();
        assert_eq!(summary["yourTurn"], 0, "{summary}");
    }

    #[test]
    fn a_draft_stays_quiet() {
        let w = World::new(CONFIG);
        world(&w, "h171", json!({"isDraft": true}));
        let one = read(&w, T1_5);
        assert_eq!(one["turn"], "done", "{one}");
        assert_eq!(one["reason"], "Draft", "{one}");
    }

    #[test]
    fn the_maps_now_is_draft() {
        let w = World::new(CONFIG);
        world(&w, "h171", json!({"isDraft": true}));
        let (one, map) = read_with_map(&w, T1_5);
        assert_eq!(one["turn"], "done", "{one}");
        assert_eq!(map["now"]["state"], "Draft", "{map}");
    }

    #[test]
    fn the_maps_now_is_your_turn() {
        let w = World::new(CONFIG);
        w.s.config(&CONFIG.replace("\"on\": true", "\"on\": false"));
        world(&w, "h171", json!({}));
        let (one, map) = read_with_map(&w, T1_5);
        assert_eq!(one["turn"], "me", "{one}");
        assert_eq!(map["now"]["state"], "Your turn", "{map}");
        assert_eq!(map["now"]["words"], "you", "{map}");
    }

    #[test]
    fn the_maps_now_is_approved() {
        let w = World::new(CONFIG);
        reviewed(&w, approved());
        let (one, map) = read_with_map(&w, T1_5);
        assert_eq!(one["reason"], "Approved", "{one}");
        assert_eq!(map["now"]["state"], "Approved", "{map}");
    }

    #[test]
    fn the_maps_now_is_not_reviewed() {
        let w = World::new(CONFIG);
        w.s.config(&CONFIG.replace(
            "\"repos\"",
            "\"rules\": [{\"author\": \"dana\", \"review_level\": \"none\"}], \"repos\"",
        ));
        world(&w, "h171", json!({}));
        let (one, map) = read_with_map(&w, T1_5);
        assert_eq!(one["turn"], "skipped", "{one}");
        assert_eq!(map["now"]["state"], "Not reviewed", "{map}");
    }

    #[test]
    fn the_maps_now_is_merged() {
        let w = World::new(CONFIG);
        world(&w, "h171", json!({}));
        let run = prw(&w, T1, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        // 171 merges: it leaves the open list, and the next check reads it by its number
        let prs = [(
            171,
            node(
                171,
                "dana",
                "Fix a thing",
                json!({"merged": true, "closed": true}),
            ),
        )];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/acme-orders/pulls?state=open&per_page=100"], &[], "\n".into()),
            answer(&["api", "graphql"], &["name=acme-orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
        let run = prw(&w, T1_5, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = serve(&w, T1_5);
        assert_eq!(
            map_of(&server, "acme-orders", 171)["now"]["state"],
            "Merged"
        );
    }

    #[test]
    fn an_approved_pr_with_your_change_request_standing_is_not_quiet() {
        let w = World::new(CONFIG);
        let both = json!({"reviews": {"nodes": [
        review("erin", "APPROVED", "h171"), review("me", "CHANGES_REQUESTED", "h171")]}});
        reviewed(&w, json!({}));
        world(&w, "h171", both);
        let one = read(&w, T1_5);
        assert_eq!(one["turn"], "author", "{one}");
    }

    #[test]
    fn a_pr_with_an_ended_run_and_open_findings_says_authors_turn_not_ended() {
        let w = World::new(CONFIG);
        let both = json!({"reviews": {"nodes": [
        review("erin", "APPROVED", "h171"), review("me", "CHANGES_REQUESTED", "h171")]}});
        reviewed(&w, json!({}));
        world(&w, "h171", both);
        let (one, map) = read_with_map(&w, T1_5);
        assert_eq!(one["turn"], "author", "{one}");
        assert_eq!(map["now"]["state"], "Author's turn", "{map}");
        assert_eq!(map["now"]["words"], "the author", "{map}");
        let done: Vec<&str> = map["done"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["state"].as_str().unwrap())
            .collect();
        assert_eq!(done, ["Queued", "Reviewing now"], "{map}");
    }

    /// The page's press of Move to Quiet and Back to Your turn.
    fn press(server: &common::server::Server, word: &str) -> common::server::Reply {
        server.api(
            "POST",
            "/api/action",
            &json!({"action": word, "repo": "acme-orders", "pr": 171}),
        )
    }

    /// The kept state of 171.
    fn state_of(w: &World) -> String {
        let list = w.s.prw(&["state", "list", "pr", "--json"]).json();
        list["states"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["key"] == "acme-orders#171"))
            .map(|one| one["state"].as_str().unwrap_or_default().to_string())
            .unwrap_or_default()
    }

    /// Dana's PR 171 with Auto review off, checked once: it waits on GitHub, in your turn.
    fn waiting() -> World {
        let w = World::new(&CONFIG.replace("\"on\": true", "\"on\": false"));
        world(&w, "h171", json!({}));
        w
    }

    #[test]
    fn move_to_quiet_holds_a_teammates_pr() {
        let w = waiting();
        let one = read(&w, T1_5);
        assert_eq!(one["quiet"], "move", "{one}");
        let server = serve(&w, T1_5);
        assert_eq!(press(&server, "quiet-move").code, 200);
        assert_eq!(state_of(&w), "held");
        let one = card(&status(&server), 171);
        assert_eq!(one["turn"], "done", "{one}");
        assert_eq!(one["reason"], "Quiet by you", "{one}");
        assert_eq!(press(&server, "quiet-move").code, 200);
        assert_eq!(state_of(&w), "held");
    }

    #[test]
    fn a_pr_moved_to_quiet_stays_after_a_push_and_a_comment() {
        let w = waiting();
        read(&w, T1_5);
        let server = serve(&w, T1_5);
        assert_eq!(press(&server, "quiet-move").code, 200);
        server.stop();
        world(&w, "h172", json!({}));
        read(&w, T1_5);
        world(
            &w,
            "h172",
            json!({"comments": {"nodes": [{"id": "c1", "url": "https://github.com/acme/acme-orders/pull/171#c1",
            "createdAt": "2026-11-02T10:03:00Z", "body": "One more thing.", "isMinimized": false,
            "author": {"login": "erin", "__typename": "User", "name": "Erin"}}]}}),
        );
        let one = read(&w, T1_5);
        assert_eq!(state_of(&w), "held");
        assert_eq!(one["turn"], "done", "{one}");
        let passes =
            w.s.prw(&["state", "list", "pass", "--json"])
                .json()
                .to_string();
        assert!(!passes.contains("acme-orders#171"), "{passes}");
    }

    #[test]
    fn back_to_your_turn_releases_it() {
        let w = waiting();
        read(&w, T1_5);
        let server = serve(&w, T1_5);
        let first = press(&server, "quiet-back");
        assert_eq!(first.code, 200, "not held: nothing changes {}", first.body);
        assert_eq!(state_of(&w), "waits_for_github");
        assert_eq!(press(&server, "quiet-move").code, 200);
        assert_eq!(press(&server, "quiet-back").code, 200);
        assert_eq!(state_of(&w), "in_review");
        let one = card(&status(&server), 171);
        assert_eq!(one["turn"], "me", "{one}");
        server.stop();
        let one = read(&w, T1_5);
        assert_eq!(state_of(&w), "waits_for_github");
        assert_eq!(one["waitingForReview"], true, "{one}");
    }

    /// The page draws the link and the menu from the card's `quiet` field (dashboard/ui/quietmove/quietmove.js).
    #[test]
    fn the_card_offers_the_move_on_a_teammates_pr_only_and_the_way_back_with_no_session() {
        let w = waiting();
        read(&w, T1_5);
        let server = serve(&w, T1_5);
        assert_eq!(press(&server, "quiet-move").code, 200);
        let one = card(&status(&server), 171);
        assert_eq!(one["quiet"], "back", "{one}");
        assert!(
            one["background"].is_null() && one["past"].is_null(),
            "{one}"
        );
        server.stop();

        let mine = World::new(&CONFIG.replace("\"on\": true", "\"on\": false"));
        world(
            &mine,
            "h171",
            json!({"author": {"login": "me", "name": "Me"}}),
        );
        prw(&mine, T1, &["check", "--once"]);
        let server = serve(&mine, T1_5);
        let text = status(&server).to_string();
        assert!(!text.contains("\"quiet\":\"move\""), "{text}");
        let refused = press(&server, "quiet-move");
        assert_eq!(refused.code, 400, "{}", refused.body);
        assert!(refused.body.contains("your own PR"), "{}", refused.body);
        assert_ne!(state_of(&mine), "held");
        server.stop();
    }
}

mod review_wait_no_park {
    //! A PR In review while its review pass is queued, running or paused is not parked at 10 minutes: it waits on the pass,
    //! which has its own limits. With the pass ended, no pass, or a private review off, it is not parked either: the check reads it again. `prw` runs as a
    //! program in the sandbox with the fake gh.
    use crate::common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const T0: &str = "2026-11-08T09:00:00Z";
    const T1: &str = "2026-11-08T09:01:00Z";
    const T12: &str = "2026-11-08T09:12:00Z";

    fn sandbox() -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "check_interval": 120, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    );
        s
    }

    fn picture(s: &Sandbox, at: &str, mine: bool, head: &str) {
        let picture = json!({
            "key": "orders#182", "mine": mine, "head": head, "base": "main", "main": "main", "reviews": [],
        });
        let body = json!({"pictures": [picture]}).to_string();
        let run = s.prw_with(&[("PRW_NOW", at)], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn pass(s: &Sandbox, moves: &[&str]) {
        for word in moves {
            let run = s.prw_with(
                &[("PRW_NOW", T0)],
                "",
                &["state", "move", "pass", "orders#182", word, "--by", "app"],
            );
            assert_eq!(run.code, 0, "{word}: {}", run.err);
        }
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

    /// A PR first seen at T0 (it waits), a new head and the pass moved by `moves` at T1 (In review from then, if the pass is
    /// coming), the pictures again 11 minutes later.
    fn after_11_minutes(moves: &[&str], mine: bool) -> Value {
        let s = sandbox();
        picture(&s, T0, mine, "h1");
        pass(&s, moves);
        picture(&s, T1, mine, "h2");
        assert_eq!(parked(&s), json!({"state": "in_review", "parked": false}));
        picture(&s, T12, mine, "h2");
        parked(&s)
    }

    #[test]
    fn in_review_with_its_pass_queued_is_not_parked() {
        assert_eq!(
            after_11_minutes(&["queue"], false),
            json!({"state": "in_review", "parked": false})
        );
    }

    #[test]
    fn in_review_with_its_pass_running_is_not_parked() {
        assert_eq!(
            after_11_minutes(&["queue", "start"], false),
            json!({"state": "in_review", "parked": false})
        );
    }

    #[test]
    fn in_review_with_its_pass_paused_is_not_parked() {
        assert_eq!(
            after_11_minutes(&["queue", "start", "pause"], false),
            json!({"state": "in_review", "parked": false})
        );
    }

    #[test]
    fn yours_in_review_with_its_pass_queued_is_not_parked() {
        assert_eq!(
            after_11_minutes(&["queue"], true),
            json!({"state": "in_review", "parked": false})
        );
    }

    #[test]
    fn yours_in_review_with_its_pass_ended_is_not_parked_at_its_limit() {
        assert_eq!(
            after_11_minutes(&["queue", "drop"], true),
            json!({"state": "in_review", "parked": false})
        );
    }

    #[test]
    fn yours_in_review_with_no_pass_is_not_parked_at_its_limit() {
        assert_eq!(
            after_11_minutes(&[], true),
            json!({"state": "in_review", "parked": false})
        );
    }
}

mod review_words {
    //! Review words: what the review says on the debate of a finding and on a report, as `prw` runs with the fake gh and the
    //! fake claude (ui/mineitems/mineitems.js and ui/mineopen/mineopen.js show a finding's Already there tag). The gaps of the parity check are in `reviews/private` and `reviews/threads`; these are their edges.
    use crate::common;
    use crate::common::fixworld::{at, item_state, told, B};
    use crate::common::privateworld as private;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use serde_json::json;

    fn review_id() -> &'static str {
        session_id(Kind::Review, "ORD-5", "orders", "167")
    }

    #[test]
    fn a_position_said_again_goes_to_you_and_your_session_answers_it_no_more() {
        let w = told();
        assert_eq!(
            at(
                &w,
                B,
                &[
                    "settled",
                    "orders",
                    "167",
                    "f1",
                    "no-change",
                    "Is it needed?"
                ]
            )
            .code,
            0
        );
        let round = |review: &str, session: &str| {
            let words = [
                "review", "settle", "orders", "167", "f1", "round", review, session,
            ];
            w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", &words)
        };
        assert_eq!(round("Rename it", "It is needed later").code, 0);
        assert_eq!(
            item_state(&w, "f1"),
            "debating",
            "a new position is a round"
        );
        let again = round("rename  IT!", "Not needed at all");
        assert_eq!(again.code, 0, "{}", again.err);
        assert_eq!(
            item_state(&w, "f1"),
            "your_call",
            "the review said it again"
        );
        let answer = at(
            &w,
            B,
            &[
                "settled",
                "orders",
                "167",
                "f1",
                "no-change",
                "One more try",
            ],
        );
        assert_eq!(answer.code, 1, "{}", answer.out);
        assert!(answer.err.contains("went to you"), "{}", answer.err);
        let verdict = w.run(
            &[("PR_WATCH_BACKGROUND", review_id())],
            "",
            &[
                "review",
                "settle",
                "orders",
                "167",
                "f1",
                "agreed",
                "rename it",
            ],
        );
        assert_eq!(
            verdict.code, 1,
            "a finding that went to you takes no verdict"
        );
        assert_eq!(item_state(&w, "f1"), "your_call");
    }

    #[test]
    fn a_report_from_a_terminal_tells_no_story_session() {
        let w = private::world().0;
        let (_, _) = private::begin(&w, private::T1);
        let folder = w.folder("plan");
        let args = [
            "--repo",
            "orders",
            "--ticket",
            "ORD-5",
            "--folder",
            folder.to_str().unwrap(),
        ];
        w.start("plan-t", "plan", &args);
        let said = w.run(
            &[],
            "",
            &["report", "a refused command", "--pr", "orders", "167"],
        );
        assert_eq!(said.code, 0, "{}", said.err);
        std::thread::sleep(std::time::Duration::from_millis(500));
        let heard = std::fs::read_to_string(w.log("plan-t")).unwrap_or_default();
        assert!(
            !heard.contains("reported"),
            "a report from you stays a record: {heard}"
        );
    }

    #[test]
    fn a_criterion_partly_met_with_no_finding_about_it_refuses_the_file() {
        let (w, remote) = private::world();
        let (_, file) = private::begin(&w, private::T1);
        let acs = json!([{"ac": "AC 1", "says": "A cap is refused", "verdict": "partly"}]);
        let end = private::finish(&w, &file, &remote.head, json!({"acs": acs}));
        assert_eq!(end.code, 1, "{}", end.out);
        assert!(end.err.contains("AC 1 is partly"), "{}", end.err);
    }

    #[test]
    fn a_recheck_writes_only_the_rows_its_change_touches_and_the_others_stay() {
        let (w, remote) = private::world();
        let (_, file) = private::begin(&w, private::T1);
        let row = |ac: &str, verdict: &str| json!({"ac": ac, "says": format!("criterion {ac}"), "verdict": verdict});
        let first = json!({"acs": [row("1", "met"), row("2", "out of scope")],
        "acs_from": "Acceptance criteria", "acs_key": "ORD-5", "acs_numbered": true});
        assert_eq!(private::finish(&w, &file, &remote.head, first).code, 0);
        private::session_ends(&w);
        let pushed = remote.teammate_pushes(&w.s);
        private::github(&w, &pushed, common::gitworld::TITLE);
        private::check(&w, private::T2);
        let (start, file) = private::begin(&w, private::T3);
        assert!(
            start.contains("AC 1 met criterion 1") && start.contains("AC 2 out of scope"),
            "{start}"
        );
        let again = json!({"acs": [row("1", "missed")], "findings": [private::finding("AC 1 not met", json!({"ac": "AC 1"}))]});
        assert_eq!(private::finish(&w, &file, &pushed, again).code, 0);
        let review = private::card(&w, private::T3)["review"].clone();
        let shown: Vec<(&str, &str)> = review["acs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["ac"].as_str().unwrap(), r["verdict"].as_str().unwrap()))
            .collect();
        assert_eq!(shown, [("1", "missed"), ("2", "out of scope")], "{review}");
        assert_eq!(
            review["acs_from"], "Acceptance criteria",
            "a recheck never renames the heading"
        );
    }

    /// Ends a pass with the findings given and answers its end line and the card.
    fn pass_with(findings: Vec<serde_json::Value>) -> (String, serde_json::Value) {
        let (w, remote) = private::world();
        let (_, file) = private::begin(&w, private::T1);
        let end = private::finish(&w, &file, &remote.head, json!({"findings": findings}));
        assert_eq!(end.code, 0, "{}", end.err);
        (end.out, private::card(&w, private::T1))
    }

    fn point_one(card: &serde_json::Value) -> Vec<serde_json::Value> {
        card["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["point"] == 1)
            .cloned()
            .collect()
    }

    #[test]
    fn a_finding_already_there_holds_no_ready_to_merge() {
        let (out, card) = pass_with(vec![private::finding("Old", json!({"existing": true}))]);
        assert!(out.contains("0 open finding(s)"), "{out}");
        assert_eq!(card["review"]["findings"][0]["existing"], true, "{card:#}");
        assert!(point_one(&card).is_empty(), "{card:#}");
        assert!(
            !card["merge"].to_string().contains("open finding"),
            "{card:#}"
        );
    }

    #[test]
    fn a_finding_on_a_changed_line_holds_ready_to_merge() {
        let (out, card) = pass_with(vec![private::finding("New", json!({}))]);
        assert!(out.contains("1 open finding(s)"), "{out}");
        assert_eq!(point_one(&card).len(), 1, "{card:#}");
    }

    #[test]
    fn one_of_each_holds_for_the_changed_one_only() {
        let (out, card) = pass_with(vec![
            private::finding("Old", json!({"existing": true})),
            private::finding("New", json!({"line": 2})),
        ]);
        assert!(out.contains("1 open finding(s)"), "{out}");
        let held = point_one(&card);
        assert_eq!(held.len(), 1, "{card:#}");
        assert_eq!(held[0]["n"], 1, "{card:#}");
        assert_eq!(card["review"]["findings"].as_array().unwrap().len(), 2);
    }

    const F1: &str = "orders-167-f1";

    fn column_of(w: &common::World, column: &str, tbl: &str, key: &str) -> String {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let sql = format!("SELECT {column} FROM states WHERE tbl = ?1 AND key LIKE ?2");
        db.query_row(&sql, [tbl, key], |row| row.get(0)).unwrap()
    }

    fn state_of(w: &common::World, tbl: &str, key: &str) -> String {
        column_of(w, "state", tbl, key)
    }

    /// A recheck whose session settles the debated finding f1 agreed, then ends naming `found`: its end line and world
    /// (the PR's own move is in `debate_unread`).
    fn recheck_that_agrees(found: Vec<serde_json::Value>) -> (String, common::World) {
        let (w, remote) = private::world();
        let (_, file) = private::begin(&w, private::T1);
        let first = json!({"findings": [private::finding("Rename it", json!({}))]});
        assert_eq!(private::finish(&w, &file, &remote.head, first).code, 0);
        let job = column_of(&w, "owner_job", "pr", "orders#167");
        let by = format!("session:{job}");
        let debate = [
            "state",
            "item",
            "orders#167",
            F1,
            "debate",
            "--by",
            &by,
            "--job",
            &job,
        ];
        let run = private::prw(&w, private::T2, &debate);
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);

        *w.now.borrow_mut() = private::T3.into();
        let (_, file) = private::begin(&w, private::T3);
        let words = [
            "review",
            "settle",
            "orders",
            "167",
            F1,
            "agreed",
            "the fix is in the head",
        ];
        let settled = private::session(&w, &words);
        assert_eq!(settled.code, 0, "{}{}", settled.out, settled.err);
        assert_eq!(state_of(&w, "item", &format!("%{F1}")), "agreed");
        let end = private::finish(&w, &file, &remote.head, json!({"findings": found}));
        assert_eq!(end.code, 0, "{}", end.err);
        (end.out, w)
    }

    /// The review agrees the fix is in the head it reads and leaves the finding out: it is done, and nothing is to fix.
    #[test]
    fn a_finding_agreed_in_a_pass_that_leaves_it_out_is_done() {
        let (out, w) = recheck_that_agrees(vec![]);
        assert!(out.ends_with("0 open finding(s)\n"), "{out}");
        assert_eq!(state_of(&w, "item", &format!("%{F1}")), "done");
    }

    /// The review agrees with the finding and names it again: the fix is still owed, and the end line says which and why.
    #[test]
    fn a_finding_agreed_in_a_pass_that_names_it_again_stays_open_and_is_named() {
        let again = private::finding("Rename it", json!({"earlier": F1}));
        let (out, w) = recheck_that_agrees(vec![again]);
        assert!(
            out.ends_with(&format!("1 open finding(s): {F1} (Agreed)\n")),
            "{out}"
        );
        assert_eq!(state_of(&w, "item", &format!("%{F1}")), "agreed");
    }
}

mod short_passes {
    //! The short passes on other people's PRs, run against `prw` as a program with the fake gh, the fake claude and real git
    //! on a temp remote. A PR of someone else in conflict with main gets the conflict pass; one with a failing required
    //! check gets the failing-check pass. Each is a short session: it prints what it needs, the session writes its file,
    //! and its end posts ONE comment on the PR (the earlier one deleted). Neither marks a head reviewed, each waits after the
    //! full reviews, is off with its switch or for a Not reviewed PR, and counts toward the day's limit.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, main_checks, node, open_prs_with};
    use common::gitworld::{git, remote, Remote, BRANCH, TITLE};
    use common::server::Server;
    use common::{tag_env, World};
    use serde_json::{json, Value};
    use testkit::Run;

    fn review_id() -> &'static str {
        session_id(Kind::Review, "", "orders", "167")
    }
    const COMMENTS: &str = "repos/acme/orders/issues/167/comments";

    /// Only when you ask (so no full review starts by itself), one repo; `top` is more of the config's top level (a switch,
    /// a rule) and `review` more of its Automatic review.
    fn config(top: &str, review: &str) -> String {
        format!(
            r#"{{"me": "me", "check_interval": 0, "review_level": "ask", {top}
        "repos": [{{"repo": "acme/orders", "name": "orders"}}],
        "auto_review": {{"on": true, "at_once": {{"prs": 1, "mine": 1}}{review}}}}}"#
        )
    }

    /// Bob's PR 167 at the remote's branch head, with `extra` fields; GitHub posts a comment as 7001, then 7002.
    fn github(w: &World, head: &str, extra: &Value, posted: &[&str]) {
        github_with(w, head, extra, posted, Vec::new());
    }

    /// `github`, with `first` answers GitHub gives before the rest (a refusal of the delete, say).
    fn github_with(w: &World, head: &str, extra: &Value, posted: &[&str], first: Vec<Value>) {
        let mut fields = json!({"headRefOid": head, "headRefName": BRANCH});
        for (name, value) in extra.as_object().expect("extra") {
            fields[name] = value.clone();
        }
        let mut answers = first;
        answers.push(answer(
            &["api", "repos/acme/orders/issues/comments/7001"],
            &[],
            String::new(),
        ));
        answers.extend(
            posted
                .iter()
                .map(|id| answer(&["api", COMMENTS], &[], format!("{id}\n"))),
        );
        answers.push(main_checks("success"));
        open_prs_with(&w.s, &[(167, node(167, "bob", TITLE, fields))], answers);
    }

    fn prw(w: &World, now: &str, words: &[&str]) -> Run {
        *w.now.borrow_mut() = now.into();
        let (args, log) = (w.log("short-args"), w.log("short"));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
        w.run(&env, "", words)
    }

    fn check(w: &World, now: &str) {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn session(w: &World, words: &[&str]) -> Run {
        w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", words)
    }

    fn posts(w: &World) -> Vec<String> {
        w.s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("issues/167/comments") && call.contains("body="))
            .collect()
    }

    fn deleted(w: &World) -> Vec<String> {
        w.s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("-X DELETE"))
            .collect()
    }

    /// The state of the pass of orders#167, and its note of a short pass.
    fn pass(w: &World) -> Option<String> {
        let list = w.s.prw(&["state", "list", "pass", "--json"]).json();
        list["states"]
            .as_array()?
            .iter()
            .find(|one| one["key"] == "orders#167")
            .map(|one| one["state"].as_str().unwrap_or_default().to_string())
    }

    /// The file the start names, written with `text`.
    fn write_file(start: &Run, text: &str) {
        let file = start
            .out
            .lines()
            .find_map(|line| {
                line.strip_prefix("Write the suggestions to: ")
                    .or_else(|| line.strip_prefix("Write the findings to: "))
            })
            .expect("the start names its file");
        std::fs::write(file, text).unwrap();
    }

    /// The PR's branch changes `a.txt`'s line and main changes it another way: the two conflict. The branch's head.
    fn conflict(w: &World, remote: &mut Remote) {
        git(&w.s, &remote.teammate, &["checkout", "-q", BRANCH]);
        std::fs::write(remote.teammate.join("a.txt"), "the PR's line\n").unwrap();
        git(
            &w.s,
            &remote.teammate,
            &["commit", "-q", "-am", "PR edits a.txt"],
        );
        git(
            &w.s,
            &remote.teammate,
            &["push", "-q", "-f", "origin", BRANCH],
        );
        remote.head = remote.branch_head(&w.s);
        remote.main_moves(&w.s, "a.txt", "main's line\n");
    }

    const T0: &str = "2026-11-03T10:00:00Z";
    const T1: &str = "2026-11-03T10:01:00Z";
    const T2: &str = "2026-11-03T10:02:00Z";
    const T3: &str = "2026-11-03T10:03:00Z";

    /// A teammate's PR you moved to Quiet gets no short pass, though it conflicts with main.
    #[test]
    fn a_pr_moved_to_quiet_gets_no_short_pass() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        github(&w, &remote.head, &json!({}), &[]);
        check(&w, T0);
        let hold =
            w.s.prw(&["state", "move", "pr", "orders#167", "hold", "--by", "you"]);
        assert_eq!(hold.code, 0, "{}", hold.err);
        conflict(&w, &mut remote);
        github(&w, &remote.head, &json!({"mergeable": "CONFLICTING"}), &[]);
        check(&w, T1);
        assert_eq!(pass(&w), None);
    }

    #[test]
    fn a_conflict_with_main_gets_one_short_pass_that_posts_one_comment_and_reads_no_head() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        conflict(&w, &mut remote);
        github(
            &w,
            &remote.head,
            &json!({"mergeable": "CONFLICTING"}),
            &["7001", "7002"],
        );

        // the check puts the pass in line and starts its session; the PR stays where it is
        check(&w, T0);
        assert_eq!(pass(&w).as_deref(), Some("running"));
        let start = session(&w, &["review", "conflict-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        assert!(start.out.contains("In conflict: a.txt"), "{}", start.out);
        assert!(start.out.contains("=== a.txt"), "{}", start.out);
        assert!(
            start.out.contains("the PR's line") && start.out.contains("main's line"),
            "{}",
            start.out
        );
        assert!(
            start.out.contains("<<<<<<<") && start.out.contains(">>>>>>>"),
            "{}",
            start.out
        );

        // the file must name a section for each conflicting file; a file without it posts nothing
        write_file(&start, "Nothing here.");
        let bad = session(&w, &["review", "conflict-end", "orders", "167"]);
        assert_eq!(bad.code, 1, "{}", bad.out);
        assert!(bad.err.contains("a.txt"), "{}", bad.err);
        assert!(posts(&w).is_empty());

        write_file(&start, "## a.txt\nPR: edits the line.\nmain: edits it too.\nSuggested resolution:\n```\nboth lines\n```\n");
        let end = session(&w, &["review", "conflict-end", "orders", "167"]);
        assert_eq!(end.code, 0, "{}", end.err);
        let sent = posts(&w);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(
            sent[0].contains("Conflicts with main") && sent[0].contains("## a.txt"),
            "{sent:?}"
        );
        assert!(deleted(&w).is_empty());

        // the session ends: the pass is over and marks no head read; the same conflict starts no other pass
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
        check(&w, T1);
        check(&w, T2);
        assert_eq!(posts(&w).len(), 1, "{:?}", posts(&w));
        assert_ne!(pass(&w).as_deref(), Some("running"));
        let head_read = w.s.prw(&["state", "list", "pr", "--json"]).json();
        assert!(
            !head_read.to_string().contains("\"reviewed\":true"),
            "{head_read}"
        );
    }

    #[test]
    fn the_conflict_comment_replaces_the_one_before_and_a_stopped_pass_posts_nothing() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        conflict(&w, &mut remote);
        github(
            &w,
            &remote.head,
            &json!({"mergeable": "CONFLICTING"}),
            &["7001", "7002"],
        );

        check(&w, T0);
        let start = session(&w, &["review", "conflict-start", "orders", "167"]);
        write_file(
            &start,
            "## a.txt\nPR: x\nmain: y\nSuggested resolution:\n```\nz\n```\n",
        );
        assert_eq!(
            session(&w, &["review", "conflict-end", "orders", "167"]).code,
            0
        );
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

        // a push to the PR is a new conflict: the second comment goes up, the first comes down
        git(&w.s, &remote.teammate, &["checkout", "-q", BRANCH]);
        std::fs::write(remote.teammate.join("a.txt"), "the PR's line again\n").unwrap();
        git(
            &w.s,
            &remote.teammate,
            &["commit", "-q", "-am", "PR edits a.txt again"],
        );
        git(
            &w.s,
            &remote.teammate,
            &["push", "-q", "-f", "origin", BRANCH],
        );
        remote.head = remote.branch_head(&w.s);
        github(
            &w,
            &remote.head,
            &json!({"mergeable": "CONFLICTING"}),
            &["7001", "7002"],
        );
        check(&w, T1);
        assert_eq!(pass(&w).as_deref(), Some("running"));
        let again = session(&w, &["review", "conflict-start", "orders", "167"]);
        write_file(
            &again,
            "## a.txt\nPR: x2\nmain: y2\nSuggested resolution:\n```\nz2\n```\n",
        );
        let end = session(&w, &["review", "conflict-end", "orders", "167"]);
        assert_eq!(end.code, 0, "{}", end.err);
        assert_eq!(posts(&w).len(), 2, "{:?}", posts(&w));
        let gone = deleted(&w);
        assert_eq!(gone.len(), 1, "{gone:?}");
        assert!(gone[0].contains("issues/comments/7001"), "{gone:?}");

        // the pass ends early: nothing more is posted
        // the pass is over: another end word has no pass to end
        let none = session(&w, &["review", "conflict-end", "orders", "167", "--none"]);
        assert_eq!(none.code, 1, "{}", none.out);
        assert_eq!(posts(&w).len(), 2);
    }

    /// Bob's PR with one failing required check, `test`, at GitHub's run 555.
    fn red() -> Value {
        json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true,
         "detailsUrl": "https://github.com/acme/orders/actions/runs/555/job/9", "completedAt": "2026-11-03T09:00:00Z"}]}}}}]}})
    }

    const VERDICT_FILE: &str = "## test\nVerdict: Flaky, not this PR: the build's cache expired. Fix: none, run it again.\n\n- What failed: `orders::t_cache`\n- Why: the cache key.\n";

    #[test]
    fn a_failing_required_check_gets_one_short_pass_that_posts_one_comment_and_reads_no_head() {
        let w = World::new(&config("", ""));
        let remote = remote(&w.s);
        github(&w, &remote.head, &red(), &["7001", "7002"]);

        check(&w, T0);
        assert_eq!(pass(&w).as_deref(), Some("running"));
        let start = session(&w, &["review", "checks-start", "orders", "167"]);
        assert_eq!(start.code, 0, "{}", start.err);
        assert!(start.out.contains("=== test"), "{}", start.out);
        assert!(
            start
                .out
                .contains("gh run view 555 -R acme/orders --log-failed"),
            "{}",
            start.out
        );

        // the file needs a section with a verdict for each check; one without posts nothing
        write_file(&start, "## test\nNo verdict line here.\n");
        let bad = session(&w, &["review", "checks-end", "orders", "167"]);
        assert_eq!(bad.code, 1, "{}", bad.out);
        assert!(bad.err.contains("Verdict"), "{}", bad.err);
        assert!(posts(&w).is_empty());

        write_file(&start, VERDICT_FILE);
        let end = session(&w, &["review", "checks-end", "orders", "167"]);
        assert_eq!(end.code, 0, "{}", end.err);
        let sent = posts(&w);
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("Failing checks at"), "{sent:?}");
        assert!(
            sent[0].contains("<b>test</b> (required)") && sent[0].contains("Flaky, not this PR"),
            "{sent:?}"
        );
        assert!(sent[0].contains("orders::t_cache"), "{sent:?}");

        // the same failure at the same head starts no other pass
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
        check(&w, T1);
        check(&w, T2);
        assert_eq!(posts(&w).len(), 1, "{:?}", posts(&w));
        assert_ne!(pass(&w).as_deref(), Some("running"));
    }

    #[test]
    fn a_red_stale_main_alone_gets_no_failing_check_pass() {
        let w = World::new(&config("", ""));
        let remote = remote(&w.s);
        let stale = json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE", "isRequired": true,
         "description": "main moved, update this branch", "createdAt": "2026-11-03T09:00:00Z"}]}}}}]}});
        github(&w, &remote.head, &stale, &[]);
        check(&w, T0);
        check(&w, T1);
        assert_eq!(pass(&w), None);
        assert!(posts(&w).is_empty(), "{:?}", posts(&w));
    }

    #[test]
    fn the_failing_check_comment_replaces_the_one_before_and_a_stopped_pass_posts_nothing() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        github(&w, &remote.head, &red(), &["7001", "7002"]);
        check(&w, T0);
        let start = session(&w, &["review", "checks-start", "orders", "167"]);
        write_file(&start, VERDICT_FILE);
        assert_eq!(
            session(&w, &["review", "checks-end", "orders", "167"]).code,
            0
        );
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

        // a push, still red: the second comment goes up, the first comes down
        remote.head = remote.teammate_pushes(&w.s);
        github(&w, &remote.head, &red(), &["7001", "7002"]);
        check(&w, T1);
        assert_eq!(pass(&w).as_deref(), Some("running"));
        let again = session(&w, &["review", "checks-start", "orders", "167"]);
        write_file(&again, VERDICT_FILE);
        let end = session(&w, &["review", "checks-end", "orders", "167"]);
        assert_eq!(end.code, 0, "{}", end.err);
        assert_eq!(posts(&w).len(), 2, "{:?}", posts(&w));
        let gone = deleted(&w);
        assert_eq!(gone.len(), 1, "{gone:?}");
        assert!(gone[0].contains("issues/comments/7001"), "{gone:?}");

        // the pass is over: another end word has no pass to end
        let none = session(&w, &["review", "checks-end", "orders", "167", "--none"]);
        assert_eq!(none.code, 1, "{}", none.out);
        assert_eq!(posts(&w).len(), 2);
    }

    /// Bob's PR with its one required check `test` at `conclusion` ("SUCCESS", or "" while it runs).
    fn checks_at(conclusion: &str) -> Value {
        let status = if conclusion.is_empty() {
            "IN_PROGRESS"
        } else {
            "COMPLETED"
        };
        json!({"commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "CheckRun", "name": "test", "status": status, "conclusion": conclusion, "isRequired": true,
         "detailsUrl": "https://github.com/acme/orders/actions/runs/555/job/9", "completedAt": "2026-11-03T09:00:00Z"}]}}}}]}})
    }

    /// The failing-check pass has run on a red PR 167 and left comment 7001; its session is over.
    fn red_pass_left_a_comment(w: &World, remote: &Remote) {
        github(w, &remote.head, &red(), &["7001", "7002"]);
        check(w, T0);
        let start = session(w, &["review", "checks-start", "orders", "167"]);
        write_file(&start, VERDICT_FILE);
        assert_eq!(
            session(w, &["review", "checks-end", "orders", "167"]).code,
            0
        );
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");
        assert!(deleted(w).is_empty());
    }

    fn comment_down(w: &World, verb: &str) -> usize {
        w.s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("issues/comments/7001") && call.contains(verb))
            .count()
    }

    #[test]
    fn the_conflict_comment_goes_once_the_conflict_is_gone_and_stays_while_it_holds() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        conflict(&w, &mut remote);
        github(
            &w,
            &remote.head,
            &json!({"mergeable": "CONFLICTING"}),
            &["7001", "7002"],
        );
        check(&w, T0);
        let start = session(&w, &["review", "conflict-start", "orders", "167"]);
        write_file(
            &start,
            "## a.txt\nPR: x\nmain: y\nSuggested resolution:\n```\nz\n```\n",
        );
        assert_eq!(
            session(&w, &["review", "conflict-end", "orders", "167"]).code,
            0
        );
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

        check(&w, T1);
        assert!(deleted(&w).is_empty(), "{:?}", deleted(&w));

        github(&w, &remote.head, &json!({"mergeable": "MERGEABLE"}), &[]);
        check(&w, T2);
        let gone = deleted(&w);
        assert_eq!(gone.len(), 1, "{gone:?}");
        assert!(gone[0].contains("issues/comments/7001"), "{gone:?}");
    }

    #[test]
    fn the_failing_checks_comment_goes_once_the_checks_are_green_and_stays_while_one_fails_or_runs()
    {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        red_pass_left_a_comment(&w, &remote);

        // a new head: the check runs, then it fails again: the comment stays
        remote.head = remote.teammate_pushes(&w.s);
        github(&w, &remote.head, &checks_at(""), &[]);
        check(&w, T1);
        github(&w, &remote.head, &red(), &[]);
        check(&w, T2);
        assert!(deleted(&w).is_empty(), "{:?}", deleted(&w));

        github(&w, &remote.head, &checks_at("SUCCESS"), &[]);
        check(&w, T3);
        assert_eq!(comment_down(&w, "-X DELETE"), 1, "{:?}", w.s.gh_calls());
    }

    #[test]
    fn a_refused_delete_edits_the_comment_to_the_out_of_date_line() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        red_pass_left_a_comment(&w, &remote);
        remote.head = remote.teammate_pushes(&w.s);
        let refused = json!({"args": ["api", "repos/acme/orders/issues/comments/7001"], "has": ["DELETE"],
            "stdout": "", "stderr": "HTTP 403 Forbidden", "code": 1});
        github_with(&w, &remote.head, &checks_at("SUCCESS"), &[], vec![refused]);
        check(&w, T1);
        let edits: Vec<String> =
            w.s.gh_calls()
                .iter()
                .map(|call| call.join(" "))
                .filter(|call| call.contains("PATCH"))
                .collect();
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert!(
            edits[0].contains("Out of date: the checks pass at")
                && edits[0].contains("pr-watch:out-of-date"),
            "{edits:?}"
        );
        assert_eq!(
            w.s.prw(&["errors", "--json"]).json()["errors"]
                .as_array()
                .map_or(0, Vec::len),
            0
        );

        // it is not looked at again
        check(&w, T2);
        assert_eq!(comment_down(&w, "PATCH"), 1);
    }

    #[test]
    fn a_refused_delete_and_a_refused_edit_make_one_errors_record_not_one_per_check() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        red_pass_left_a_comment(&w, &remote);
        remote.head = remote.teammate_pushes(&w.s);
        let refuse = |verb: &str| {
            json!({"args": ["api", "repos/acme/orders/issues/comments/7001"], "has": [verb],
            "stdout": "", "stderr": "HTTP 403 Forbidden", "code": 1})
        };
        github_with(
            &w,
            &remote.head,
            &checks_at("SUCCESS"),
            &[],
            vec![refuse("DELETE"), refuse("PATCH")],
        );
        check(&w, T1);
        github_with(
            &w,
            &remote.head,
            &checks_at("SUCCESS"),
            &[],
            vec![refuse("DELETE"), refuse("PATCH")],
        );
        check(&w, T2);
        let listed = w.s.prw(&["errors", "--json"]).json();
        let records = listed["errors"].as_array().expect("the records");
        assert_eq!(records.len(), 1, "{listed}");
        let text = records[0].to_string();
        assert!(
            text.contains("403") && text.contains("issuecomment-7001") && text.contains("orders"),
            "{text}"
        );
    }

    #[test]
    fn a_switch_off_or_a_not_reviewed_author_gets_no_short_pass() {
        // (the config, what GitHub says of the PR): none of them starts a pass
        let cases = [
            (
                r#""suggest_conflicts": {"on": false},"#,
                json!({"mergeable": "CONFLICTING"}),
            ),
            (
                r#""rules": [{"author": "bob", "suggest_conflicts": false}],"#,
                json!({"mergeable": "CONFLICTING"}),
            ),
            (
                r#""rules": [{"author": "bob", "review_level": "none"}],"#,
                json!({"mergeable": "CONFLICTING"}),
            ),
            (r#""investigate_checks": {"on": false},"#, red()),
            (
                r#""rules": [{"author": "bob", "review_level": "none"}],"#,
                red(),
            ),
        ];
        for (top, extra) in cases {
            let w = World::new(&config(top, ""));
            let mut remote = remote(&w.s);
            conflict(&w, &mut remote);
            github(&w, &remote.head, &extra, &[]);
            check(&w, T0);
            assert_eq!(pass(&w), None, "{top} {extra}");
        }
    }

    #[test]
    fn a_short_pass_counts_toward_the_days_limit_and_waits_when_it_is_used() {
        let w = World::new(&config("", r#", "max_per_day": 1"#));
        let mut remote = remote(&w.s);
        conflict(&w, &mut remote);
        github(
            &w,
            &remote.head,
            &json!({"mergeable": "CONFLICTING"}),
            &["7001"],
        );
        check(&w, T0);
        assert_eq!(
            pass(&w).as_deref(),
            Some("running"),
            "the first pass of the day starts"
        );
        let start = session(&w, &["review", "conflict-start", "orders", "167"]);
        write_file(
            &start,
            "## a.txt\nPR: x\nmain: y\nSuggested resolution:\n```\nz\n```\n",
        );
        assert_eq!(
            session(&w, &["review", "conflict-end", "orders", "167"]).code,
            0
        );
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(common::wait(|| w.sessions().is_empty()), "the host ended");

        // a new push, still in conflict: its pass waits in line, the limit of one a day is used
        git(&w.s, &remote.teammate, &["checkout", "-q", BRANCH]);
        std::fs::write(remote.teammate.join("a.txt"), "the PR's line again\n").unwrap();
        git(&w.s, &remote.teammate, &["commit", "-q", "-am", "again"]);
        git(
            &w.s,
            &remote.teammate,
            &["push", "-q", "-f", "origin", BRANCH],
        );
        remote.head = remote.branch_head(&w.s);
        github(
            &w,
            &remote.head,
            &json!({"mergeable": "CONFLICTING"}),
            &["7001"],
        );
        check(&w, T1);
        assert_eq!(pass(&w).as_deref(), Some("queued"));
        let (waiting, _) = card(&w, T1);
        assert_eq!(waiting["queued"]["conflict"], true, "{waiting}");
        assert_eq!(waiting["queued"].get("checks"), None, "{waiting}");
    }

    /// The card of orders#167 in /api/status at `now`, and the status's `background` part.
    fn card(w: &World, now: &str) -> (Value, Value) {
        let (args, log) = (w.log("card-args"), w.log("card"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        let server = Server::start(&w.s, &env);
        let said = server.api("GET", "/api/status", &json!({}));
        assert_eq!(said.code, 200, "{}", said.body);
        let state = said.json();
        let card = state["repos"][0]["prs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == 167)
            .cloned()
            .expect("the card of 167");
        (card, state["background"].clone())
    }

    /// A short pass shows as itself while it works and ends at its end word, also with `--none`: its pass is Ended, the card
    /// leaves Reviewing now, and the same cause starts nothing again.
    fn ends_at_its_word(w: &World, (kind, start, end): (&str, &[&str], &[&str]), file: &str) {
        check(w, T0);
        assert_eq!(pass(w).as_deref(), Some("running"));
        let (working, _) = card(w, T0);
        assert_eq!(working["background"]["phase"], "reviewing", "{working}");
        assert_eq!(working["background"][kind], true, "{working}");

        let started = session(w, start);
        assert_eq!(started.code, 0, "{}", started.err);
        if !file.is_empty() {
            write_file(&started, file);
        }
        let ended = session(w, end);
        assert_eq!(ended.code, 0, "{}", ended.err);
        // the session is open and not idle, yet the pass is over
        assert_eq!(w.sessions().len(), 1, "the session stays");
        assert_eq!(pass(w).as_deref(), Some("ended"));
        let (after, background) = card(w, T0);
        assert_eq!(after["background"], Value::Null, "{after}");
        assert_eq!(background["running"], json!([]), "{background}");
        check(w, T1);
        check(w, T2);
        assert_ne!(pass(w).as_deref(), Some("running"));
    }

    #[test]
    fn a_failing_check_pass_shows_as_itself_and_ends_at_its_end_word() {
        let w = World::new(&config("", ""));
        let remote = remote(&w.s);
        github(&w, &remote.head, &red(), &["7001", "7002"]);
        let words = (
            "checks",
            &["review", "checks-start", "orders", "167"][..],
            &["review", "checks-end", "orders", "167"][..],
        );
        ends_at_its_word(&w, words, VERDICT_FILE);
        assert_eq!(posts(&w).len(), 1);
    }

    #[test]
    fn a_failing_check_pass_ends_at_none_too() {
        let w = World::new(&config("", ""));
        let remote = remote(&w.s);
        github(&w, &remote.head, &red(), &["7001", "7002"]);
        let words = (
            "checks",
            &["review", "checks-start", "orders", "167"][..],
            &["review", "checks-end", "orders", "167", "--none"][..],
        );
        ends_at_its_word(&w, words, "");
        assert!(posts(&w).is_empty());
    }

    const CONFLICT_FILE: &str = "## a.txt\nPR: x\nmain: y\nSuggested resolution:\n```\nz\n```\n";

    #[test]
    fn a_conflict_pass_shows_as_itself_and_ends_at_its_end_word() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        conflict(&w, &mut remote);
        github(
            &w,
            &remote.head,
            &json!({"mergeable": "CONFLICTING"}),
            &["7001"],
        );
        let words = (
            "conflict",
            &["review", "conflict-start", "orders", "167"][..],
            &["review", "conflict-end", "orders", "167"][..],
        );
        ends_at_its_word(&w, words, CONFLICT_FILE);
        assert_eq!(posts(&w).len(), 1);
    }

    #[test]
    fn a_conflict_pass_ends_at_none_too() {
        let w = World::new(&config("", ""));
        let mut remote = remote(&w.s);
        conflict(&w, &mut remote);
        github(
            &w,
            &remote.head,
            &json!({"mergeable": "CONFLICTING"}),
            &["7001"],
        );
        let words = (
            "conflict",
            &["review", "conflict-start", "orders", "167"][..],
            &["review", "conflict-end", "orders", "167", "--none"][..],
        );
        ends_at_its_word(&w, words, "");
        assert!(posts(&w).is_empty());
    }
}

mod debate_review {
    //! A finding the review has not settled is open work on the card and holds the merge, whatever the fix session said
    //! (orders#180 f3, 2026-11-06: Debating, yet the card said "Ready to merge · all clear"). `prw` runs as a program with
    //! the fake gh and the fake claude.
    use crate::common;

    use crate::common::fixworld::{at, item_state, mine_github_with, my_card, thread, told_on, B};
    use common::World;
    use serde_json::Value;

    /// PR 167 with one finding f1 of the private review, only a teammate's comment on GitHub, and the review having read the head.
    fn reviewed_with_finding() -> World {
        let w = told_on(|w| mine_github_with(w, vec![thread("t-1", "ann", "why?")]));
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO serve (name, value) VALUES ('note:privreviewed:orders#167', 'h167')",
            [],
        )
        .unwrap();
        w
    }

    fn ready_points(card: &Value, point: u64) -> Vec<Value> {
        card["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["point"] == point)
            .cloned()
            .collect()
    }

    #[test]
    fn a_finding_the_fix_session_answered_is_a_missing_point_of_the_card() {
        let w = reviewed_with_finding();
        assert_eq!(
            at(
                &w,
                B,
                &[
                    "settled",
                    "orders",
                    "167",
                    "f1",
                    "no-change",
                    "No change needed"
                ]
            )
            .code,
            0
        );
        assert_eq!(item_state(&w, "f1"), "debating");
        let card = my_card(&w, B);
        let found = ready_points(&card, 1);
        assert_eq!(found.len(), 1, "{card:#}");
        assert_eq!(found[0]["kind"], "findings");
        assert_eq!(found[0]["n"], 1);
        assert_eq!(card["ready"]["line"]["state"], "not", "{card:#}");
        assert_eq!(card["ready"]["ready"], false);
    }

    #[test]
    fn an_open_finding_is_a_missing_point_and_a_finding_for_you_is_the_seventh() {
        let w = reviewed_with_finding();
        let card = my_card(&w, B);
        assert_eq!(ready_points(&card, 1).len(), 1, "open: {card:#}");
        for round in 1..=4 {
            let said = format!("round {round}");
            assert_eq!(
                at(
                    &w,
                    B,
                    &["settled", "orders", "167", "f1", "no-change", &said]
                )
                .code,
                0
            );
        }
        assert_eq!(item_state(&w, "f1"), "your_call");
        let card = my_card(&w, B);
        assert!(ready_points(&card, 1).is_empty(), "{card:#}");
        let call = ready_points(&card, 7);
        assert_eq!(call.len(), 1, "{card:#}");
        assert_eq!(call[0]["kind"], "calls");
    }
}

mod debate_unread {
    //! An answer of your session to a finding wakes the private review (orders#180 f3, 2026-11-06: Debating for 39 minutes
    //! with no review to answer it). End to end: `prw` runs as a program with real git on a temp remote, the fake gh and
    //! the fake claude; the clock is `PRW_NOW`.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::gitworld::{kept, remote, BRANCH, TITLE};
    use common::{tag_env, wait, World};
    use serde_json::{json, Value};
    use testkit::Run;

    const T0: &str = "2026-11-02T10:00:00Z";
    const T1: &str = "2026-11-02T10:01:00Z";
    const T2: &str = "2026-11-02T10:02:00Z";
    const T3: &str = "2026-11-02T10:03:00Z";
    const T4: &str = "2026-11-02T10:04:00Z";
    const T5: &str = "2026-11-02T10:05:00Z";
    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": true, "mine": {"on": true}, "quiet_minutes": 0, "at_once": {"prs": 1, "mine": 1}}}"#;
    fn review_id() -> &'static str {
        session_id(Kind::Review, "ORD-5", "orders", "167")
    }
    const F1: &str = "orders-167-f1";
    const ANSWER: &str = "No change needed: the head already has this";

    fn github(w: &World, head: &str) {
        let fields = json!({"headRefOid": head, "headRefName": BRANCH});
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(167, node(167, "me", TITLE, fields))]).to_string()),
        ]})
        .to_string(),
    );
    }

    fn prw(w: &World, now: &str, words: &[&str]) -> Run {
        *w.now.borrow_mut() = now.into();
        let (args, log) = (w.log("debate-args"), w.log("debate"));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("PRW_ZONE_OFFSET_MINUTES", "0"));
        w.run(&env, "", words)
    }

    fn ok(run: Run) -> String {
        assert_eq!(run.code, 0, "{}", run.err);
        run.out
    }

    fn session(w: &World, words: &[&str]) -> Run {
        w.run(&[("PR_WATCH_BACKGROUND", review_id())], "", words)
    }

    fn state(w: &World) -> String {
        kept(&w.s, "orders#167")["state"].as_str().unwrap().into()
    }

    fn item(w: &World, id: &str) -> String {
        let list = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["item"] == id)
            .map_or(String::new(), |row| row["state"].as_str().unwrap().into())
    }

    fn session_ends(w: &World) {
        w.s.prw(&["send", review_id(), "quit"]);
        assert!(wait(|| w.sessions().is_empty()), "the host ended");
    }

    /// The review of the head found one critical finding f1; the pass is over and the PR is in Fixing.
    fn found_one() -> (World, String) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote.head);
        ok(prw(&w, T0, &["check", "--once"]));
        ok(prw(&w, T1, &["check", "--once"]));
        assert!(
            wait(|| w.state_of(review_id()) == "working"),
            "the second look starts the review: {}",
            w.state_of(review_id())
        );
        let start = session(&w, &["review", "self-start", "orders", "167"]);
        let file = file_of(&start.out);
        let found = json!([{"file": "b.txt", "line": 1, "title": "The cap is 1200 months", "problem": "Other tests' orders are hit.",
        "fix": "", "severity": "critical"}]);
        let text = json!({"head": remote.head, "summary": "one", "findings": found, "fixed": []});
        std::fs::write(&file, text.to_string()).unwrap();
        ok(session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file],
        ));
        session_ends(&w);
        assert_eq!(state(&w), "fixing");
        common::auto_on(&w.s, "orders#167");
        (w, remote.head)
    }

    fn file_of(out: &str) -> String {
        out.lines()
            .find_map(|line| line.strip_prefix("findings file: "))
            .unwrap_or_else(|| panic!("no findings file: {out}"))
            .to_string()
    }

    #[test]
    fn the_answer_of_your_session_wakes_the_review_and_the_fix_session_is_not_told_the_finding_again(
    ) {
        let (w, head) = found_one();
        ok(prw(
            &w,
            T1,
            &["settled", "orders", "167", F1, "no-change", ANSWER],
        ));
        assert_eq!(item(&w, F1), "debating");
        ok(prw(&w, T2, &["check", "--once"]));
        assert_eq!(
            state(&w),
            "in_review",
            "the answer is for the review, not the fix session"
        );
        assert!(
            wait(|| w.state_of(review_id()) == "working"),
            "the review was started for it: {}",
            w.state_of(review_id())
        );
        assert!(
            w.sessions().iter().all(|one| one["id"] == review_id()),
            "no fix session: {:?}",
            w.sessions()
        );

        // its start lines name the finding with the answer and the word to settle it
        let start = ok(session(&w, &["review", "self-start", "orders", "167"]));
        let at = start
            .find("debating:")
            .unwrap_or_else(|| panic!("no debating lines: {start}"));
        let lines = &start[at..];
        assert!(lines.contains(F1) && lines.contains(ANSWER), "{lines}");
        assert!(lines.contains("prw review settle"), "{lines}");

        // the verdict settles it; the pass leaves it out, so its fix is in the head: done, nothing to fix, no second pass
        ok(session(
            &w,
            &[
                "review",
                "settle",
                "orders",
                "167",
                F1,
                "agreed",
                "rename it",
            ],
        ));
        assert_eq!(item(&w, F1), "agreed");
        let file = file_of(&start);
        let text = json!({"head": head, "summary": "agreed", "findings": [], "fixed": []});
        std::fs::write(&file, text.to_string()).unwrap();
        ok(session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file],
        ));
        assert_eq!(item(&w, F1), "done");
        assert_ne!(state(&w), "fixing", "nothing is left to fix");
        session_ends(&w);
        ok(prw(&w, T3, &["check", "--once"]));
        assert_ne!(state(&w), "fixing", "nothing is left to fix");
        assert!(
            w.sessions().iter().all(|one| one["id"] != review_id()),
            "{:?}",
            w.sessions()
        );
    }

    #[test]
    fn a_pass_that_ends_without_a_verdict_is_not_started_again_and_the_finding_still_holds_the_merge(
    ) {
        let (w, head) = found_one();
        ok(prw(
            &w,
            T1,
            &["settled", "orders", "167", F1, "no-change", ANSWER],
        ));
        ok(prw(&w, T2, &["check", "--once"]));
        assert!(
            wait(|| w.state_of(review_id()) == "working"),
            "the review was started for it: {}",
            w.state_of(review_id())
        );
        let start = ok(session(&w, &["review", "self-start", "orders", "167"]));
        let file = file_of(&start);
        let found: Value = json!([{"file": "b.txt", "line": 1, "title": "The cap is 1200 months", "problem": "Same.",
        "fix": "", "severity": "critical", "earlier": F1}]);
        let text = json!({"head": head, "summary": "no word", "findings": found, "fixed": []});
        std::fs::write(&file, text.to_string()).unwrap();
        ok(session(
            &w,
            &["review", "self-end", "orders", "167", "--file", &file],
        ));
        session_ends(&w);
        for now in [T3, T4, T5] {
            ok(prw(&w, now, &["check", "--once"]));
        }
        assert_eq!(item(&w, F1), "debating", "nobody settled it");
        assert!(w.sessions().is_empty(), "no pass again: {:?}", w.sessions());
        assert_ne!(state(&w), "merging");
    }
}

mod lock_by_hand {
    //! A review lock someone dismissed by hand, or whose review or PR is gone, comes off the record at the next
    //! sweep with no failure; a lock GitHub still shows active is dismissed once. `prw` runs as a program with the fake gh.
    use crate::common;

    use common::ghworld::{answer, no_threads};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";

    /// The world with `first` answered before the rest; the PR is `pr_state`.
    fn world(s: &Sandbox, first: Vec<Value>, pr_state: &str) {
        let mut answers = first;
        answers.extend([
            answer(
                &["api", &format!("{REVIEWS}/9001/dismissals")],
                &[],
                "{}".into(),
            ),
            answer(
                &["api", "repos/acme/orders/pulls/301"],
                &[],
                format!("{pr_state}\th301\tann\tmain\n"),
            ),
            answer(
                &["api", REVIEWS],
                &["event=REQUEST_CHANGES"],
                "9001\n".into(),
            ),
            answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "ACTIVE\n".into()),
            answer(
                &["api", "repos/acme/orders/issues/301/comments"],
                &[],
                "7001\n".into(),
            ),
            no_threads(),
        ]);
        s.world(&json!({"answers": answers}).to_string());
    }

    fn review_is(state: &str) -> Value {
        answer(
            &["api", &format!("{REVIEWS}/9001"), "--jq"],
            &[],
            format!("{state}\n"),
        )
    }

    fn review_gone() -> Value {
        json!({"args": ["api", &format!("{REVIEWS}/9001"), "--jq"], "stdout": "",
        "stderr": "gh: Not Found (HTTP 404)", "code": 1})
    }

    fn dismissals(s: &Sandbox) -> usize {
        s.gh_calls()
            .iter()
            .filter(|call| call.join(" ").contains("9001/dismissals"))
            .count()
    }

    fn errors(s: &Sandbox) -> usize {
        s.prw(&["errors", "--json"]).json()["errors"]
            .as_array()
            .unwrap()
            .len()
    }

    /// A pass starts, then the world is `first` and the PR is `pr_state` when it ends: the end's code.
    fn ended_with(first: Vec<Value>, pr_state: &str) -> (Sandbox, i32) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, vec![], "open");
        let started = s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1")],
            "",
            &["review", "start-pass", "orders", "301"],
        );
        assert_eq!(started.code, 0, "{}", started.err);
        world(&s, first, pr_state);
        let note = s.home().join("note.md");
        std::fs::write(&note, "Nothing outstanding.").unwrap();
        s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1")],
            "",
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        let end = s.prw_with(
            &[("PR_WATCH_BACKGROUND", "s1")],
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                note.to_str().unwrap(),
            ],
        );
        (s, end.code)
    }

    #[test]
    fn a_lock_already_dismissed_is_dropped_and_not_dismissed_again() {
        let (s, code) = ended_with(vec![review_is("DISMISSED")], "open");
        assert_eq!(code, 0);
        assert_eq!(dismissals(&s), 0);
        assert_eq!(errors(&s), 0);
    }

    #[test]
    fn a_lock_whose_review_is_gone_is_dropped() {
        let (s, code) = ended_with(vec![review_gone()], "open");
        assert_eq!(code, 0);
        assert_eq!(dismissals(&s), 0);
    }

    #[test]
    fn a_lock_on_a_merged_pr_is_dropped() {
        let (s, code) = ended_with(vec![], "closed");
        assert_eq!(code, 0);
        assert_eq!(dismissals(&s), 0);
    }

    #[test]
    fn a_lock_that_is_active_is_dismissed_once() {
        let (s, code) = ended_with(vec![], "open");
        assert_eq!(code, 0);
        // Under load `end-pass` answers before its posting program has dismissed: wait for it.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while dismissals(&s) == 0 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(dismissals(&s), 1);
    }
}

mod leftovers_locks {
    //! A reviewing lock a pass could not take off is tried again at each check, and while GitHub still refuses it is one
    //! error in Errors ("reviewing lock still on after one more try"), naming the PR; once it is off the error works
    //! again. `prw` runs as a program with the fake gh. The old file's tests: tests/test_locksleft.py.
    use crate::common;

    use common::ghworld::answer;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{Run, Sandbox};

    const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";

    fn world(s: &Sandbox, dismissal: Value) {
        s.world(
        &json!({"answers": [
            dismissal,
            answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/issues/301/comments"], &[], "7001\n".into()),
        ]})
        .to_string(),
    );
    }

    fn refusing() -> Value {
        json!({"args": ["api", &format!("{REVIEWS}/9001/dismissals")], "stdout": "",
        "stderr": "HTTP 502 bad gateway", "code": 1})
    }

    fn working() -> Value {
        answer(
            &["api", &format!("{REVIEWS}/9001/dismissals")],
            &[],
            "{}".into(),
        )
    }

    fn prw(s: &Sandbox, words: &[&str]) -> Run {
        s.prw_with(&[("PR_WATCH_BACKGROUND", "s1")], "", words)
    }

    fn open_errors(s: &Sandbox) -> Vec<Value> {
        s.prw(&["errors", "--json"]).json()["errors"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn dismissals(s: &Sandbox) -> usize {
        s.gh_calls()
            .iter()
            .filter(|call| call.join(" ").contains("9001/dismissals"))
            .count()
    }

    #[test]
    fn a_lock_left_on_is_tried_again_at_each_check_and_is_one_error_until_it_is_off() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s, working());
        let started = prw(&s, &["review", "start-pass", "orders", "301"]);
        assert_eq!(started.code, 0, "{}", started.err);

        // the pass ends while GitHub refuses the dismissal: the pass did not end, the lock stays
        world(&s, refusing());
        let note = s.home().join("note.md");
        std::fs::write(&note, "Nothing outstanding.").unwrap();
        prw(
            &s,
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        let end = prw(
            &s,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "comment",
                "--note",
                note.to_str().unwrap(),
            ],
        );
        assert_eq!(end.code, 1, "{} {}", end.out, end.err);
        // the claim stays with s1 after a failed end; s1 gives it up and GitHub still refuses, so the lock stays
        assert_eq!(prw(&s, &["review", "release", "orders", "301"]).code, 1);
        assert!(
            open_errors(&s).is_empty(),
            "nothing in Errors before the one more try"
        );

        // the next check tries once more, GitHub still refuses: one error, naming the PR, with the link
        prw(&s, &["review", "tidy"]);
        let errors = open_errors(&s);
        assert_eq!(errors.len(), 1, "{errors:?}");
        let message = errors[0]["message"].as_str().unwrap();
        assert!(
            message.contains("orders PR 301")
                && message.contains("reviewing lock still on after one more try"),
            "{message}"
        );
        assert_eq!(errors[0]["severity"], "critical");
        assert_eq!(errors[0]["repo"], "orders");
        assert_eq!(errors[0]["pr"], 301);

        // and again: still the one error
        prw(&s, &["review", "tidy"]);
        assert_eq!(open_errors(&s).len(), 1);

        // GitHub is back: the lock comes off and the error works again
        world(&s, working());
        let before = dismissals(&s);
        prw(&s, &["review", "tidy"]);
        assert_eq!(dismissals(&s), before + 1);
        assert!(open_errors(&s).is_empty(), "{:?}", open_errors(&s));
        prw(&s, &["review", "tidy"]);
        assert_eq!(dismissals(&s), before + 1, "nothing left to try");
    }
}

mod act_review_post {
    //! The act of a review or comment post, on its own: `prw` run as a program with the fake gh logging every call. Where a
    //! PR's rule says Comments only (also when no rule answers) a full pass posts its comments and the closing note, and
    //! GitHub sees no approval and, once the lock is dismissed, no change request; end-pass refuses an approval or a
    //! change request there and posts nothing. With Full review and Approve by itself off, no approval is posted until you
    //! press Approve, and then once, at the head the pass offered. With it on for everyone, as Settings saves it
    //! (`{"on": true}`), a clear pass approves once at the head; a rule's or a repo's own plain true or false wins over
    //! it. Each comment is posted once with its one footer.
    use crate::common;
    use prw_core::statedir::StateDir;

    use common::ghworld::{answer, no_threads};
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{Run, Sandbox};

    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
    const COMMENTS_ONLY: &str =
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const FULL_MANUAL: &str = r#"{"me": "me", "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    // Settings saves Approve by itself for everyone as an object, {"on": true}.
    // A rule's and a repo's own switch is a plain true or false.
    const FULL_AUTO: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": true},
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const FULL_SAVED_OFF: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": false},
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const RULE_OFF_OVER_ON: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": true},
    "rules": [{"repo": "orders", "auto_approve": false}],
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const RULE_ON_OVER_OFF: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": false},
    "rules": [{"repo": "orders", "auto_approve": true}],
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const REPO_OFF_OVER_ON: &str = r#"{"me": "me", "review_level": "full", "auto_approve": {"on": true},
    "repos": [{"repo": "acme/orders", "name": "orders", "auto_approve": false}]}"#;

    fn world(s: &Sandbox) {
        world_with(s, no_threads());
    }

    /// The PR's review threads as GitHub answers them, `bodies` each opened by `me`.
    fn threads_of_me(bodies: &[&str]) -> Value {
        let nodes: Vec<Value> = bodies
        .iter()
        .enumerate()
        .map(|(n, body)| {
            json!({"id": format!("t{n}"), "isResolved": false, "isOutdated": false, "path": "src/a.rs",
                "line": 4, "comments": {"nodes": [{"author": {"login": "me"}, "body": body}]}})
        })
        .collect();
        answer(
            &["api", "graphql"],
            &["reviewThreads(first: 100)"],
            json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": nodes}}}}})
                .to_string(),
        )
    }

    fn world_with(s: &Sandbox, threads: Value) {
        world_on(s, threads, "main\tmain");
    }

    /// The PR goes into `bases`: its base branch and the repo's default branch, tab apart.
    fn world_on(s: &Sandbox, threads: Value, bases: &str) {
        s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls/301"], &[], format!("open\th301\tann\t{bases}\n")),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=COMMENT"], "9002\n".into()),
            answer(&["api", REVIEWS], &["event=APPROVE"], "9003\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
            answer(&["api", "repos/acme/orders/issues/301/comments"], &[], "7001\n".into()),
            threads,
        ]})
        .to_string(),
    );
    }

    fn prw(s: &Sandbox, words: &[&str]) -> Run {
        s.prw_with(&[("PR_WATCH_BACKGROUND", "s1")], "", words)
    }

    fn posts(s: &Sandbox) -> Vec<String> {
        s.gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .filter(|call| call.contains("event=") || call.contains("issues/301/comments"))
            .collect()
    }

    fn count(list: &[String], text: &str) -> usize {
        list.iter().filter(|call| call.contains(text)).count()
    }

    fn refused(run: &Run) {
        assert_eq!(
            (run.code, run.err.lines().count()),
            (1, 1),
            "{} {}",
            run.out,
            run.err
        );
    }

    fn started(s: &Sandbox) {
        let run = prw(s, &["review", "start-pass", "orders", "301"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    /// The pass records a limit, then ends: an empty plan cannot end.
    fn end(s: &Sandbox, verdict: &str) -> Run {
        prw(
            s,
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        end_as_is(s, verdict)
    }

    fn end_as_is(s: &Sandbox, verdict: &str) -> Run {
        let note = s.home().join("note.md");
        std::fs::write(&note, "Nothing outstanding.").unwrap();
        prw(
            s,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                verdict,
                "--note",
                note.to_str().unwrap(),
            ],
        )
    }

    #[test]
    fn a_pass_that_recorded_nothing_it_checked_cannot_end_and_posts_nothing() {
        let s = Sandbox::new(PRW);
        s.config(COMMENTS_ONLY);
        world(&s);
        started(&s);
        let run = end_as_is(&s, "comment");
        refused(&run);
        assert!(
            run.err.contains("record what this pass checked first"),
            "{}",
            run.err
        );
        // only the lock is up: no verdict, no note, no dismissal
        let calls = posts(&s);
        assert!(
            !calls
                .iter()
                .any(|c| c.contains("event=COMMENT") || c.contains("dismissals")),
            "{calls:?}"
        );
        // the claim is still held: recording and ending again works
        assert_eq!(end(&s, "comment").code, 0);
    }

    #[test]
    fn a_pass_with_one_answered_question_ends() {
        let s = Sandbox::new(PRW);
        s.config(COMMENTS_ONLY);
        world(&s);
        started(&s);
        for words in [
            vec![
                "review",
                "ask",
                "orders",
                "301",
                "the change",
                "Is it safe?",
            ],
            vec![
                "review",
                "answer",
                "orders",
                "301",
                "1",
                "yes",
                "tests cover it",
            ],
        ] {
            assert_eq!(prw(&s, &words).code, 0);
        }
        assert_eq!(end_as_is(&s, "comment").code, 0);
    }

    #[test]
    fn a_pass_with_only_a_limit_ends() {
        let s = Sandbox::new(PRW);
        s.config(COMMENTS_ONLY);
        world(&s);
        started(&s);
        assert_eq!(end(&s, "comment").code, 0);
    }

    fn findings(s: &Sandbox) -> Run {
        let file = s.home().join("findings.json");
        let review = json!({"body": "", "comments": [
            {"path": "src/a.rs", "line": 4, "body": "Rename this."},
            {"path": "src/b.rs", "line": 9, "body": "Drop this."},
        ]});
        std::fs::write(&file, review.to_string()).unwrap();
        prw(
            s,
            &["review", "post", "orders", "301", file.to_str().unwrap()],
        )
    }

    #[test]
    fn comments_only_posts_comments_and_a_note_and_never_an_approval_or_a_change_request_after_the_lock(
    ) {
        // the default: no rule answers, so Comments only
        let s = Sandbox::new(PRW);
        s.config(COMMENTS_ONLY);
        world(&s);
        started(&s);
        assert_eq!(findings(&s).code, 0);

        // an approval or a change request is refused, one line, and nothing more is posted
        let before = posts(&s);
        refused(&end(&s, "approve"));
        refused(&end(&s, "request"));
        assert_eq!(posts(&s), before, "a refused end posts nothing");

        let done = end(&s, "comment");
        assert_eq!(done.code, 0, "{}", done.err);
        let all = posts(&s);
        assert_eq!(count(&all, "event=APPROVE"), 0, "{all:?}");
        assert_eq!(
            count(&all, "event=REQUEST_CHANGES"),
            1,
            "only the lock: {all:?}"
        );
        assert_eq!(
            count(&all, "event=DISMISS"),
            1,
            "the lock is dismissed: {all:?}"
        );
        let lock_at = all
            .iter()
            .position(|call| call.contains("event=REQUEST_CHANGES"))
            .unwrap();
        let dismiss_at = all
            .iter()
            .position(|call| call.contains("event=DISMISS"))
            .unwrap();
        assert!(lock_at < dismiss_at, "{all:?}");
        // the findings and the comment review that carries the triage: each once, each with its one footer
        assert_eq!(count(&all, "event=COMMENT"), 2, "{all:?}");
        assert_eq!(
            count(&all, "issues/301/comments"),
            0,
            "no separate note: {all:?}"
        );
        let findings_review = all
            .iter()
            .find(|call| call.contains("Rename this."))
            .unwrap();
        assert_eq!(
            findings_review.matches("🤖 Written by AI.").count(),
            2,
            "one footer on each comment"
        );
        let note = all
            .iter()
            .find(|call| call.contains("**Triage: head"))
            .unwrap();
        assert_eq!(note.matches("🤖 Written by AI.").count(), 1, "{note}");
    }

    #[test]
    fn an_inline_comment_goes_up_without_a_side_field_so_an_enterprise_schema_accepts_it() {
        let s = Sandbox::new(PRW);
        s.config(COMMENTS_ONLY);
        world(&s);
        started(&s);
        assert_eq!(findings(&s).code, 0);
        let review = posts(&s)
            .into_iter()
            .find(|call| call.contains("Rename this."))
            .unwrap();
        assert!(review.contains("comments[0][line]=4"), "{review}");
        assert!(!review.contains("side"), "{review}");
    }

    #[test]
    fn a_full_review_that_ends_with_request_posts_no_review_and_dismisses_its_lock() {
        let s = Sandbox::new(PRW);
        s.config(FULL_MANUAL);
        world(&s);
        started(&s);
        let done = end(&s, "request");
        assert_eq!(done.code, 0, "{}", done.err);
        let all = posts(&s);
        assert_eq!(
            count(&all, "event=REQUEST_CHANGES"),
            1,
            "only the lock: {all:?}"
        );
        assert_eq!(count(&all, "event=DISMISS"), 1, "{all:?}");
        assert_eq!(count(&all, "event=APPROVE"), 0, "{all:?}");
        assert_eq!(count(&all, "event=COMMENT"), 0, "{all:?}");
        assert_eq!(count(&all, "issues/301/comments"), 1, "the note: {all:?}");
    }

    #[test]
    fn full_review_with_approve_by_itself_off_posts_no_approval_until_you_press_approve_and_then_once(
    ) {
        let s = Sandbox::new(PRW);
        s.config(FULL_MANUAL);
        world(&s);
        started(&s);
        refused(&end(&s, "approve"));
        let done = end(&s, "comment");
        assert_eq!(done.code, 0, "{}", done.err);
        assert_eq!(count(&posts(&s), "event=APPROVE"), 0, "{:?}", posts(&s));

        let server = Server::start(&s, &[]);
        let press = |head: &str| -> Value {
            let reply = server.api(
                "POST",
                "/api/approve",
                &json!({"repo": "orders", "pr": 301, "head": head}),
            );
            reply.json()
        };
        assert_eq!(press("h999")["ok"], false, "not the head the pass offered");
        assert_eq!(count(&posts(&s), "event=APPROVE"), 0);
        assert_eq!(press("h301")["ok"], true);
        assert_eq!(press("h301")["ok"], false, "once");
        server.stop();
        let all = posts(&s);
        assert_eq!(count(&all, "event=APPROVE"), 1, "{all:?}");
        assert!(
            all.iter()
                .any(|call| call.contains("event=APPROVE") && call.contains("commit_id=h301")),
            "{all:?}"
        );
    }

    /// A clear full pass ends with `verdict` and a note `text`, under FULL_AUTO: that run, and how many approvals GitHub got.
    fn end_with_note(verdict: &str, text: &str) -> (Run, usize) {
        let (run, all) = end_over(verdict, text, no_threads());
        (run, count(&all, "event=APPROVE"))
    }

    /// The same pass over the PR's `threads`: that run, and every post GitHub got.
    fn end_over(verdict: &str, text: &str, threads: Value) -> (Run, Vec<String>) {
        let s = Sandbox::new(PRW);
        s.config(FULL_AUTO);
        world_with(&s, threads);
        started(&s);
        prw(
            &s,
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        let note = s.home().join("note.md");
        std::fs::write(&note, text).unwrap();
        let run = prw(
            &s,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                verdict,
                "--note",
                note.to_str().unwrap(),
            ],
        );
        (run, posts(&s))
    }

    /// Review threads as GitHub answers them: `(id, author, resolved by, anchor number)` each.
    fn threads_json(nodes: &[(&str, &str, Option<&str>, u32)]) -> Value {
        let nodes: Vec<Value> = nodes
            .iter()
            .map(|(id, by, resolved, n)| {
                json!({"id": id, "isResolved": resolved.is_some(), "resolvedBy": resolved.map(|r| json!({"login": r})),
                    "isOutdated": false, "path": "src/a.rs", "line": 4,
                    "comments": {"nodes": [{"author": {"login": by}, "body": "Rename it.",
                        "url": format!("https://github.example/acme/orders/pull/301#discussion_r{n}")}]}})
            })
            .collect();
        answer(
            &["api", "graphql"],
            &["reviewThreads(first: 100)"],
            json!({"data": {"repository": {"pullRequest": {"reviewThreads": {"nodes": nodes}}}}})
                .to_string(),
        )
    }

    #[test]
    fn a_note_with_still_open_and_a_resolved_thread_gets_the_head_line_and_no_resolve_ask() {
        let threads = threads_json(&[
            ("t1", "me", Some("ann"), 10),
            ("t2", "roman", Some("ann"), 11),
        ]);
        let note = "**Still open:**\n- Re-run the `OrderIT` job: a flake.\n- [roman's thread](https://github.example/acme/orders/pull/301#discussion_r11) is fixed in the code. roman resolves it.";
        let (run, all) = end_over("comment", note, threads);
        assert_eq!(run.code, 0, "{} {}", run.out, run.err);
        let body = all
            .iter()
            .find(|call| call.contains("event=COMMENT"))
            .expect("a COMMENT review");
        assert!(body.contains("**Triage: head `h301`.**"), "{body}");
        assert!(!body.contains("Nothing outstanding."), "{body}");
        assert!(!body.contains("resolves it"), "{body}");
        assert!(body.contains("Re-run"), "{body}");
    }

    #[test]
    fn a_head_whose_only_line_links_a_resolved_thread_leaves_with_it() {
        let threads = threads_json(&[("t2", "roman", Some("ann"), 11)]);
        let note = "**Still open:**\n- [roman's thread](https://github.example/acme/orders/pull/301#discussion_r11) is fixed. roman resolves it.";
        let (run, all) = end_over("comment", note, threads);
        assert_eq!(run.code, 0, "{} {}", run.out, run.err);
        let body = all
            .iter()
            .find(|call| call.contains("event=COMMENT"))
            .expect("a COMMENT review");
        assert!(body.contains("Nothing outstanding."), "{body}");
        assert!(!body.contains("Still open"), "{body}");
    }

    #[test]
    fn an_approval_is_not_held_by_a_head_whose_only_line_links_a_resolved_thread() {
        let threads = threads_json(&[("t2", "roman", Some("ann"), 11)]);
        let note = "**Still open:**\n- [roman's thread](https://github.example/acme/orders/pull/301#discussion_r11) is fixed. roman resolves it.";
        let (run, all) = end_over("approve", note, threads);
        assert_eq!(run.code, 0, "{} {}", run.out, run.err);
        assert!(all.iter().any(|call| call.contains("APPROVE")), "{all:?}");
    }

    #[test]
    fn a_note_naming_another_reviewers_open_thread_gets_the_head_line_alone() {
        let threads = threads_json(&[("t3", "bo", None, 12)]);
        let note = "**Other reviewers**\n- [bo asks](https://github.example/acme/orders/pull/301#discussion_r12) enum or plain String";
        let (run, all) = end_over("comment", note, threads);
        assert_eq!(run.code, 0, "{} {}", run.out, run.err);
        let body = all
            .iter()
            .find(|call| call.contains("event=COMMENT"))
            .expect("a COMMENT review");
        assert!(!body.contains("Nothing outstanding."), "{body}");
        assert!(body.contains("enum or plain String"), "{body}");
    }

    // Green before the change too: it is the pair of the test below, which holds the approval.
    #[test]
    fn a_note_whose_only_ask_is_another_reviewers_approves_at_full_review() {
        let note = "**Other reviewers**\n- [bo asks](https://x/pull/301#pullrequestreview-9) enum or plain String";
        let (run, approvals) = end_with_note("approve", note);
        assert_eq!((run.code, approvals), (0, 1), "{} {}", run.out, run.err);
    }

    #[test]
    fn a_note_with_a_spec_ask_of_ours_holds_the_approval() {
        let (run, approvals) = end_with_note("approve", "**Spec**\n- Answer the timeout question.");
        refused(&run);
        assert_eq!(approvals, 0);
    }

    /// A full pass into `bases` ends with a comment: the lock's words and how many approvals GitHub got.
    fn comment_pass_on(bases: &str) -> (String, usize) {
        let s = Sandbox::new(PRW);
        s.config(FULL_AUTO);
        world_on(&s, no_threads(), bases);
        started(&s);
        let run = end(&s, "comment");
        assert_eq!(run.code, 0, "{}", run.err);
        let all = s
            .gh_calls()
            .iter()
            .map(|call| call.join(" "))
            .collect::<Vec<_>>()
            .join("\n");
        (all, count(&posts(&s), "event=APPROVE"))
    }

    #[test]
    fn a_comment_pass_into_the_default_branch_says_no_base_reason() {
        let (all, _) = comment_pass_on("develop\tdevelop");
        assert!(!all.contains("no approval"), "{all}");
    }

    #[test]
    fn a_comment_pass_into_another_branch_says_why_it_gives_no_approval() {
        let (all, approvals) = comment_pass_on("release\tmain");
        assert!(
            all.contains("Base is not the default branch: no approval"),
            "{all}"
        );
        assert_eq!(approvals, 0);
    }

    #[test]
    fn an_approve_pass_into_another_branch_is_refused_and_posts_no_approval() {
        let s = Sandbox::new(PRW);
        s.config(FULL_AUTO);
        world_on(&s, no_threads(), "release\tmain");
        started(&s);
        let run = end(&s, "approve");
        assert_eq!(run.code, 1, "{} {}", run.out, run.err);
        assert!(
            run.err
                .contains("Base is not the default branch: no approval"),
            "{}",
            run.err
        );
        assert_eq!(count(&posts(&s), "event=APPROVE"), 0);
    }

    #[test]
    fn full_review_with_approve_by_itself_on_approves_once_at_the_head() {
        let s = Sandbox::new(PRW);
        s.config(FULL_AUTO);
        world(&s);
        started(&s);
        let done = end(&s, "approve");
        assert_eq!(done.code, 0, "{}", done.err);
        let all = posts(&s);
        assert_eq!(count(&all, "event=APPROVE"), 1, "{all:?}");
        assert!(
            all.iter()
                .any(|call| call.contains("event=APPROVE") && call.contains("commit_id=h301")),
            "{all:?}"
        );
    }

    /// A clear full review ends with `approve` under `config`: that run, and how many approvals GitHub got.
    fn approve_under(config: &str) -> (Run, usize) {
        let s = Sandbox::new(PRW);
        s.config(config);
        world(&s);
        started(&s);
        let run = end(&s, "approve");
        (run, count(&posts(&s), "event=APPROVE"))
    }

    #[test]
    fn approve_by_itself_saved_off_for_everyone_approves_nothing() {
        let (run, approvals) = approve_under(FULL_SAVED_OFF);
        refused(&run);
        assert_eq!(approvals, 0);
    }

    #[test]
    fn a_rules_or_a_repos_own_switch_wins_over_the_saved_everyone_switch() {
        for (config, code, approvals) in [
            (RULE_OFF_OVER_ON, 1, 0),
            (REPO_OFF_OVER_ON, 1, 0),
            (RULE_ON_OVER_OFF, 0, 1),
        ] {
            let (run, posted) = approve_under(config);
            assert_eq!(
                (run.code, posted),
                (code, approvals),
                "{config}: {} {}",
                run.out,
                run.err
            );
        }
    }

    #[test]
    fn the_switch_of_these_tests_is_the_shape_settings_saves() {
        let s = Sandbox::new(PRW);
        s.config(FULL_MANUAL);
        prw_settings::file::ConfigFile::of(&StateDir::new(s.state()))
            .key(&["auto_approve", "on"], json!(true), "the test")
            .unwrap();
        let saved = std::fs::read_to_string(s.state().join("config.json")).unwrap();
        let saved: Value = serde_json::from_str(&saved).unwrap();
        let used: Value = serde_json::from_str(FULL_AUTO).unwrap();
        assert_eq!(saved["auto_approve"], used["auto_approve"]);
    }

    #[test]
    fn two_inline_comments_with_helm_braces_go_up_each_whole() {
        let s = Sandbox::new(PRW);
        s.config(COMMENTS_ONLY);
        world(&s);
        started(&s);
        let file = s.home().join("findings.json");
        let review = json!({"body": "", "comments": [
            {"path": "chart/a.yaml", "line": 4, "body": "Quote {{ .Values.name }} here."},
            {"path": "chart/b.yaml", "line": 9, "body": "Drop this."},
        ]});
        std::fs::write(&file, review.to_string()).unwrap();
        let done = prw(
            &s,
            &["review", "post", "orders", "301", file.to_str().unwrap()],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        let post = posts(&s)
            .into_iter()
            .find(|call| call.contains("Quote"))
            .unwrap();
        for want in [
            "comments[0][path]=chart/a.yaml",
            "comments[0][line]=4",
            "comments[0][body]=Quote {{ .Values.name }} here.",
            "comments[1][path]=chart/b.yaml",
            "comments[1][line]=9",
            "comments[1][body]=Drop this.",
        ] {
            assert!(post.contains(want), "{want} missing in {post}");
        }
    }

    fn request_under(bodies: &[&str]) -> (Run, Vec<String>) {
        let s = Sandbox::new(PRW);
        s.config(FULL_MANUAL);
        world_with(&s, threads_of_me(bodies));
        started(&s);
        let done = end(&s, "request");
        let all = posts(&s);
        (done, all)
    }

    #[test]
    fn request_is_refused_when_every_open_finding_is_already_there() {
        let (done, all) = request_under(&["Already there: Rename this."]);
        assert_eq!(done.code, 1, "{}", done.out);
        assert!(done.err.contains("Already there"), "{}", done.err);
        assert_eq!(count(&all, "event=DISMISS"), 0, "{all:?}");
    }

    #[test]
    fn request_stands_for_a_finding_on_a_changed_line() {
        let (done, _) = request_under(&["Rename this."]);
        assert_eq!(done.code, 0, "{}", done.err);
    }

    #[test]
    fn request_stands_with_one_finding_of_each_kind() {
        let (done, _) = request_under(&["Already there: Old.", "Rename this."]);
        assert_eq!(done.code, 0, "{}", done.err);
    }

    #[test]
    fn post_writes_already_there_in_front_of_an_existing_comment() {
        let s = Sandbox::new(PRW);
        s.config(COMMENTS_ONLY);
        world(&s);
        started(&s);
        let file = s.home().join("findings.json");
        let review = json!({"body": "", "comments": [
            {"path": "src/a.rs", "line": 4, "body": "Old bug.", "existing": true},
            {"path": "src/b.rs", "line": 9, "body": "New bug."},
        ]});
        std::fs::write(&file, review.to_string()).unwrap();
        let done = prw(
            &s,
            &["review", "post", "orders", "301", file.to_str().unwrap()],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        let post = posts(&s)
            .into_iter()
            .find(|call| call.contains("Old bug"))
            .unwrap();
        assert!(
            post.contains("comments[0][body]=Already there: Old bug."),
            "{post}"
        );
        assert!(post.contains("comments[1][body]=New bug."), "{post}");
    }
}
