mod act_hide_notes {
    use crate::common;

    use common::ghworld::{answer, approved_on_main, mine, node, open_prs_with};
    use common::gitworld::BRANCH;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;

    fn comment(id: &str, by: &str, minute: u32, body: &str, hidden: bool) -> Value {
        json!({"id": id, "url": format!("u/{id}"), "createdAt": format!("2026-11-05T10:{minute:02}:00Z"),
        "body": body, "isMinimized": hidden, "author": {"login": by, "__typename": "User"}})
    }

    fn rebase(id: &str, minute: u32) -> Value {
        comment(
            id,
            "me",
            minute,
            "<!-- pr-watch:rebase -->\nRebased on main abc1234: new head def5678 (was 1112223).",
            false,
        )
    }

    fn hidden(s: &Sandbox) -> Vec<String> {
        s.github_seen()
            .iter()
            .filter(|call| call.contains("minimizeComment"))
            .filter_map(|call| {
                let json = call.strip_prefix("POST graphql ")?;
                let body: Value = serde_json::from_str(json).ok()?;
                body["variables"]["id"].as_str().map(String::from)
            })
            .collect()
    }

    fn fold() -> Value {
        json!({
            "call": "POST graphql",
            "has": ["minimizeComment"],
            "body": {"data": {"minimizeComment": {"minimizedComment": {"isMinimized": true}}}}
        })
    }

    fn check_with(comments: &[Value], merged: bool) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let (number, mut pr) = mine(167, ("a000167", BRANCH, "main"), "clean");
        pr["comments"] = json!({ "nodes": comments });
        pr["merged"] = json!(merged);
        open_prs_with(&s, &[(number, pr)], vec![fold()]);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        s
    }

    #[test]
    fn of_three_rebase_notes_the_newest_stays_shown_and_two_are_hidden() {
        let s = check_with(
            &[rebase("IC_1", 1), rebase("IC_2", 2), rebase("IC_3", 3)],
            false,
        );
        assert_eq!(hidden(&s), ["IC_1", "IC_2"]);
    }

    #[test]
    fn each_kind_keeps_its_own_newest_and_only_your_marked_notes_count() {
        let mark = |kind: &str| format!("<!-- pr-watch:{kind} -->\nstep 2 of 6");
        let s = check_with(
            &[
                comment("IC_1", "me", 1, &mark("progress"), false),
                comment("IC_2", "me", 2, &mark("lock"), false),
                comment("IC_3", "me", 3, &mark("progress"), false),
                comment("IC_4", "ann", 4, &mark("progress"), false),
                comment("IC_5", "me", 5, "Fixed in the next push.", false),
                comment("IC_6", "me", 6, &mark("lock"), false),
                comment(
                    "IC_7",
                    "me",
                    7,
                    "Rebased onto #137's new head. The diff is unchanged.",
                    false,
                ),
                comment(
                    "IC_8",
                    "me",
                    8,
                    "Rebased on main 1a2b3c4: new head 2 (was 1).",
                    false,
                ),
            ],
            false,
        );
        assert_eq!(hidden(&s), ["IC_1", "IC_2", "IC_7"]);
    }

    #[test]
    fn an_old_rebase_note_with_no_marker_is_known_by_the_start_of_its_words() {
        let s = check_with(
            &[
                comment(
                    "IC_1",
                    "me",
                    1,
                    "#152 merged; rebased on main `b8c1d0d`: new head 2 (was 1).",
                    false,
                ),
                comment(
                    "IC_2",
                    "me",
                    2,
                    "Rebased on #73 `6bbf887`: new head 2 (was 1).",
                    false,
                ),
                comment("IC_3", "me", 3, "I rebased on main by hand.", false),
                rebase("IC_4", 4),
            ],
            false,
        );
        assert_eq!(hidden(&s), ["IC_1", "IC_2"]);
    }

    #[test]
    fn a_note_already_hidden_is_not_asked_again() {
        let mut old = rebase("IC_1", 1);
        old["isMinimized"] = json!(true);
        let s = check_with(&[old, rebase("IC_2", 2), rebase("IC_3", 3)], false);
        assert_eq!(hidden(&s), ["IC_2"]);
    }

    #[test]
    fn a_merged_pr_hides_every_marked_note_and_leaves_the_others() {
        let s = check_with(
            &[
                rebase("IC_1", 1),
                rebase("IC_2", 2),
                comment("IC_3", "me", 3, "Fixed in the next push.", false),
                comment("IC_4", "ann", 4, "Looks good.", false),
            ],
            true,
        );
        assert_eq!(hidden(&s), ["IC_1", "IC_2"]);
    }

    #[test]
    fn another_pr_than_yours_is_left_alone() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let pr = node(
            168,
            "ann",
            "ORD-6 Add the other thing",
            &json!({"comments": {"nodes": [rebase("IC_1", 1), rebase("IC_2", 2)]}}),
        );
        open_prs_with(&s, &[(168, pr)], vec![fold()]);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(hidden(&s).is_empty(), "{:?}", s.github_seen());
    }

    #[test]
    fn a_pr_that_prw_merges_hides_its_marked_notes() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let (number, mut pr) = mine(167, ("a000167", BRANCH, "main"), "clean");
        pr["reviews"] = json!({"nodes": [
        {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "a000167"}},
        {"author": {"login": "ann"}, "state": "APPROVED", "commit": {"oid": "a000167"}}]});
        approved_on_main(&mut pr);
        let comments = json!({"data": {"repository": {"pullRequest": {"comments": {"nodes": [
        rebase("IC_1", 1), rebase("IC_2", 2), comment("IC_3", "me", 3, "Fixed in the next push.", false)]}}}}});
        let more = vec![
            fold(),
            json!({"call": "PUT repos/acme/orders/pulls/167/merge", "body": {}}),
            answer(
                &["api", "graphql"],
                &["comments(last: 100) { nodes { id createdAt body"],
                &comments.to_string(),
            ),
        ];
        open_prs_with(&s, &[(number, pr)], more);
        let run = s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(hidden(&s), ["IC_1", "IC_2"]);
    }
}

mod act_post_reply {
    use crate::common;

    use common::ghworld::thread_quiet;
    use common::gitworld::{picture, remote, send, stage};
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "rules": [{"repo": "acme/orders", "review_level": "comments"}],
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn posts(s: &Sandbox) -> Vec<String> {
        s.github_seen()
            .into_iter()
            .filter(|call| call.contains("addPullRequestReviewThreadReply"))
            .collect()
    }

    fn world(s: &Sandbox) {
        s.world(
            &json!({"answers": [
                thread_quiet(),
                {"call": "POST graphql", "has": ["addPullRequestReviewThreadReply"], "body": {}},
            ]})
            .to_string(),
        );
    }

    fn reply(s: &Sandbox, thread: &str, text: &str) {
        let run = s.prw(&["reply", "orders", "167", thread, text]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.out.lines().count(), 1, "{}", run.out);
    }

    #[test]
    fn each_reply_is_posted_once_in_its_thread_after_the_push_as_a_comment() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s);
        let remote = remote(&s);
        send(&s, &[picture(&remote.head, &json!({}))]);
        reply(&s, "t-1", "Fixed: renamed it.");
        reply(&s, "t-2", "Left as it is, the test needs it.");
        stage(&s, "fix.txt", "the fix\n");
        assert!(posts(&s).is_empty(), "nothing is posted before the push");

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.json()["outcome"], "pushed");

        let posted = posts(&s);
        assert_eq!(posted.len(), 2, "{posted:?}");
        assert!(posted[0].contains("t-1") && posted[0].contains("Fixed: renamed it."));
        assert!(posted[1].contains("t-2") && posted[1].contains("Left as it is"));
        for call in &posted {
            assert_eq!(
                call.matches("🤖 Written by AI. It can be wrong.").count(),
                1,
                "{call}"
            );
        }
        let calls = s.github_seen();
        assert!(
            calls
                .iter()
                .all(|call| !call.contains("addPullRequestReview(")
                    && !call.contains("pr review")
                    && !call.contains("APPROVE")
                    && !call.contains("REQUEST_CHANGES")),
            "a reply is a comment, never a review: {calls:?}"
        );
        let again = s.prw(&["check", "--once"]);
        assert_eq!(again.code, 0, "{}", again.err);
        assert_eq!(posts(&s).len(), 2);
    }

    #[test]
    fn no_reply_is_posted_when_the_push_is_refused() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s);
        let remote = remote(&s);
        send(&s, &[picture(&remote.head, &json!({}))]);
        reply(&s, "t-1", "Fixed: renamed it.");
        stage(&s, "fix.txt", "the fix\n");
        remote.teammate_pushes(&s);

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.json()["outcome"], "lease_lost");
        assert!(posts(&s).is_empty(), "{:?}", s.github_seen());
        let _: Value = run.json();
    }

    #[test]
    fn a_draft_posted_by_the_card_goes_up_once_as_a_comment_and_the_push_does_not_post_it_again() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        world(&s);
        let remote = remote(&s);
        send(&s, &[picture(&remote.head, &json!({}))]);
        let folder = stage(&s, "fix.txt", "the fix\n");
        let word = s.prw(&[
            "settled",
            "orders",
            "167",
            "t-1",
            "fixed",
            "renamed",
            "--reply",
            "Fixed: renamed it.",
            "--folder",
            folder.to_str().unwrap(),
        ]);
        assert_eq!(word.code, 0, "{}", word.err);
        assert!(posts(&s).is_empty(), "a draft is not posted by writing it");

        let server = Server::start(&s, &[]);
        let body = json!({"repo": "orders", "pr": 167, "id": "t-1"});
        let first = server.api("POST", "/api/teamcomments/post", &body);
        assert_eq!(first.json()["ok"], true, "{}", first.body);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let said = status["myPrs"][0]["fromReviewers"]["threads"][0]["said"].clone();
        assert!(
            said["posted"].is_string(),
            "the card says when it went up: {said}"
        );
        assert_eq!(said["unsure"], false, "{said}");
        let again = server.api("POST", "/api/teamcomments/post", &body);
        assert_eq!(again.json()["ok"], false, "{}", again.body);
        let nothing = server.api(
            "POST",
            "/api/teamcomments/post",
            &json!({"repo": "orders", "pr": 167, "id": "t-2"}),
        );
        assert_eq!(nothing.json()["ok"], false, "no draft, no post");
        server.stop();
        assert_eq!(posts(&s).len(), 1, "{:?}", posts(&s));

        let pushed = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(pushed.json()["outcome"], "pushed");
        let posted = posts(&s);
        assert_eq!(posted.len(), 1, "the push posts nothing twice: {posted:?}");
        assert!(posted[0].contains("t-1") && posted[0].contains("Fixed: renamed it."));
        let calls = s.github_seen();
        assert!(
            calls
                .iter()
                .all(|call| !call.contains("addPullRequestReview(")
                    && !call.contains("APPROVE")
                    && !call.contains("REQUEST_CHANGES")),
            "a reply is a comment, never a review: {calls:?}"
        );
    }
}

mod held_session_told {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use crate::fix::pr_fix::{fix_id, github, prw, CONFIG, T0, T10, T9};
    use crate::tickets::claimed_ticket::{actions, story_read};
    use common::gitworld::{remote, Remote};
    use common::server::Server;
    use common::{tag_env, World};
    use serde_json::{json, Value};
    use std::path::PathBuf;
    use testkit::Run;

    const HELD: &str = "ORD-5 void flag";
    const SOCKET: &str = "/run/claude/mine-1.sock";

    fn thread(id: &str, body: &str) -> Value {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 3,
        "comments": {"nodes": [{"author": {"login": "cy", "name": "CY"}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
    }

    fn thread_with_comment(id: &str, comment: u64, body: &str) -> Value {
        let mut one = thread(id, body);
        one["comments"]["nodes"][0]["databaseId"] = json!(comment);
        one
    }

    fn holder(w: &World, status: &str) -> PathBuf {
        let listed = w.s.home().join(".claude/sessions");
        std::fs::create_dir_all(&listed).unwrap();
        let file = listed.join(format!("{}.json", std::process::id()));
        let one = json!({"pid": std::process::id(), "sessionId": "mine-1", "name": HELD, "status": status,
        "cwd": w.folder("elsewhere"), "messagingSocketPath": SOCKET,
        "startedAt": 1_793_000_000_000u64, "updatedAt": 1_793_000_100_000u64});
        std::fs::write(&file, one.to_string()).unwrap();
        file
    }

    fn at(w: &World, now: &str, words: &[&str]) -> Run {
        let answer = w.log("messenger-answer");
        std::fs::write(&answer, "SENT\n").unwrap();
        *w.now.borrow_mut() = now.into();
        let (args, log) = (w.log("fix-args"), w.log("fix"));
        let mut env = tag_env(&args, &log).to_vec();
        env.push(("FAKE_CLAUDE_ANSWER", answer.to_str().unwrap()));
        w.run(&env, "", words)
    }

    fn check(w: &World, now: &str) {
        let run = at(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn held(status: &str) -> (World, Remote, PathBuf) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        check(&w, T0);
        let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        let file = holder(&w, status);
        (w, remote, file)
    }

    fn sent(w: &World) -> Vec<String> {
        std::fs::read_to_string(w.log("fix-args"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|run| run["args"][0] == "-p")
            .map(|run| run["args"][1].as_str().unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn each_new_comment_goes_to_the_session_that_holds_the_pr_once_with_the_words_to_answer() {
        let (w, remote, _) = held("idle");
        check(&w, T0);
        check(&w, T9);
        let first = sent(&w);
        assert_eq!(first.len(), 1, "told once, not twice: {first:?}");
        for want in [
            format!("uds:{SOCKET}"),
            "why?".into(),
            "and this?".into(),
            "ticket-workflow ack".into(),
            "ticket-workflow settled".into(),
        ] {
            assert!(first[0].contains(&want), "{want}: {}", first[0]);
        }
        let threads = json!({"nodes": [thread("t-1", "why?"), thread("t-2", "and this?"), thread("t-3", "new one?")]});
        github(&w, &remote, &json!({"reviewThreads": threads}));
        check(&w, T9);
        check(&w, T9);
        let all = sent(&w);
        assert_eq!(all.len(), 2, "the new comment alone, once: {all:?}");
        assert!(
            all[1].contains("new one?") && !all[1].contains("why?"),
            "{}",
            all[1]
        );
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    }

    #[test]
    fn ten_minutes_with_no_answer_the_fix_session_takes_the_pr() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        check(&w, T9);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        check(&w, T10);
        assert!(w.session(fix_id()).is_some(), "{:?}", w.sessions());
    }

    const YOURS: [&[&str]; 4] = [
        &["ack", "orders", "167", "t-1"],
        &[
            "settled",
            "orders",
            "167",
            "t-1",
            "no-change",
            "fine as it is",
        ],
        &["reply", "orders", "167", "t-1", "thanks"],
        &["claim", "orders", "167"],
    ];

    #[test]
    fn after_the_take_your_session_is_refused_ack_settled_reply_and_claim_and_nothing_is_written() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        check(&w, T9);
        check(&w, T10);
        assert!(w.session(fix_id()).is_some(), "{:?}", w.sessions());
        for words in YOURS {
            let run = at(&w, T10, words);
            assert_ne!(run.code, 0, "{words:?}: {}", run.out);
            assert!(
                run.err
                    .contains("orders #167 is taken: PR Watch's own session fixes it now"),
                "{words:?}: {}",
                run.err
            );
        }
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let kept: i64 = db
        .rx().query_row(
            "SELECT count(*) FROM serve WHERE name LIKE 'note:read:%' OR name LIKE 'note:claim:%' OR name LIKE 'note:draft%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
        assert_eq!(kept, 0, "nothing was written");
    }

    #[test]
    fn before_the_take_your_session_still_reads() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        let ack = at(&w, T9, &["ack", "orders", "167", "t-1"]);
        assert_eq!(ack.code, 0, "{}", ack.err);
    }

    #[test]
    fn the_fix_session_never_takes_the_pr_while_your_session_waits_at_a_prompt() {
        let (w, _, _) = held("waiting");
        check(&w, T0);
        check(&w, T10);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        holder(&w, "idle");
        check(&w, T10);
        assert_eq!(sent(&w).len(), 1, "told once it is free");
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        check(&w, T20);
        assert!(
            common::wait(|| w.session(fix_id()).is_some()),
            "it takes the PR ten minutes after the telling"
        );
    }

    #[test]
    fn the_fix_session_that_takes_the_pr_reads_the_story_s_decisions_and_answers_to_your_session() {
        let (w, _, _) = held("idle");
        let said = "no jq, the integrity test runs in LocalStack";
        let kept = at(&w, T0, &["decision", "ORD-5", said]);
        assert_eq!(kept.code, 0, "{}", kept.err);
        check(&w, T0);
        check(&w, T10);
        check(&w, T20);
        assert!(common::wait(|| w.session(fix_id()).is_some()));
        let starts: Vec<Value> = std::fs::read_to_string(w.log("fix-args"))
            .unwrap()
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|run| run["args"][0] != "-p")
            .collect();
        let prompt = starts[0]["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .to_string();
        assert!(prompt.contains(said), "{prompt}");
        assert!(
            prompt.contains(&format!("You answer to {HELD}")),
            "{prompt}"
        );
    }

    #[test]
    fn a_session_at_a_prompt_is_not_told_and_is_told_once_it_is_free() {
        let (w, _, _) = held("waiting");
        check(&w, T0);
        assert!(sent(&w).is_empty(), "{:?}", sent(&w));
        holder(&w, "idle");
        check(&w, T9);
        let told = sent(&w);
        assert_eq!(told.len(), 1, "{told:?}");
        for want in ["why?", "ticket-workflow ack"] {
            assert!(told[0].contains(want), "{want}: {}", told[0]);
        }
    }

    #[test]
    fn under_a_claim_an_idle_holder_is_reminded_once_ten_minutes_after_the_telling() {
        let w = claimed();
        let mut counts = Vec::new();
        for now in [T0, T9, T10, T11] {
            check(&w, now);
            counts.push(sent(&w).len());
        }
        assert_eq!(counts, [1, 1, 2, 2]);
        let again = &sent(&w)[1];
        for want in ["t-1", "t-2", "ticket-workflow settled"] {
            assert!(again.contains(want), "{want}: {again}");
        }
        assert!(!again.contains("turns red"), "{again}");
        assert!(w.sessions().is_empty(), "no fix session under a claim");
    }

    #[test]
    fn under_a_claim_on_the_pr_an_idle_holder_is_told_no_takeover_and_reminded_once() {
        let (w, _, _) = held("idle");
        let claim = at(&w, T0, &["claim", "orders", "167"]);
        assert_eq!(claim.code, 0, "{}", claim.err);
        let mut counts = Vec::new();
        for now in [T0, T9, T10, T11] {
            check(&w, now);
            counts.push(sent(&w).len());
        }
        assert_eq!(counts, [1, 1, 2, 2]);
        assert!(!sent(&w)[0].contains("takes the PR"), "{}", sent(&w)[0]);
        assert!(w.sessions().is_empty(), "no fix session under a claim");
    }

    #[test]
    fn under_a_claim_a_holder_at_a_prompt_is_not_reminded() {
        let w = claimed();
        holder(&w, "waiting");
        check(&w, T0);
        check(&w, T10);
        assert!(sent(&w).is_empty(), "{:?}", sent(&w));
    }

    fn new_stay(w: &World, back: &str) {
        for (event, by) in [("your_call", "app"), ("review_again", "you")] {
            let moved = prw(
                w,
                T9,
                &["state", "move", "pr", "orders#167", event, "--by", by],
            );
            assert_eq!(moved.code, 0, "{event}: {}", moved.err);
        }
        let on = prw(w, back, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
    }

    #[test]
    fn a_new_fixing_stay_tells_the_holder_again_and_its_card_names_it() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        assert_eq!(sent(&w).len(), 1);
        new_stay(&w, S0);
        check(&w, S0);
        check(&w, S0);
        let told = sent(&w);
        assert_eq!(told.len(), 2, "{told:?}");
        assert!(told[1].contains("why?"), "{}", told[1]);
        holder(&w, "waiting");
        check(&w, S80);
        check(&w, S80);
        assert!(!parked(&w), "no park at 80 minutes");
        assert!(!late(&w, S80), "no flow alarm at 80 minutes");
        assert_eq!(name_of(&card(&w, S80)), format!("Fixing · {HELD}"));
    }

    #[test]
    fn an_answer_of_an_earlier_stay_does_not_silence_the_item_told_again() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        for id in ["t-1", "t-2"] {
            let ack = at(&w, T9, &["ack", "orders", "167", id]);
            assert_eq!(ack.code, 0, "{}", ack.err);
        }
        new_stay(&w, S0);
        check(&w, S0);
        check(&w, S0);
        assert_eq!(sent(&w).len(), 2, "told again in the new stay");
        check(&w, S10);
        assert!(
            common::wait(|| w.session(fix_id()).is_some()),
            "no answer in the new stay: the fix session takes the PR"
        );
    }

    #[test]
    fn when_the_holder_ends_in_a_later_stay_the_fix_session_owns_it_again() {
        let (w, _, file) = held("idle");
        check(&w, T0);
        new_stay(&w, S0);
        std::fs::remove_file(file).unwrap();
        check(&w, S0);
        check(&w, S0);
        assert_eq!(name_of(&card(&w, S80)), "Fixing · fix session");
        assert!(late(&w, S80), "the flow alarm");
    }

    #[test]
    fn an_ack_and_a_not_mine_stop_the_clock() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        let ack = at(&w, T9, &["ack", "orders", "167", "t-1"]);
        assert_eq!(ack.code, 0, "{}", ack.err);
        let no = at(
            &w,
            T9,
            &[
                "settled",
                "orders",
                "167",
                "t-2",
                "not-mine",
                "the board has it",
            ],
        );
        assert_eq!(no.code, 0, "{}", no.err);
        check(&w, T10);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
    }

    #[test]
    fn an_ack_of_a_comment_with_ids_stops_the_clock_and_the_card_reads_it_answered() {
        let (w, remote, _) = held("idle");
        let threads = json!({"nodes": [thread_with_comment("t-1", 101, "why?"), thread_with_comment("t-2", 102, "and this?")]});
        github(&w, &remote, &json!({"reviewThreads": threads}));
        check(&w, T0);
        for id in ["t-1", "t-2"] {
            let ack = at(&w, T9, &["ack", "orders", "167", id]);
            assert_eq!(ack.code, 0, "{}", ack.err);
        }
        check(&w, T10);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        let shown = card(&w, T10);
        let owner = &shown["thread"]["owners"]["c1"];
        assert_eq!(owner["answered"], true, "{owner}");
    }

    #[test]
    fn the_card_says_who_holds_the_pr_since_when_and_when_it_was_told() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        let server = Server::start(&w.s, &[("PRW_NOW", T9)]);
        let said = server.api("GET", "/api/status", &json!({}));
        server.stop();
        let card = said.json()["myPrs"]
            .as_array()
            .and_then(|cards| cards.iter().find(|one| one["number"] == 167).cloned())
            .unwrap();
        let owner = &card["thread"]["owners"]["c1"];
        assert_eq!(owner["kind"], "holds", "{owner}");
        assert_eq!(owner["who"], HELD, "{owner}");
        for field in ["since", "told"] {
            assert!(
                owner[field].as_str().is_some_and(|at| at.contains("10:00")),
                "{field}: {owner}"
            );
        }
    }

    const T11: &str = "2026-11-02T10:11:00Z";
    const T20: &str = "2026-11-02T10:20:00Z";
    const S0: &str = "2026-11-02T11:00:00Z";
    const S10: &str = "2026-11-02T11:10:00Z";
    const S80: &str = "2026-11-02T12:20:00Z";
    const T80: &str = "2026-11-02T11:20:00Z";
    const T79: &str = "2026-11-02T11:19:00Z";
    const T81: &str = "2026-11-02T11:21:00Z";

    fn card(w: &World, now: &str) -> Value {
        let server = Server::start(&w.s, &[("PRW_NOW", now)]);
        let said = server.api("GET", "/api/status", &json!({}));
        server.stop();
        said.json()["myPrs"]
            .as_array()
            .and_then(|cards| cards.iter().find(|one| one["number"] == 167).cloned())
            .unwrap()
    }

    fn parked(w: &World) -> bool {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT parked FROM states WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
            == 1
    }

    fn reread(w: &World) -> Option<String> {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT value FROM serve WHERE name = 'note:reread:pr orders#167'",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
    }

    fn late(w: &World, now: &str) -> bool {
        let found = at(w, now, &["health", "--json"]).json();
        found["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|one| one["id"] == "late:pr:orders#167")
    }

    fn name_of(card: &Value) -> String {
        card["stateName"].as_str().unwrap_or_default().to_string()
    }

    #[test]
    fn a_pr_in_fixing_held_by_your_session_is_its_session_s_not_parked_and_raises_no_alarm() {
        let (w, _, _) = held("waiting");
        check(&w, T0);
        check(&w, T80);
        check(&w, T80);
        assert!(!parked(&w), "no park at 80 minutes");
        assert!(!late(&w, T80), "no flow alarm at 80 minutes");
        assert_eq!(name_of(&card(&w, T80)), format!("Fixing · {HELD}"));
    }

    #[test]
    fn without_the_holder_the_card_says_the_fix_session_and_the_late_line_stays_with_no_park() {
        let (w, _, file) = held("waiting");
        check(&w, T0);
        std::fs::remove_file(file).unwrap();
        check(&w, T80);
        check(&w, T80);
        assert!(!parked(&w), "nothing parks at 80 minutes");
        assert!(
            reread(&w).is_some_and(|found| found.ends_with("the world agrees")),
            "read again at the limit"
        );
        assert!(late(&w, T80), "the flow alarm");
    }

    fn moves(w: &World) -> i64 {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT count(*) FROM moves WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn a_pr_parked_at_its_limit_before_is_read_again_at_the_next_check() {
        let (w, _, file) = held("waiting");
        check(&w, T0);
        std::fs::remove_file(file).unwrap();
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| tx.exec(
            "UPDATE states SET parked = 1, parked_at = 1, why = 'Fixing for over 70 minutes: parked' WHERE tbl = 'pr' AND key = 'orders#167'",
            [],
        ))
        .unwrap();
        drop(db);
        assert!(parked(&w));
        check(&w, T80);
        check(&w, T80);
        assert!(!parked(&w), "the old park is lifted");
        assert!(reread(&w).is_some(), "and the PR is read again");
    }

    #[test]
    fn a_read_at_the_limit_while_github_has_not_answered_on_conflicts_still_reads_the_world_and_takes_no_pick(
    ) {
        let (w, remote, file) = held("waiting");
        check(&w, T0);
        std::fs::remove_file(file).unwrap();
        github(&w, &remote, &json!({"mergeable": "UNKNOWN"}));
        check(&w, T80);
        check(&w, T80);
        assert!(
            reread(&w)
                .is_some_and(|found| found.contains("GitHub has not answered on conflicts yet")),
            "the world is read at the limit"
        );
        assert_eq!(state_of(&w), "fixing", "and GitHub's guess moves nothing");
    }

    #[test]
    fn two_checks_past_the_limit_read_once_and_move_once() {
        let (w, _, file) = held("waiting");
        check(&w, T0);
        std::fs::remove_file(file).unwrap();
        check(&w, T80);
        check(&w, T80);
        let (read, moved) = (reread(&w), moves(&w));
        assert!(read.is_some());
        check(&w, T80);
        assert_eq!((reread(&w), moves(&w)), (read, moved));
    }

    fn state_of(w: &World) -> String {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT state FROM states WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn version_of(w: &World) -> i64 {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT version FROM states WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn a_pr_in_pushing_past_its_limit_is_moved_by_the_read_through_the_door_once() {
        let (w, _, _) = held("waiting");
        check(&w, T0);
        let sent = prw(
            &w,
            T0,
            &[
                "state",
                "move",
                "pr",
                "orders#167",
                "fixes_staged_push",
                "--by",
                "session",
            ],
        );
        assert_eq!(sent.code, 0, "{}", sent.err);
        assert_eq!(state_of(&w), "pushing");
        let job = format!("fix-orders#167-{}", version_of(&w) + 1);
        let waits = prw(
            &w,
            T0,
            &[
                "state",
                "done",
                "orders#167",
                "fixes_staged",
                "--job",
                &job,
                "--json",
            ],
        );
        assert_eq!(waits.code, 0, "{}", waits.err);
        check(&w, T80);
        let (read, moved) = (reread(&w), moves(&w));
        let read = read.expect("read at the limit");
        assert!(read.contains("GitHub says Fixing"), "{read}");
        assert_eq!(state_of(&w), "staged", "the waiting done is taken: {read}");
        check(&w, T80);
        assert_eq!((reread(&w), moves(&w)), (Some(read), moved), "moved once");
    }

    #[test]
    fn after_the_take_the_fix_session_owns_it_and_the_70_minutes_count_from_the_take() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        check(&w, T10);
        assert!(w.session(fix_id()).is_some(), "{:?}", w.sessions());
        assert_eq!(name_of(&card(&w, T10)), "Fixing · fix session");
        check(&w, T79);
        assert!(!parked(&w), "70 minutes from the take at 10:10 is 11:20");
        check(&w, T81);
        assert!(!parked(&w), "nothing parks past it");
        assert!(
            reread(&w).is_some_and(|found| found.ends_with("the world agrees")),
            "read again at the limit"
        );
    }

    #[test]
    fn the_messenger_starts_claude_with_telemetry_off() {
        let (w, _, _) = held("idle");
        check(&w, T0);
        assert_eq!(sent(&w).len(), 1, "the messenger ran");
        assert!(common::quiet_starts(&w.s) >= 1);
    }

    const BOARD: &str = "UPL-752-orders";

    fn claimed() -> World {
        let (w, _, file) = held("idle");
        story_read(&w);
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let claim = json!({"at": "2026-11-01T21:44:07Z", "by": session_id(Kind::Plan, "ORD-5", "orders", ""), "own": "a walk by hand, no code"});
        db.write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:ticket-claim:ORD-5', ?1)",
                [claim.to_string()],
            )
        })
        .unwrap();
        let mut one: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        one["name"] = json!(BOARD);
        std::fs::write(&file, one.to_string()).unwrap();
        w
    }

    #[test]
    fn under_a_claim_your_session_is_told_once_with_no_takeover_and_the_fix_session_never_starts() {
        let w = claimed();
        check(&w, T0);
        check(&w, T0);
        let told = sent(&w);
        assert_eq!(told.len(), 1, "told once, not twice: {told:?}");
        for want in [
            "why?",
            "and this?",
            "ticket-workflow ack",
            "ticket-workflow settled",
        ] {
            assert!(told[0].contains(want), "{want}: {}", told[0]);
        }
        for never in ["10 minutes", "takes the PR"] {
            assert!(!told[0].contains(never), "{never}: {}", told[0]);
        }
        check(&w, T11);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        let log = actions(&w.s);
        assert!(
            log.contains(&format!(
                "orders#167: left alone: ORD-5 is claimed by {}",
                session_id(Kind::Plan, "ORD-5", "orders", "")
            )),
            "{log}"
        );
        assert_eq!(sent(&w).len(), 2, "only the one reminder was sent");
        assert_eq!(name_of(&card(&w, T11)), format!("Fixing · {BOARD}"));
        let ack = at(&w, T11, &["ack", "orders", "167", "t-1"]);
        assert_eq!(ack.code, 0, "{}", ack.err);
        let settled = at(
            &w,
            T11,
            &[
                "settled",
                "orders",
                "167",
                "t-2",
                "not-mine",
                "the board has it",
            ],
        );
        assert_eq!(settled.code, 0, "{}", settled.err);
    }

    #[test]
    fn with_no_claim_the_session_the_board_named_is_told_of_the_takeover() {
        let (w, _, file) = held("idle");
        story_read(&w);
        let mut one: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        one["name"] = json!(BOARD);
        std::fs::write(&file, one.to_string()).unwrap();
        check(&w, T0);
        check(&w, T0);
        let told = sent(&w);
        assert_eq!(told.len(), 1, "told once, not twice: {told:?}");
        for want in ["why?", "and this?", "10 minutes", "takes the PR"] {
            assert!(told[0].contains(want), "{want}: {}", told[0]);
        }
        check(&w, T11);
        assert!(w.session(fix_id()).is_some(), "{:?}", w.sessions());
    }
}

mod open_shows_draft {
    use crate::common;

    use common::ghworld::thread_quiet;
    use common::gitworld::{picture, remote, send, stage};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn open(s: &Sandbox) -> String {
        let run = s.prw(&["open", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        run.out
    }

    #[test]
    fn a_drafted_reply_shows_under_its_comment_until_the_push_posts_it() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [
                thread_quiet(),
                {"call": "POST graphql", "has": ["addPullRequestReviewThreadReply"], "body": {}},
            ]})
            .to_string(),
        );
        let remote = remote(&s);
        send(&s, &[picture(&remote.head, &json!({}))]);

        let before = open(&s);
        assert!(before.contains("t-1 comment by"), "{before}");
        assert!(!before.contains("Your drafted reply"), "{before}");

        let long = "x".repeat(400);
        let run = s.prw(&["reply", "orders", "167", "t-1", &long]);
        assert_eq!(run.code, 0, "{}", run.err);
        let drafted = open(&s);
        let lines: Vec<&str> = drafted.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with("t-1 comment by"))
            .unwrap();
        let expected = format!("  Your drafted reply: {}…", "x".repeat(300));
        assert_eq!(lines[at + 1], expected, "{drafted}");
        assert_eq!(
            drafted.matches("Your drafted reply").count(),
            1,
            "{drafted}"
        );

        stage(&s, "fix.txt", "the fix\n");
        let pushed = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(pushed.json()["outcome"], "pushed");
        let after = open(&s);
        assert!(after.contains("t-1 comment by"), "{after}");
        assert!(!after.contains("Your drafted reply"), "{after}");
    }
}

mod post_not_changed {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use crate::fix::pr_fix::{github, prw, CONFIG, T0, T9};
    use common::gitworld::{kept, remote, Remote};
    use common::World;
    use serde_json::{json, Value};

    const OFF: &str = r#"{"me": "me", "check_interval": 0, "post_every_reply": {"on": false},
    "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;

    fn threads(last: Option<&str>) -> Value {
        let comment = |by: &str, at: &str| {
            json!({"author": {"login": by, "name": by}, "body": "why?", "createdAt": at,
            "url": "https://github.com/acme/orders/pull/167#t-1"})
        };
        let mut nodes = vec![comment("ann", "2026-11-02T09:00:00Z")];
        if let Some(by) = last {
            nodes.push(comment(by, "2026-11-02T10:05:00Z"));
        }
        json!({"reviewThreads": {"nodes": [{"id": "t-1", "isResolved": false, "isOutdated": false,
        "path": "b.txt", "line": 1, "comments": {"nodes": nodes},
        "last": {"nodes": [{"author": {"login": last.unwrap_or("ann")}}]}}]}})
    }

    fn posts(w: &World) -> usize {
        w.s.github_seen()
            .iter()
            .filter(|call| call.contains("addPullRequestReviewThreadReply"))
            .count()
    }

    fn check(w: &World, now: &str) {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn written(config: &str) -> (World, Remote) {
        let w = World::new(config);
        common::auto_on(&w.s, "orders#167");
        let remote = remote(&w.s);
        github(&w, &remote, &threads(None));
        check(&w, T0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        let said = prw(
            &w,
            T0,
            &[
                "settled",
                "orders",
                "167",
                "t-1",
                "no-change",
                "outside the ticket",
                "--reply",
                "Not in this PR.",
            ],
        );
        assert_eq!(said.code, 0, "{}", said.err);
        assert_eq!(posts(&w), 0, "writing it posts nothing");
        (w, remote)
    }

    #[test]
    fn a_not_changed_reply_goes_up_at_the_check_when_no_push_is_due_and_the_pr_leaves_fixing() {
        let (w, remote) = written(CONFIG);
        check(&w, T9);
        assert_eq!(posts(&w), 1, "{:?}", w.s.github_seen());
        github(&w, &remote, &threads(Some("me")));
        let idle = prw(
            &w,
            T9,
            &[
                "event",
                session_id(Kind::Fix, "ORD-5", "orders", "167"),
                "idle",
            ],
        );
        assert_eq!(idle.code, 0, "{}", idle.err);
        check(&w, T9);
        assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
        check(&w, T9);
        assert_eq!(posts(&w), 1, "once");
    }

    #[test]
    fn with_post_every_reply_off_the_reply_waits_for_the_card() {
        let (w, _) = written(OFF);
        check(&w, T9);
        check(&w, T9);
        assert_eq!(posts(&w), 0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    }

    #[test]
    fn a_thread_that_has_a_reply_of_yours_on_github_gets_nothing() {
        let (w, remote) = written(CONFIG);
        github(&w, &remote, &threads(Some("me")));
        check(&w, T9);
        assert_eq!(posts(&w), 0, "{:?}", w.s.github_seen());
    }

    #[test]
    fn a_reply_of_a_fix_not_pushed_yet_waits_for_its_push() {
        let (w, _) = written(CONFIG);
        let folder = common::gitworld::stage(&w.s, "fix.txt", "the fix\n");
        let fixed = prw(
            &w,
            T0,
            &[
                "settled",
                "orders",
                "167",
                "t-1",
                "fixed",
                "renamed",
                "--reply",
                "Fixed: renamed it.",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        assert_eq!(fixed.code, 0, "{}", fixed.err);
        check(&w, T9);
        assert_eq!(posts(&w), 0, "{:?}", w.s.github_seen());
    }
}

mod reply_answered {
    use crate::common;

    use common::ghworld::{answer, thread_quiet};
    use common::gitworld::{picture, remote, send, stage};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn posts(s: &Sandbox) -> Vec<String> {
        s.github_seen()
            .into_iter()
            .filter(|call| call.contains("addPullRequestReviewThreadReply"))
            .collect()
    }

    #[test]
    fn a_due_reply_on_an_answered_thread_is_dropped_and_the_next_reply_posts() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [
                common::ghworld::user("me"),
                answer(
                    &["api", "graphql"],
                    &["node(id: $thread)", "thread=t-1"],
                    &json!({"data": {"node": {"isResolved": false, "comments": {"nodes": [
                        {"createdAt": "2020-01-01T00:00:00Z", "author": {"login": "ann"}},
                        {"createdAt": "2030-01-01T00:00:00Z", "author": {"login": "me"}}]}}}})
                    .to_string(),
                ),
                thread_quiet(),
                {"call": "POST graphql", "has": ["addPullRequestReviewThreadReply"], "body": {}},
            ]})
            .to_string(),
        );
        let remote = remote(&s);
        send(&s, &[picture(&remote.head, &json!({}))]);
        for (thread, text) in [("t-1", "Fixed: renamed it."), ("t-2", "Fixed: moved it.")] {
            let run = s.prw(&["reply", "orders", "167", thread, text]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        stage(&s, "fix.txt", "the fix\n");

        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.json()["outcome"], "pushed");
        let posted = posts(&s);
        assert_eq!(posted.len(), 1, "{posted:?}");
        assert!(posted[0].contains(r#""thread":"t-2""#), "{posted:?}");

        let _ = s.prw(&["check", "--once"]);
        assert_eq!(posts(&s).len(), 1, "{:?}", posts(&s));
        let late = s.prw(&["reply", "orders", "167", "t-1", "--drop"]);
        assert_eq!(late.code, 1, "{}", late.out);
        assert!(late.err.contains("no drafted reply"), "{}", late.err);
    }
}

mod reply_drop {
    use crate::common;

    use common::ghworld::thread_quiet;
    use common::gitworld::{picture, remote, send, stage};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn posts(s: &Sandbox) -> Vec<String> {
        s.github_seen()
            .into_iter()
            .filter(|call| call.contains("addPullRequestReviewThreadReply"))
            .collect()
    }

    #[test]
    fn a_dropped_draft_is_not_posted_by_the_push_and_a_posted_reply_cannot_be_dropped() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [
                thread_quiet(),
                {"call": "POST graphql", "has": ["addPullRequestReviewThreadReply"], "body": {}},
            ]})
            .to_string(),
        );
        let remote = remote(&s);
        send(&s, &[picture(&remote.head, &json!({}))]);
        for (thread, text) in [("t-1", "Fixed: renamed it."), ("t-2", "Fixed: moved it.")] {
            let run = s.prw(&["reply", "orders", "167", thread, text]);
            assert_eq!(run.code, 0, "{}", run.err);
        }

        let drop = s.prw(&["reply", "orders", "167", "t-1", "--drop"]);
        assert_eq!(drop.code, 0, "{}", drop.err);
        let open = s.prw(&["open", "orders", "167"]).out;
        assert_eq!(open.matches("Your drafted reply").count(), 1, "{open}");
        assert!(open.contains("Fixed: moved it."), "{open}");

        let none = s.prw(&["reply", "orders", "167", "t-1", "--drop"]);
        assert_eq!(
            (none.code, none.err.lines().count()),
            (1, 1),
            "{}",
            none.err
        );
        assert!(none.err.contains("no drafted reply on t-1"), "{}", none.err);
        assert_eq!(
            s.prw(&["open", "orders", "167"])
                .out
                .matches("Your drafted reply")
                .count(),
            1
        );

        stage(&s, "fix.txt", "the fix\n");
        let pushed = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(pushed.json()["outcome"], "pushed");
        let posted = posts(&s);
        assert_eq!(posted.len(), 1, "{posted:?}");
        assert!(posted[0].contains(r#""thread":"t-2""#), "{posted:?}");

        let late = s.prw(&["reply", "orders", "167", "t-2", "--drop"]);
        assert_eq!(late.code, 1, "{}", late.out);
        assert!(late.err.contains("posted"), "{}", late.err);
    }
}

mod reply_in_old_thread {
    use crate::common;

    use crate::fix::pr_fix::{fix_id, github, prw, CONFIG, T0, T10};
    use common::gitworld::remote;
    use common::{wait, World};
    use serde_json::{json, Value};

    const LATER: &str = "2026-12-01T10:00:00Z";
    const REPLY_AT: &str = "2026-11-02T10:30:00Z";

    fn say(id: u64, by: &str, body: &str, at: &str) -> Value {
        json!({"databaseId": id, "author": {"login": by, "name": by.to_uppercase()}, "body": body,
        "url": format!("https://github.com/acme/orders/pull/167#c{id}"), "createdAt": at})
    }

    fn thread(says: &[Value]) -> Value {
        json!({"id": "t-1", "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 3,
        "comments": {"nodes": [says[0].clone()]}, "last": {"nodes": says}})
    }

    fn then_check(w: &World, now: &str) {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn told(w: &World, text: &str) -> usize {
        std::fs::read_to_string(w.log("fix"))
            .unwrap_or_default()
            .matches(text)
            .count()
    }

    fn fix_session_runs_after_checks(w: &World) -> bool {
        (0..3).any(|_| {
            then_check(w, T10);
            let ends = std::time::Instant::now() + std::time::Duration::from_secs(40);
            while std::time::Instant::now() < ends {
                if w.session(fix_id()).is_some() {
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            false
        })
    }

    fn fix_session_lines(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("actions.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains("fix session"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn answered_world() -> (World, crate::common::gitworld::Remote) {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
        then_check(&w, T0);
        let on = prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(on.code, 0, "{}", on.err);
        assert!(
            fix_session_runs_after_checks(&w),
            "the fix session runs; actions.log: {}",
            fix_session_lines(&w)
        );
        (w, remote)
    }

    fn with_thread(w: &World, remote: &crate::common::gitworld::Remote, says: &[Value]) {
        github(
            w,
            remote,
            &json!({"reviewThreads": {"nodes": [thread(says)]}}),
        );
    }

    #[test]
    fn a_reply_in_an_answered_thread_is_shown_told_once_and_waits_for_a_read() {
        let (w, remote) = answered_world();
        let first = say(101, "cy", "Nit: Boolean", "2026-11-02T09:00:00Z");
        with_thread(&w, &remote, std::slice::from_ref(&first));
        then_check(&w, T10);
        let word = prw(
            &w,
            T10,
            &["settled", "orders", "167", "t-1", "no-change", "kept"],
        );
        assert_eq!(word.code, 0, "{}", word.err);
        let mine = say(102, "me", "Kept as it is.", "2026-11-02T10:00:00Z");
        let reply = say(103, "cy", "Could you link the rule?", REPLY_AT);
        with_thread(&w, &remote, &[first, mine, reply]);
        then_check(&w, LATER);
        assert!(
            wait(|| told(&w, "Could you link the rule?") > 0),
            "the reply is told"
        );
        then_check(&w, LATER);
        assert_eq!(told(&w, "Could you link the rule?"), 1, "told twice");
        let open = prw(&w, LATER, &["open", "orders", "167"]);
        assert!(
            open.out.contains(&format!("103 CY at {REPLY_AT}")),
            "{}",
            open.out
        );
        assert!(
            open.out.contains("Could you link the rule?"),
            "{}",
            open.out
        );
        let draft = prw(&w, LATER, &["reply", "orders", "167", "t-1", "x"]);
        assert_ne!(draft.code, 0, "a reply on an unread comment is drafted");
        assert!(draft.err.contains("not read"), "{}", draft.err);
        let ack = prw(&w, LATER, &["ack", "orders", "167", "t-1"]);
        assert_eq!(ack.code, 0, "{}", ack.err);
        let draft = prw(&w, LATER, &["reply", "orders", "167", "t-1", "x"]);
        assert_eq!(draft.code, 0, "{}", draft.err);
    }

    fn kept_word(w: &World) -> String {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.rx()
            .query_row(
                "SELECT value FROM serve WHERE name = 'note:said:orders#167/t-1'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn not_mine_takes_a_comment_id() {
        for id in ["103", "c103"] {
            let (w, remote) = answered_world();
            let says = vec![
                say(101, "cy", "Nit: Boolean", "2026-11-02T09:00:00Z"),
                say(103, "cy", "Could you link the rule?", REPLY_AT),
            ];
            with_thread(&w, &remote, &says);
            then_check(&w, T10);
            let run = prw(
                &w,
                T10,
                &[
                    "settled",
                    "orders",
                    "167",
                    id,
                    "not-mine",
                    "the ticket's session has it",
                ],
            );
            assert_eq!(run.code, 0, "{}", run.err);
            assert_eq!(kept_word(&w), "not changed: the ticket's session has it");
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            let replies: i64 = db
                .rx()
                .query_row("SELECT count(*) FROM replies", [], |row| row.get(0))
                .unwrap();
            assert_eq!(replies, 0, "nothing drafted for GitHub");
        }
    }
}

mod teammates_closed {
    use crate::common;

    use crate::fix::pr_fix::{prw, T0, T10, T9};
    use common::ghworld::{node, open_prs};
    use common::gitworld::kept;
    use common::server::Server;
    use common::World;
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const REVIEW: &str = "MDE3OlB1bGxSZXF1ZXN0UmV2aWV3NzAwMQ==";
    const TEXT: &str = "Please add a test for the empty case before this merges.";

    fn world() -> World {
        let w = World::new(CONFIG);
        let review = json!({"id": REVIEW, "state": "COMMENTED", "body": TEXT,
        "url": "https://github.com/acme/orders/pull/167#pullrequestreview-7001",
        "submittedAt": "2026-11-01T10:00:00Z", "createdAt": "2026-11-01T10:00:00Z",
        "author": {"login": "ann", "__typename": "User"}, "commit": {"oid": "a000167"}});
        let fields = json!({"comments": {"nodes": []}, "reviews": {"nodes": [review]}});
        open_prs(
            &w.s,
            &[(167, node(167, "me", "ORD-5 Add the thing", &fields))],
        );
        check(&w);
        w
    }

    fn check(w: &World) {
        let run = w.run(&[], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn from_reviewers(server: &Server) -> Value {
        let said = server.api("GET", "/api/status", &json!({}));
        assert_eq!(said.code, 200, "{}", said.body);
        said.json()["myPrs"][0]["fromReviewers"].clone()
    }

    fn mark(server: &Server, mark: &str) {
        let said = server.api(
            "POST",
            "/api/teamcomments/mark",
            &json!({"repo": "orders", "pr": 167, "id": REVIEW, "mark": mark}),
        );
        assert_eq!(said.code, 200, "{}", said.body);
        assert_eq!(said.json()["ok"], true, "{}", said.body);
    }

    #[test]
    fn mark_done_or_not_relevant_closes_the_comment_in_the_card_and_its_count() {
        for word in ["done", "not relevant"] {
            let w = world();
            let server = Server::start(&w.s, &[]);
            assert_eq!(from_reviewers(&server)["count"], 1);
            mark(&server, word);
            let after = from_reviewers(&server);
            assert_eq!(after["count"], 0, "{word}: {after}");
            assert_eq!(after["threads"][0]["mark"], word, "{after}");
            server.stop();
        }
    }

    #[test]
    fn left_as_is_and_a_mark_taken_off_leave_the_comment_open() {
        let w = world();
        let server = Server::start(&w.s, &[]);
        mark(&server, "left as is");
        assert_eq!(from_reviewers(&server)["count"], 1);
        mark(&server, "done");
        assert_eq!(from_reviewers(&server)["count"], 0);
        mark(&server, "");
        assert_eq!(from_reviewers(&server)["count"], 1);
        server.stop();
    }

    #[test]
    fn a_comment_marked_done_no_longer_keeps_the_pr_in_fixing() {
        let w = world();
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        let server = Server::start(&w.s, &[]);
        mark(&server, "done");
        settle_in_fixing(&w);
        server.stop();
    }

    fn settle_in_fixing(w: &World) {
        common::auto_on(&w.s, "orders#167");
        for now in [T0, T9, T10] {
            let run = prw(w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
    }

    fn not_changed(w: &World, posted: bool) {
        let said = w.s.prw(&[
            "settled",
            "orders",
            "167",
            REVIEW,
            "no-change",
            "the empty case is in the head",
            "--reply",
            "The empty case is tested in the head.",
        ]);
        assert_eq!(said.code, 0, "{}{}", said.out, said.err);
        if posted {
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            db.write(|tx| {
                tx.exec(
                    "UPDATE states SET state = 'posted', since = unixepoch('2026-11-02T10:09:00Z')
                 WHERE tbl = 'say' AND key LIKE 'orders#167/reply/%'",
                    [],
                )
            })
            .unwrap();
        }
    }

    #[test]
    fn a_posted_not_changed_reply_settles_a_comment_that_only_comments() {
        let w = world();
        let server = Server::start(&w.s, &[]);
        not_changed(&w, true);
        check(&w);
        let after = from_reviewers(&server);
        assert_eq!(after["count"], 0, "{after}");
        assert_eq!(after["threads"][0]["noted"], true, "{after}");
        settle_in_fixing(&w);
        server.stop();
    }

    #[test]
    fn a_not_changed_reply_not_posted_yet_leaves_the_comment_open() {
        let w = world();
        let server = Server::start(&w.s, &[]);
        not_changed(&w, false);
        check(&w);
        assert_eq!(from_reviewers(&server)["count"], 1);
        server.stop();
    }
}

mod teammates_comments {
    use crate::common;

    use common::ghworld::{node, open_prs};
    use common::server::Server;
    use common::World;
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn comment(id: &str, by: &str, at: &str, body: &str) -> Value {
        let kind = if by.ends_with("[bot]") { "Bot" } else { "User" };
        json!({"id": id, "url": format!("https://github.com/acme/orders/pull/167#issuecomment-{id}"),
        "createdAt": at, "body": body, "isMinimized": false, "author": {"login": by, "__typename": kind}})
    }

    fn review(id: &str, by: &str, state: &str, body: &str) -> Value {
        json!({"id": id, "url": format!("https://github.com/acme/orders/pull/167#pullrequestreview-{id}"),
        "state": state, "body": body, "submittedAt": "2026-11-01T10:00:00Z", "createdAt": "2026-11-01T10:00:00Z",
        "author": {"login": by, "__typename": "User"}, "commit": {"oid": "a000167"}})
    }

    fn mine(comments: &[Value], reviews: &[Value]) -> Value {
        node(
            167,
            "me",
            "ORD-5 Add the thing",
            &json!({"comments": {"nodes": comments}, "reviews": {"nodes": reviews}}),
        )
    }

    fn card(server: &Server) -> Value {
        let said = server.api("GET", "/api/status", &json!({}));
        assert_eq!(said.code, 200, "{}", said.body);
        said.json()["myPrs"][0].clone()
    }

    fn check(w: &World) {
        let run = w.run(&[], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn the_conversation_and_a_reviews_text_show_and_a_reply_answers_only_the_comment_it_names() {
        let w = World::new(CONFIG);
        let says = vec![
            comment("IC_1", "lena", "2026-11-01T10:00:00Z", "Rename the flag."),
            comment("IC_2", "omar", "2026-11-01T10:01:00Z", "Why a count?"),
            comment(
                "IC_3",
                "me",
                "2026-11-01T10:02:00Z",
                "> Rename the flag.\n\nDone.",
            ),
            comment(
                "IC_4",
                "ci[bot]",
                "2026-11-01T10:03:00Z",
                "Coverage fell by a lot of points.",
            ),
            comment(
                "IC_5",
                "ann",
                "2026-11-01T10:04:00Z",
                "Rebased on main 1a2b3c4: <!-- pr-watch:note -->",
            ),
        ];
        let reviews = vec![
            review(
                "R_1",
                "lena",
                "CHANGES_REQUESTED",
                "Please rename the flag and add a test for it.",
            ),
            review("R_2", "ann", "APPROVED", "LGTM"),
        ];
        open_prs(&w.s, &[(167, mine(&says, &reviews))]);
        check(&w);
        let server = Server::start(&w.s, &[]);
        let from = card(&server)["fromReviewers"].clone();
        let threads = from["threads"].as_array().unwrap();
        let kinds: Vec<(&str, &str)> = threads
            .iter()
            .map(|t| (t["id"].as_str().unwrap(), t["kind"].as_str().unwrap()))
            .collect();
        assert_eq!(
            kinds,
            [
                ("IC_1", "conversation"),
                ("R_1", "review"),
                ("IC_2", "conversation")
            ],
            "a bot, PR Watch's own post, a short LGTM and your own are left out: {from}"
        );
        assert_eq!(threads[0]["comments"][0]["text"], "Rename the flag.");
        assert_eq!(threads[0]["answered"], true, "your quote names the first");
        assert_eq!(threads[2]["answered"], false, "the second stays open");
        assert_eq!(from["count"], 2, "an answered one is not counted: {from}");
        server.stop();
    }

    #[test]
    fn an_approving_reviews_note_your_session_settled_with_not_changed_is_muted() {
        let w = World::new(CONFIG);
        let note = "Looks good overall, though the name could be shorter if you like.";
        open_prs(
            &w.s,
            &[(167, mine(&[], &[review("R_9", "ann", "APPROVED", note)]))],
        );
        check(&w);
        let server = Server::start(&w.s, &[]);
        assert_eq!(card(&server)["fromReviewers"]["count"], 1);
        let said = w.s.prw(&[
            "settled",
            "orders",
            "167",
            "R_9",
            "no-change",
            "the name is fine",
        ]);
        assert_eq!(said.code, 0, "{}{}", said.out, said.err);
        check(&w);
        let after = card(&server)["fromReviewers"].clone();
        assert_eq!(after["count"], 0, "{after}");
        assert_eq!(after["threads"].as_array().unwrap().len(), 0, "{after}");
        server.stop();
    }
}

mod teammates_post {
    use crate::common;

    use common::ghworld::answer;
    use common::gitworld::{picture, remote, send, stage};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const OLD: &str = "2020-01-01T00:00:00Z";
    const NEWER: &str = "2099-01-01T00:00:00Z";
    const ISSUE: &str = "repos/acme/orders/issues/167/comments";

    fn said(by: &str, at: &str, body: &str) -> Value {
        let id = if by == "lena" { "IC_1" } else { "IC_9" };
        json!({"id": id, "url": format!("https://github.com/acme/orders/pull/167#issuecomment-{id}"),
        "createdAt": at, "body": body, "author": {"login": by, "__typename": "User"}})
    }

    fn world(s: &Sandbox, line: &[Value], conversation: &[Value]) {
        s.world(
            &json!({"answers": [
                common::ghworld::user("me"),
                answer(&["api", "graphql"], &["node(id: $thread)"], &json!({"data": {"node": {
                    "__typename": "PullRequestReviewThread", "isResolved": false,
                    "comments": {"nodes": line}}}}).to_string()),
                answer(&["api", "graphql"], &["again:"], &json!({"data": {"repository": {"again": crate::common::ghworld::whole_node(
                    json!({"comments": {"nodes": conversation}}))}}}).to_string()),
                {"call": "POST graphql", "has": ["addPullRequestReviewThreadReply"], "body": {}},
                {"call": format!("POST {ISSUE}"), "body": {"id": 7001}},
            ]})
            .to_string(),
        );
    }

    fn conversation_thread() -> Value {
        json!({"id": "IC_1", "by": "lena", "name": "Lena", "path": "", "line": 0, "kind": "conversation",
        "body": "Rename the flag.", "url": "https://github.com/acme/orders/pull/167#issuecomment-IC_1", "at": OLD})
    }

    fn calls(s: &Sandbox, word: &str) -> Vec<String> {
        s.github_seen()
            .into_iter()
            .filter(|call| call.contains(word))
            .collect()
    }

    fn pushed(s: &Sandbox, thread: &str, extra: &Value) {
        s.config(CONFIG);
        let remote = remote(s);
        send(s, &[picture(&remote.head, extra)]);
        let run = s.prw(&["reply", "orders", "167", thread, "Renamed it."]);
        assert_eq!(run.code, 0, "{}", run.err);
        stage(s, "fix.txt", "the fix\n");
        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.json()["outcome"], "pushed");
    }

    #[test]
    fn nothing_goes_to_a_line_thread_that_has_a_newer_teammate_comment() {
        let s = Sandbox::new(PRW);
        world(
            &s,
            &[
                said("ann", OLD, "why?"),
                said("ann", NEWER, "and also this?"),
            ],
            &[],
        );
        pushed(&s, "t-1", &json!({}));
        assert!(
            s.github_seen()
                .iter()
                .filter(|call| call.contains("node(id: $thread)"))
                .count()
                == 1,
            "the thread is read again first"
        );
        assert!(
            calls(&s, "addPullRequestReviewThreadReply").is_empty(),
            "{:?}",
            s.github_seen()
        );
    }

    #[test]
    fn nothing_goes_to_a_line_thread_where_a_reply_of_yours_is_there_already() {
        let s = Sandbox::new(PRW);
        world(
            &s,
            &[said("ann", OLD, "why?"), said("me", NEWER, "Because.")],
            &[],
        );
        pushed(&s, "t-1", &json!({}));
        assert!(
            calls(&s, "addPullRequestReviewThreadReply").is_empty(),
            "{:?}",
            s.github_seen()
        );
    }

    #[test]
    fn a_line_thread_with_nothing_new_gets_its_reply_once() {
        let s = Sandbox::new(PRW);
        world(&s, &[said("ann", OLD, "why?")], &[]);
        pushed(&s, "t-1", &json!({}));
        assert_eq!(calls(&s, "addPullRequestReviewThreadReply").len(), 1);
    }

    #[test]
    fn a_reply_in_the_conversation_names_its_comment_and_goes_once() {
        let s = Sandbox::new(PRW);
        world(&s, &[], &[said("lena", OLD, "Rename the flag.")]);
        pushed(
            &s,
            "IC_1",
            &json!({"threads": [conversation_thread()], "teammate_comments": 1}),
        );
        let posted = calls(&s, ISSUE);
        assert_eq!(posted.len(), 1, "{:?}", s.github_seen());
        assert!(
        posted[0].contains(
            "> [lena](https://github.com/acme/orders/pull/167#issuecomment-IC_1): Rename the flag."
        ),
        "{}",
        posted[0]
    );
        assert!(posted[0].contains("Renamed it."), "{}", posted[0]);
        assert!(
            calls(&s, "addPullRequestReviewThreadReply").is_empty(),
            "not a thread reply"
        );
    }

    #[test]
    fn an_answer_to_a_conversation_comment_is_posted_when_someone_else_commented_later() {
        let s = Sandbox::new(PRW);
        world(
            &s,
            &[],
            &[
                said("lena", OLD, "Rename the flag."),
                said("kim", NEWER, "I disagree."),
            ],
        );
        pushed(
            &s,
            "IC_1",
            &json!({"threads": [conversation_thread()], "teammate_comments": 1}),
        );
        assert_eq!(calls(&s, ISSUE).len(), 1, "{:?}", s.github_seen());
    }

    #[test]
    fn nothing_goes_to_a_conversation_comment_with_a_reply_already() {
        let s = Sandbox::new(PRW);
        world(
            &s,
            &[],
            &[
                said("lena", OLD, "Rename the flag."),
                said("me", NEWER, "> Rename the flag.\n\nSure."),
            ],
        );
        pushed(
            &s,
            "IC_1",
            &json!({"threads": [conversation_thread()], "teammate_comments": 1}),
        );
        assert!(calls(&s, ISSUE).is_empty(), "{:?}", s.github_seen());
    }
}

mod waiting_reply_ends {
    use crate::common;

    use common::ghworld::answer;
    use common::gitworld::{picture, remote, send, stage};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "review_level": "comments",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const OLD: &str = "2020-01-01T00:00:00Z";
    const NEWER: &str = "2099-01-01T00:00:00Z";
    const THREADS: [&str; 3] = ["t-1", "t-2", "t-3"];
    const POST: &str = "addPullRequestReviewThreadReply";

    fn read(thread: &str, node: &Value) -> Value {
        answer(
            &["api", "graphql"],
            &["node(id: $thread)", &format!("thread={thread}")],
            &json!({"data": {"node": node}}).to_string(),
        )
    }

    fn quiet() -> Value {
        json!({"isResolved": false, "comments": {"nodes": [
        {"createdAt": OLD, "author": {"login": "ann"}}]}})
    }

    fn world(s: &Sandbox, first: &Value, post_first: Option<Value>) {
        let mut answers = vec![
            common::ghworld::user("me"),
            read("t-1", first),
            read("t-2", &quiet()),
            read("t-3", &quiet()),
        ];
        answers.extend(post_first);
        answers.push(json!({"call": "POST graphql", "has": [POST], "body": {}}));
        s.world(&json!({ "answers": answers }).to_string());
    }

    fn three_threads(head: &str) -> Value {
        let say = |id: &str| json!({"id": id, "by": "ann", "name": "Ann", "path": "b.txt", "line": 1, "body": "why?"});
        picture(head, &json!({"threads": THREADS.map(say)}))
    }

    fn pushed(s: &Sandbox) {
        s.config(CONFIG);
        let remote = remote(s);
        send(s, &[three_threads(&remote.head)]);
        for thread in THREADS {
            let run = s.prw(&[
                "reply",
                "orders",
                "167",
                thread,
                &format!("Done in {thread}."),
            ]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        stage(s, "fix.txt", "the fix\n");
        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.json()["outcome"], "pushed");
    }

    fn posts(s: &Sandbox) -> Vec<String> {
        s.github_seen()
            .into_iter()
            .filter(|call| call.contains(POST))
            .collect()
    }

    fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    fn count(s: &Sandbox, sql: &str) -> i64 {
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.rx().query_row(sql, [], |row| row.get(0)).unwrap()
    }

    fn rows(s: &Sandbox, thread: &str) -> i64 {
        count(
            s,
            &format!(
                "SELECT count(*) FROM replies r JOIN states s ON s.tbl = 'say'
                 AND s.key = r.key || '/reply/' || r.id
                 WHERE r.thread = '{thread}' AND s.state NOT IN ('posted', 'dropped')"
            ),
        )
    }

    fn kept_reply(db: &prw_store::store::Db, thread: &str, state: &str) {
        db.write(|tx| {
            tx.exec(
                "INSERT INTO replies (key, thread, body, at) VALUES ('orders#167', ?1, 'x', 1)",
                [thread],
            )
        })
        .unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES ('say', 'orders#167/reply/' || last_insert_rowid(), ?1, 1, 1, 'app', 'kept')",
                [state],
            )
        })
        .unwrap();
    }

    fn the_other_two_went_up(s: &Sandbox) {
        let posted = posts(s);
        assert_eq!(posted.len(), 2, "{posted:?}");
        assert!(
            posted[0].contains(r#""thread":"t-2""#) && posted[1].contains(r#""thread":"t-3""#),
            "{posted:?}"
        );
    }

    #[test]
    fn a_gone_thread_is_dropped_and_the_replies_after_it_go_up_in_the_same_check() {
        let s = Sandbox::new(PRW);
        world(&s, &Value::Null, None);
        pushed(&s);
        the_other_two_went_up(&s);
        assert_eq!(rows(&s, "t-1"), 0);
        assert!(
            actions(&s).contains("orders#167: reply in t-1 dropped"),
            "{}",
            actions(&s)
        );
    }

    #[test]
    fn a_resolved_thread_is_dropped_and_the_replies_after_it_go_up_in_the_same_check() {
        let s = Sandbox::new(PRW);
        world(
            &s,
            &json!({"isResolved": true, "comments": {"nodes": []}}),
            None,
        );
        pushed(&s);
        the_other_two_went_up(&s);
        assert_eq!(rows(&s, "t-1"), 0);
        assert!(
            actions(&s).contains("it is resolved on GitHub"),
            "{}",
            actions(&s)
        );
    }

    #[test]
    fn a_newer_teammate_comment_holds_only_its_own_reply() {
        let s = Sandbox::new(PRW);
        let newer = json!({"isResolved": false, "comments": {"nodes": [
        {"createdAt": NEWER, "author": {"login": "ann"}}]}});
        world(&s, &newer, None);
        pushed(&s);
        the_other_two_went_up(&s);
        assert_eq!(rows(&s, "t-1"), 1, "it waits for a new word");
        assert!(
            actions(&s).contains("a reply waits: ann commented after"),
            "{}",
            actions(&s)
        );
    }

    #[test]
    fn a_network_failure_on_the_first_reply_stops_the_loop() {
        let s = Sandbox::new(PRW);
        let down = json!({"call": "POST graphql", "has": [POST, "thread=t-1"], "drop": true});
        world(&s, &quiet(), Some(down));
        pushed(&s);
        let calls = s.github_seen();
        assert!(
            calls.iter().all(|call| !call.contains(r#""thread":"t-2""#)),
            "{calls:?}"
        );
        assert_eq!(rows(&s, "t-1") + rows(&s, "t-2") + rows(&s, "t-3"), 3);
    }

    fn unsent(s: &Sandbox) -> String {
        s.config(CONFIG);
        let remote = remote(s);
        s.world(&json!({"answers": []}).to_string());
        send(s, &[three_threads(&remote.head)]);
        common::gitworld::keep_auto_push(s, false);
        let run = s.prw(&["reply", "orders", "167", "t-1", "Done."]);
        assert_eq!(run.code, 0, "{}", run.err);
        stage(s, "fix.txt", "the fix\n");
        let note = s.home().join("note.md");
        std::fs::write(&note, "1. Fixed it.\n").unwrap();
        let run = s.prw(&[
            "fixes-staged",
            "orders",
            "167",
            "--note",
            &note.to_string_lossy(),
            "--json",
        ]);
        assert_eq!(run.json()["outcome"], "staged", "{}", run.err);
        assert_eq!(count(s, "SELECT count(*) FROM staged"), 1);
        assert_eq!(
            count(
                s,
                "SELECT count(*) FROM serve WHERE name = 'note:push_note:orders#167'"
            ),
            1
        );
        remote.head
    }

    #[test]
    fn a_merged_pr_has_no_unposted_reply_staged_row_or_push_note_after_its_end_move() {
        let s = Sandbox::new(PRW);
        let head = unsent(&s);
        send(&s, &[picture(&head, &json!({"merged": true}))]);
        assert_eq!(rows(&s, "t-1"), 0);
        assert_eq!(count(&s, "SELECT count(*) FROM staged"), 0);
        assert_eq!(
            count(
                &s,
                "SELECT count(*) FROM serve WHERE name LIKE 'note:push_note%'"
            ),
            0
        );
    }

    #[test]
    fn a_pr_that_ended_before_is_cleared_at_the_next_check() {
        let s = Sandbox::new(PRW);
        let head = unsent(&s);
        send(&s, &[picture(&head, &json!({"merged": true}))]);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        kept_reply(&db, "t-2", "due");
        db.write(|tx| {
            tx.exec(
            "INSERT INTO staged (key, folder, head, at) VALUES ('orders#167', '/x', 'a000001', 1)",
            [],
        )
        })
        .unwrap();
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(rows(&s, "t-2"), 0);
        assert_eq!(count(&s, "SELECT count(*) FROM staged"), 0);
        assert!(posts(&s).is_empty(), "{:?}", s.github_seen());
    }

    #[test]
    fn prune_leaves_no_reply_or_staged_row_of_a_forgotten_key() {
        let s = Sandbox::new(PRW);
        let head = unsent(&s);
        send(&s, &[picture(&head, &json!({"merged": true}))]);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        kept_reply(&db, "t-2", "posted");
        db.write(|tx| {
            tx.exec(
            "INSERT INTO staged (key, folder, head, at) VALUES ('orders#167', '/x', 'a000001', 1)",
            [],
        )
        })
        .unwrap();
        db.write(|tx| {
            tx.exec(
                "UPDATE states SET since = 1 WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
            )
        })
        .unwrap();
        drop(db);
        let run = s.prw(&["daily"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            count(&s, "SELECT count(*) FROM replies WHERE key = 'orders#167'"),
            0
        );
        assert_eq!(
            count(&s, "SELECT count(*) FROM staged WHERE key = 'orders#167'"),
            0
        );
    }

    const NOTE_POST: &str = "issues/167/comments";

    fn note_posts(s: &Sandbox) -> usize {
        s.github_seen()
            .iter()
            .filter(|call| call.starts_with(&format!("POST repos/acme/orders/{NOTE_POST}")))
            .count()
    }

    fn note_reads() -> [Value; 2] {
        [
            json!({"call": "POST graphql", "has": ["again: pullRequest"],
                "body": {"data": {"repository": {"again": {"state": "OPEN"}}}}}),
            json!({"call": "POST graphql", "has": ["reviews(last: 100)"],
            "body": {"data": {"repository": {"pullRequest": {
                "reviews": {"nodes": []},
                "comments": {"nodes": []}
            }}}}}),
        ]
    }

    fn note_pushed(s: &Sandbox, take_it: bool) -> String {
        s.config(CONFIG);
        let remote = remote(s);
        let no = json!({"call": format!("POST repos/acme/orders/{NOTE_POST}"), "status": 502, "body": {"message": "Bad Gateway"}});
        let yes =
            json!({"call": format!("POST repos/acme/orders/{NOTE_POST}"), "body": {"id": 7001}});
        let mut answers = vec![if take_it { yes } else { no }];
        answers.extend(note_reads());
        s.world(&json!({"answers": answers}).to_string());
        send(s, &[picture(&remote.head, &json!({}))]);
        stage(s, "fix.txt", "the fix\n");
        let note = s.home().join("note.md");
        std::fs::write(&note, "1. Fixed it.\n").unwrap();
        let run = s.prw(&[
            "fixes-staged",
            "orders",
            "167",
            "--note",
            &note.to_string_lossy(),
            "--json",
        ]);
        assert_eq!(run.json()["outcome"], "pushed", "{}", run.err);
        remote.head
    }

    #[test]
    fn a_failed_note_post_keeps_the_note_and_the_next_check_posts_it_once() {
        let s = Sandbox::new(PRW);
        let head = note_pushed(&s, false);
        assert_eq!(note_posts(&s), 1);
        assert_eq!(
            count(
                &s,
                "SELECT count(*) FROM serve WHERE name = 'note:push_note:orders#167'"
            ),
            1
        );

        let yes =
            json!({"call": format!("POST repos/acme/orders/{NOTE_POST}"), "body": {"id": 7001}});
        let mut world = common::ghworld::before_a_push(&[167]);
        world.insert(0, yes);
        world.extend(note_reads());
        let mine = common::ghworld::mine(167, (&head, common::gitworld::BRANCH, "main"), "clean");
        common::ghworld::open_prs_with(&s, &[mine], world);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(note_posts(&s), 2, "{:?}", s.github_seen());
        assert_eq!(
            count(
                &s,
                "SELECT count(*) FROM serve WHERE name LIKE 'note:push_note%'"
            ),
            0
        );
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(note_posts(&s), 2, "a posted note is not posted twice");
    }

    #[test]
    fn a_posted_note_is_gone_and_is_not_posted_twice() {
        let s = Sandbox::new(PRW);
        note_pushed(&s, true);
        assert_eq!(note_posts(&s), 1);
        assert_eq!(
            count(
                &s,
                "SELECT count(*) FROM serve WHERE name LIKE 'note:push_note%'"
            ),
            0
        );
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(note_posts(&s), 1);
    }

    #[test]
    fn a_reply_found_already_posted_is_unsure_no_more() {
        let s = Sandbox::new(PRW);
        let mine = json!({"isResolved": false, "comments": {"nodes": [
        {"createdAt": OLD, "author": {"login": "ann"}}, {"createdAt": NEWER, "author": {"login": "me"}}]}});
        world(&s, &mine, None);
        s.config(CONFIG);
        let remote = remote(&s);
        send(&s, &[three_threads(&remote.head)]);
        let run = s.prw(&["reply", "orders", "167", "t-1", "Done in t-1."]);
        assert_eq!(run.code, 0, "{}", run.err);
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| tx.exec(
            "UPDATE states SET state = 'unsure' WHERE tbl = 'say' AND key LIKE 'orders#167/reply/%'",
            [],
        ))
        .unwrap();
        drop(db);
        stage(&s, "fix.txt", "the fix\n");
        let run = s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.json()["outcome"], "pushed");
        assert_eq!(rows(&s, "t-1"), 0);
        assert_eq!(
            count(
                &s,
                "SELECT count(*) FROM states WHERE tbl = 'say' AND state = 'unsure'"
            ),
            0
        );
    }
}

mod waiting_word {
    use crate::common;

    use common::ghworld::thread_quiet;
    use common::gitworld::{picture, remote, send, stage};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const AT: [(&str, &str); 2] = [
        ("PRW_NOW", "2026-11-09T15:08:00Z"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
    ];

    fn world(s: &Sandbox, reads: bool) {
        let mut answers = vec![json!({
            "call": "POST graphql",
            "has": ["addPullRequestReviewThreadReply"],
            "body": {}
        })];
        if reads {
            answers.insert(0, thread_quiet());
        }
        s.world(&json!({ "answers": answers }).to_string());
    }

    fn start(s: &Sandbox, reads: bool) {
        s.config(CONFIG);
        world(s, reads);
        let remote = remote(s);
        send(s, &[picture(&remote.head, &json!({}))]);
    }

    fn waiting(s: &Sandbox) -> String {
        let run = s.prw_with(&AT, "", &["waiting", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        run.out
    }

    fn reply(s: &Sandbox, thread: &str) {
        let run = s.prw(&["reply", "orders", "167", thread, "Fixed: renamed it."]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn push(s: &Sandbox, extra: &[&str]) {
        stage(s, "fix.txt", "the fix\n");
        let mut words = vec!["fixes-staged", "orders", "167", "--json"];
        words.extend(extra);
        let run = s.prw_with(&AT, "", &words);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn a_posted_reply_says_posted_with_its_time() {
        let s = Sandbox::new(PRW);
        start(&s, true);
        reply(&s, "t-1");
        push(&s, &[]);

        assert_eq!(waiting(&s).trim(), "reply in t-1: posted 15:08");
    }

    #[test]
    fn a_written_reply_waits_for_a_push() {
        let s = Sandbox::new(PRW);
        start(&s, false);
        common::gitworld::keep_auto_push(&s, false);
        reply(&s, "t-1");
        push(&s, &[]);
        assert_eq!(
            waiting(&s).lines().collect::<Vec<_>>(),
            [
                "reply in t-1: written, posts with the next push",
                "push: staged, pushes when the lease is clear"
            ]
        );
    }

    #[test]
    fn a_reply_the_push_made_due_but_github_did_not_take_posts_at_the_next_check() {
        let s = Sandbox::new(PRW);
        start(&s, false);
        reply(&s, "t-1");
        push(&s, &[]);

        assert_eq!(
            waiting(&s).trim(),
            "reply in t-1: due, posts at the next check"
        );
    }

    #[test]
    fn a_staged_push_and_a_kept_note_are_both_listed() {
        let s = Sandbox::new(PRW);
        start(&s, true);
        common::gitworld::keep_auto_push(&s, false);
        let note = s.home().join("note.md");
        std::fs::write(&note, "1. Renamed it.\n").unwrap();
        push(&s, &["--note", &note.to_string_lossy()]);

        assert_eq!(
            waiting(&s).lines().collect::<Vec<_>>(),
            [
                "push: staged, pushes when the lease is clear",
                "push note: written, posts with the next push"
            ]
        );
    }

    #[test]
    fn a_pr_with_nothing_says_nothing_waits() {
        let s = Sandbox::new(PRW);
        start(&s, true);

        assert_eq!(waiting(&s).trim(), "nothing waits");
    }

    #[test]
    fn the_word_changes_no_row() {
        let s = Sandbox::new(PRW);
        start(&s, false);
        common::gitworld::keep_auto_push(&s, false);
        reply(&s, "t-1");
        push(&s, &[]);
        let rows = || {
            let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
            ["replies", "staged", "serve"]
                .map(|table| {
                    db.rx()
                        .query_map(&format!("SELECT * FROM {table}"), [], |row| {
                            let width = row.as_ref().column_count();
                            Ok((0..width)
                                .map(|at| format!("{:?}", row.get_ref(at).unwrap()))
                                .collect::<Vec<_>>())
                        })
                        .unwrap()
                })
                .to_vec()
        };
        let before = rows();
        let first = waiting(&s);
        assert_eq!(waiting(&s), first);
        assert_eq!(rows(), before);
    }

    #[test]
    fn two_posting_runs_at_once_post_a_drafted_reply_once() {
        let s = Sandbox::new(PRW);
        start(&s, false);
        reply(&s, "t-1");
        push(&s, &[]);
        let slow = json!({
            "call": "POST graphql",
            "has": ["addPullRequestReviewThreadReply"],
            "body": {},
            "sleep_ms": 3000
        });
        s.world(&json!({ "answers": [thread_quiet(), slow] }).to_string());

        let post = || s.prw(&["post-replies", "orders", "167"]);
        std::thread::scope(|runs| {
            let first = runs.spawn(post);
            let second = post();
            assert_eq!(second.code, 0, "{}", second.err);
            assert_eq!(first.join().unwrap().code, 0);
        });

        let posts = s
            .github_seen()
            .iter()
            .filter(|call| {
                call.contains("addPullRequestReviewThreadReply") && call.contains("Fixed: renamed")
            })
            .count();
        let log = std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap();
        assert_eq!(posts, 1, "{log}");
    }

    #[test]
    fn the_fix_build_and_review_sessions_may_run_it_and_the_others_may_not() {
        let s = Sandbox::new(PRW);
        for (kind, line, allowed) in [
            ("fix", "- `ticket-workflow waiting`", true),
            ("build", "- `ticket-workflow waiting`", true),
            ("review", "- `pr-watch waiting`", true),
            ("plan", "- `ticket-workflow waiting`", false),
            ("check", "- `ticket-workflow waiting`", false),
        ] {
            let words = s.prw(&["guard", "words", kind]);
            assert_eq!(words.code, 0, "{}", words.err);
            let listed = words.out.lines().any(|one| one.starts_with(line));
            assert_eq!(listed, allowed, "{kind}: {}", words.out);
        }
    }
}

mod reader_waits {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use crate::fix::pr_fix::{prw, T0, T10, T20, T9};
    use common::ghworld::{
        answer, approved_on_main, before_a_push, node, open_list, thread_quiet, world_for,
    };
    use common::gitworld::{kept, remote, Remote, BRANCH, TITLE};
    use common::World;
    use serde_json::{json, Value};

    const ON: &str = r#"{"me": "me", "check_interval": 0, "auto_merge": {"on": true},
    "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
    const SWITCH_OFF: &str = r#"{"me": "me", "check_interval": 0, "auto_merge": {"on": true},
    "post_every_reply": {"on": false}, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
    const ASKED: &str = "2026-11-02T09:00:00Z";
    const REPLIED: &str = "2026-11-02T10:09:30Z";
    const WAITS: &str = "waits for ann to read your reply";

    fn says(id: u64, by: &str, kind: &str, at: &str) -> Value {
        json!({"databaseId": id, "author": {"login": by, "name": by, "__typename": kind},
        "body": "why?", "url": format!("https://github.com/acme/orders/pull/167#r{id}"), "createdAt": at})
    }

    fn thread(resolved: bool, said: &[Value]) -> Value {
        json!({"id": "t-1", "isResolved": resolved, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": [said[0].clone()]}, "last": {"nodes": said}})
    }

    fn approval(by: &str, head: &str, at: &str) -> Value {
        json!({"author": {"login": by}, "state": "APPROVED", "commit": {"oid": head}, "submittedAt": at})
    }

    struct Read {
        said: Vec<Value>,
        resolved: bool,
        reviews: Vec<Value>,
        talk: Vec<Value>,
        gone: bool,
    }

    impl Read {
        fn asked() -> Read {
            Read {
                said: vec![says(1, "ann", "User", ASKED)],
                resolved: false,
                reviews: Vec::new(),
                talk: Vec::new(),
                gone: false,
            }
        }

        fn answered() -> Read {
            let mut read = Read::asked();
            read.said.push(says(2, "me", "User", REPLIED));
            read
        }

        fn put(&self, w: &World, remote: &Remote) {
            let mut reviews = vec![
                json!({"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": remote.head}}),
                approval("bob", &remote.head, "2026-11-02T08:00:00Z"),
            ];
            reviews.extend(self.reviews.clone());
            let threads: Vec<Value> = if self.gone {
                Vec::new()
            } else {
                vec![thread(self.resolved, &self.said)]
            };
            let mut fields = json!({"headRefOid": remote.head, "headRefName": BRANCH,
            "reviewThreads": {"nodes": threads}, "reviews": {"nodes": reviews},
            "comments": {"nodes": self.talk}});
            approved_on_main(&mut fields);
            let mut answers = before_a_push(&[167]);
            answers.extend([
                thread_quiet(),
                answer(
                    &["api", "graphql"],
                    &["addPullRequestReviewThreadReply"],
                    "{}",
                ),
                json!({"call": "PUT repos/acme/orders/pulls/", "has": ["/merge"], "body": {}}),
                open_list("acme/orders", &[167]),
                answer(
                    &["api", "graphql"],
                    &["name=orders"],
                    &world_for(&[(167, node(167, "me", TITLE, &fields))]).to_string(),
                ),
            ]);
            w.s.world(&json!({ "answers": answers }).to_string());
        }
    }

    fn check(w: &World, now: &str) {
        let run = prw(w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn calls(w: &World, word: &str) -> usize {
        w.s.github_seen()
            .iter()
            .filter(|call| call.contains(word))
            .count()
    }

    fn card(w: &World) -> Value {
        w.s.prw(&["cards", "--json"]).json()["cards"][0].clone()
    }

    fn line(w: &World) -> String {
        card(w)["merge"]["text"].as_str().unwrap_or_default().into()
    }

    fn went_idle(w: &World, now: &str) {
        let idle = prw(
            w,
            now,
            &[
                "event",
                session_id(Kind::Fix, "ORD-5", "orders", "167"),
                "idle",
            ],
        );
        assert_eq!(idle.code, 0, "{}", idle.err);
    }

    fn said_no(w: &World, remote: &Remote, by_card: bool) {
        common::auto_on(&w.s, "orders#167");
        Read::asked().put(w, remote);
        check(w, T0);
        let ack = prw(w, T0, &["ack", "orders", "167", "t-1"]);
        assert_eq!(ack.code, 0, "{}", ack.err);
        let said = prw(
            w,
            T0,
            &[
                "settled",
                "orders",
                "167",
                "t-1",
                "no-change",
                "outside the ticket",
                "--reply",
                "Not in this PR.",
            ],
        );
        assert_eq!(said.code, 0, "{}", said.err);
        assert_eq!(calls(w, "addPullRequestReviewThreadReply"), 0);
        if by_card {
            let server = common::server::Server::start(&w.s, &[]);
            let sent = server.api(
                "POST",
                "/api/teamcomments/post",
                &json!({"repo": "orders", "pr": 167, "id": "t-1"}),
            );
            assert_eq!(sent.json()["ok"], true, "{}", sent.body);
            server.stop();
        } else {
            check(w, T9);
        }
        assert_eq!(
            calls(w, "addPullRequestReviewThreadReply"),
            1,
            "{:?}",
            w.s.github_seen()
        );
    }

    fn posted(config: &str) -> (World, Remote) {
        let w = World::new(config);
        let remote = remote(&w.s);
        said_no(&w, &remote, config == SWITCH_OFF);
        (w, remote)
    }

    fn after_the_reply(w: &World, remote: &Remote, read: &Read) {
        read.put(w, remote);
        check(w, T10);
        went_idle(w, T10);
        check(w, T10);
    }

    #[test]
    fn a_no_posted_by_itself_holds_merge_until_its_teammate_has_read_it() {
        let (w, remote) = posted(ON);
        assert_eq!(
            calls(&w, "addPullRequestReviewThreadReply"),
            1,
            "{:?}",
            w.s.github_seen()
        );
        after_the_reply(&w, &remote, &Read::answered());
        assert_eq!(line(&w), WAITS);
        assert_eq!(card(&w)["fromReviewers"]["threads"][0]["unread"], "ann");
        assert_eq!(kept(&w.s, "orders#167")["state"], "waits_for_approval");
        check(&w, T20);
        assert_eq!(calls(&w, "/merge "), 0, "{:?}", w.s.github_seen());
    }

    #[test]
    fn it_merges_at_the_next_check_after_the_teammate_approves() {
        let (w, remote) = posted(ON);
        after_the_reply(&w, &remote, &Read::answered());
        assert_eq!(calls(&w, "/merge "), 0);
        let mut read = Read::answered();
        read.reviews
            .push(approval("ann", &remote.head, "2026-11-02T10:15:00Z"));
        read.put(&w, &remote);
        check(&w, T20);
        assert_eq!(calls(&w, "/merge "), 1, "{:?}", w.s.github_seen());
        assert_eq!(kept(&w.s, "orders#167")["state"], "merged");
    }

    #[test]
    fn an_approval_from_before_the_reply_does_not_free_it() {
        let (w, remote) = posted(ON);
        let mut read = Read::answered();
        read.reviews
            .push(approval("ann", &remote.head, "2026-11-02T08:30:00Z"));
        after_the_reply(&w, &remote, &read);
        assert_eq!(line(&w), WAITS);
        assert_eq!(calls(&w, "/merge "), 0);
    }

    #[test]
    fn each_of_these_alone_frees_it() {
        let mut later = Read::answered();
        later
            .said
            .push(says(3, "ann", "User", "2026-11-02T10:12:00Z"));
        let mut talks = Read::answered();
        talks.talk.push(json!({"id": "IC_9", "url": "u/9", "createdAt": "2026-11-02T10:12:00Z",
        "body": "fine, leave it", "isMinimized": false, "author": {"login": "ann", "__typename": "User"}}));
        let mut resolved = Read::answered();
        resolved.resolved = true;
        let mut approves = Read::answered();
        approves
            .reviews
            .push(approval("ann", "x", "2026-11-02T10:12:00Z"));
        for (word, read) in [
            ("comments", later),
            ("talks", talks),
            ("resolves", resolved),
            ("approves", approves),
        ] {
            let (w, remote) = posted(ON);
            after_the_reply(&w, &remote, &Read::answered());
            assert_eq!(line(&w), WAITS, "{word}");
            read.put(&w, &remote);
            check(&w, T20);
            assert_ne!(line(&w), WAITS, "{word}");
            assert_eq!(
                card(&w)["fromReviewers"]["threads"][0]["unread"],
                Value::Null,
                "{word}"
            );
        }
    }

    #[test]
    fn a_mark_on_the_card_frees_it() {
        let (w, remote) = posted(ON);
        after_the_reply(&w, &remote, &Read::answered());
        assert_eq!(line(&w), WAITS);
        let server = common::server::Server::start(&w.s, &[]);
        let said = server.api(
            "POST",
            "/api/teamcomments/mark",
            &json!({"repo": "orders", "pr": 167, "id": "t-1", "mark": "done"}),
        );
        assert_eq!(said.json()["ok"], true, "{}", said.body);
        server.stop();
        check(&w, T20);
        assert_ne!(line(&w), WAITS);
        assert_eq!(calls(&w, "/merge "), 1, "{:?}", w.s.github_seen());
    }

    #[test]
    fn a_thread_the_read_no_longer_lists_frees_it_but_a_failed_read_does_not() {
        let (w, remote) = posted(ON);
        after_the_reply(&w, &remote, &Read::answered());
        w.s.world(&json!({"answers": []}).to_string());
        let failed = prw(&w, T20, &["check", "--once"]);
        let _ = failed;
        assert_eq!(line(&w), WAITS, "one failed read frees nothing");
        let mut read = Read::answered();
        read.gone = true;
        read.put(&w, &remote);
        check(&w, T20);
        assert_ne!(line(&w), WAITS);
    }

    #[test]
    fn a_bot_never_holds_the_merge() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        let mut asked = Read::asked();
        asked.said = vec![says(1, "ci-helper[bot]", "Bot", ASKED)];
        common::auto_on(&w.s, "orders#167");
        asked.put(&w, &remote);
        check(&w, T0);
        let ack = prw(&w, T0, &["ack", "orders", "167", "t-1"]);
        assert_eq!(ack.code, 0, "{}", ack.err);
        let said = prw(
            &w,
            T0,
            &[
                "settled",
                "orders",
                "167",
                "t-1",
                "no-change",
                "a bot",
                "--reply",
                "Not in this PR.",
            ],
        );
        assert_eq!(said.code, 0, "{}", said.err);
        check(&w, T9);
        let mut read = Read::asked();
        read.said = vec![
            says(1, "ci-helper[bot]", "Bot", ASKED),
            says(2, "me", "User", REPLIED),
        ];
        after_the_reply(&w, &remote, &read);
        assert!(!line(&w).contains("to read your reply"), "{}", line(&w));
    }

    #[test]
    fn a_reply_posted_with_the_switch_off_holds_nothing_even_once_it_is_on_again() {
        let (w, remote) = posted(SWITCH_OFF);
        after_the_reply(&w, &remote, &Read::answered());
        assert_ne!(line(&w), WAITS);
        w.s.config(ON);
        check(&w, T20);
        assert_ne!(line(&w), WAITS, "an old reply has no note: nothing holds");
        assert_eq!(calls(&w, "/merge "), 1, "{:?}", w.s.github_seen());
    }

    #[test]
    fn a_reply_posted_with_the_switch_on_still_holds_once_it_is_off() {
        let (w, remote) = posted(ON);
        w.s.config(SWITCH_OFF);
        after_the_reply(&w, &remote, &Read::answered());
        assert_eq!(line(&w), WAITS, "the hold is kept with the post");
    }
}
