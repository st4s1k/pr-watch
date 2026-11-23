mod cards_calls {
    //! My PRs cards, part 4: what waits for your call, the debates of the findings, the changes handed to the fix session
    //! and whether a check starts the private review by itself (dev/specs/rust-parity.md). `prw` runs as a program with the
    //! fake gh.
    use crate::common;
    use crate::common::fixworld::{at, mine_github_with, my_card, thread, told, told_on, B};

    use common::gitworld::kept;
    use serde_json::Value;

    fn finding_to(w: &common::World, id: &str, event: &str) {
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let by = if event == "fixed" || event == "stage" {
            format!("session:{job}")
        } else {
            "you".into()
        };
        let call = [
            "state",
            "item",
            "orders#167",
            id,
            event,
            "--by",
            &by,
            "--job",
            &job,
        ];
        assert_eq!(at(w, B, &call).code, 0);
    }

    fn settle_of(card: &Value, id: &str) -> (String, String) {
        let line = &card["settle"]["findings"][id];
        (
            line["kind"].as_str().unwrap_or_default().into(),
            line["text"].as_str().unwrap_or_default().into(),
        )
    }

    #[test]
    fn each_finding_has_the_line_of_where_its_debate_stands() {
        let kinds = [
            ("debate", ("debating", "debating")),
            ("agree", ("agreed", "your session builds it")),
            ("your_call", ("call", "your call · no agreement")),
            ("not_relevant", ("settled", "agreed: not a problem")),
            (
                "leave",
                ("left", "left as is: what stays open was not said"),
            ),
        ];
        for (event, (kind, text)) in kinds {
            let w = told();
            finding_to(&w, "f1", event);
            let card = my_card(&w, B);
            assert_eq!(
                settle_of(&card, "f1"),
                (kind.into(), text.into()),
                "{event}: {}",
                card["settle"]
            );
        }
    }

    #[test]
    fn all_agreed_is_the_top_line_once_every_finding_is_fixed_and_staged() {
        let w = told_on(|w| mine_github_with(w, vec![thread("PRRT_me", "me", "rename it")]));
        finding_to(&w, "f1", "agree");
        finding_to(&w, "f1", "fixed");
        let card = my_card(&w, B);
        assert_eq!(
            card["settle"]["top"], "Not ready · 1 left",
            "{}",
            card["settle"]
        );
        assert_eq!(
            at(&w, B, &["switch", "orders#167", "auto_push", "off"]).code,
            0
        );
        finding_to(&w, "f1", "stage");
        let card = my_card(&w, B);
        assert_eq!(
            card["settle"]["top"], "all agreed · ready to push",
            "{}",
            card["settle"]
        );
        assert_eq!(
            settle_of(&card, "f1").1,
            "fixed, checked by the review",
            "{}",
            card["settle"]
        );
        assert_eq!(
            at(&w, B, &["change", "orders", "167", "use the new name"]).code,
            0
        );
        assert_eq!(
            my_card(&w, B)["settle"]["top"],
            "",
            "a handed change is open"
        );
    }

    #[test]
    fn a_staged_fix_with_auto_push_on_says_pr_watch_pushes_it() {
        let w = told_on(|w| mine_github_with(w, vec![thread("PRRT_me", "me", "rename it")]));
        finding_to(&w, "f1", "agree");
        finding_to(&w, "f1", "fixed");
        finding_to(&w, "f1", "stage");
        assert_eq!(
            at(&w, B, &["switch", "orders#167", "auto_push", "on"]).code,
            0
        );
        let card = my_card(&w, B);
        assert_eq!(
            card["settle"]["top"], "all agreed · PR Watch pushes it",
            "{}",
            card["settle"]
        );
    }

    #[test]
    fn a_staged_fix_with_the_global_auto_push_off_says_ready_to_push() {
        let w = told_on(|w| mine_github_with(w, vec![thread("PRRT_me", "me", "rename it")]));
        finding_to(&w, "f1", "agree");
        finding_to(&w, "f1", "fixed");
        finding_to(&w, "f1", "stage");
        assert_eq!(
            at(&w, B, &["switch", "orders#167", "auto_push", "on"]).code,
            0
        );
        let path = w.s.state().join("config.json");
        let mut config: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or("{}".into())).unwrap();
        config["auto_push"] = serde_json::json!({"on": false});
        std::fs::write(&path, config.to_string()).unwrap();
        let card = my_card(&w, B);
        assert_eq!(
            card["settle"]["top"], "all agreed · ready to push",
            "{}",
            card["settle"]
        );
    }

    #[test]
    fn a_teammates_comment_your_session_left_to_you_is_a_call_with_its_label() {
        let w = told();
        let said = [
            "your-call",
            "orders",
            "167",
            "t-1",
            "it is a matter of taste",
        ];
        assert_eq!(at(&w, B, &said).code, 0);
        let calls = my_card(&w, B)["calls"].clone();
        assert_eq!(calls.as_array().map(Vec::len), Some(1), "{calls}");
        assert_eq!(calls[0]["id"], "c1", "{calls}");
        assert_eq!(
            calls[0]["text"], "c1 from ann: it is a matter of taste",
            "{calls}"
        );
        assert!(
            calls[0]["key"]
                .as_str()
                .unwrap_or("")
                .starts_with("comment:t-1:"),
            "{calls}"
        );
    }

    #[test]
    fn a_handed_change_has_its_id_its_words_and_no_done_yet() {
        let w = told();
        assert_eq!(
            at(&w, B, &["change", "orders", "167", "use the new name"]).code,
            0
        );
        let handed = my_card(&w, B)["handed"][0].clone();
        assert_eq!(handed["id"], "h1", "{handed}");
        assert_eq!(handed["what"], "use the new name", "{handed}");
        assert!(
            handed["done"].is_null() && handed["closed"].is_null(),
            "{handed}"
        );
        assert!(handed["at"].is_string(), "{handed}");
    }

    #[test]
    fn a_card_in_fixing_has_no_review_to_start_by_itself() {
        let card = my_card(&told(), B);
        assert_eq!(card["state"], "fixing", "{card}");
        assert!(
            card["queued"].is_null() && card["background"].is_null(),
            "{card}"
        );
        assert_eq!(card["startsByItself"], false, "{card}");
    }

    #[test]
    fn an_open_comment_of_a_teammate_keeps_it_from_being_all_agreed() {
        let w = told();
        finding_to(&w, "f1", "agree");
        finding_to(&w, "f1", "fixed");
        assert_eq!(my_card(&w, B)["settle"]["top"], "");
    }

    #[test]
    fn a_handed_change_left_as_is_says_left_as_is_and_not_done() {
        let w = told();
        assert_eq!(
            at(&w, B, &["change", "orders", "167", "use the new name"]).code,
            0
        );
        let left = at(
            &w,
            B,
            &[
                "settled",
                "orders",
                "167",
                "h1",
                "no-change",
                "the name stays",
            ],
        );
        assert_eq!(left.code, 0, "{}", left.err);
        let handed = my_card(&w, B)["handed"][0].clone();
        assert_eq!(handed["closed"], "left as is", "{handed}");
        assert!(handed["done"].is_null(), "{handed}");
    }
}

mod cards_ci_dot {
    //! A PR's check dot says what the old app said: `none` for a PR with no checks (no dot), else `green`, `red` or
    //! `running`, the words the page reads (ui/minesay). `prw` runs as a program with the fake gh.
    use crate::common;

    use common::ghworld::{node, open_prs};
    use common::server::Server;
    use common::ticketworld::T0;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": false}}"#;

    fn run(name: &str, status: &str, conclusion: &str, required: bool) -> Value {
        json!({"__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion,
        "startedAt": "2026-11-02T08:30:00Z", "isRequired": required})
    }

    fn pr(number: u32, contexts: Value) -> (u32, Value) {
        let rollup = json!({"totalCount": 1, "nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": contexts}}}}]});
        (
            number,
            node(number, "me", "T", json!({ "commits": rollup })),
        )
    }

    #[test]
    fn a_pr_with_no_checks_has_no_dot_and_the_others_keep_green_red_and_running() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let stale = run("Stale main", "COMPLETED", "SUCCESS", true);
        open_prs(
            &s,
            &[
                pr(401, json!([])),
                pr(402, json!([stale])),
                pr(403, json!([run("test", "COMPLETED", "SUCCESS", true)])),
                pr(404, json!([run("test", "COMPLETED", "FAILURE", true)])),
                pr(405, json!([run("test", "IN_PROGRESS", "", true)])),
                pr(406, json!([run("lint", "COMPLETED", "SUCCESS", false)])),
            ],
        );
        let checked = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(checked.code, 0, "{}", checked.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let ci = |number: u64| {
            let card = status["myPrs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["number"] == number);
            card.unwrap_or_else(|| panic!("no card {number}"))["ci"]["state"].clone()
        };
        let said: Vec<Value> = (401..=406).map(ci).collect();
        assert_eq!(
            said,
            [
                json!("none"),
                json!("none"),
                json!("green"),
                json!("red"),
                json!("running"),
                json!("green")
            ]
        );
    }

    #[test]
    fn a_failed_optional_check_shows_amber_on_the_card_and_holds_nothing() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let scan = run("orchard / scanning", "COMPLETED", "FAILURE", false);
        let test = run("test", "COMPLETED", "SUCCESS", true);
        open_prs(
            &s,
            &[pr(409, json!([test.clone(), scan])), pr(410, json!([test]))],
        );
        let checked = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(checked.code, 0, "{}", checked.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let by = |number: u64| {
            let all = status["myPrs"].as_array().unwrap();
            all.iter().find(|c| c["number"] == number).unwrap().clone()
        };
        let (card, plain) = (by(409), by(410));
        assert_eq!(card["ci"]["state"], "amber");
        assert_eq!(card["ci"]["passed"], 1);
        let failing = card["ci"]["failing"].as_array().unwrap();
        assert_eq!(failing.len(), 1, "{failing:?}");
        assert_eq!(failing[0]["name"], "orchard / scanning");
        assert_eq!(failing[0]["required"], false);
        // it holds nothing: the card reads as a PR whose checks all passed
        assert_eq!(card["state"], plain["state"]);
        assert_eq!(card["owner"], plain["owner"]);
    }

    /// GitHub's status of that name, red, as a repo's workflow posts it (and required by the branch rule).
    fn red_stale_main(name: &str) -> Value {
        json!({"__typename": "StatusContext", "context": name, "state": "FAILURE",
        "description": "main moved, update this branch", "createdAt": "2026-11-02T08:00:00Z", "isRequired": true})
    }

    #[test]
    fn a_required_red_stale_main_is_its_own_pill_and_never_a_failed_check() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let test = run("test", "COMPLETED", "FAILURE", true);
        open_prs(
            &s,
            &[
                pr(407, json!([red_stale_main("Stale main")])),
                pr(408, json!([red_stale_main("STALE main"), test])),
            ],
        );
        let checked = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(checked.code, 0, "{}", checked.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let card = |number: u64| {
            let found = status["myPrs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["number"] == number);
            found.unwrap_or_else(|| panic!("no card {number}")).clone()
        };
        let (alone, with_test) = (card(407), card(408));
        assert_eq!(alone["staleMain"]["state"], "red");
        assert_eq!(alone["ci"]["failing"], json!([]));
        assert_ne!(alone["ci"]["state"], "red");
        // a real failing check next to it is still counted, and only it
        assert_eq!(with_test["staleMain"]["state"], "red");
        let names: Vec<&Value> = with_test["ci"]["failing"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| &row["name"])
            .collect();
        assert_eq!(names, [&json!("test")]);
        assert_eq!(with_test["ci"]["state"], "red");
    }
}

mod cards_comment_words {
    //! A teammate's comment on a PR of yours reaches the page with its text, so the row shows its first line; a comment
    //! that is only a suggestion block or code still has one. The card's heading follows its items: it says "Ready to
    //! merge" only when none is left. `prw` runs as a program with the fake gh.
    use crate::common;

    use common::ghworld::{node, open_prs};
    use common::gitworld::TITLE;
    use common::server::Server;
    use common::World;
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"on": false}}"#;

    fn thread(id: &str, body: &str) -> Value {
        let say = json!({"author": {"login": "lena", "name": "lena"}, "body": body,
        "url": "https://github.com/acme/orders/pull/167#r1", "createdAt": "2026-11-02T09:00:00Z"});
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 387,
        "comments": {"nodes": [say.clone()]}, "last": {"nodes": [say]}})
    }

    fn card(bodies: &[&str]) -> Value {
        card_with(bodies, json!({}))
    }

    /// The card of #167 with a thread for each of `bodies` and the node's `extra` fields.
    fn card_with(bodies: &[&str], extra: Value) -> Value {
        let w = World::new(CONFIG);
        let threads: Vec<Value> = bodies
            .iter()
            .enumerate()
            .map(|(n, body)| thread(&format!("t-{n}"), body))
            .collect();
        let mut fields = json!({"headRefOid": "h167", "reviewThreads": {"nodes": threads}});
        for (name, value) in extra.as_object().expect("extra") {
            fields[name] = value.clone();
        }
        open_prs(&w.s, &[(167, node(167, "me", TITLE, fields))]);
        let run = w.run(&[], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&w.s, &[]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        status["myPrs"][0].clone()
    }

    #[test]
    fn a_comment_reaches_the_page_with_its_text_and_a_suggestion_or_code_has_a_first_line() {
        let shown = card(&[
            "Rename it.\nIt lies.",
            "```suggestion\nlet x = 1;\n```",
            "```rust\n  let y = 2;\n```",
            "Use this:\n```suggestion\nlet z = 3;\n```",
        ]);
        let threads = shown["fromReviewers"]["threads"].as_array().unwrap();
        let first = |n: usize| {
            threads[n]["comments"][0]["text"]
                .as_str()
                .unwrap_or("none")
                .to_string()
        };
        let words = |n: usize| threads[n]["words"].as_str().unwrap_or("none").to_string();
        assert_eq!(
            first(0),
            "Rename it.\nIt lies.",
            "the page reads `text`: {threads:?}"
        );
        assert_eq!(words(0), "Rename it.");
        assert_eq!(words(1), "Suggested change: let x = 1;");
        assert_eq!(words(2), "let y = 2;");
        assert_eq!(words(3), "Use this:");
    }

    #[test]
    fn the_heading_says_not_ready_while_an_item_is_amber_or_running() {
        // no private review of this head, and no approval: two items
        let shown = card(&[]);
        let items: Vec<&str> = shown["ready"]["line"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["kind"].as_str().unwrap())
            .collect();
        assert_eq!(items, ["unreviewed", "approval"]);
        assert_eq!(shown["ready"]["line"]["state"], "not");
        assert_eq!(shown["ready"]["line"]["left"], 2);
    }

    fn line(card: &Value) -> (String, u64) {
        let line = &card["ready"]["line"];
        (
            line["state"].as_str().unwrap().into(),
            line["left"].as_u64().unwrap(),
        )
    }

    fn review(by: &str, state: &str) -> Value {
        json!({"author": {"login": by}, "state": state, "commit": {"oid": "h167"},
        "url": "https://github.com/acme/orders/pull/167#pullrequestreview-1"})
    }

    fn failing(name: &str) -> Value {
        json!({"__typename": "CheckRun", "name": name, "status": "COMPLETED", "conclusion": "FAILURE",
        "completedAt": "2026-11-02T08:00:00Z", "isRequired": true})
    }

    #[test]
    fn the_line_counts_each_open_comment_and_each_failing_check_and_says_not_ready() {
        // four open comments, no private review of this head, no approval: 1 + 4 + 1
        let shown = card(&["a", "b", "c", "d"]);
        assert_eq!(line(&shown), ("not".to_string(), 6));
        // reviewed by you, two required checks failing, no approval: 2 + 1
        let mine = review("me", "COMMENTED");
        let rollup = json!({"totalCount": 2, "nodes": [{"commit": {"statusCheckRollup": {"contexts":
        {"nodes": [failing("build"), failing("lint")]}}}}]});
        let shown = card_with(
            &[],
            json!({"reviews": {"nodes": [mine]}, "commits": rollup}),
        );
        assert_eq!(line(&shown), ("not".to_string(), 3));
    }

    #[test]
    fn only_a_teammates_approval_left_says_review_and_nothing_left_says_ready() {
        let mine = review("me", "COMMENTED");
        let shown = card_with(&[], json!({"reviews": {"nodes": [mine.clone()]}}));
        assert_eq!(line(&shown), ("review".to_string(), 1), "{shown:#}");
        let approved = review("lena", "APPROVED");
        let shown = card_with(&[], json!({"reviews": {"nodes": [mine, approved]}}));
        assert_eq!(line(&shown), ("ready".to_string(), 0), "{shown:#}");
    }
}

mod cards_mine_state {
    //! A My PRs card's state is worked out by `prw` (crates/features/cards/src/minestate.rs), and the page only reads it:
    //! index.html's mineState is a reader, and mineready.js, teamcomments.js, ci.js, owner.js, cirunning.js, waitmark.js,
    //! findings.js, rebase.js and queuerow.js lost their part of working it out. tourmenubar.js and tourchapters.js give
    //! their made-up PR its state. Each test but the last reads one entry of `myPrs`; the last asks a running `prw serve`.
    use crate::common;

    use common::fixworld::{at, my_card, told, LATE, STUCK};
    use common::ghworld::{node, open_prs};
    use common::server::Server;
    use common::shape::reads;
    use common::ticketworld::T0;
    use common::PRW;
    use prw_cards::minestate::MineState;
    use prw_core::clock;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const NOW: &str = "2026-11-02T10:00:00Z";
    const REVIEWED: &str = "2026-11-02T09:22:00Z";

    /// The state of one entry at `NOW`, in a zone with no offset, in a status that says nothing else.
    fn state(pr: Value) -> Value {
        state_in(pr, &json!({}))
    }

    /// The state of one entry at `NOW` in the status `answer`.
    fn state_in(pr: Value, answer: &Value) -> Value {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        MineState::of(&pr, answer, clock::parse(NOW).unwrap()).json()
    }

    /// An entry of `myPrs`: #12 with `more` over it.
    fn card(more: Value) -> Value {
        let mut pr = json!({"repo": "orders", "number": 12});
        for (key, value) in more.as_object().unwrap() {
            pr[key] = value.clone();
        }
        pr
    }

    /// #12 with a review of its head that found `findings`, and `more`.
    fn reviewed(findings: Value, more: Value) -> Value {
        let mut pr = card(more);
        pr["current"] = json!(true);
        pr["review"] = json!({"findings": findings, "reviewedAt": REVIEWED});
        pr
    }

    fn two_open() -> Value {
        json!([{"id": "f1", "severity": "critical"}, {"id": "f2"}, {"id": "f3", "mark": "done"}])
    }

    #[test]
    fn a_running_review_is_blue_and_a_paused_one_amber() {
        let running = |more: Value| {
            let mut pr = card(
                json!({"background": {"phase": "reviewing", "startedAt": "2026-11-02T09:41:00Z"}}),
            );
            for (key, value) in more.as_object().unwrap() {
                pr[key] = value.clone();
            }
            pr
        };
        let s = state(running(json!({})));
        assert_eq!(
            (&s["kind"], &s["word"], &s["icon"], &s["colour"], &s["rank"]),
            (
                &json!("reviewing"),
                &json!("Reviewing"),
                &json!("spinner"),
                &json!("blue"),
                &json!(2)
            )
        );
        assert_eq!(s["when"], "#12 · since 09:41");
        assert_eq!(s["needs"], false);
        let mut asking = running(json!({}));
        asking["background"]["asking"] = json!(true);
        assert_eq!(state(asking)["needs"], true, "it asks you");
        let behind = state(running(json!({"behindMain": {"branch": "main"}})));
        assert_eq!(behind["needs"], true, "behind its base");

        let paused = |background: Value| state(card(json!({"background": background})));
        let s = paused(json!({"phase": "reviewing", "paused": "2026-11-02T09:50:00Z"}));
        assert_eq!(
            (&s["kind"], &s["word"], &s["icon"], &s["colour"], &s["rank"]),
            (
                &json!("reviewing"),
                &json!("Paused · goes on next"),
                &json!("pause"),
                &json!("amber"),
                &json!(2)
            )
        );
        assert_eq!(
            s["when"],
            "#12 · paused at 09:50 · goes on next, in its own session"
        );
        let s = paused(
            json!({"phase": "reviewing", "paused": "2026-11-02T09:50:00Z", "resume": true,
        "asking": true}),
        );
        assert_eq!(s["word"], "Paused · goes on first");
        assert_eq!(s["needs"], false, "a paused review needs nobody");
        let s = paused(json!({"phase": "reviewing", "pausing": true}));
        assert_eq!(s["word"], "Pausing after its step");
        assert_eq!(s["icon"], "pause");
        assert_eq!(s["when"], "#12 · pausing once its start or end step ends");
    }

    #[test]
    fn a_queued_pr_is_grey_and_needs_you_only_when_behind() {
        let s = state(card(json!({"queued": {"place": 2}})));
        assert_eq!(
            (&s["kind"], &s["word"], &s["colour"], &s["rank"], &s["icon"]),
            (
                &json!("queued"),
                &json!("Queued"),
                &json!("grey"),
                &json!(3),
                &Value::Null
            )
        );
        assert_eq!(s["when"], "#12 · 2nd");
        assert_eq!(s["needs"], false);
        let behind = state(card(
            json!({"queued": {"place": 2}, "behindMain": {"branch": "main"}}),
        ));
        assert_eq!(behind["needs"], true);
        let moved = state(card(
            json!({"queued": {"place": 2}, "behindMain": {"pr": 71, "branch": "feature/x"}}),
        ));
        assert_eq!(moved["needs"], false, "a moved base is not urgent");
    }

    #[test]
    fn a_queued_pr_says_where_it_waits() {
        let when = |queued: Value, answer: Value| {
            state_in(card(json!({"queued": queued})), &answer)["when"].clone()
        };
        let busy = json!({"background": {"runs": {"mine": ["orders#9"]}}});
        assert_eq!(when(json!({"place": 2}), busy.clone()), "#12 · 2nd");
        assert_eq!(when(json!({"place": 1}), busy), "#12 · starts next");
        let two = json!({"background": {"atOnce": {"mine": 2}, "runs": {"mine": ["orders#9", "orders#8"]}}});
        assert_eq!(
            when(json!({"place": 3}), two),
            "#12 · 3rd · 2 workers, both busy"
        );
        let three = json!({"background": {"atOnce": {"mine": 3}, "runs": {"mine": ["orders#9"]}}});
        assert_eq!(
            when(json!({"place": 2}), three.clone()),
            "#12 · starts next",
            "two workers are free"
        );
        assert_eq!(
            when(json!({"place": 11}), three),
            "#12 · 11th · 3 workers, 1 busy"
        );

        let hours = json!({"autoReview": {"hours": {"from": "09:00"}}});
        assert_eq!(
            when(json!({"place": 2, "why": "hours"}), hours),
            "#12 · starts at 09:00"
        );
        assert_eq!(
            when(json!({"why": "hours"}), json!({})),
            "#12 · starts at the start of the hours"
        );
        assert_eq!(
            when(
                json!({"place": 1, "planUntil": "2026-11-02T11:30:00Z"}),
                json!({})
            ),
            "#12 · waits: your plan's limit · goes on about 11:30"
        );
        let week = json!({"usageWait": {"limit": "week budget", "until": "2026-11-03T23:30:00Z"}});
        assert_eq!(
            when(week, json!({})),
            "#12 · Waits: week budget · tomorrow 23:30"
        );
        assert_eq!(
            when(json!({"place": 1, "folderBusy": "orders#7"}), json!({})),
            "#12 · after orders #7 (one at a time in its own folder)"
        );
        let blocked = json!({"session": "fix-x-1", "state": "waits_for_answer", "at": "2026-11-02T09:03:00Z"});
        assert_eq!(
            when(json!({"place": 1, "blockedBy": blocked}), json!({})),
            "#12 · Review waits for fix-x-1 to close (waits for your answer, last heard 09:03)"
        );
        assert_eq!(
            when(json!({"place": 1, "front": true}), json!({})),
            "#12 · starts next · you sent it to the front"
        );

        let pushing = |more: Value| {
            let mut queued = json!({"pushes": true, "quietUntil": "2026-11-02T10:07:00Z"});
            for (key, value) in more.as_object().unwrap() {
                queued[key] = value.clone();
            }
            queued
        };
        assert_eq!(
            when(pushing(json!({})), json!({})),
            "#12 · waits until you stop pushing · starts 10:07"
        );
        assert_eq!(
            when(pushing(json!({})), json!({"watcher": {"interval": 0}})),
            "#12 · waits until you stop pushing · starts at a Check now from 10:07"
        );
        assert_eq!(
            when(
                pushing(json!({"quietUntil": "2026-11-02T09:59:00Z"})),
                json!({})
            ),
            "#12 · starts next",
            "the wait is over"
        );
        assert_eq!(
            when(pushing(json!({})), json!({"watcher": {"afterHours": true}})),
            "#12 · starts at the start of the hours"
        );
        assert_eq!(
            when(
                pushing(json!({"planUntil": "2026-11-02T11:30:00Z"})),
                json!({})
            ),
            "#12 · waits: your plan's limit · goes on about 11:30",
            "a limit holds every start"
        );

        let running = card(json!({"queued": {"place": 2},
        "background": {"phase": "reviewing", "startedAt": "2026-11-02T09:41:00Z"}}));
        assert_eq!(
            state(running)["when"],
            "#12 · since 09:41",
            "a review that runs is not in line"
        );
        let mark = json!({"who": "Lena", "what": "an answer"});
        let held = state(card(
            json!({"queued": {"place": 2}, "wait": {"mark": mark}}),
        ));
        assert_eq!(
            (&held["word"], &held["when"]),
            (&json!("Waits for Lena"), &json!("#12 · 2nd")),
            "under a wait mark too"
        );
    }

    #[test]
    fn findings_need_you_only_when_their_point_is_yours() {
        let missing = |owner: &str, kind: &str| json!({"ready": {"missing": [{"point": 1, "kind": kind, "owner": owner}]}});
        let s = state(reviewed(two_open(), missing("API-12", "findings")));
        assert_eq!(
            (&s["word"], &s["colour"], &s["needs"]),
            (
                &json!("2 findings · 1 critical"),
                &json!("amber"),
                &json!(false)
            )
        );
        let s = state(reviewed(two_open(), missing("you", "findings")));
        assert_eq!(s["needs"], json!(true), "Auto-fix off: the owner is you");
        let local = json!([{"id": "f1", "mark": "fixed locally"}]);
        let s = state(reviewed(local, missing("you", "local")));
        assert_eq!(s["needs"], json!(true), "a push you must press");
        let threads = json!({"threads": [{"id": "t1"}]});
        let mut more = missing("API-12", "comments");
        more["fromReviewers"] = threads;
        let s = state(reviewed(json!([]), more));
        assert_eq!(s["needs"], json!(false), "a session answers the comments");
        let mut more = missing("API-12", "findings");
        more["fromReviewers"] = json!({"changesRequested": ["lena"]});
        let s = state(reviewed(two_open(), more));
        assert_eq!(
            s["needs"],
            json!(true),
            "a teammate's change request is yours"
        );
    }

    #[test]
    fn a_session_answering_comments_keeps_an_earlier_need() {
        let mut more = json!({"behindMain": {"conflicts": true}});
        more["ready"] = json!({"missing": [{"point": 2, "kind": "comments", "owner": "API-12"}]});
        more["fromReviewers"] = json!({"threads": [{"id": "t1"}]});
        let s = state(reviewed(json!([]), more));
        assert_eq!(s["needs"], json!(true), "the conflict is still yours");
    }

    #[test]
    fn an_approved_green_pr_with_merge_off_needs_you() {
        let line = |kind: &str| json!({"merge": {"kind": kind, "text": "x"}});
        let s = state(reviewed(json!([]), line("merge-you")));
        assert_eq!(
            (&s["needs"], &s["rank"], &s["kind"]),
            (&json!(true), &json!(0), &json!("clean"))
        );
        let s = state(reviewed(json!([]), line("ready")));
        assert_eq!(s["needs"], json!(false), "Merge on: it merges by itself");
    }

    #[test]
    fn open_findings_are_amber_and_count_the_critical() {
        let yours =
            json!({"ready": {"missing": [{"point": 1, "kind": "findings", "owner": "you"}]}});
        let s = state(reviewed(two_open(), yours));
        assert_eq!(
            (
                &s["kind"],
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"]
            ),
            (
                &json!("findings"),
                &json!("2 findings · 1 critical"),
                &json!("amber"),
                &json!(0),
                &json!(true)
            )
        );
        assert_eq!(s["when"], "#12 · 09:22");
        let one = state(reviewed(json!([{"id": "f1"}]), json!({})));
        assert_eq!(one["word"], "1 finding");
        let debated = state(reviewed(
            two_open(),
            json!({"settle": {"top": "1 agreed · 1 your call"}}),
        ));
        assert_eq!(debated["word"], "1 agreed · 1 your call");
        let unstaged = state(reviewed(
            json!([{"id": "f1", "mark": "fixed locally"}]),
            json!({}),
        ));
        assert_eq!(unstaged["word"], "Not ready · 1 left");
        let local = state(reviewed(
            json!([{"id": "f1", "mark": "fixed locally"}]),
            json!({"staged": true}),
        ));
        assert_eq!(
            (&local["kind"], &local["word"]),
            (&json!("findings"), &json!("all agreed · ready to push"))
        );
        let mut old = reviewed(two_open(), json!({}));
        old["current"] = json!(false);
        assert_eq!(
            state(old)["kind"],
            "unreviewed",
            "findings of an older head"
        );
    }

    #[test]
    fn a_pr_behind_its_base_is_red_and_a_moved_base_grey() {
        let s = state(card(json!({"behindMain": {"conflicts": true}})));
        assert_eq!(
            (
                &s["kind"],
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"]
            ),
            (
                &json!("behind"),
                &json!("Conflicts"),
                &json!("red"),
                &json!(1),
                &json!(true)
            )
        );
        assert_eq!(s["when"], "#12");
        let s = state(reviewed(json!([]), json!({"behindMain": {}})));
        assert_eq!(
            (&s["word"], &s["title"], &s["when"]),
            (&json!("Behind main"), &json!(""), &json!("#12 · 09:22"))
        );
        let long = "feature/a-very-long-branch-name-here";
        let s = state(card(json!({"behindMain": {"branch": long}})));
        assert_eq!(
            s["word"], "Behind feature/a-very-long-bra…",
            "cut at 24 characters"
        );
        assert_eq!(s["title"], format!("Behind {long}"));
        let exact = "feature/just-24-chars-ab";
        let s = state(card(json!({"behindMain": {"branch": exact}})));
        assert_eq!(s["word"], format!("Behind {exact}"));

        let moved = json!({"pr": 71, "branch": "feature/x"});
        let s = state(card(json!({"behindMain": moved})));
        assert_eq!(
            (
                &s["kind"],
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"]
            ),
            (
                &json!("basemoved"),
                &json!("Base moved"),
                &json!("grey"),
                &json!(3),
                &json!(false)
            )
        );
        let skipped = state(card(
            json!({"behindMain": moved, "rebase": {"state": "skipped"}}),
        ));
        assert_eq!(
            skipped["word"], "Behind feature/x",
            "a skipped rebase is yours"
        );
        let clash = state(card(
            json!({"behindMain": {"pr": 71, "branch": "feature/x", "conflicts": true}}),
        ));
        assert_eq!(clash["word"], "Conflicts");
    }

    #[test]
    fn a_head_not_reviewed_says_so_or_starts_by_itself() {
        let s = state(card(json!({})));
        assert_eq!(
            (
                &s["kind"],
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"]
            ),
            (
                &json!("unreviewed"),
                &json!("Not reviewed yet"),
                &json!("grey"),
                &json!(4),
                &json!(false)
            )
        );
        assert_eq!(s["when"], "#12");
        let s = state(card(json!({"startsByItself": true})));
        assert_eq!(
            (&s["kind"], &s["word"], &s["colour"], &s["rank"], &s["when"]),
            (
                &json!("queued"),
                &json!("Starts by itself"),
                &json!("grey"),
                &json!(3),
                &json!("#12")
            )
        );
    }

    #[test]
    fn a_clean_review_says_nothing_open_or_nothing_found() {
        let s = state(reviewed(json!([]), json!({})));
        assert_eq!(
            (
                &s["kind"],
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"]
            ),
            (
                &json!("clean"),
                &json!("Nothing found"),
                &json!("green"),
                &json!(5),
                &json!(false)
            )
        );
        assert_eq!(s["when"], "#12 · 09:22");
        let settled = state(reviewed(json!([{"id": "f1", "mark": "done"}]), json!({})));
        assert_eq!(
            (&settled["kind"], &settled["word"]),
            (&json!("clean"), &json!("Nothing open"))
        );
    }

    #[test]
    fn a_clean_card_with_a_gap_says_not_ready() {
        let gap =
            |missing: Value| state(reviewed(json!([]), json!({"ready": {"missing": missing}})));
        for point in 1..=3 {
            let s = gap(json!([{"point": point, "owner": "you"}]));
            assert_eq!(
                (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
                (
                    &json!("Not ready"),
                    &json!("amber"),
                    &json!(0),
                    &json!(true)
                ),
                "point {point}"
            );
            assert_eq!(s["kind"], "clean");
        }
        for point in [4, 5, 6, 7] {
            let s = gap(json!([{"point": point, "owner": "you"}]));
            assert_eq!(
                (&s["word"], &s["colour"]),
                (&json!("Nothing found"), &json!("green")),
                "point {point}"
            );
        }
        let theirs = gap(json!([{"point": 2, "owner": "API-12"}]));
        assert_eq!(
            (&theirs["word"], &theirs["needs"]),
            (&json!("Not ready"), &json!(false)),
            "a session owns the gap"
        );
        let both = gap(json!([{"point": 2, "owner": "API-12"}, {"point": 6, "owner": "you"}]));
        assert_eq!(both["needs"], true, "another point is yours");
        let open = state(reviewed(
            two_open(),
            json!({"ready": {"missing": [{"point": 1, "owner": "you"}]}}),
        ));
        assert_eq!(open["word"], "2 findings · 1 critical", "only a clean card");
    }

    #[test]
    fn a_change_request_and_open_comments_turn_it_amber() {
        let threads = json!([{"id": "t1"}, {"id": "t2", "resolved": true}, {"id": "t3", "mark": "done"},
        {"id": "t4", "answered": true}, {"id": "t5", "noted": true}]);
        let asked = json!({"changesRequested": ["lena", "omar"], "threads": threads});
        let s = state(reviewed(json!([]), json!({"fromReviewers": asked})));
        assert_eq!(
            (
                &s["kind"],
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"]
            ),
            (
                &json!("findings"),
                &json!("Changes requested by lena, omar"),
                &json!("amber"),
                &json!(0),
                &json!(true)
            )
        );
        let said = json!({"threads": threads});
        let s = state(reviewed(json!([]), json!({"fromReviewers": said})));
        assert_eq!(
            (&s["kind"], &s["word"], &s["colour"]),
            (&json!("findings"), &json!("1 finding"), &json!("amber")),
            "only the open comment counts"
        );
        let s = state(reviewed(two_open(), json!({"fromReviewers": said})));
        assert_eq!(
            s["word"], "3 findings · 1 critical",
            "with the review's own"
        );
        let s = state(reviewed(
            two_open(),
            json!({"fromReviewers": said, "settle": {"top": "1 agreed · 1 your call"}}),
        ));
        assert_eq!(
            s["word"], "1 agreed · 1 your call · 1 from reviewers",
            "a debate's word stays"
        );
        let queued = state(card(
            json!({"queued": {"place": 1}, "fromReviewers": asked}),
        ));
        assert_eq!(
            (&queued["kind"], &queued["word"], &queued["colour"]),
            (&json!("queued"), &json!("Queued"), &json!("grey")),
            "a queued card keeps its own"
        );
        let running = state(card(
            json!({"background": {"phase": "reviewing"}, "fromReviewers": asked}),
        ));
        assert_eq!(
            (&running["kind"], &running["word"], &running["colour"]),
            (&json!("reviewing"), &json!("Reviewing"), &json!("blue")),
            "a running review keeps its own"
        );
        let quiet = json!({"threads": [{"id": "t2", "resolved": true}]});
        let s = state(reviewed(json!([]), json!({"fromReviewers": quiet})));
        assert_eq!(s["word"], "Nothing found");
    }

    #[test]
    fn a_failing_required_check_turns_it_red() {
        let failing = json!({"failing": [{"name": "lint", "required": false}, {"name": "test", "required": true}]});
        let s = state(reviewed(json!([]), json!({"ci": failing})));
        assert_eq!(
            (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
            (
                &json!("Nothing found"),
                &json!("red"),
                &json!(1),
                &json!(true)
            )
        );
        assert_eq!(s["panel"], "test failed");
        let ready = json!({"missing": [{"point": 1, "kind": "findings", "owner": "you"}]});
        let s = state(reviewed(two_open(), json!({"ci": failing, "ready": ready})));
        assert_eq!(
            (&s["colour"], &s["rank"], &s["panel"]),
            (&json!("red"), &json!(0), &json!("")),
            "a card that needs you keeps its own panel word"
        );
        let optional = json!({"failing": [{"name": "lint", "required": false}]});
        let s = state(reviewed(json!([]), json!({"ci": optional})));
        assert_eq!(
            (
                &s["word"],
                &s["colour"],
                &s["rank"],
                &s["needs"],
                &s["panel"]
            ),
            (
                &json!("Nothing found"),
                &json!("green"),
                &json!(5),
                &json!(false),
                &json!("")
            ),
            "an optional check changes nothing"
        );
        let running = state(card(
            json!({"background": {"phase": "reviewing"}, "ci": failing}),
        ));
        assert_eq!(
            (&running["colour"], &running["needs"], &running["panel"]),
            (&json!("red"), &json!(true), &json!("")),
            "a running review keeps the panel's word"
        );
    }

    #[test]
    fn a_stuck_item_turns_it_red_with_its_minutes() {
        let owners = json!({"owners": {
        "f1": {"kind": "stuck", "who": "API-12", "since": "2026-11-02T09:38:00Z"},
        "f2": {"kind": "review stuck", "since": "2026-11-02T09:55:00Z"},
        "f3": {"kind": "on it", "since": "2026-11-02T08:00:00Z"}}});
        let s = state(reviewed(two_open(), json!({"thread": owners})));
        assert_eq!(
            (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
            (
                &json!("2 findings · stuck 22 min"),
                &json!("red"),
                &json!(0),
                &json!(true)
            )
        );
        let s = state(reviewed(json!([]), json!({"thread": owners})));
        assert_eq!(
            (&s["word"], &s["colour"], &s["rank"], &s["needs"]),
            (
                &json!("Stuck 22 min"),
                &json!("red"),
                &json!(1),
                &json!(true)
            )
        );
        let s = state(card(json!({"thread": owners})));
        assert_eq!(
            (&s["word"], &s["colour"]),
            (&json!("Not reviewed yet"), &json!("red")),
            "another state keeps its word"
        );
        let ahead = json!({"owners": {"f1": {"kind": "stuck", "since": "2026-11-02T10:05:00Z"}}});
        let s = state(reviewed(json!([]), json!({"thread": ahead})));
        assert_eq!(s["word"], "Stuck 0 min", "never under 0");
        let half = json!({"owners": {"f1": {"kind": "stuck", "since": "2026-11-02T09:38:30Z"}}});
        let s = state(reviewed(json!([]), json!({"thread": half})));
        assert_eq!(s["word"], "Stuck 22 min", "21 and a half minutes round up");
        let review =
            json!({"owners": {"f2": {"kind": "review stuck", "since": "2026-11-02T09:55:00Z"}}});
        let s = state(reviewed(json!([]), json!({"thread": review})));
        assert_eq!(
            (&s["word"], &s["colour"]),
            (&json!("Stuck 5 min"), &json!("red")),
            "a stuck review counts"
        );
        let busy = json!({"owners": {"f3": {"kind": "on it", "since": "2026-11-02T08:00:00Z"}}});
        let s = state(reviewed(json!([]), json!({"thread": busy})));
        assert_eq!(s["colour"], "green");
    }

    #[test]
    fn a_clean_card_waits_for_its_running_checks() {
        let one = json!({"runningChecks": [{"name": "test", "required": true}, {"name": "lint", "required": false}]});
        let s = state(reviewed(json!([]), json!({"ci": one})));
        assert_eq!(
            (&s["kind"], &s["word"], &s["colour"], &s["mark"]),
            (
                &json!("checks"),
                &json!("Waits for test"),
                &json!("blue"),
                &json!("chk")
            )
        );
        let two =
            json!([{"name": "test", "required": true}, {"name": "orchard", "required": true}]);
        let s = state(reviewed(json!([]), json!({"ci": {"runningChecks": two}})));
        assert_eq!(s["word"], "Waits for 2 checks");

        let stays = |more: Value| {
            let s = state(reviewed(json!([]), more));
            assert_ne!(s["kind"], "checks", "{s}");
            assert_eq!(s["mark"], Value::Null);
        };
        stays(json!({"ci": {"runningChecks": [{"name": "lint", "required": false}]}}));
        stays(
            json!({"ci": {"runningChecks": two, "failing": [{"name": "lint", "required": false}]}}),
        );
        stays(json!({"ci": {"runningChecks": two}, "calls": [{"id": "f1"}]}));
        stays(
            json!({"ci": {"runningChecks": two}, "ready": {"missing": [{"point": 2, "owner": "you"}]}}),
        );
        let unreviewed = state(card(json!({"ci": {"runningChecks": two}})));
        assert_eq!(unreviewed["word"], "Not reviewed yet");
    }

    #[test]
    fn a_wait_mark_goes_over_every_other_state() {
        let what = "which orders count as gifts?";
        let mark = json!({"who": "Lena", "what": what, "link": "https://chat.example/1", "linkName": "Slack",
        "pr": "orders#403", "ticket": "API-12", "by": "you", "at": "2026-11-02T09:00:00Z"});
        let ready = json!({"missing": [{"point": 1, "kind": "findings", "owner": "you"}]});
        let s = state(reviewed(
            two_open(),
            json!({"wait": {"mark": mark}, "ready": ready}),
        ));
        assert_eq!(
            (&s["kind"], &s["word"], &s["colour"], &s["panel"]),
            (
                &json!("waiting"),
                &json!("Waits for Lena"),
                &json!("amber"),
                &json!("waits for Lena")
            )
        );
        assert_eq!(s["say"], format!("Waits for Lena: {what}"));
        assert_eq!(
            (&s["shut"], &s["needs"], &s["rank"]),
            (&json!(false), &json!(true), &json!(0)),
            "what needs you still opens the card"
        );
        assert_eq!(
            s["line"],
            json!({"text": what, "link": "https://chat.example/1", "linkName": "Slack"})
        );
        assert_eq!(
        s["title"],
        format!("{what}\norders #403 and the PRs on it wait for Lena, set by you at 09:00. Merge holds them until it is cleared.")
    );

        let long =
            "Ask the architect whether a cancelled order counts as lost or is returned\nand tell QA";
        let yours = json!({"who": "you", "yours": true, "what": long, "ticket": "API-12"});
        let s = state(reviewed(json!([]), json!({"wait": {"mark": yours}})));
        assert_eq!(
            (&s["kind"], &s["word"], &s["panel"], &s["shut"]),
            (
                &json!("waiting"),
                &json!("Your go"),
                &json!("your go"),
                &json!(true)
            )
        );
        assert_eq!(s["say"], format!("Yours: {long}"));
        let cut = "Ask the architect whether a cancelled order settles as lost or i…";
        assert_eq!(
            s["line"],
            json!({"text": cut, "link": null, "linkName": null})
        );
        assert_eq!(cut.chars().count(), 61, "60 characters and the mark");
        assert_eq!(
            s["title"],
            format!("{long}\nAPI-12 waits for you. Merge holds them until it is cleared.")
        );

        let running = json!({"background": {"phase": "reviewing"}, "wait": {"mark": mark},
        "ci": {"runningChecks": [{"name": "test", "required": true}]}});
        let s = state(card(running));
        assert_eq!(
            (&s["word"], &s["icon"], &s["mark"]),
            (&json!("Waits for Lena"), &Value::Null, &Value::Null),
            "the mark's word has no icon"
        );
        let two_lines = json!({"who": "Lena", "what": "short\nmore", "ticket": "API-12"});
        let s = state(card(json!({"wait": {"mark": two_lines}})));
        assert_eq!(
            s["line"]["text"], "short…",
            "a second line is cut with the mark"
        );
        let whole = "x".repeat(60);
        let s = state(card(
            json!({"wait": {"mark": {"who": "Lena", "what": whole}}}),
        ));
        assert_eq!(s["line"]["text"], whole, "60 characters fit");
        let spaced = format!("{} and more", "x".repeat(59));
        let s = state(card(
            json!({"wait": {"mark": {"who": "Lena", "what": spaced}}}),
        ));
        assert_eq!(
            s["line"]["text"],
            format!("{}…", "x".repeat(59)),
            "no space before the mark"
        );
    }

    #[test]
    fn the_status_carries_the_state_on_each_card() {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": false}}"#,
    );
        open_prs(&s, &[(401, node(401, "me", "Mine", json!({})))]);
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        reads(&status, "status");
        assert_eq!(
            status["myPrs"][0]["mineState"],
            json!({"kind": "unreviewed", "word": "Not reviewed yet", "icon": null, "colour": "grey", "rank": 4,
            "needs": false, "when": "#401", "mark": null, "line": null, "title": "", "panel": "", "say": "",
            "shut": false}),
            "{status:#}"
        );
        server.stop();

        // a stuck owner comes with the card's thread: the state is worked out once the thread is on the card
        let w = told();
        assert_eq!(at(&w, LATE, &["check", "--once"]).code, 0);
        assert_eq!(at(&w, STUCK, &["check", "--once"]).code, 0);
        let card = my_card(&w, STUCK);
        assert_eq!(card["thread"]["owners"]["c1"]["kind"], "stuck", "{card:#}");
        assert_eq!(
            (&card["mineState"]["word"], &card["mineState"]["colour"]),
            (&json!("1 finding · stuck 29 min"), &json!("red")),
            "{card:#}"
        );
    }
}

mod cards_mine_steps {
    //! An opened My PRs card's steps (Review, Fix, Push, Merge) are worked out by `prw`
    //! (crates/features/cards/src/minesteps.rs) and only read: minestrip.js, maprows.js and tourchapters.js lost
    //! the tables. Each test but the last reads the steps of one entry of `myPrs`.
    use std::fs;
    use std::path::Path;

    use prw_cards::minesteps::MineSteps;
    use prw_core::clock;
    use serde_json::{json, Value};

    const NOW: &str = "2026-11-02T10:00:00Z";
    const REVIEWED: &str = "2026-11-02T09:22:00Z";

    /// The steps of one entry at `NOW`, in a zone with no offset.
    fn steps(pr: Value) -> Value {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        MineSteps::json(&pr, clock::parse(NOW).unwrap())
    }

    /// #12 of orders with `more` over it, its review of its head found `findings`.
    fn reviewed(findings: Value, more: Value) -> Value {
        let mut pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123",
            "review": {"findings": findings, "reviewedAt": REVIEWED}});
        for (key, value) in more.as_object().unwrap() {
            pr[key] = value.clone();
        }
        pr
    }

    fn two_open() -> Value {
        json!([{"id": "f1"}, {"id": "f2"}])
    }

    /// The step of this name: its state and fact.
    fn said(steps: &Value, name: &str) -> (String, String) {
        let step = steps
            .as_array()
            .unwrap()
            .iter()
            .find(|step| step["name"] == name)
            .unwrap_or_else(|| panic!("no step {name}: {steps:#}"));
        let (state, fact) = (step["state"].as_str(), step["fact"].as_str());
        (state.unwrap().to_string(), fact.unwrap().to_string())
    }

    fn step<'a>(steps: &'a Value, name: &str) -> &'a Value {
        steps
            .as_array()
            .unwrap()
            .iter()
            .find(|step| step["name"] == name)
            .unwrap()
    }

    fn pair(state: &str, fact: &str) -> (String, String) {
        (state.to_string(), fact.to_string())
    }

    #[test]
    fn fix_says_idle_with_its_clock() {
        let owner = json!({"kind": "idle", "who": "API-12", "since": "2026-11-02T09:49:00Z"});
        let pr = reviewed(two_open(), json!({"thread": {"owners": {"f1": owner}}}));
        let steps = steps(pr);
        assert_eq!(said(&steps, "Fix"), pair("waits", "0 of 2 · idle 11 min"));
        assert_eq!(step(&steps, "Fix")["since"], "2026-11-02T09:49:00Z");
    }

    #[test]
    fn fix_counts_settled_teammate_comments() {
        let fix = |findings: Value, resolved: [bool; 2]| {
            let threads = json!([
                {"id": "c1", "label": "a", "resolved": resolved[0]},
                {"id": "c2", "label": "b", "resolved": resolved[1]}
            ]);
            let pr = reviewed(findings, json!({"fromReviewers": {"threads": threads}}));
            said(&steps(pr), "Fix")
        };
        let marked = json!([{"id": "f1", "mark": "fixed"}]);
        assert_eq!(fix(json!([]), [false, true]), pair("you", "1 of 2 · yours"));
        assert_eq!(fix(json!([]), [true, true]), pair("done", "2 settled"));
        assert_eq!(
            fix(marked.clone(), [false, true]),
            pair("you", "2 of 3 · yours")
        );
        assert_eq!(fix(marked, [true, true]), pair("done", "3 settled"));
        let none = reviewed(json!([]), json!({}));
        assert_eq!(said(&steps(none), "Fix"), pair("done", "nothing to fix"));
    }

    #[test]
    fn while_the_check_session_fixes_push_and_merge_wait_for_their_default() {
        let pr = reviewed(
            json!([]),
            json!({"state": "check_failing", "ci": {"state": "red", "failing": [{"name": "test", "required": true}]},
                "live": [{"fix": true}],
                "ready": {"line": {"items": [{"kind": "check", "say": "test failed · you", "owner": "you"}]}}}),
        );
        let s = steps(pr);
        assert_eq!(said(&s, "Fix"), pair("run", "fixing test"));
        assert_eq!(said(&s, "Push"), pair("wait", "after the fixes"));
        assert_eq!(said(&s, "Merge"), pair("wait", "after the push"));
    }

    #[test]
    fn fix_runs_in_check_failing_at_a_head_nobody_reviewed() {
        let pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123",
            "state": "check_failing", "ci": {"state": "red", "failing": [{"name": "test", "required": true}]},
            "live": [{"fix": true}]});
        let s = steps(pr);
        assert_eq!(said(&s, "Fix"), pair("run", "fixing test"));
        assert_eq!(said(&s, "Merge"), pair("wait", "after the push"));
    }

    #[test]
    fn fix_does_not_run_in_check_failing_while_no_check_session_works() {
        let pr = reviewed(
            json!([]),
            json!({"state": "check_failing", "ci": {"state": "red", "failing": [{"name": "test", "required": true}]}}),
        );
        assert_eq!(said(&steps(pr), "Fix"), pair("wait", "no session at work"));
    }

    #[test]
    fn a_running_review_leaves_the_steps_after_it_waiting() {
        let running = json!({"repo": "orders", "number": 12,
            "background": {"phase": "reviewing", "startedAt": REVIEWED}});
        let s = steps(running.clone());
        assert_eq!(said(&s, "Review"), pair("run", "since 09:22"));
        assert_eq!(said(&s, "Fix"), pair("wait", "after the review"));
        assert_eq!(said(&s, "Push"), pair("wait", "after the fixes"));
        let mut paused = running;
        paused["background"]["paused"] = json!("2026-11-02T09:30:00Z");
        assert_eq!(said(&steps(paused), "Review"), pair("wait", "paused"));
        let new = json!({"repo": "orders", "number": 12, "review": {"findings": []}});
        assert_eq!(said(&steps(new), "Review"), pair("wait", "new push"));
        let none = json!({"repo": "orders", "number": 12});
        assert_eq!(said(&steps(none), "Review"), pair("wait", "not yet"));
    }

    #[test]
    fn fix_says_who_has_the_open_items() {
        let owners = |owner: Value| reviewed(two_open(), json!({"thread": {"owners": owner}}));
        let stuck = owners(json!({"f1": {"kind": "stuck", "since": REVIEWED, "who": "API-12"}}));
        assert_eq!(said(&steps(stuck), "Fix"), pair("stuck", "0 of 2 · stuck"));

        let on_it = owners(json!({"f1": {"kind": "on it", "since": "2026-11-02T09:57:00Z"}}));
        let s = steps(on_it);
        assert_eq!(said(&s, "Fix"), pair("run", "0 of 2 · on it 3 min"));
        let fix = step(&s, "Fix");
        assert_eq!(
            (&fix["lead"], &fix["clock"], &fix["since"]),
            (
                &json!("0 of 2 · on it "),
                &json!("3 min"),
                &json!("2026-11-02T09:57:00Z")
            )
        );

        let told = reviewed(
            two_open(),
            json!({"thread": {"owners": {}, "tell": {"state": "telling", "name": "API-12-orders",
                "session": "API-12-orders", "told": {"status": "delivered", "at": REVIEWED}}}}),
        );
        let s = steps(told);
        assert_eq!(said(&s, "Fix"), pair("run", "0 of 2 · with API-12"));
        assert_eq!(
            step(&s, "Fix")["link"],
            json!({"id": "API-12-orders", "name": "API-12"})
        );
        assert_eq!(step(&s, "Fix")["lead"], "0 of 2 · with ");

        let nobody = reviewed(two_open(), json!({}));
        assert_eq!(said(&steps(nobody), "Fix"), pair("you", "0 of 2 · yours"));
        let stray = reviewed(
            two_open(),
            json!({"thread": {"tell": {"state": "none", "startsAt": "2026-11-02T10:07:00Z"}}}),
        );
        assert_eq!(
            said(&steps(stray), "Fix"),
            pair("you", "0 of 2 · yours"),
            "a stray startsAt puts no \"starts at\" in the Fix step"
        );
        let check = owners(json!({"check:lint": {"kind": "stuck", "since": REVIEWED}}));
        assert_eq!(
            said(&steps(check), "Fix"),
            pair("you", "0 of 2 · yours"),
            "a check's owner is not an item's"
        );
    }

    #[test]
    fn push_says_staged_fixes_and_auto_push() {
        let staged = |more: Value| reviewed(json!([{"id": "f1", "mark": "fixed locally"}]), more);
        assert_eq!(
            said(&steps(staged(json!({}))), "Push"),
            pair("you", "yours to push")
        );
        let auto = staged(json!({"autoFix": {"on": true}, "fixPush": {"on": true}}));
        assert_eq!(said(&steps(auto), "Push"), pair("run", "Auto-push"));
        let held = staged(json!({"fixPush": {"line": {"needs": true}}}));
        assert_eq!(said(&steps(held), "Push"), pair("you", "held"));

        let line = json!({"sha": "abcdef0123", "ids": ["f1", "f2"], "others": []});
        let pushed = reviewed(
            json!([{"id": "f1", "mark": "done"}]),
            json!({"fixPush": {"line": line}}),
        );
        let s = steps(pushed);
        assert_eq!(said(&s, "Push"), pair("done", "pushed abcdef0"));
        assert_eq!(step(&s, "Push")["push"], 2);
        let other = reviewed(
            json!([{"id": "f1", "mark": "done"}]),
            json!({"fixPush": {"line": {"sha": "9999999", "ids": ["f1"]}}}),
        );
        assert_eq!(
            step(&steps(other), "Push")["push"],
            0,
            "another head's push"
        );
    }

    #[test]
    fn an_open_conflict_with_nothing_staged_is_not_ready_and_does_not_light_push() {
        let open = |more: Value| {
            let mut more = more;
            more["behindMain"] = json!({"conflicts": true});
            more["autoFix"] = json!({"on": true});
            more["fixPush"] = json!({"on": true});
            reviewed(json!([{"id": "f1", "mark": "fixed locally"}]), more)
        };
        let waiting = open(json!({}));
        assert_eq!(
            said(&steps(waiting.clone()), "Push"),
            pair("wait", "Auto-push")
        );
        assert_eq!(
            prw_cards::minestate::MineState::of(&waiting, &json!({}), clock::parse(NOW).unwrap())
                .json()["word"],
            "Not ready · 1 left"
        );
        let staged = open(json!({"staged": true}));
        assert_eq!(said(&steps(staged), "Push"), pair("run", "Auto-push"));
    }

    #[test]
    fn merge_says_the_first_open_point_else_what_it_waits_for() {
        let item =
            |kind: &str, say: &str, owner: &str| json!({"kind": kind, "say": say, "owner": owner});
        let ready =
            |items: Value| reviewed(json!([]), json!({"ready": {"line": {"items": items}}}));
        let asks = ready(json!([item("findings", "2 findings · API-12", "API-12")]));
        assert_eq!(said(&steps(asks), "Merge"), pair("waits", "2 findings"));
        let base = ready(json!([item("base", "waits for #109 to merge", "#109")]));
        assert_eq!(said(&steps(base), "Merge"), pair("waits", "after #109"));
        let fixed = ready(json!([item("fixed", "3 fixed · PAY-1", "PAY-1")]));
        assert_eq!(said(&steps(fixed), "Merge").1, "3 fixed");
        let yours = ready(json!([item("draft", "It is a draft", "you")]));
        assert_eq!(said(&steps(yours), "Merge"), pair("you", "It is a draft"));

        let approval = steps(reviewed(json!([]), json!({})));
        assert_eq!(said(&approval, "Merge"), pair("waits", "an approval"));
        assert_eq!(step(&approval, "Merge")["person"], true);
        assert_eq!(step(&approval, "Merge")["life"], "waiting");

        let approved = |more: Value| {
            let mut pr = reviewed(json!([]), json!({"reviewDecision": "APPROVED"}));
            pr["merge"] = more;
            pr
        };
        let next = approved(json!({"kind": "ready", "text": "merges when green"}));
        assert_eq!(said(&steps(next), "Merge"), pair("run", "merges next"));
        let none = reviewed(json!([]), json!({"reviewDecision": "APPROVED"}));
        assert_eq!(said(&steps(none), "Merge"), pair("you", "yours to merge"));
        let link = "https://github.com/acme/orders/pull/12";
        let yours =
            approved(json!({"kind": "merge-you", "text": "Merge on GitHub ↗", "url": link}));
        let yours = steps(yours);
        assert_eq!(said(&yours, "Merge"), pair("you", "Merge on GitHub ↗"));
        assert_eq!(step(&yours, "Merge")["url"], link);
        let red = reviewed(
            json!([]),
            json!({"reviewDecision": "APPROVED", "ci": {"state": "red"}}),
        );
        assert_eq!(said(&steps(red), "Merge"), pair("you", "the check"));
    }

    #[test]
    fn a_fix_session_at_work_breathes_with_its_words() {
        let at_work = |busy: bool| {
            reviewed(
                two_open(),
                json!({"thread": {"owners": {"f1": {"kind": "on it", "since": REVIEWED}}},
                    "live": [{"fix": true, "busy": busy, "now": "running tests",
                    "nowSince": "2026-11-02T09:58:00Z"}]}),
            )
        };
        let s = steps(at_work(true));
        let fix = step(&s, "Fix");
        assert_eq!(
            (
                &fix["life"],
                &fix["doing"],
                &fix["doingSince"],
                &fix["doingClock"]
            ),
            (
                &json!("active"),
                &json!("running tests"),
                &json!("2026-11-02T09:58:00Z"),
                &json!("2 min")
            )
        );
        assert!(fix["label"]
            .as_str()
            .unwrap()
            .ends_with(", running tests · 2 min"));
        let idle = steps(at_work(false));
        assert_eq!(
            (&step(&idle, "Fix")["life"], &step(&idle, "Fix")["doing"]),
            (&json!(""), &json!(""))
        );
    }

    #[test]
    fn the_page_draws_the_steps_prw_works_out() {
        let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/ui");
        let read = |file: &str| fs::read_to_string(ui.join(file)).unwrap();
        let strip = read("minestrip/minestrip.js");
        for gone in ["const REVIEW", "const FIX", "const PUSH", "function merge"] {
            assert!(!strip.contains(gone), "minestrip.js still holds {gone}");
        }
        assert!(!read("minemove/minemove.js").contains("sessionTone"));
        assert!(read("statemap/maprows.js").contains("mineSteps"));
        let states = read("statemap/mapstates.js");
        assert!(
            states.contains("mineSteps") && !states.contains("reviewDecision"),
            "mapstates.js: the UI kit's card gives its steps, not the fields the page worked them from"
        );
        let map = read("statemap/statemap.js");
        assert!(
            map.contains("mapRows.withCard(map, pr)") && !map.contains("withCard(map, pr, view)"),
            "statemap.js: the map reads the card's steps, no view"
        );
        assert!(read("tourchapters/tourchapters.js").contains("mineSteps"));
        let card = read("minecard/minecard.js");
        let on_row = card.split("function onRow").nth(1).unwrap();
        let on_row = on_row.split("function html").next().unwrap();
        assert!(
            !on_row.contains("mineStrip.html"),
            "prw draws an opened card's steps"
        );
    }
}

mod cards_mine_fold {
    //! An opened My PRs card's Not ready fold is worked out by `prw` (crates/features/cards/src/minefold.rs, with
    //! `mineitems` and `mineowners` under it) and only read: readyfold.js lost its rows, and mineowners.js is gone.
    //! Each test but the last reads the fold of one entry of `myPrs` at a fixed time.
    use std::fs;
    use std::path::Path;

    use prw_cards::minefold::MineFold;
    use prw_core::clock;
    use serde_json::{json, Value};

    const NOW: &str = "2026-11-02T10:00:00Z";

    /// The fold of one entry at `NOW`, in a zone with no offset.
    fn fold(pr: Value) -> Value {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        MineFold::json(&pr, clock::parse(NOW).unwrap())
    }

    /// #12 of orders with `findings` and the ready check's `items`, `more` over it.
    fn card(findings: Value, items: Value, more: Value) -> Value {
        let mut pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123",
            "review": {"findings": findings, "reviewedAt": "2026-11-02T09:22:00Z"},
            "ready": {"missing": items, "line": {"state": "not", "left": 1, "items": items}}});
        for (key, value) in more.as_object().unwrap() {
            pr[key] = value.clone();
        }
        pr
    }

    fn point(number: u32, kind: &str, say: &str, owner: &str) -> Value {
        json!({"point": number, "kind": kind, "say": say, "owner": owner})
    }

    fn ids(fold: &Value) -> Vec<&str> {
        let rows = fold["rows"].as_array().unwrap();
        rows.iter().map(|row| row["id"].as_str().unwrap()).collect()
    }

    fn finding(id: &str, severity: &str, more: Value) -> Value {
        let mut found = json!({"id": id, "severity": severity, "problem": format!("Problem {id}. More words."),
            "file": "src/limits.rs", "line": 25});
        for (key, value) in more.as_object().unwrap() {
            found[key] = value.clone();
        }
        found
    }

    fn told_session() -> Value {
        json!({"state": "telling", "name": "API-12-orders", "session": "s1", "number": 12,
            "told": {"status": "delivered", "at": "2026-11-02T09:55:00Z"},
            "claimed": {"by": "session", "at": "2026-11-02T09:50:00Z"}})
    }

    #[test]
    fn rows_follow_the_points_and_a_criterion_a_finding_names_is_that_findings_row() {
        let findings = json!([
            finding("f1", "major", json!({})),
            finding("f2", "critical", json!({"ac": "5"})),
        ]);
        let items = json!([
            point(1, "findings", "2 findings · you", "you"),
            point(6, "running", "test running", "GitHub"),
        ]);
        let drawn = fold(card(findings.clone(), items, json!({})));
        assert_eq!(
            ids(&drawn),
            ["f2", "f1", "running-test running"],
            "critical first"
        );
        let running = &drawn["rows"][2];
        assert_eq!(running["glyph"], "spin");
        assert_eq!(running["mark"], "run");
        assert_eq!(running["owner"]["name"], "GitHub");

        let by_gap = json!([
            point(3, "gap", "AC 5 is not met · you", "you"),
            point(
                5,
                "questions",
                "A question waits · a teammate",
                "a teammate"
            ),
        ]);
        let mut gap = by_gap[0].clone();
        gap["ac"] = json!("5");
        let drawn = fold(card(findings, json!([gap, by_gap[1]]), json!({})));
        assert_eq!(
            ids(&drawn),
            ["f2", "questions-A question waits · a teammate"],
            "the finding that names the criterion is its row, and no other finding is listed"
        );
        assert_eq!(drawn["rows"][0]["point"], 3, "the criterion's point");
    }

    #[test]
    fn a_finding_told_to_a_session_names_it_and_a_finding_nobody_has_is_yours() {
        let findings = json!([finding("f1", "major", json!({"title": "A short title"}))]);
        let items = json!([point(1, "findings", "1 finding · API-12", "API-12")]);
        let told = fold(card(
            findings.clone(),
            items.clone(),
            json!({"thread": {"tell": told_session()}}),
        ));
        let owner = &told["rows"][0]["owner"];
        assert_eq!(
            (&owner["kind"], &owner["name"], &owner["id"]),
            (&json!("told"), &json!("API-12"), &json!("s1"))
        );
        assert_eq!(told["told"], true);
        assert!(owner["title"]
            .as_str()
            .unwrap()
            .contains("claimed #12 at 09:50"));
        assert_eq!(owner["ask"]["id"], "orders#12 f1");
        assert_eq!(owner["ask"]["head"], "A short title · limits.rs:25");

        let alone = fold(card(findings.clone(), items.clone(), json!({})));
        let owner = &alone["rows"][0]["owner"];
        assert_eq!(
            (&owner["kind"], &owner["name"]),
            (&json!("you"), &json!("You"))
        );
        assert_eq!(alone["told"], false);

        let owners = json!({"f1": {"kind": "on it", "who": "API-7-orders", "since": "2026-11-02T09:57:00Z"}});
        let elsewhere = fold(card(findings, items, json!({"thread": {"owners": owners}})));
        let owner = &elsewhere["rows"][0]["owner"];
        assert_eq!(
            (&owner["kind"], &owner["name"], &owner["id"]),
            (&json!("session"), &json!("API-7"), &json!("API-7-orders"))
        );
    }

    #[test]
    fn a_call_with_comments_open_is_one_row_of_yours() {
        let threads = json!([{"id": "PRRT_1", "label": "c1", "by": "lena", "path": "src/a.rs", "line": 8,
            "said": {"state": "your call"}, "comments": [{"by": "lena", "text": "Why not reuse it?"}]}]);
        let mut call = point(
            7,
            "calls",
            "Fix sessions ended, 1 comment still open · you",
            "you",
        );
        call["link"] = json!({"text": "lena's comment", "url": "https://github.example/c1"});
        let items = json!([point(2, "comments", "1 comment · you", "you"), call]);
        let more = json!({"state": "your_call", "fromReviewers": {"threads": threads},
            "thread": {"tell": {"state": "none"}}});
        let drawn = fold(card(json!([]), items, more));
        assert_eq!(ids(&drawn), ["ended"]);
        let row = &drawn["rows"][0];
        assert_eq!(
            (&row["kind"], &row["call"], &row["open"]),
            (&json!("ended"), &json!(true), &json!(true))
        );
        assert_eq!(row["link"]["text"], "lena's comment");
        assert_eq!(row["ref"], "your call");
        assert_eq!(row["owner"]["kind"], "call");
        assert_eq!(
            row["owner"]["start"], true,
            "nobody has it: Start a fix session"
        );
    }

    #[test]
    fn a_new_call_is_a_new_part_so_what_you_kept_for_an_old_one_is_forgotten() {
        let call = point(
            7,
            "calls",
            "Fix sessions ended, 1 comment still open · you",
            "you",
        );
        let part = |thread: &str| {
            let threads = json!([{"id": thread, "label": "c1", "by": "lena", "comments": [{"text": "Why?"}]}]);
            let more = json!({"state": "your_call", "fromReviewers": {"threads": threads},
                "thread": {"tell": {"state": "none"}}});
            let drawn = fold(card(json!([]), json!([call.clone()]), more));
            drawn["rows"][0]["part"].clone()
        };
        assert_eq!(part("PRRT_1"), json!("row ended PRRT_1"));
        assert_ne!(
            part("PRRT_1"),
            part("PRRT_2"),
            "the next call starts as it starts"
        );
    }

    #[test]
    fn the_group_over_open_items_with_nobody_never_says_starts_at() {
        let findings = json!([finding("f1", "major", json!({}))]);
        let items = json!([point(1, "findings", "1 finding · you", "you")]);
        let tell = json!({"state": "none", "startsAt": "2026-11-02T10:07:00Z"});
        let drawn = fold(card(findings, items, json!({"thread": {"tell": tell}})));
        let owner = drawn["rows"][0]["owner"].to_string();
        assert!(owner.contains("No session"), "{owner}");
        assert!(!owner.to_lowercase().contains("starts at"), "{owner}");
    }

    #[test]
    fn a_rows_clock_shows_only_when_it_differs_from_its_groups() {
        let findings = json!([
            finding("f1", "major", json!({})),
            finding("f2", "major", json!({})),
            finding("f3", "major", json!({})),
        ]);
        let owners = json!({
            "f1": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:57:00Z"},
            "f2": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:51:00Z"},
            "f3": {"kind": "sent", "who": "API-12-orders", "at": "2026-11-02T09:55:00Z"},
        });
        let items = json!([point(1, "findings", "3 findings · API-12", "API-12")]);
        let more = json!({"thread": {"tell": told_session(), "owners": owners}});
        let drawn = fold(card(findings, items, more));
        let clock = |at: usize| drawn["rows"][at]["clock"].clone();
        assert_eq!(clock(0), json!(null), "the group's own");
        assert_eq!(
            clock(1),
            json!({"text": "on it 9 min", "tone": "blue", "since": "2026-11-02T09:51:00Z"})
        );
        assert_eq!(
            clock(2),
            json!({"text": "told 09:55", "tone": "blue", "since": null})
        );
        let title = drawn["rows"][0]["owner"]["title"].as_str().unwrap();
        assert!(
            title.starts_with("on it 3 min"),
            "the group's words lead the hover: {title}"
        );
    }

    #[test]
    fn the_green_line_names_the_clear_points_and_optional_checks_fold_apart() {
        let findings = json!([finding("f1", "major", json!({}))]);
        let items = json!([point(3, "gap", "AC 2 is not met · you", "you")]);
        let mut gap = items[0].clone();
        gap["ac"] = json!("2");
        let ci = json!({"state": "amber", "passed": 9, "failing": [{"name": "lint", "required": false}]});
        let drawn = fold(card(findings.clone(), json!([gap]), json!({"ci": ci})));
        let green = drawn["green"].as_str().unwrap();
        assert_eq!(
            green,
            "Review, comments, waits, questions, your call: clear"
        );
        assert!(
            !green.contains("checks"),
            "optional checks fold apart: {green}"
        );
        assert_eq!(
            drawn["soft"]["summary"],
            "1 optional check failed · 9 passed"
        );
        assert_eq!(drawn["soft"]["rows"][0]["owner"]["kind"], "soft");
        assert_eq!(drawn["soft"]["rows"][0]["mark"], "check-soft");

        let items = json!([
            point(1, "review", "Review", "you"),
            point(2, "comments", "1 comment · you", "you")
        ]);
        let none = fold(card(json!([]), items, json!({})));
        assert_eq!(
            none["green"],
            "Criteria, waits, questions, checks, your call: clear"
        );
        assert_eq!(none["soft"], json!(null));
        let heads = fold(card(
            json!([]),
            json!([]),
            json!({"ready": {"missing": [], "headsUp": ["the doc lags"],
            "line": {"state": "not", "left": 1, "items": [point(1, "wait", "It waits · you", "you")]}}}),
        ));
        assert_eq!(heads["heads"], json!(["the doc lags"]));
    }

    #[test]
    fn a_ready_pr_has_no_rows() {
        let ready = json!({"missing": [], "line": {"state": "ready", "left": 0, "checks": false, "items": []}});
        let drawn = fold(card(json!([]), json!([]), json!({"ready": ready})));
        assert_eq!(drawn["line"]["state"], "ready");
        assert_eq!(drawn["rows"], json!([]));
        assert_eq!(drawn["green"], "");
        assert_eq!(drawn["told"], false);
        let unchecked = json!({"repo": "orders", "number": 12});
        assert_eq!(fold(unchecked), json!(null), "no ready check, no fold");
    }

    #[test]
    fn telling_js_no_longer_promises_a_start_after_10_minutes() {
        let dashboard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
        let telling = fs::read_to_string(dashboard.join("ui/telling/telling.js")).unwrap();
        assert!(
            telling.contains("claim ${"),
            "telling.js lost the claim note"
        );
        assert!(
            !telling.contains("no claim in 10 min"),
            "telling.js still names the 10 minute wait"
        );
        assert!(
            !telling.contains("starts one"),
            "telling.js still says PR Watch starts a session"
        );
    }

    #[test]
    fn the_page_draws_the_fold_prw_works_out() {
        let dashboard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
        let read = |file: &str| fs::read_to_string(dashboard.join("ui").join(file)).unwrap();
        let fold = read("readyfold/readyfold.js");
        for gone in [
            "function rows",
            "function who",
            "function green",
            "function optional",
            "function readyRow",
        ] {
            assert!(!fold.contains(gone), "readyfold.js still holds {gone}");
        }
        assert!(!fold.contains("function fill"), "prw draws each row's body");
        assert!(!dashboard.join("ui/mineowners/mineowners.js").exists());
        assert!(!read("minemove/minemove.js").contains("mineOwners"));
        assert!(
            !read("mineitems/mineitems.js").contains("ui/mineowners/"),
            "mineitems.js points at the deleted ui/mineowners/"
        );
        let card = read("minecard/minecard.js");
        let on_row = card.split("function onRow").nth(1).unwrap();
        let on_row = on_row.split("function html").next().unwrap();
        assert!(
            !on_row.contains("readyFold.html"),
            "prw draws an opened card's fold"
        );
        assert!(
            !on_row.contains("readyFold.fill"),
            "the page fills no row's body"
        );
    }
}

mod cards_mine_opens {
    //! What a finding row, a comment row and the call row of an opened My PRs card open to is worked out by `prw`
    //! (crates/features/cards/src/mineopens.rs, with `minereplies` and `mineownerline`) and drawn by
    //! `mine_body.html`: findings.js, teamcomments.js and the rest no longer draw it. Each test reads the fold of one
    //! entry of `myPrs` at a fixed time, run through `opened`.
    use crate::common::session_id;
    use prw_core::session::Kind;
    use std::fs;
    use std::path::Path;

    use prw_cards::minefold::MineFold;
    use prw_cards::mineopens::opened;
    use prw_core::clock;
    use serde_json::{json, Value};

    const NOW: &str = "2026-11-02T10:00:00Z";

    /// The fold of one entry at `NOW` in a zone with no offset, each row with what it opens to; `kept` is what is kept.
    fn open_fold(pr: &Value, kept: &dyn Fn(&str) -> Option<Value>) -> Value {
        open_answered(pr, &json!({}), kept)
    }

    /// The same, with the status's own answer (the running rebases, the watcher, the working hours).
    fn open_answered(pr: &Value, answer: &Value, kept: &dyn Fn(&str) -> Option<Value>) -> Value {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let now = clock::parse(NOW).unwrap();
        opened(MineFold::json(pr, now), pr, answer, now, kept)
    }

    /// #12 of orders with `findings`, the ready check's `items` and `more` over it.
    fn card(findings: Value, items: Value, more: Value) -> Value {
        let mut pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123", "url": "https://github.example/12",
            "review": {"findings": findings, "head": "abc1234", "reviewedAt": "2026-11-02T09:22:00Z"},
            "ready": {"missing": items, "line": {"state": "not", "left": 1, "items": items}}});
        for (key, value) in more.as_object().unwrap() {
            pr[key] = value.clone();
        }
        pr
    }

    fn point(number: u32, kind: &str, say: &str, owner: &str) -> Value {
        json!({"point": number, "kind": kind, "say": say, "owner": owner})
    }

    fn finding(id: &str, more: Value) -> Value {
        let mut found = json!({"id": id, "severity": "major", "problem": format!("Problem {id}. More words."),
            "file": "src/limits.rs", "line": 25, "link": "https://github.example/12/files#L25"});
        for (key, value) in more.as_object().unwrap() {
            found[key] = value.clone();
        }
        found
    }

    fn row<'a>(fold: &'a Value, id: &str) -> &'a Value {
        let rows = fold["rows"].as_array().unwrap();
        rows.iter()
            .find(|row| row["id"] == id)
            .unwrap_or_else(|| panic!("no row {id}: {fold}"))
    }

    fn said(who: &str, minute: u32, text: &str) -> Value {
        json!({"who": who, "at": format!("2026-11-02T09:{minute:02}:00Z"), "parts": [{"kind": "text", "text": text}]})
    }

    fn nothing(_: &str) -> Option<Value> {
        None
    }

    /// What the row `id` of the entry's fold opens to, nothing kept.
    fn opens_of(pr: &Value, id: &str) -> Value {
        row(&open_fold(pr, &nothing), id)["opens"].clone()
    }

    fn findings_point() -> Value {
        json!([point(1, "findings", "findings · you", "you")])
    }

    #[test]
    fn a_finding_opens_to_its_debate_owner_and_newest_three_replies() {
        let mut lines: Vec<Value> = (1..=5)
            .map(|n| said("review", 50 + n, &format!("reply {n}")))
            .collect();
        lines[4] = said("API-12", 57, "use `retry()` and **stop** at 3");
        let more = json!({
            "settle": {"findings": {"f1": {"kind": "agreed", "text": "agreed: fix it"}}},
            "thread": {"threads": {"f1": lines}, "waiting": {},
                "owners": {"f1": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:57:00Z"}}},
        });
        let pr = card(json!([finding("f1", json!({}))]), findings_point(), more);
        let fold = open_fold(&pr, &nothing);
        let opens = &row(&fold, "f1")["opens"];
        assert_eq!(opens["kind"], "finding");
        assert_eq!(opens["dom"], "finding-orders-12-f1");
        assert_eq!(opens["problem"], "Problem f1. More words.");
        assert_eq!(opens["settle"]["kind"], "agreed");
        assert_eq!(opens["settle"]["text"], "agreed: fix it");
        assert_eq!(opens["place"]["text"], "src/limits.rs:25");
        assert_eq!(opens["place"]["url"], "https://github.example/12/files#L25");

        let owner = &opens["owner"];
        assert_eq!(owner["tone"], "");
        assert_eq!(owner["since"], "2026-11-02T09:57:00Z");
        assert_eq!(
            owner["pieces"],
            json!([{"kind": "session", "text": "API-12-orders"}, {"kind": "text", "text": " is on it · "},
                {"kind": "tick", "text": "3 min"}])
        );

        let thread = &opens["thread"];
        let at = |lines: &Value| -> Vec<String> {
            let each = lines.as_array().unwrap().iter();
            each.map(|line| line["at"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(
            at(&thread["older"]),
            ["09:51", "09:52"],
            "two older ones apart"
        );
        assert_eq!(
            at(&thread["newest"]),
            ["09:53", "09:54", "09:57"],
            "the newest three"
        );
        assert_eq!(thread["earlier"], "2 earlier replies");
        let last = &thread["newest"][2];
        assert_eq!(last["key"], "orders#12 f1 4");
        assert_eq!(
            last["parts"][0]["pieces"],
            json!([{"kind": "text", "text": "use "}, {"kind": "code", "text": "retry()"},
                {"kind": "text", "text": " and "}, {"kind": "b", "pieces": [{"kind": "text", "text": "stop"}]},
                {"kind": "text", "text": " at 3"}]),
            "a code piece and a bold one are apart"
        );
    }

    #[test]
    fn bold_may_hold_code_and_three_stars_keep_the_bold() {
        let lines = vec![
            said("review", 51, "**`name`** is wrong"),
            said("review", 52, "**see `x` here**"),
            said("review", 53, "***word***"),
        ];
        let more = json!({"thread": {"threads": {"f1": lines}, "waiting": {}}});
        let pr = card(json!([finding("f1", json!({}))]), findings_point(), more);
        let fold = open_fold(&pr, &nothing);
        let thread = &row(&fold, "f1")["opens"]["thread"];
        let pieces = |n: usize| thread["newest"][n]["parts"][0]["pieces"].clone();
        assert_eq!(
            pieces(0),
            json!([{"kind": "b", "pieces": [{"kind": "code", "text": "name"}]},
                {"kind": "text", "text": " is wrong"}])
        );
        assert_eq!(
            pieces(1),
            json!([{"kind": "b", "pieces": [{"kind": "text", "text": "see "},
                {"kind": "code", "text": "x"}, {"kind": "text", "text": " here"}]}])
        );
        assert_eq!(
            pieces(2),
            json!([{"kind": "text", "text": "*"},
                {"kind": "b", "pieces": [{"kind": "text", "text": "word"}]}, {"kind": "text", "text": "*"}])
        );
    }

    #[test]
    fn a_calls_positions_name_the_session_that_took_it() {
        let call =
            json!({"kind": "call", "text": "your call", "review": "keep it", "session": "drop it"});
        let more = json!({"settle": {"findings": {"f1": call}}, "thread": {"tell": {"state": "telling",
            "name": "API-12-orders", "session": "s1"}}});
        let items = json!([point(7, "calls", "1 call · you", "you")]);
        let fold = open_fold(
            &card(json!([finding("f1", json!({}))]), items, more),
            &nothing,
        );
        let opens = &row(&fold, "f1")["opens"];
        assert_eq!(opens["settle"]["call"], true);
        assert_eq!(opens["settle"]["review"], "keep it");
        assert_eq!(opens["settle"]["session"], "drop it");
        assert_eq!(
            opens["settle"]["by"],
            json!({"id": "s1", "name": "API-12-orders", "link": true})
        );
        let choices: Vec<Value> =
            serde_json::from_str(opens["mark"]["choices"].as_str().unwrap()).unwrap();
        let values: Vec<&str> = choices
            .iter()
            .map(|one| one["value"].as_str().unwrap())
            .collect();
        assert_eq!(
            values,
            [
                "",
                "pick:review",
                "pick:session",
                "done",
                "not relevant",
                "left as is"
            ]
        );
        assert_eq!(opens["mark"]["label"], "Your call");
    }

    #[test]
    fn send_is_offered_only_for_a_finding_not_told_and_not_a_call() {
        let found = json!([
            finding("f1", json!({})),
            finding("f2", json!({})),
            finding("f3", json!({}))
        ]);
        let items = json!([
            point(1, "findings", "findings · you", "you"),
            point(7, "calls", "1 call · you", "you")
        ]);
        let more = json!({"settle": {"findings": {"f3": {"kind": "call", "text": "your call"}}},
            "thread": {"told": {"f2": "2026-11-02T09:55:00Z"}}});
        let fold = open_fold(&card(found, items, more), &nothing);
        let send = |id: &str| row(&fold, id)["opens"]["send"].clone();
        assert_eq!(send("f1"), true);
        assert_eq!(send("f2"), false, "told by itself, no answer yet");
        assert_eq!(send("f3"), false, "a call goes to you");
    }

    #[test]
    fn a_calls_fix_starts_open_and_a_kept_press_wins() {
        let found = json!([
            finding("f1", json!({"fix": "stop at 3"})),
            finding(
                "f3",
                json!({"fix": "stop at 5",
            "fallback": "return", "stays": "the limit"})
            )
        ]);
        let items = json!([
            point(1, "findings", "findings · you", "you"),
            point(7, "calls", "1 call · you", "you")
        ]);
        let more = json!({"settle": {"findings": {"f3": {"kind": "call", "text": "your call"}}}});
        let pr = card(found, items, more);
        let fold = open_fold(&pr, &nothing);
        let fix = |fold: &Value, id: &str| row(fold, id)["opens"]["fix"].clone();
        assert_eq!(fix(&fold, "f3")["open"], true, "a call starts open");
        assert_eq!(fix(&fold, "f1")["open"], false);
        assert_eq!(fix(&fold, "f3")["part"], "fix abc1234 f3");
        assert_eq!(fix(&fold, "f3")["key"], "orders#12 abc1234 f3");
        assert_eq!(fix(&fold, "f3")["stays"], "the limit");
        assert_eq!(fix(&fold, "f1")["words"], "The fix");

        let kept = |key: &str| (key == "orders#12 fix abc1234 f3").then_some(Value::Bool(false));
        assert_eq!(
            fix(&open_fold(&pr, &kept), "f3")["open"],
            false,
            "what you kept wins"
        );
        let kept = |key: &str| (key == "orders#12 fix abc1234 f1").then_some(Value::Bool(true));
        assert_eq!(fix(&open_fold(&pr, &kept), "f1")["open"], true);
        let older = |key: &str| (key == "orders#12 fix 9999999 f3").then_some(Value::Bool(false));
        assert_eq!(
            fix(&open_fold(&pr, &older), "f3")["open"],
            true,
            "a fix closed on another review's head does not carry over"
        );

        let plain = open_fold(
            &card(
                json!([finding("f2", json!({}))]),
                findings_point(),
                json!({}),
            ),
            &nothing,
        );
        assert_eq!(
            row(&plain, "f2")["opens"]["fix"],
            json!(null),
            "no fix, no fold"
        );
    }

    fn thread(more: Value) -> Value {
        let mut thread = json!({"id": "PRRT_1", "label": "c1", "by": "lena", "path": "src/a.rs", "line": 8,
            "url": "https://github.example/c1", "comments": [{"by": "lena", "at": "2026-11-02T09:30:00Z", "text": "Why not reuse it?"}]});
        for (key, value) in more.as_object().unwrap() {
            thread[key] = value.clone();
        }
        thread
    }

    fn comment_fold(thread: Value) -> Value {
        let items = json!([point(2, "comments", "1 comment · you", "you")]);
        let more = json!({"fromReviewers": {"threads": [thread]}});
        open_fold(&card(json!([]), items, more), &nothing)
    }

    #[test]
    fn a_comments_reply_is_posted_only_once_its_fix_is_pushed() {
        let word = |more: Value| {
            let mut word =
                json!({"state": "fixed", "why": "it reuses it now", "reply": "Reused it."});
            for (key, value) in more.as_object().unwrap() {
                word[key] = value.clone();
            }
            word
        };
        let draft = |thread: Value| row(&comment_fold(thread), "c1")["opens"]["draft"].clone();

        let staged = draft(thread(json!({"said": word(json!({}))})));
        assert_eq!(staged["head"], "reply to post once the fix is pushed");
        assert_eq!(staged["post"], json!(null), "no Post yet");

        let pushed = draft(thread(
            json!({"said": word(json!({"pushed": "4a1b2c3d4e"}))}),
        ));
        assert_eq!(pushed["head"], "reply to post");
        assert_eq!(pushed["post"]["thread"], "PRRT_1");
        assert_eq!(pushed["text"], "Reused it.");

        let posted = draft(thread(
            json!({"said": word(json!({"pushed": "4a1b2c3d4e", "posted": "2026-11-02T09:40:00Z"}))}),
        ));
        assert_eq!(posted["head"], "your reply, posted 09:40");
        assert_eq!(posted["post"], json!(null));

        assert_eq!(
            draft(thread(json!({"said": word(json!({})), "replied": true}))),
            json!(null),
            "you replied"
        );
        assert_eq!(draft(thread(json!({}))), json!(null), "nothing drafted");

        let shown = comment_fold(thread(
            json!({"said": word(json!({"pushed": "4a1b2c3d4e"})), "outdated": true}),
        ));
        let words = &row(&shown, "c1")["opens"]["state"];
        assert_eq!(words["outdated"], true);
        assert_eq!(
            words["said"],
            json!({"look": "fixed", "text": "fixed, pushed 4a1b2c3 · it reuses it now"})
        );
    }

    #[test]
    fn a_comment_opens_in_full_with_its_place_and_the_newest_replies_after_its_first() {
        let comments: Vec<Value> = (0..3)
            .map(|n| json!({"by": "lena", "at": format!("2026-11-02T09:3{n}:00Z"), "text": format!("Comment {n}")}))
            .collect();
        let fold = comment_fold(thread(json!({"comments": comments})));
        let opens = &row(&fold, "c1")["opens"];
        assert_eq!(opens["dom"], "team-orders-12-PRRT_1");
        assert_eq!(opens["first"]["who"], "lena");
        assert_eq!(opens["first"]["key"], "orders#12 PRRT_1 0");
        assert_eq!(
            opens["thread"]["newest"].as_array().unwrap().len(),
            2,
            "its first is not a reply"
        );
        assert_eq!(opens["place"]["text"], "src/a.rs:8");
        assert_eq!(opens["marked"], false, "an open comment is not marked");
        assert_eq!(opens["mark"]["value"], "");
        assert_eq!(opens["mark"]["label"], "Mark");
    }

    #[test]
    fn the_call_row_opens_to_each_open_comment_not_a_call() {
        let call = json!({"id": "PRRT_1", "label": "c1", "by": "lena", "said": {"state": "your call"},
            "comments": [{"by": "lena", "text": "Why not reuse it?"}]});
        let plain = json!({"id": "PRRT_2", "label": "c2", "by": "sam", "comments": [{"by": "sam", "text": "Rename it."}]});
        let answered = json!({"id": "PRRT_3", "label": "c3", "by": "kim", "answered": true, "comments": [{"by": "kim", "text": "Done?"}]});
        let items = json!([
            point(2, "comments", "1 comment · you", "you"),
            point(7, "calls", "Fix sessions ended · you", "you")
        ]);
        let more = json!({"state": "your_call", "fromReviewers": {"threads": [call, plain, answered]},
            "thread": {"tell": {"state": "none"}}});
        let fold = open_fold(&card(json!([]), items, more), &nothing);
        let opens = &row(&fold, "ended")["opens"];
        assert_eq!(opens["kind"], "ended");
        let ids: Vec<&Value> = opens["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|part| &part["id"])
            .collect();
        assert_eq!(
            ids,
            [&json!("PRRT_2")],
            "the call itself and the answered one are not listed"
        );
    }

    #[test]
    fn a_stuck_owner_offers_its_window_and_where_to_switch_only_for_a_session_it_started() {
        let owner = json!({"kind": "stuck", "who": "API-12-orders", "since": "2026-11-02T09:38:00Z", "acts": "stuck",
            "ids": ["f1", "f2"], "nudged": "2026-11-02T09:48:00Z"});
        let tell = |state: &str| {
            json!({"state": state, "session": "s1", "name": "API-12-orders",
            "menu": [{"session": "s1"}, {"session": "s2", "name": "API-7-orders"}]})
        };
        let line = |state: &str| {
            let more = json!({"thread": {"tell": tell(state), "owners": {"f1": owner}}});
            let fold = open_fold(
                &card(json!([finding("f1", json!({}))]), findings_point(), more),
                &nothing,
            );
            row(&fold, "f1")["opens"]["owner"].clone()
        };
        let started = line("started");
        assert_eq!(started["tone"], "red");
        assert_eq!(started["where"], "switch the session above");
        assert_eq!(started["acts"][0]["text"], "Open its window");
        assert_eq!(started["acts"][0]["ids"], "f1,f2");
        assert_eq!(started["pieces"][0]["text"], "Stuck 22 min: ");
        assert_eq!(
            started["pieces"][2]["text"],
            " has not answered · nudged at 09:48"
        );
        assert_eq!(
            line("telling")["acts"],
            json!([]),
            "a window it did not start cannot be opened here"
        );
    }

    /// A card with one failing check `test`, its point and `more` over it.
    fn failing_card(check: Value, more: Value) -> Value {
        let items = json!([point(6, "failing", "1 failing check · you", "you")]);
        let mut shown = json!({"ci": {"state": "red", "failing": [check]}});
        for (key, value) in more.as_object().unwrap() {
            shown[key] = value.clone();
        }
        card(json!([]), items, shown)
    }

    fn red_test(more: Value) -> Value {
        let mut check = json!({"name": "test", "required": true, "url": "https://github.example/job/1",
            "at": "2026-11-02T09:42:00Z", "run": "1"});
        for (key, value) in more.as_object().unwrap() {
            check[key] = value.clone();
        }
        check
    }

    #[test]
    fn a_failing_check_opens_to_its_line_rerun_owner_word_and_reading() {
        let reading = json!({"verdict": "infra: the database container crashed", "details": "- What failed: the tests never ran",
            "at": "2026-11-02T09:50:00Z"});
        let more = json!({"head": "abc1234", "review": {"head": "old0000", "findings": []},
            "thread": {"threads": {"check:test": [said("API-12", 55, "noted, no change")]}, "waiting": {},
                "owners": {"check:test": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:57:00Z"}}}});
        let shown = failing_card(red_test(json!({"found": reading})), more);
        let fold = open_fold(&shown, &nothing);
        let opens = &row(&fold, "check:test")["opens"];
        assert_eq!(opens["kind"], "check");
        assert_eq!(opens["name"], "test");
        assert_eq!(opens["url"], "https://github.example/job/1");
        assert_eq!(opens["required"], true);
        assert_eq!(opens["at"], "09:42");
        assert_eq!(
            opens["rerun"]["state"], "button",
            "Re-run is there to press"
        );
        assert_eq!(opens["owner"]["pieces"][0]["text"], "API-12-orders");
        assert_eq!(opens["thread"]["newest"][0]["who"], "API-12");
        assert_eq!(
            opens["thread"]["newest"][0]["key"],
            "orders#12 check:test 0"
        );
        let found = &opens["found"];
        assert_eq!(found["verdict"], "infra: the database container crashed");
        assert_eq!(found["at"], "09:50");
        assert_eq!(
            found["part"], "found abc1234 test",
            "kept by the PR's head, a check runs on it, not by the review's older one"
        );
        assert_eq!(found["open"], false, "closed until you open it");

        let kept = |key: &str| (key == "orders#12 found abc1234 test").then_some(json!(true));
        let fold = open_fold(&shown, &kept);
        assert_eq!(row(&fold, "check:test")["opens"]["found"]["open"], true);

        let optional = failing_card(red_test(json!({"required": false, "run": null})), json!({}));
        let soft = &open_fold(&optional, &nothing)["soft"]["rows"][0]["opens"];
        assert_eq!(soft["required"], false);
        assert_eq!(soft["rerun"]["state"], "", "no run to run again, no button");
        assert!(soft["found"].is_null());
    }

    #[test]
    fn a_rerun_says_who_ran_it_and_how_it_ended() {
        let at = "2026-11-02T09:50:00Z";
        let run = |rerun: Value, check: Value| -> Value {
            let mut check = red_test(check);
            check["rerun"] = rerun;
            let fold = open_fold(&failing_card(check, json!({})), &nothing);
            row(&fold, "check:test")["opens"].clone()
        };
        let yours = run(json!({"at": at, "ok": true, "by": "you"}), json!({}));
        assert_eq!(yours["rerun"]["state"], "running", "your re-run runs");
        assert_eq!(yours["rerun"]["started"], "09:50");
        assert!(yours["ran"].is_null(), "yours is on the check's line only");

        let app = run(json!({"at": at, "ok": true, "by": "app"}), json!({}));
        assert_eq!(
            app["ran"]["text"],
            "PR Watch ran it again at 09:50 · running"
        );
        assert_eq!(app["ran"]["tone"], "");
        assert_eq!(
            app["rerun"]["state"], "",
            "it runs: no Re-run to press, and it is not yours to say"
        );

        let again = run(
            json!({"at": "2026-11-02T09:30:00Z", "ok": true, "by": "app"}),
            json!({"at": "2026-11-02T09:42:00Z"}),
        );
        assert_eq!(
            again["ran"]["text"],
            "PR Watch ran it again at 09:30 · failed again"
        );
        assert_eq!(again["ran"]["tone"], "red");
        assert_eq!(
            again["rerun"]["state"], "button",
            "it reported, so Re-run is back"
        );

        let refused = run(
            json!({"at": at, "ok": false, "why": "", "by": "app"}),
            json!({}),
        );
        assert_eq!(
            refused["ran"]["text"],
            "PR Watch could not run it again: GitHub refused"
        );
        assert_eq!(refused["ran"]["tone"], "amber");
        let said_why = run(
            json!({"at": at, "ok": false, "why": "too old", "by": "app"}),
            json!({}),
        );
        assert_eq!(
            said_why["ran"]["text"],
            "PR Watch could not run it again: too old"
        );
    }

    #[test]
    fn the_check_session_that_looked_and_told_you_is_named() {
        let session = json!({"name": session_id(Kind::Check, "ORD-5", "orders", "167"), "at": "2026-11-02T09:10:00Z"});
        let fold = open_fold(
            &failing_card(red_test(json!({"session": session})), json!({})),
            &nothing,
        );
        let told = &row(&fold, "check:test")["opens"]["told"];
        assert_eq!(
            told["name"],
            session_id(Kind::Check, "ORD-5", "orders", "167")
        );
        assert_eq!(told["at"], "09:10");
        let fold = open_fold(&failing_card(red_test(json!({})), json!({})), &nothing);
        assert!(row(&fold, "check:test")["opens"]["told"].is_null());
    }

    /// An entry with a Solve change handed to its session.
    fn handed_card(change: Value) -> Value {
        let items = json!([point(9, "change", "1 change handed · you", "you")]);
        card(json!([]), items, json!({"handed": [change]}))
    }

    const SOLVE: &str = "Rebase on main and solve the conflicts. It conflicts in src/a/one.rs, src/b/two.rs. Keep both tests. Run exactly: git rebase 0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn a_handed_change_opens_to_its_words_files_and_command() {
        let change = json!({"id": "h1", "what": SOLVE, "by": "API-10-orders", "at": "2026-11-02T09:20:00Z", "why": "https://chat.example/p1"});
        let fold = open_fold(&handed_card(change), &|key| {
            (key == "orders#12 hand h1").then_some(json!(true))
        });
        let opens = &row(&fold, "h1")["opens"];
        assert_eq!(opens["kind"], "change");
        assert_eq!(
            opens["said"],
            "Rebase on main and solve the conflicts. Keep both tests."
        );
        assert_eq!(
            opens["files"],
            json!([{"name": "one.rs", "path": "src/a/one.rs"}, {"name": "two.rs", "path": "src/b/two.rs"}])
        );
        assert_eq!(opens["part"], "hand h1");
        assert_eq!(opens["open"], true, "the files fold is as you left it");
        assert_eq!(opens["command"]["text"], "git rebase 0123456");
        assert_eq!(
            opens["command"]["title"], "git rebase 0123456789abcdef0123456789abcdef01234567",
            "the full sha is the hover"
        );
        assert_eq!(opens["by"], "API-10-orders");
        assert_eq!(opens["at"], "09:20");
        assert_eq!(
            opens["why"],
            json!({"text": "https://chat.example/p1", "link": true})
        );
    }

    #[test]
    fn any_other_change_is_said_as_it_is() {
        let change = json!({"id": "h2", "what": "Name the key after the order", "by": "API-10-orders",
            "at": "2026-11-02T09:20:00Z", "why": "the lock waits"});
        let fold = open_fold(&handed_card(change), &nothing);
        let opens = &row(&fold, "h2")["opens"];
        assert_eq!(opens["said"], "Name the key after the order");
        assert_eq!(opens["files"], json!([]));
        assert!(opens["command"].is_null());
        assert_eq!(
            opens["why"],
            json!({"text": "the lock waits", "link": false})
        );
        assert_eq!(opens["open"], false);
        let bare = json!({"id": "h3", "what": "Drop it", "by": "API-10-orders", "at": "2026-11-02T09:20:00Z"});
        let fold = open_fold(&handed_card(bare), &nothing);
        assert!(row(&fold, "h3")["opens"]["why"].is_null());
    }

    /// An entry behind main with the ready check's point `kind` for it.
    fn behind_card(kind: &str, behind: Value, more: Value) -> Value {
        let items = json!([point(8, kind, "behind · you", "you")]);
        let mut shown = json!({"behindMain": behind, "state": "behind_main"});
        for (key, value) in more.as_object().unwrap() {
            shown[key] = value.clone();
        }
        card(json!([]), items, shown)
    }

    fn behind_of(shown: &Value, answer: &Value, id: &str) -> Value {
        row(&open_answered(shown, answer, &nothing), id)["opens"].clone()
    }

    #[test]
    fn the_conflict_and_behind_rows_open_to_the_branch_line() {
        let conflict = json!({"main": "a2f10b0", "conflicts": true});
        let tried =
            json!({"why": "conflicts", "main": "a2f10b09", "files": ["src/a.rs", "src/b.rs"]});
        let shown = behind_card(
            "conflict",
            conflict.clone(),
            json!({"rebase": tried, "conflict": {"files": ["old.rs"]},
            "staleMain": {"state": "red", "text": "Stale main"}, "url": "https://github.example/12"}),
        );
        let opens = behind_of(&shown, &json!({}), "conflict");
        assert_eq!(opens["kind"], "conflict");
        assert_eq!(opens["what"], "Conflicts with main");
        assert_eq!(
            opens["tail"], " in src/a.rs, src/b.rs.",
            "the rebase's try at this main"
        );
        assert_eq!(
            opens["stale"],
            json!({"url": "https://github.example/12", "title": "Stale main"})
        );
        assert_eq!(opens["solve"]["state"], "button");
        assert_eq!(opens["key"], "orders#12");

        let other = json!({"why": "conflicts", "main": "9999999", "files": ["x.rs"]});
        let shown = behind_card(
            "conflict",
            conflict.clone(),
            json!({"rebase": other, "conflict": {"files": ["old.rs"],
            "suggestions": "Take main's.", "suggestedAt": "2026-11-02T09:40:00Z"}}),
        );
        let opens = behind_of(&shown, &json!({}), "conflict");
        assert_eq!(
            opens["tail"], " in old.rs.",
            "an older main's files are not this main's"
        );
        assert_eq!(
            opens["suggested"],
            json!({"at": "09:40", "text": "Take main's."})
        );
        assert!(opens["stale"].is_null());

        let solving = behind_card(
            "conflict",
            conflict,
            json!({"solve": {"who": "API-3-orders", "at": "2026-11-02T09:00:00Z"}}),
        );
        let opens = behind_of(&solving, &json!({}), "conflict");
        assert_eq!(
            opens["solve"],
            json!({"state": "on", "who": "API-3-orders", "at": "09:00"})
        );
        assert_eq!(opens["tail"], ".", "no files known");
        assert!(
            opens["commits"].is_null(),
            "the conflict row says nothing of commits"
        );
    }

    #[test]
    fn a_behind_row_says_what_the_branch_lacks_and_how_many_commits_it_has() {
        let behind = json!({"main": "a2f10b0", "behind": 3});
        let shown = behind_card("behind", behind, json!({"commits": 2}));
        let opens = behind_of(&shown, &json!({}), "behind-behind · you");
        assert_eq!(opens["what"], "Behind main");
        assert_eq!(
            opens["tail"],
            " (a2f10b0): 3 commits of main are not in this branch."
        );
        assert_eq!(opens["commits"], "2 commits: fold them into one");
        assert_eq!(opens["quiet"], false);
        assert!(opens["solve"].is_null());

        let one = json!({"main": "a2f10b0", "behind": 1, "branch": "feature/x", "pr": 72});
        let opens = behind_of(
            &behind_card("behind", one, json!({"commits": 1})),
            &json!({}),
            "behind-behind · you",
        );
        assert_eq!(
            opens["what"], "Base moved",
            "the PR it builds on moved: grey"
        );
        assert_eq!(opens["quiet"], true);
        assert_eq!(
            opens["tail"],
            " (a2f10b0): 1 commit of feature/x (#72) is not in this branch."
        );
        assert!(opens["commits"].is_null(), "one commit says nothing");

        let none = json!({"main": "a2f10b0"});
        let opens = behind_of(
            &behind_card("behind", none, json!({})),
            &json!({}),
            "behind-behind · you",
        );
        assert_eq!(
            opens["tail"],
            " (a2f10b0): main has commits that are not in this branch."
        );
    }

    #[test]
    fn rebase_now_says_what_it_does_and_when_it_cannot() {
        let behind = json!({"main": "a2f10b0", "behind": 3});
        let id = "behind-behind · you";
        let shown = behind_card("behind", behind.clone(), json!({}));
        let now = &behind_of(&shown, &json!({}), id)["now"];
        assert_eq!(now["state"], "button");
        assert_eq!(now["disabled"], false);
        assert_eq!(
            now["title"],
            "Rebase the branch on main and push it, now (asks first): CI reruns, approvals may drop"
        );
        let running = json!({"autoRebase": {"running": ["orders#12"]}});
        assert_eq!(behind_of(&shown, &running, id)["now"]["state"], "running");

        let reviewing = behind_card(
            "behind",
            behind.clone(),
            json!({"background": {"phase": "reviewing"}}),
        );
        let now = &behind_of(&reviewing, &json!({}), id)["now"];
        assert_eq!(now["disabled"], true);
        assert_eq!(
            now["title"],
            "Its private review runs now: rebase it once that is done"
        );

        let fork = behind_card("behind", behind, json!({"fork": true}));
        assert!(
            behind_of(&fork, &json!({}), id)["now"].is_null(),
            "a fork's is not rebased here"
        );

        let built = behind_card(
            "behind",
            json!({"main": "", "pr": 72, "behind": 1}),
            json!({"follows": 72}),
        );
        let now = &behind_of(&built, &json!({}), id)["now"];
        assert_eq!(
            now["title"],
            "Move its own commits onto #72's rebased head and push it, now (asks first): CI reruns, approvals may drop"
        );
    }

    #[test]
    fn a_skipped_rebase_says_why_with_its_details_kept_and_auto_rebase_says_when_it_comes() {
        let behind = json!({"main": "a2f10b0", "behind": 3});
        let id = "behind-behind · you";
        let skipped = json!({"state": "skipped", "text": "not rebased: the check failed", "at": "2026-11-02T09:30:00Z", "detail": "last lines"});
        let shown = behind_card(
            "behind",
            behind.clone(),
            json!({"rebase": skipped, "head": "abcdef0123"}),
        );
        let kept = |key: &str| (key == "orders#12 rebase abcdef0123").then_some(json!(true));
        let fold = open_answered(&shown, &json!({}), &kept);
        let note = &row(&fold, id)["opens"]["note"];
        assert_eq!(note["kind"], "skipped");
        assert_eq!(note["text"], "the check failed");
        assert_eq!(note["at"], "09:30");
        assert_eq!(note["detail"], "last lines");
        assert_eq!(note["part"], "rebase abcdef0123");
        assert_eq!(note["open"], true);

        let plain = behind_card("behind", behind, json!({}));
        let auto = |answer: Value| behind_of(&plain, &answer, id)["note"].clone();
        assert!(auto(json!({})).is_null(), "Auto-rebase off says nothing");
        let on = json!({"autoRebase": {"on": true}});
        assert_eq!(
            auto(on.clone())["text"],
            "Auto-rebase is on: rebased at the next check."
        );
        let answer = |more: Value| {
            let mut answer = on.clone();
            for (key, value) in more.as_object().unwrap() {
                answer[key] = value.clone();
            }
            answer
        };
        let off = auto(answer(json!({"watcher": {"off": true}})));
        assert_eq!(off["text"], "Auto-rebase is on: rebased once you power on.");
        let hours = json!({"autoReview": {"hours": {"active": false, "from": "09:00"}}});
        assert_eq!(
            auto(answer(hours))["text"],
            "Auto-rebase is on: rebased when the working hours start (09:00)."
        );
        let manual = auto(answer(json!({"watcher": {"interval": 0}})));
        assert_eq!(
            manual["text"],
            "Auto-rebase is on: rebased at the next Check now."
        );
        let running = answer(json!({"autoRebase": {"on": true, "running": ["orders#12"]}}));
        assert!(auto(running).is_null(), "it runs already");
    }

    /// An entry that waits, with the point `kind` for it.
    fn wait_card(kind: &str, wait: Value) -> Value {
        let items = json!([point(4, kind, "waits · Lena", "Lena")]);
        card(json!([]), items, json!({"wait": wait}))
    }

    #[test]
    fn a_wait_row_opens_to_the_mark_with_clear_and_a_closed_after() {
        let mark = json!({"who": "Lena", "what": "which orders count as gifts?", "link": "https://chat.example/p1",
            "linkName": "Slack", "pr": "orders#12", "ticket": "ORD-5", "by": "Stan", "at": "2026-11-02T09:00:00Z"});
        let shown = wait_card("wait", json!({"ticket": "ORD-5", "mark": mark}));
        let opens = opens_of(&shown, "wait-waits · Lena");
        assert_eq!(opens["kind"], "wait");
        assert_eq!(opens["key"], "orders#12");
        assert!(opens["after"].is_null());
        let line = &opens["mark"];
        assert_eq!(line["yours"], false);
        assert_eq!(line["who"], "Lena");
        assert_eq!(line["what"], "which orders count as gifts?");
        assert_eq!(
            line["link"],
            json!({"url": "https://chat.example/p1", "name": "Slack"})
        );
        assert_eq!(
            line["by"],
            "orders #12 and the PRs on it · set by Stan, 09:00"
        );

        let whole = json!({"yours": true, "ticket": "ORD-5", "link": "https://chat.example/p2"});
        let shown = wait_card("go", json!({"mark": whole}));
        let line = &opens_of(&shown, "go-waits · Lena")["mark"];
        assert_eq!(line["yours"], true);
        assert_eq!(
            line["link"],
            json!({"url": "https://chat.example/p2", "name": "link"})
        );
        assert_eq!(
            line["by"], "ORD-5",
            "a mark kept without who set it says less, never an empty gap"
        );

        let after = json!({"after": {"pr": "orders#11", "closed": true}});
        let shown = wait_card("afterClosed", after);
        let opens = &opens_of(&shown, "afterClosed-waits · Lena");
        assert_eq!(opens["after"], json!({"pr": "orders#11"}));
        assert!(opens["mark"].is_null());
        let open_after = json!({"after": {"pr": "orders#11", "closed": false}});
        let opens = &opens_of(&wait_card("after", open_after), "after-waits · Lena");
        assert!(
            opens.is_null(),
            "a kind with no body of its own stays empty"
        );
    }

    #[test]
    fn a_merge_row_opens_to_merges_line() {
        let held = json!({"kind": "held", "text": "held: waits for Lena"});
        let items = json!([point(8, "merge", "Merge · GitHub", "GitHub")]);
        let shown = card(json!([]), items.clone(), json!({"merge": held}));
        let opens = &opens_of(&shown, "merge-Merge · GitHub");
        assert_eq!(
            opens,
            &json!({"kind": "merge", "line": {"kind": "held", "text": "held: waits for Lena"}})
        );
        let quiet = card(
            json!([]),
            items,
            json!({"merge": {"kind": "held", "text": ""}}),
        );
        let opens = &opens_of(&quiet, "merge-Merge · GitHub");
        assert_eq!(opens["line"], Value::Null, "no words, no line");
    }

    #[test]
    fn the_page_no_longer_fills_a_rows_body() {
        let dashboard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
        let read = |file: &str| fs::read_to_string(dashboard.join("ui").join(file)).unwrap();
        let gone = |file: &str, names: &[&str]| {
            let source = read(file);
            for name in names {
                assert!(!source.contains(name), "{file} still holds {name}");
            }
        };
        gone(
            "readyfold/readyfold.js",
            &[
                "const ITEMS",
                "const BODIES",
                "function fill(",
                "SPINNER",
                "{closed, html, fill,",
            ],
        );
        gone(
            "ci/ci.js",
            &[
                "function one(",
                "const lines",
                "function word(",
                "function found(",
                "function rerun(",
                "const opened",
                "function bind(",
                "part(\"ci\"",
            ],
        );
        gone(
            "owner/owner.js",
            &["function rerun(", "const told", "const check ="],
        );
        gone(
            "rebase/rebase.js",
            &[
                "function line(",
                "function solve(",
                "function note(",
                "function suggested(",
                "const moved",
                "function lacking(",
                "const autoLifts",
            ],
        );
        gone(
            "waitmark/waitmark.js",
            &[
                "const afterLine",
                "const said = m",
                "const part =",
                "const holds",
                "const setBy",
            ],
        );
        for folder in ["mergeline", "onecommit"] {
            assert!(
                !dashboard.join("ui").join(folder).exists(),
                "ui/{folder}/ is gone"
            );
        }
        let card = read("minecard/minecard.js");
        assert!(!card.contains("readyFold.fill"), "no page part fills a row");
        let tour = read("tourchapters/tourchapters.js");
        assert!(
            !tour.contains("readyFold.fill"),
            "the tour's sample fills nothing"
        );
        let page = fs::read_to_string(dashboard.join("index.html")).unwrap();
        assert!(!page.contains("ciUi.bind"), "prw draws a check's fold");
    }

    #[test]
    fn the_page_no_longer_draws_a_finding_or_a_comment_open() {
        let dashboard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
        let read = |file: &str| fs::read_to_string(dashboard.join("ui").join(file)).unwrap();
        let findings = read("findings/findings.js");
        for gone in [
            "function finding(",
            "function fix(",
            "function settleLine(",
            "const sessionBy",
            "const foldWords",
        ] {
            assert!(!findings.contains(gone), "findings.js still holds {gone}");
        }
        let thread = read("thread/thread.js");
        assert!(
            !thread.contains("function sendButton("),
            "thread.js still draws a finding's own Send"
        );
        assert!(
            !thread.contains("{thread, first, sendButton,"),
            "thread.js still exports sendButton"
        );
        assert!(
            thread.contains("function sendAllButton("),
            "thread.js keeps the card bar's Send all"
        );
        let fold = read("readyfold/readyfold.js");
        assert!(!fold.contains("ended:"), "the call row's body is prw's");
        assert!(
            !fold.contains("mineGroups.BODIES.comment"),
            "a comment's body is prw's"
        );
        let hidden = read("fold/fold.js");
        let hidden = hidden.split("function bindHidden").nth(1).unwrap();
        let hidden = hidden.split("const bind =").next().unwrap();
        assert!(
            hidden.contains("show(button, opened.has(button.dataset.unfold))"),
            "a diff prw drew is as you left it"
        );
        let tour = read("tourchapters/tourchapters.js");
        let sample = tour.split("const foldRow").nth(1).unwrap();
        let sample = sample.split("const plainRow").next().unwrap();
        assert!(
            sample.contains("body: false"),
            "the tour's sample has no body prw did not draw"
        );
    }
}

mod cards_pills {
    //! My PRs cards, the pills and lines the old card had (dev/specs/rust-parity.md): the Base moved pill, the link on
    //! Changes requested and the commit count, from the facts GitHub gives. `prw` runs as a program with the fake gh.
    use crate::common;

    use common::ghworld::{answer, node, open_prs, open_prs_with};
    use common::server::Server;
    use common::ticketworld::T0;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": false}}"#;

    fn rollup(contexts: Value) -> Value {
        json!({"totalCount": 2, "nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": contexts}}}}]})
    }

    fn cards(prs: &[(u32, Value)]) -> Value {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        open_prs(&s, prs);
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        server.api("GET", "/api/status", &json!({})).json()
    }

    fn card(status: &Value, number: u64) -> &Value {
        status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == number)
            .unwrap_or_else(|| panic!("no card {number} in {status:#}"))
    }

    fn review(id: &str, by: &str, state: &str) -> Value {
        json!({"author": {"login": by}, "state": state, "url": format!("https://github.com/acme/orders/pull/301#pullrequestreview-{id}"),
        "commit": {"oid": "h301"}})
    }

    #[test]
    fn a_card_has_the_stale_main_pill_the_changes_link_and_the_commit_count() {
        let red = json!({"__typename": "StatusContext", "context": "Stale main", "state": "FAILURE",
        "description": "Base moved: update the branch", "createdAt": "2026-11-02T08:00:00Z", "isRequired": true});
        let green = json!({"__typename": "CheckRun", "name": "stale main", "status": "COMPLETED", "conclusion": "SUCCESS",
        "startedAt": "2026-11-02T08:30:00Z", "isRequired": true});
        let reviews = json!({"nodes": [review("1", "lena", "CHANGES_REQUESTED"), review("2", "omar", "COMMENTED")]});
        let status = cards(&[
            (
                301,
                node(
                    301,
                    "me",
                    "Red",
                    json!({"commits": rollup(json!([red])), "reviews": reviews}),
                ),
            ),
            (
                302,
                node(
                    302,
                    "me",
                    "Green",
                    json!({"commits": rollup(json!([green]))}),
                ),
            ),
            (
                303,
                node(
                    303,
                    "me",
                    "None",
                    json!({"commits": {"totalCount": 1, "nodes": []}}),
                ),
            ),
        ]);
        let (red, green, quiet) = (card(&status, 301), card(&status, 302), card(&status, 303));
        assert_eq!(
            red["staleMain"],
            json!({"state": "red", "text": "Base moved: update the branch", "at": "2026-11-02T08:00:00Z"})
        );
        assert_eq!(green["staleMain"]["state"], "green");
        assert_eq!(quiet["staleMain"], Value::Null);
        assert_eq!(
            red["changesUrl"],
            "https://github.com/acme/orders/pull/301#pullrequestreview-1"
        );
        assert_eq!(green["changesUrl"], Value::Null);
        assert_eq!(
            (red["commits"].clone(), quiet["commits"].clone()),
            (json!(2), json!(1))
        );
    }

    fn ran(names: &[&str]) -> Value {
        let contexts: Vec<Value> = names
        .iter()
        .map(|name| json!({"__typename": "CheckRun", "name": name, "status": "COMPLETED", "conclusion": "SUCCESS",
            "startedAt": "2026-11-02T08:30:00Z", "isRequired": false}))
        .collect();
        rollup(json!(contexts))
    }

    #[test]
    fn a_card_has_its_ticket_from_the_description_what_it_lacks_of_main_and_the_checks_it_never_ran(
    ) {
        let compare = |head: &str, behind: u32| {
            answer(
                &[
                    "api",
                    &format!("repos/acme/orders/compare/mainsha1234...{head}?per_page=1"),
                ],
                &[],
                json!({"behind": behind, "base": "abcdef1234"}).to_string(),
            )
        };
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        open_prs_with(
            &s,
            &[
                (
                    301,
                    node(
                        301,
                        "me",
                        "No key here",
                        json!({"body": "Relates to ORD-77, see there", "mergeStateStatus": "BEHIND"}),
                    ),
                ),
                (
                    302,
                    node(
                        302,
                        "me",
                        "Blocked",
                        json!({"mergeStateStatus": "BLOCKED", "commits": ran(&["build"])}),
                    ),
                ),
                (
                    303,
                    node(
                        303,
                        "ann",
                        "Other",
                        json!({"commits": ran(&["build", "e2e", "Stale main"])}),
                    ),
                ),
            ],
            vec![
                answer(
                    &["api", "repos/acme/orders/branches/main"],
                    &[],
                    "mainsha1234\n".into(),
                ),
                compare("h301", 3),
                compare("h302", 0),
            ],
        );
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let (behind, blocked) = (card(&status, 301), card(&status, 302));
        assert_eq!(behind["ticket"], "ORD-77");
        assert_eq!(
            behind["behindMain"],
            json!({"branch": "main", "main": "mainsha", "forked": "abcdef1", "behind": 3, "pr": null, "conflicts": false, "onMain": true})
        );
        assert_eq!(blocked["behindMain"], Value::Null);
        assert_eq!(blocked["mergeState"], "BLOCKED");
        assert_eq!(blocked["missingChecks"], json!(["e2e"]));
    }
}

mod cards_ready {
    //! My PRs cards, the seven-point ready check (dev/specs/rust-parity.md): what waits (point 4: a draft, a wait mark, the
    //! PR it is built on) is named with who must act. `prw` runs as a program with the fake gh.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{node, open_prs};
    use common::server::Server;
    use common::ticketworld::T0;
    use common::{World, PRW};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": false}}"#;
    /// The same with reviews on, so a review of your own PR can be asked for.
    const REVIEWS: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": true, "mine": {"on": false}, "at_once": {"prs": 1, "mine": 1}}}"#;

    fn missing(status: &Value, number: u64) -> Vec<(&str, &str, &str)> {
        let card = status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == number)
            .unwrap_or_else(|| panic!("no card {number} in {status:#}"));
        card["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|point| point["point"] == 4)
            .map(|point| {
                (
                    point["kind"].as_str().unwrap(),
                    point["say"].as_str().unwrap(),
                    point["owner"].as_str().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn a_draft_a_wait_mark_and_the_pr_it_is_built_on_are_the_fourth_point_with_who_must_act() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        open_prs(
            &s,
            &[
                (401, node(401, "me", "Draft", json!({"isDraft": true}))),
                (
                    402,
                    node(402, "me", "On top", json!({"baseRefName": "feature/x-401"})),
                ),
                (403, node(403, "me", "Marked", json!({}))),
                (404, node(404, "me", "Free", json!({}))),
            ],
        );
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let mark = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &["wait", "orders", "403", "Lena", "the answer"],
        );
        assert_eq!(mark.code, 0, "{}{}", mark.out, mark.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        assert_eq!(
            missing(&status, 401),
            [("draft", "It is a draft · you", "you")]
        );
        assert_eq!(
            missing(&status, 402),
            [("base", "Waits for #401 to merge", "#401")]
        );
        assert_eq!(missing(&status, 403), [("wait", "Waits for Lena", "Lena")]);
        assert!(missing(&status, 404).is_empty());
    }

    fn mark_of(s: &Sandbox, number: u64) -> Value {
        let server = Server::start(s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let card = status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == number)
            .unwrap_or_else(|| panic!("no card {number} in {status:#}"));
        card["wait"]["mark"].clone()
    }

    #[test]
    fn a_wait_mark_says_who_set_it_when_and_what_it_holds() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        open_prs(
            &s,
            &[(
                403,
                node(
                    403,
                    "me",
                    "API-12 Marked",
                    json!({"headRefName": "feature/API-12-marked"}),
                ),
            )],
        );
        let now = [("PRW_NOW", T0), ("PR_WATCH_BACKGROUND", "s-7")];
        let run = s.prw_with(&now, "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let on_pr = s.prw_with(&now, "", &["wait", "orders", "403", "Lena", "the answer"]);
        assert_eq!(on_pr.code, 0, "{}{}", on_pr.out, on_pr.err);
        assert_eq!(
            mark_of(&s, 403),
            json!({"who": "Lena", "what": "the answer", "link": "", "by": "session s-7", "at": T0,
            "ticket": "API-12", "pr": "orders#403"})
        );
        let unmarked = s.prw_with(&now, "", &["unwait", "orders", "403"]);
        assert_eq!(unmarked.code, 0, "{}{}", unmarked.out, unmarked.err);
        let on_story = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &["wait", "orders", "403", "Lena", "the answer", "--story"],
        );
        assert_eq!(on_story.code, 0, "{}{}", on_story.out, on_story.err);
        assert_eq!(
            mark_of(&s, 403),
            json!({"who": "Lena", "what": "the answer", "link": "", "by": "you", "at": T0,
            "ticket": "API-12", "pr": null})
        );
    }

    #[test]
    fn a_your_call_from_leftover_files_names_the_menu_for_set_aside_and_keep() {
        use crate::fix::fix_start_fails::{check, dirty};
        let (w, _, _) = dirty();
        for _ in 0..3 {
            check(&w);
        }
        let server = Server::start(&w.s, &[("PRW_NOW", crate::fix::pr_fix::T10)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let card = status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == 167)
            .unwrap_or_else(|| panic!("no card 167 in {status:#}"));
        let call: Vec<&Value> = card["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|point| point["point"] == 7)
            .collect();
        assert_eq!(call.len(), 1, "{call:?}");
        assert_eq!(call[0]["say"], "Leftover files block the fix");
        assert_eq!(call[0]["act"], "Set aside or Keep, in the ⋯ menu");
        assert_eq!(call[0]["owner"], "you");
    }

    #[test]
    fn a_stopped_rebase_from_leftover_files_names_the_same_menu() {
        use crate::rebase::rebase_unsaved::dirty_and_behind;
        let (s, _) = dirty_and_behind();
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        let server = Server::start(&s, &[]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        let card = status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == 167)
            .unwrap_or_else(|| panic!("no card 167 in {status:#}"));
        let call: Vec<&Value> = card["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|point| point["point"] == 7)
            .collect();
        assert_eq!(call.len(), 1, "{call:?}");
        assert_eq!(call[0]["say"], "Leftover files block the rebase");
        assert_eq!(call[0]["act"], "Set aside or Keep, in the ⋯ menu");
        assert_eq!(call[0]["owner"], "you");
    }

    /// PR 167 of the fix world (two teammates' comments open), moved to Your call; `starts` is the note of how many fix
    /// sessions PR Watch started for its job.
    fn your_call_card(starts: Option<u32>) -> Value {
        use crate::fix::pr_fix::{github, prw, CONFIG as FIX_CONFIG, T0};
        use common::gitworld::{kept, remote};
        let w = common::World::new(FIX_CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let moved = w.s.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "your_call",
            "--by",
            "app",
        ]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        if let Some(count) = starts {
            let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
            db.execute(
                "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                rusqlite::params![format!("note:fixstarts:{job}"), count.to_string()],
            )
            .unwrap();
        }
        let server = Server::start(&w.s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == 167)
            .unwrap_or_else(|| panic!("no card 167 in {status:#}"))
            .clone()
    }

    fn call_says(card: &Value) -> String {
        let call: Vec<&Value> = card["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|point| point["point"] == 7)
            .collect();
        assert_eq!(call.len(), 1, "{call:?}");
        assert!(
            call[0].get("act").is_none(),
            "no box to answer in: {call:?}"
        );
        call[0]["say"].as_str().unwrap().to_string()
    }

    #[test]
    fn a_card_in_your_call_with_comments_open_says_the_call_once_with_the_fix_sessions_ended() {
        let card = your_call_card(Some(2));
        assert_eq!(card["state"], "your_call");
        assert_eq!(
            call_says(&card),
            "2 fix sessions ended, 2 comments still open"
        );
    }

    #[test]
    fn the_call_row_says_one_fix_session_and_never_a_number_it_cannot_know() {
        assert_eq!(
            call_says(&your_call_card(Some(1))),
            "1 fix session ended, 2 comments still open"
        );
        assert_eq!(
            call_says(&your_call_card(None)),
            "Fix sessions ended, 2 comments still open"
        );
    }

    #[test]
    fn the_call_row_links_the_first_open_comment_with_and_more_for_the_rest() {
        let card = your_call_card(Some(2));
        let call = card["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .find(|point| point["point"] == 7)
            .unwrap();
        assert_eq!(
            call["link"],
            json!({"text": "ANN's comment and 1 more", "url": "https://github.com/acme/orders/pull/167#t-1"}),
            "{call}"
        );
    }

    /// The repo's Stale main check, green: the check reads no compare for such a PR.
    fn green_stale_main() -> Value {
        json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
            {"context": "Stale main", "state": "SUCCESS", "description": "Checks run on the latest main"}
        ]}}}}]})
    }

    #[test]
    fn a_pr_built_on_an_open_pr_names_it_with_a_green_stale_main_check() {
        let w = World::new(REVIEWS);
        let s = &w.s;
        let on_top = json!({"baseRefName": "feature/x-401", "commits": green_stale_main()});
        open_prs(
            s,
            &[
                (
                    401,
                    node(401, "me", "Under", json!({"commits": green_stale_main()})),
                ),
                (402, node(402, "me", "ORD-5 On top", on_top)),
            ],
        );
        for words in [&["check", "--once"][..], &["review-mine", "orders", "402"]] {
            let run = s.prw_with(&[("PRW_NOW", T0)], "", words);
            assert_eq!(run.code, 0, "{}", run.err);
        }
        let start = s.prw_with(
            &[
                ("PRW_NOW", T0),
                (
                    "PR_WATCH_BACKGROUND",
                    session_id(Kind::Review, "ORD-5", "orders", "402"),
                ),
            ],
            "",
            &["review", "self-start", "orders", "402"],
        );
        assert!(
            start.out.contains("base PR: #401 is still open\n"),
            "{}{}",
            start.out,
            start.err
        );
        let server = Server::start(s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        assert_eq!(
            missing(&status, 402),
            [("base", "Waits for #401 to merge", "#401")]
        );
        let card = &status["myPrs"].as_array().unwrap()[1];
        assert_eq!(card["staleMain"]["state"], "green", "{card}");
        assert_ne!(card["ready"]["ready"], true, "{card}");
    }
}

mod cards_recency {
    //! The order of My PRs' cards by GitHub's last activity, and `prw switches` telling a PR's switches.
    use crate::common;

    use common::ghworld::{answer, mine, open_prs_with};
    use common::gitworld::BRANCH;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    use common::loopworld::{get, serve};

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    #[test]
    fn my_prs_are_listed_by_their_last_activity_on_github_newest_first() {
        // old app: cards/recency.py. The PR that moved last on GitHub is on top.
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let mut first = mine(167, ("h167", BRANCH, "main"), "clean");
        first.1["updatedAt"] = json!("2026-11-02T07:00:00Z");
        let mut second = mine(168, ("h168", "feature/y-168", "main"), "clean");
        second.1["updatedAt"] = json!("2026-11-02T09:00:00Z");
        open_prs_with(&s, &[first, second], vec![]);
        assert_eq!(
            s.prw_at("2026-11-02T10:00:00Z", &["check", "--once"]).code,
            0
        );
        let server = serve(&s, &[]);
        let status = get(&server, "/api/status");
        let numbers: Vec<u64> = status["myPrs"]
            .as_array()
            .expect("myPrs")
            .iter()
            .filter_map(|card| card["number"].as_u64())
            .collect();
        assert_eq!(numbers, vec![168, 167], "{status}");
    }

    #[test]
    fn the_switches_of_a_pr_are_told_as_lines_and_as_json() {
        // old app: prswitches. `switches <repo> <pr> [--json]` says each switch of the PR and whether it is on.
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let (number, node) = mine(167, ("h167", BRANCH, "main"), "clean");
        let view = answer(
            &["pr", "view", "167"],
            &[],
            json!({"state": "OPEN", "author": {"login": "me"}}).to_string(),
        );
        open_prs_with(&s, &[(number, node)], vec![view]);
        assert_eq!(s.prw(&["check", "--once"]).code, 0);
        assert_eq!(
            s.prw(&["switch", "orders#167", "auto_merge", "off"]).code,
            0
        );
        let shown = s.prw(&["switches", "orders", "167", "--json"]);
        assert_eq!(shown.code, 0, "{}", shown.err);
        assert!(shown.out.contains("auto_merge"), "{}", shown.out);
        let lines = s.prw(&["switches", "orders", "167"]);
        assert_eq!(lines.code, 0, "{}", lines.err);
        assert!(lines.out.to_lowercase().contains("merge"), "{}", lines.out);
    }
}

mod cards_rounds {
    //! The review map's Reviewing now row lists its rounds: each pass, when it began, what kind it was and how it ended.
    use crate::common;

    use common::ghworld::{answer, node, world_for};
    use common::server::Server;
    use common::World;
    use serde_json::json;

    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn github(w: &World) {
        let prs = [(301, node(301, "ann", "Fix a thing", json!({})))];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "301\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
            answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
        ]})
        .to_string(),
    );
    }

    fn review(w: &World, words: &[&str]) {
        let run = w.run(&[("PR_WATCH_BACKGROUND", "s1")], "", words);
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    }

    #[test]
    fn the_review_map_lists_the_rounds_of_its_reviewing_now_row() {
        let w = World::new(CONFIG);
        github(&w);
        assert_eq!(w.run(&[], "", &["check", "--once"]).code, 0);
        for _ in 0..1 {
            review(&w, &["review", "start-pass", "orders", "301"]);
            review(
                &w,
                &["review", "limit", "orders", "301", "checked nothing more"],
            );
            review(
                &w,
                &[
                    "review",
                    "end-pass",
                    "orders",
                    "301",
                    "--head",
                    "h301",
                    "--verdict",
                    "none",
                ],
            );
        }
        let server = Server::start(&w.s, &[]);
        let map = server.api("GET", "/api/map/review?repo=orders&number=301", &json!({}));
        assert_eq!(map.code, 200, "{}", map.body);
        let map = map.json();
        let rows = map["done"].as_array().unwrap();
        let row = |state: &str| {
            rows.iter()
                .find(|one| one["state"] == state)
                .unwrap()
                .clone()
        };
        assert_eq!(row("Queued")["rounds"], json!([]), "{map}");
        let rounds = row("Reviewing now")["rounds"].clone();
        assert_eq!(rounds.as_array().unwrap().len(), 1, "{map}");
        assert_eq!(rounds[0]["kind"], "review", "{rounds}");
        assert_eq!(rounds[0]["outcome"], "reviewed", "{rounds}");
        assert_eq!(rounds[0]["at"], row("Reviewing now")["first"], "{rounds}");
        // the window's Stages asks the same map worded: its kind, its head and the rounds as lines under their row
        let said = server
            .api(
                "GET",
                "/api/stages?repo=orders&number=301&review=1",
                &json!({}),
            )
            .json();
        server.stop();
        assert_eq!(said["kind"], "review", "{said}");
        assert!(
            said["sub"]
                .as_str()
                .unwrap()
                .starts_with("orders #301 \u{b7} by "),
            "{said}"
        );
        let reviewing = said["done"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["label"] == "Reviewing now")
            .unwrap_or_else(|| panic!("{said}"));
        assert_eq!(reviewing["rounds"].as_array().unwrap().len(), 1, "{said}");
        let boxes = said["picture"]["boxes"].as_array().unwrap();
        assert!(
            boxes.iter().any(|one| one["id"] == "review:Reviewing now"),
            "the picture is the review's own: {said}"
        );
    }
}

mod maps_done {
    //! A delivered ticket's map says "Done" in words, as the diagram's boxes are keyed.
    use crate::common;

    use common::chatworld::{get, serve_at};
    use common::jiraworld::issue;
    use common::ticketworld::{check, jira_of, kept, sub, world, T0};

    #[test]
    fn a_done_tickets_map_and_a_done_subtasks_row_say_the_word_done() {
        let family = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("Done", "done"), "PRJ-1"),
            sub("PRJ-3", ("In Progress", "indeterminate"), "PRJ-1"),
        ];
        let jira = jira_of(&family);
        let w = world(&jira);
        check(&w, T0);
        for (key, events) in [
            (
                "PRJ-2",
                &[
                    "plan",
                    "written",
                    "build_it",
                    "test",
                    "pr_opened",
                    "merged",
                    "delivered",
                    "in_jira",
                ][..],
            ),
            ("PRJ-3", &["plan"][..]),
        ] {
            for event in events {
                let by = match *event {
                    "build_it" => "you",
                    "in_jira" => "check",
                    _ => "session:t",
                };
                let run = w.run(&[], "", &["state", "move", "step", key, event, "--by", by]);
                assert_eq!(run.code, 0, "{key} {event}: {}", run.err);
            }
        }
        assert_eq!(kept(&w, "PRJ-2")["state"], "done");
        let server = serve_at(&w, "t", T0);
        let story = get(&server, "/api/map?ticket=PRJ-1");
        let ticket = get(&server, "/api/map?ticket=PRJ-2");
        server.stop();
        assert_eq!(
            ticket["now"]["state"], "Done",
            "the ticket's map is {ticket}"
        );
        let one = |key: &str| {
            story["subtasks"]
                .as_array()
                .and_then(|all| all.iter().find(|one| one["key"] == key))
                .unwrap_or_else(|| panic!("no {key} in {story}"))
                .clone()
        };
        assert_eq!(one("PRJ-2")["state"], "Done", "the story's map is {story}");
        assert_eq!(one("PRJ-3")["state"], "Planning");
    }

    #[test]
    fn the_stages_answer_words_a_storys_map_for_the_window_with_its_subtasks_on_their_boxes() {
        let family = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("In Progress", "indeterminate"), "PRJ-1"),
            sub("PRJ-3", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&family);
        let w = world(&jira);
        check(&w, T0);
        let run = w.run(
            &[],
            "",
            &[
                "state",
                "move",
                "step",
                "PRJ-2",
                "plan",
                "--by",
                "session:t",
            ],
        );
        assert_eq!(run.code, 0, "plan: {}", run.err);
        let server = serve_at(&w, "t", T0);
        let story = get(&server, "/api/stages?ticket=PRJ-1");
        let ticket = get(&server, "/api/stages?ticket=PRJ-2");
        let none = get(&server, "/api/stages?ticket=NONE-9");
        server.stop();
        assert_eq!(story["kind"], "story", "{story}");
        let planning = story["picture"]["boxes"]
            .as_array()
            .and_then(|boxes| boxes.iter().find(|one| one["id"] == "step:Planning"))
            .cloned();
        assert_eq!(
            planning.map(|one| (one["mark"].clone(), one["keys"].clone())),
            Some((serde_json::json!("holds"), serde_json::json!(["PRJ-2"])))
        );
        assert!(
            story["picture"]["arrows"]
                .as_array()
                .unwrap()
                .iter()
                .all(|one| one["mark"] == "plain"),
            "{story}"
        );
        assert_eq!(ticket["kind"], "ticket", "{ticket}");
        assert_eq!(ticket["now"]["label"], "Planning", "{ticket}");
        assert_eq!(none["ok"], false);
    }

    #[test]
    fn a_subtask_jira_closed_that_never_had_a_step_reads_done_but_an_open_one_reads_not_started() {
        let family = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("In Progress", "indeterminate"), "PRJ-1"),
            sub("PRJ-3", ("Closed", "done"), "PRJ-1"),
            sub("PRJ-4", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&family);
        let w = world(&jira);
        check(&w, T0);
        let run = w.run(
            &[],
            "",
            &[
                "state",
                "move",
                "step",
                "PRJ-2",
                "plan",
                "--by",
                "session:t",
            ],
        );
        assert_eq!(run.code, 0, "plan: {}", run.err);
        let server = serve_at(&w, "t", T0);
        let story = get(&server, "/api/map?ticket=PRJ-1");
        server.stop();
        w.start(
            "plan",
            "plan",
            &[
                "--repo",
                "orders",
                "--ticket",
                "PRJ-2",
                "--folder",
                w.folder("job").to_str().unwrap(),
            ],
        );
        let server = serve_at(&w, "t", T0);
        let alive = get(&server, "/api/map?ticket=PRJ-1");
        server.stop();
        let running = |story: &serde_json::Value| {
            story["subtasks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|one| {
                    (
                        one["key"].as_str().unwrap().to_string(),
                        one["running"].clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert!(running(&story).iter().all(|(_, on)| on == false), "{story}");
        assert!(
            running(&alive).contains(&("PRJ-2".to_string(), true.into())),
            "a live plan session on PRJ-2 runs it: {alive}"
        );
        assert!(
            running(&alive).contains(&("PRJ-3".to_string(), false.into())),
            "{alive}"
        );
        let one = |key: &str| {
            story["subtasks"]
                .as_array()
                .and_then(|all| all.iter().find(|one| one["key"] == key))
                .unwrap_or_else(|| panic!("no {key} in {story}"))
                .clone()
        };
        assert_eq!(one("PRJ-2")["state"], "Planning", "{story}");
        assert_eq!(one("PRJ-3")["state"], "Done", "{story}");
        assert_eq!(one("PRJ-3")["label"], "Done", "{story}");
        assert!(
            one("PRJ-3")["since"].is_null(),
            "no step, no since: {story}"
        );
        assert!(one("PRJ-4")["state"].is_null(), "{story}");
        assert_eq!(one("PRJ-4")["label"], "not started", "{story}");
    }
}

mod maps_look {
    //! The Stages pictures, end to end: `prw serve` with the fake gh draws a PR's and a ticket's step at the old
    //! hand-placed places, and a teammate's PR shows its ten states, lit by the page's own classes.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, prompted, watch_looked, CONFIG, T1, T1_5};
    use common::World;
    use serde_json::{json, Value};

    use crate::common::reviewsworld::serve;

    fn the_id() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }

    fn get(server: &common::server::Server, path: &str) -> common::server::Reply {
        server.api("GET", path, &json!({}))
    }

    /// A world where the pass of a teammate's PR (orders#201) began and ended.
    fn ended_pass() -> World {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        prompted(&w, the_id());
        let idle = w.s.prw(&["event", the_id(), "idle"]);
        assert_eq!(idle.code, 0, "{}", idle.err);
        // the watch told it and looked: its pass ends
        watch_looked(&w, the_id());
        check(&w, T1_5);
        w
    }

    fn states(map: &Value, list: &str) -> Vec<String> {
        map[list]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["state"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_teammates_pr_shows_its_ten_states_never_the_prs_picture() {
        let w = ended_pass();
        let server = serve(&w, T1_5);
        let map = get(&server, "/api/map/review?repo=orders&number=201").json();
        let picture = get(&server, "/api/map/review/diagram").json();
        server.stop();
        // the page opens its review panel on `review`, and heads it with the repo, the number and the author
        assert_eq!(map["review"], "orders#201");
        assert_eq!(map["repo"], "orders");
        assert_eq!(map["number"], 201);
        assert_eq!(map["author"], "ann");
        // the pass was cut short (idle), so the PR waits for you again: the band and the map's Now are the same one
        assert_eq!(states(&map, "done"), ["Queued", "Reviewing now"]);
        assert_eq!(map["now"]["state"], "Your turn");
        assert_eq!(map["now"]["part"], "review");
        // the map is read from the card and the kept pass: the page prints no "Kept from" line
        assert_eq!(map["partial"], false);
        let svg = picture["svg"].as_str().unwrap();
        for state in [
            "Draft",
            "Queued",
            "Your turn",
            "Reviewing now",
            "Ready for your approval",
            "Author's turn",
            "Approved",
            "Reviewed, nothing open",
            "Not reviewed",
            "Merged",
            "Closed",
        ] {
            assert!(
                svg.contains(&format!(
                    "data-state=\"review:{}\"",
                    state.replace('\'', "&#x27;")
                )),
                "no box for {state}"
            );
        }
        assert!(!svg.contains("data-state=\"pr:"), "the PR's picture");
        assert!(picture["css"].as_str().unwrap().contains(".smap svg .b"));
    }

    #[test]
    fn the_picture_is_served_by_part_with_no_colour_of_its_own() {
        let w = ended_pass();
        let server = serve(&w, T1_5);
        let pr = get(&server, "/api/map/diagram").json();
        let step = get(&server, "/api/map/diagram?part=step").json();
        let none = get(&server, "/api/map/diagram?part=review");
        server.stop();
        let (pr_svg, step_svg) = (pr["svg"].as_str().unwrap(), step["svg"].as_str().unwrap());
        // the PR's: the old hand-placed boxes, an arrow with its moves, and the OPEN frame
        assert!(pr_svg.contains(
        "data-state=\"pr:Waits for GitHub\" data-id=\"waits_for_github\"><rect x=\"780\" y=\"698\" width=\"180\" height=\"56\""
    ));
        assert!(pr_svg.contains("data-moves=\"Fixing&gt;Staged\""));
        assert!(pr_svg.contains(">OPEN</text>"));
        assert!(!pr_svg.contains("data-state=\"step:"));
        // a ticket's own steps, not the PR's
        assert!(step_svg.contains("data-state=\"step:Plan ready\""));
        assert!(step_svg.contains("data-state=\"step:Stopped\""));
        assert!(!step_svg.contains("data-state=\"pr:"));
        assert_eq!(none.code, 400, "a part with no picture");
        // no fill or stroke colour of its own: the page's variables colour every class
        for svg in [pr_svg, step_svg] {
            assert!(
                !svg.replace("url(#a)", "")
                    .replace("&#x27;", "")
                    .contains('#'),
                "a colour in the picture"
            );
            assert!(!svg.contains("<style"), "a style of its own");
        }
        for css in [pr["css"].as_str().unwrap(), step["css"].as_str().unwrap()] {
            assert!(css.contains(
                ".smap svg .ses rect { fill: var(--accent-soft); stroke: var(--accent); }"
            ));
            assert!(!css.contains('#'), "a colour in the rules");
        }
    }
}

mod cards_mine_review {
    //! The Review row of an opened My PRs card is worked out by `prw` (crates/features/cards/src/minereview.rs, with
    //! `minecriteria`, `minefacts` and `minesettled`) and drawn by `mine_review.html`: mineparts.js, criteria.js,
    //! findings.js and mineopen.js no longer draw it. Each test reads the row of one entry of `myPrs` at a fixed time.
    use std::fs;
    use std::path::Path;

    use prw_cards::minereview::MineReview;
    use prw_core::clock;
    use serde_json::{json, Value};

    const NOW: &str = "2026-11-02T10:00:00Z";

    fn nothing(_: &str) -> Option<Value> {
        None
    }

    /// The row at `NOW`, in a zone with no offset, with `kept` and the status `answer`.
    fn row_with(pr: &Value, answer: &Value, kept: &dyn Fn(&str) -> Option<Value>) -> Value {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        MineReview::json(pr, answer, clock::parse(NOW).unwrap(), kept)
    }

    fn row(pr: &Value) -> Value {
        row_with(pr, &json!({}), &nothing)
    }

    /// #12 of orders, reviewed at its head, with `more` over it.
    fn card(review: Value, more: Value) -> Value {
        let mut pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123",
            "url": "https://github.example/12", "mineState": {"kind": "clean"},
            "review": {"head": "abc1234", "findings": []}});
        for (key, value) in review.as_object().unwrap() {
            pr["review"][key] = value.clone();
        }
        for (key, value) in more.as_object().unwrap() {
            pr[key] = value.clone();
        }
        pr
    }

    fn finding(id: &str, more: Value) -> Value {
        let mut found = json!({"id": id, "severity": "major", "problem": format!("Problem {id}. More words."),
            "file": "src/limits.rs", "line": 25, "link": "https://github.example/12/files#L25"});
        for (key, value) in more.as_object().unwrap() {
            found[key] = value.clone();
        }
        found
    }

    fn criterion(ac: &str, verdict: &str, more: Value) -> Value {
        let mut row = json!({"ac": ac, "says": format!("Says {ac}."), "verdict": verdict});
        for (key, value) in more.as_object().unwrap() {
            row[key] = value.clone();
        }
        row
    }

    /// The facts line of the Mac, as the words it says: each fact's pieces joined, the bold ones in stars.
    fn said(line: &Value) -> Vec<String> {
        let facts = line["facts"].as_array().unwrap();
        facts
            .iter()
            .map(|fact| {
                let pieces = fact["pieces"].as_array().unwrap();
                pieces
                    .iter()
                    .map(|piece| match piece["b"] == true {
                        true => format!("*{}*", piece["text"].as_str().unwrap()),
                        false => piece["text"].as_str().unwrap().to_string(),
                    })
                    .collect::<String>()
            })
            .collect()
    }

    #[test]
    fn the_count_says_met_and_out_of_scope_else_summary() {
        let rows = json!([
            criterion("1", "met", json!({})),
            criterion("2", "met", json!({})),
            criterion("3", "out of scope", json!({}))
        ]);
        let named = card(
            json!({"acs": rows, "acs_from": "Acceptance criteria", "acs_numbered": true}),
            json!({}),
        );
        assert_eq!(row(&named)["count"], "AC 2 of 3 met · 1 out of scope");

        let done = json!([
            criterion("a", "met", json!({})),
            criterion("b", "met", json!({}))
        ]);
        let other = card(
            json!({"acs": done, "acs_from": "Definition of done"}),
            json!({}),
        );
        assert_eq!(row(&other)["count"], "Definition of done: 2 of 2 met");

        let short = card(json!({"acs": done, "acs_from": "ACs"}), json!({}));
        assert_eq!(
            row(&short)["count"],
            "AC 2 of 2 met",
            "the ticket's \"ACs\" says AC"
        );
        let dotted = card(json!({"acs": done, "acs_from": "  A.C.s: list"}), json!({}));
        assert_eq!(row(&dotted)["count"], "AC 2 of 2 met");
        let access = card(json!({"acs": done, "acs_from": "Access rules"}), json!({}));
        assert_eq!(
            row(&access)["count"],
            "Access rules: 2 of 2 met",
            "a word that only starts with ac is its own name"
        );

        let plain = card(json!({"summary": "It retries."}), json!({}));
        assert_eq!(row(&plain)["count"], "Summary");
        assert_eq!(row(&plain)["summary"], "It retries.");
    }

    #[test]
    fn criteria_list_in_scope_first_with_place_test_and_ask() {
        let rows = json!([
            criterion(
                "1",
                "met",
                json!({"file": "src/a.py", "line": 4, "test": "shouldRetry", "link": "https://github.example/a#L4"})
            ),
            criterion("2", "out of scope", json!({})),
            criterion("3", "missed", json!({})),
            criterion("4", "partly", json!({"file": "src/b.py"}))
        ]);
        let pr = card(
            json!({"acs": rows, "acs_from": "Acceptance criteria", "acs_key": "ABC-1", "acs_numbered": true}),
            json!({}),
        );
        let criteria = &row(&pr)["criteria"];
        let order: Vec<&str> = criteria["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["n"].as_str().unwrap())
            .collect();
        assert_eq!(order, ["1", "3", "4", "2"], "out of scope last");
        let first = &criteria["rows"][0];
        assert_eq!(first["class"], "ac-met");
        assert_eq!(
            first["under"][0],
            json!({"kind": "file", "name": "a.py", "line": "4", "title": "src/a.py: where the code meets it, on GitHub", "url": "https://github.example/a#L4"})
        );
        assert_eq!(
            first["under"][1],
            json!({"kind": "test", "text": "shouldRetry"})
        );
        assert_eq!(
            first["ask"],
            json!({"id": "orders#12 ac-1", "head": "AC 1 · a.py:4", "words": "Says 1."})
        );
        assert_eq!(
            criteria["rows"][1]["under"],
            json!([{"kind": "none", "text": "Not in the change"}])
        );
        assert_eq!(
            criteria["rows"][2]["under"][0]["url"],
            Value::Null,
            "no link: a plain name"
        );
        assert_eq!(
            criteria["rows"][2]["under"][1],
            json!({"kind": "none", "text": "no test"})
        );
        assert_eq!(
            criteria["rows"][3]["under"],
            json!([]),
            "out of scope with no file and no test says nothing"
        );
        assert_eq!(
            criteria["source"],
            json!({"ticket": "ABC-1", "from": "Acceptance criteria"})
        );

        let named = card(
            json!({"acs": [criterion("Metric", "partly", json!({}))], "acs_from": "Acceptance criteria",
            "acs_numbered": false}),
            json!({}),
        );
        let one = &row(&named)["criteria"]["rows"][0];
        assert_eq!(
            (one["n"].as_str(), one["ask"]["head"].as_str()),
            (Some("•"), Some("Metric"))
        );

        let before = card(
            json!({"acs": [criterion("5", "met", json!({}))]}),
            json!({}),
        );
        assert_eq!(
            row(&before)["criteria"]["rows"][0]["n"],
            "5",
            "a review from before names no source: numbered"
        );

        let none = card(json!({"noCriteria": true, "acs_key": "ABC-2"}), json!({}));
        assert_eq!(row(&none)["criteria"]["none"], json!({"ticket": "ABC-2"}));
    }

    #[test]
    fn fixed_since_groups_by_file_and_a_new_head_starts_folded() {
        let fixed = json!([
            finding("f1", json!({"problem": "One."})),
            finding("f2", json!({"problem": "Two.", "line": 30, "link": null})),
            finding(
                "f3",
                json!({"problem": "Three.", "file": null, "line": null, "link": null, "where": "description"})
            )
        ]);
        let pr = card(
            json!({"previousHead": "1111111aaaa", "fixed": fixed}),
            json!({}),
        );
        let drawn = row(&pr);
        let list = &drawn["fixed"];
        assert_eq!(list["summary"], "Fixed since 1111111: 3");
        assert_eq!(list["part"], "fixed abc1234");
        assert_eq!(list["open"], false);
        let files = list["files"].as_array().unwrap();
        assert_eq!(files.len(), 2, "src/limits.rs and the description");
        assert_eq!(
            files[0]["head"],
            json!({"kind": "file", "dir": "src/", "name": "limits.rs",
            "url": "https://github.example/12/files", "title": "src/limits.rs"})
        );
        assert_eq!(files[0]["items"].as_array().unwrap().len(), 2);
        assert_eq!(
            files[0]["items"][1],
            json!({"line": "30", "url": "", "problem": "Two."})
        );
        assert_eq!(
            files[1]["head"],
            json!({"kind": "pr", "text": "The PR description", "url": "https://github.example/12"})
        );

        let kept = |key: &str| (key == "orders#12 fixed abc1234").then_some(json!(true));
        assert_eq!(row_with(&pr, &json!({}), &kept)["fixed"]["open"], true);
        let next = card(
            json!({"previousHead": "1111111aaaa", "head": "abc9999", "fixed": [finding("f1", json!({}))]}),
            json!({}),
        );
        assert_eq!(
            row_with(&next, &json!({}), &kept)["fixed"]["open"],
            false,
            "the next head starts folded"
        );
        let first = card(json!({"fixed": [finding("f1", json!({}))]}), json!({}));
        assert_eq!(
            row(&first)["fixed"],
            Value::Null,
            "no earlier head, nothing fixed since"
        );
    }

    fn mac(pr: &Value, answer: &Value) -> Vec<String> {
        said(&row_with(pr, answer, &nothing)["facts"]["mac"])
    }

    #[test]
    fn the_facts_say_findings_open_fixed_locally_since_and_carried() {
        let findings = json!([
            finding("f1", json!({"since": "new"})),
            finding("f2", json!({"mark": "fixed locally"})),
            finding("f3", json!({"mark": "done"}))
        ]);
        let pr = card(
            json!({"findings": findings, "noTicket": true, "previousHead": "1111111aaaa", "recheck": true,
            "fixed": [finding("f9", json!({}))], "carried": {"from": "2222222bbbb", "base": "develop", "main": "3333333cccc"}}),
            json!({}),
        );
        let facts = mac(&pr, &json!({}));
        assert_eq!(
            facts[0],
            "reviewed at abc1234: 3 findings, 1 open, 1 fixed locally · no ticket · recheck since 1111111: 1 fixed, 1 new · carried over from 2222222 after a rebase on develop 3333333"
        );

        let before = card(
            json!({"findings": [finding("f1", json!({}))], "carried": {"local": true}}),
            json!({"mineState": {"kind": "findings"}}),
        );
        assert_eq!(
            mac(&before, &json!({}))[0],
            "reviewed at abc1234 · reviewed before the push"
        );
        let clean = card(json!({}), json!({}));
        assert_eq!(
            mac(&clean, &json!({}))[0],
            "reviewed at abc1234: nothing found"
        );
        let open = card(
            json!({"findings": [finding("f1", json!({})), finding("f2", json!({}))]}),
            json!({"mineState": {"kind": "findings"}}),
        );
        assert_eq!(
            mac(&open, &json!({}))[0],
            "reviewed at abc1234",
            "every finding open under a findings card says nothing more"
        );
        let one = card(
            json!({"findings": [finding("f1", json!({"mark": "done"}))]}),
            json!({}),
        );
        assert_eq!(
            mac(&one, &json!({}))[0],
            "reviewed at abc1234: 1 finding, 0 open"
        );
    }

    #[test]
    fn a_push_since_the_review_says_review_now() {
        let stale = |more: Value, kind: &str| {
            let mut pr = card(
                json!({}),
                json!({"current": false, "mineState": {"kind": kind}}),
            );
            for (key, value) in more.as_object().unwrap() {
                pr[key] = value.clone();
            }
            mac(&pr, &json!({}))
        };
        assert_eq!(
            stale(json!({}), "unreviewed"),
            ["pushed since the review of abc1234: *Review now* reviews abcdef0"]
        );
        assert_eq!(
            stale(json!({}), "clean"),
            ["pushed since the review of abc1234"]
        );
        assert_eq!(
            stale(json!({"changedSince": "2 commits"}), "unreviewed"),
            ["2 commits since the review of abc1234: *Review now* reviews it again"]
        );
        assert_eq!(
            stale(json!({"edited": true}), "unreviewed"),
            ["title or description edited since the review of abc1234: *Review now* reviews it again"]
        );
    }

    fn pass(steps: Value, more: Value) -> Value {
        let mut pass = json!({"steps": steps, "title": "4 steps done, 2 skipped", "startedAt": "2026-11-02T09:00:00Z",
            "endedAt": "2026-11-02T09:06:00Z"});
        for (key, value) in more.as_object().unwrap() {
            pass[key] = value.clone();
        }
        pass
    }

    fn steps(done: usize, skipped: usize, actions: i64) -> Value {
        let mut all: Vec<Value> = (0..done)
            .map(|_| json!({"state": "done", "actions": actions}))
            .collect();
        all.extend((0..skipped).map(|_| json!({"state": "skipped"})));
        json!(all)
    }

    #[test]
    fn the_done_line_counts_time_steps_and_actions_and_names_skipped_steps() {
        let session = json!({"phase": "done", "closesAt": "2026-11-02T14:41:00Z", "model": "Opus",
            "reviewed": pass(steps(6, 0, 10), json!({}))});
        let pr = card(json!({}), json!({"background": session}));
        let drawn = row(&pr);
        let line = &drawn["facts"]["mac"];
        assert_eq!(line["mode"], "done");
        assert_eq!(line["words"], "Reviewed in 6 min · 6 steps · 60 actions");
        assert_eq!(
            said(line),
            ["at abc1234: nothing found", "Opus", "questions until 14:41"]
        );
        assert_eq!(
            line["notes"],
            json!([]),
            "a done line needs no \"review done\""
        );

        let skipped =
            json!({"phase": "done", "reviewed": pass(steps(4, 2, 1), json!({"startedAt": null}))});
        let line = row(&card(json!({}), json!({"background": skipped})))["facts"]["mac"].clone();
        assert_eq!(
            line["words"], "Reviewed · 4 steps done, 2 skipped · 4 actions",
            "no start, no time; skipped names the title"
        );

        let one = json!({"phase": "done", "reviewed": pass(steps(1, 0, 1), json!({}))});
        let line = row(&card(json!({}), json!({"background": one})))["facts"]["mac"].clone();
        assert_eq!(line["words"], "Reviewed in 6 min · 1 steps · 1 action");
    }

    #[test]
    fn what_it_did_only_for_a_finished_pass_with_steps_and_a_running_review_has_no_count() {
        let ran = json!({"phase": "done", "reviewed": pass(steps(2, 0, 1), json!({}))});
        assert_eq!(
            row(&card(json!({}), json!({"background": ran})))["did"],
            true
        );
        let none = json!({"phase": "done", "reviewed": pass(json!([]), json!({}))});
        let bare = row(&card(json!({}), json!({"background": none})));
        assert_eq!(
            bare["did"], false,
            "a pass with no step has nothing to open"
        );
        assert_eq!(bare["facts"]["mac"]["mode"], "line");
        assert_eq!(
            said(&bare["facts"]["mac"])[0],
            "reviewed at abc1234: nothing found"
        );
        assert_eq!(
            bare["facts"]["mac"]["notes"],
            json!([]),
            "a pass is done: no \"review done\" note"
        );
        let unfinished = json!({"phase": "done"});
        let waiting = row(&card(json!({}), json!({"background": unfinished})));
        let facts = waiting["facts"]["mac"]["facts"].as_array().unwrap();
        let note = &facts.last().unwrap()["pieces"][0]["text"];
        assert_eq!(
            note, "review done",
            "no pass here to show: the note says it"
        );

        let past =
            json!({"at": "2026-11-02T08:00:00Z", "reviewed": pass(steps(2, 0, 1), json!({}))});
        assert_eq!(
            row(&card(json!({}), json!({"past": past})))["did"],
            true,
            "a closed session's pass too"
        );

        let running = json!({"phase": "reviewing", "asking": true, "name": "orders-12", "attach": "tmux attach -t orders-12",
            "model": "Opus", "reviewed": pass(steps(2, 0, 1), json!({}))});
        let drawn = row(&card(
            json!({"findings": [finding("f1", json!({}))]}),
            json!({"background": running}),
        ));
        assert_eq!(drawn["running"], true);
        assert_eq!(drawn.get("count"), None, "no count and no body");
        assert_eq!(drawn.get("did"), None);
        assert_eq!(drawn["facts"]["mac"]["mode"], "line");
        let words = said(&drawn["facts"]["mac"]);
        assert_eq!(
            words[0],
            "may be waiting for your answer · reviewed at abc1234: 1 finding"
        );
        assert_eq!(words[1], "Opus");
        assert_eq!(words[2], "open the terminal to answer (tmux orders-12)");
        assert_eq!(
            said(&drawn["facts"]["phone"])[2],
            "open it to answer: tmux attach -t orders-12"
        );
    }

    #[test]
    fn the_closed_sessions_facts_are_the_macs() {
        let past = json!({"at": "2026-11-02T08:00:00Z", "head": "9999999aaaa", "ended": "ended at 08:20", "why": "its folder is gone"});
        let pr = card(json!({}), json!({"past": past}));
        let drawn = row(&pr);
        assert_eq!(
            said(&drawn["facts"]["mac"]),
            [
                "reviewed at abc1234: nothing found",
                "review of 9999999aaaa · 08:00",
                "ended at 08:20",
                "Nothing to reopen: its folder is gone"
            ]
        );
        assert_eq!(
            said(&drawn["facts"]["phone"]),
            ["reviewed at abc1234: nothing found"]
        );
        let bare = card(
            json!({"head": "9999999aaaa"}),
            json!({"past": {"at": "2026-11-02T08:00:00Z", "head": "9999999aaaa"}, "review": null}),
        );
        let none = row(&bare);
        assert_eq!(
            none["shown"],
            json!({"mac": true, "phone": false}),
            "the phone has nothing to show"
        );
    }

    fn hint(pr: &Value, answer: &Value) -> Option<Vec<String>> {
        let line = row_with(pr, answer, &nothing)["facts"]["mac"].clone();
        let facts = said(&line);
        let all = line["facts"].as_array().unwrap();
        let at = all.iter().position(|fact| fact["class"] == "pushhint");
        at.map(|at| vec![facts[at].clone()])
    }

    #[test]
    fn the_hint_says_what_the_next_push_starts() {
        let open = card(
            json!({"findings": [finding("f1", json!({}))]}),
            json!({"lines": 40}),
        );
        let on = json!({"background": {"active": true}, "repos": [{"name": "orders"}]});
        assert_eq!(
            hint(&open, &on),
            Some(vec![
                "The next private review starts after a push.".to_string()
            ])
        );
        let off = json!({"repos": [{"name": "orders"}]});
        assert_eq!(
            hint(&open, &off),
            Some(vec![
                "The next private review reads what is on GitHub.".to_string()
            ])
        );
        let by_hand = json!({"background": {"active": true}, "repos": [{"name": "orders", "autoReview": false}]});
        assert_eq!(
            hint(&open, &by_hand),
            Some(vec![
                "After a push, *Review now* starts the next private review.".to_string()
            ])
        );
        let mine_off = json!({"background": {"active": true}, "mineReview": {"on": false}});
        assert_eq!(
            hint(&open, &mine_off),
            Some(vec![
                "After a push, *Review now* starts the next private review.".to_string()
            ])
        );
        let big = json!({"background": {"active": true}, "autoReview": {"maxLines": 30}});
        assert_eq!(
            hint(&open, &big),
            Some(vec![
                "The next private review reads what is on GitHub.".to_string()
            ])
        );
        let spent =
            json!({"background": {"active": true}, "autoReview": {"maxPerDay": 3, "today": 3}});
        assert_eq!(
            hint(&open, &spent),
            Some(vec![
                "The next private review reads what is on GitHub.".to_string()
            ])
        );

        let described = card(
            json!({"findings": [finding("f1", json!({"where": "description"}))]}),
            json!({}),
        );
        assert_eq!(
            hint(&described, &on),
            Some(vec![
                "The next private review starts after an edit of the PR.".to_string()
            ])
        );
        let local = card(
            json!({"findings": [finding("f1", json!({"mark": "fixed locally"}))]}),
            json!({}),
        );
        assert_eq!(
            hint(&local, &on),
            Some(vec![
                "A push of what the review read locally needs no new review.".to_string()
            ])
        );
        let clean = card(
            json!({"findings": [finding("f1", json!({"mark": "done"}))]}),
            json!({}),
        );
        assert_eq!(hint(&clean, &on), None, "nothing open, nothing to start");
        let waits = card(
            json!({"findings": [finding("f1", json!({}))]}),
            json!({"thread": {"tell": {"state": "none", "waits": true}}}),
        );
        assert_eq!(
            hint(&waits, &on),
            None,
            "while a session claim waits, its own note says how"
        );
    }

    #[test]
    fn the_review_fold_starts_closed_and_a_kept_press_wins() {
        let pr = card(json!({"summary": "It retries."}), json!({}));
        assert_eq!(row(&pr)["open"], false);
        let kept = |key: &str| (key == "orders#12 review").then_some(json!(true));
        assert_eq!(row_with(&pr, &json!({}), &kept)["open"], true);
        let shut = |key: &str| (key == "orders#12 review").then_some(json!(false));
        assert_eq!(row_with(&pr, &json!({}), &shut)["open"], false);
    }

    /// The card with every kind settled: findings f1 (fixed) and f2 (not relevant), a resolved and an answered thread,
    /// and a change done and pushed, one closed.
    fn settled_card() -> Value {
        let threads = json!([
            {"id": "PRRT_1", "label": "c1", "by": "lena", "resolved": true, "url": "https://github.example/c1",
                "comments": [{"by": "lena", "at": "2026-11-02T09:30:00Z", "text": "Why not reuse it?"}]},
            {"id": "PRRT_2", "by": "kim", "answered": true, "url": "https://github.example/c2",
                "comments": [{"by": "kim", "at": "2026-11-02T09:31:00Z", "text": "Rename it."}]},
            {"id": "PRRT_3", "by": "joe", "comments": [{"by": "joe", "text": "Still open."}]}]);
        let handed = json!([
            {"id": "h1", "what": "Name the key.", "by": "API-10", "at": "2026-11-02T09:00:00Z", "done": {"did": "renamed it", "pushed": true}},
            {"id": "h2", "what": "Drop it.", "by": "API-10", "at": "2026-11-02T09:00:00Z", "closed": "closed by you"},
            {"id": "h3", "what": "Still going.", "by": "API-10", "at": "2026-11-02T09:00:00Z"}]);
        card(
            json!({"findings": [finding("f1", json!({"mark": "fixed"})), finding("f2", json!({"mark": "not relevant", "severity": "critical"})),
                finding("f3", json!({}))]}),
            json!({"fromReviewers": {"threads": threads}, "handed": handed,
                "settle": {"findings": {"f1": {"kind": "agreed", "text": "agreed: fixed it"}}},
                "thread": {"threads": {"f1": [{"who": "review", "at": "2026-11-02T09:40:00Z", "parts": [{"kind": "text", "text": "Fixed."}]},
                    {"who": "API-12", "at": "2026-11-02T09:41:00Z", "parts": [{"kind": "text", "text": "Done."}]}]}}}),
        )
    }

    #[test]
    fn settled_lists_each_kind_under_its_heading_with_its_word() {
        let drawn = row(&settled_card());
        let settled = &drawn["settled"];
        assert_eq!(settled["summary"], "Settled");
        assert_eq!(settled["count"], 6);
        assert_eq!(settled["open"], false);
        let sections = settled["sections"].as_array().unwrap();
        let heads: Vec<&str> = sections
            .iter()
            .map(|s| s["heading"].as_str().unwrap())
            .collect();
        assert_eq!(
            heads,
            ["Findings", "Comments", "Changes handed to the session"]
        );
        let words = |section: &Value| -> Vec<String> {
            let rows = section["rows"].as_array().unwrap();
            rows.iter()
                .map(|r| {
                    format!(
                        "{}={}",
                        r["id"].as_str().unwrap(),
                        r["word"].as_str().unwrap()
                    )
                })
                .collect()
        };
        assert_eq!(
            words(&sections[0]),
            ["f2=not relevant", "f1=fixed"],
            "critical first"
        );
        assert_eq!(words(&sections[1]), ["c1=resolved", "PRRT_2=answered"]);
        assert_eq!(words(&sections[2]), ["h1=pushed", "h2=closed by you"]);
        let first = &sections[0]["rows"][1];
        assert_eq!(
            (
                first["part"].as_str(),
                first["open"].clone(),
                first["mark"].as_str()
            ),
            (Some("settled f1"), json!(false), Some("ok"))
        );

        let one = card(
            json!({"findings": [finding("f1", json!({"mark": "done"}))]}),
            json!({}),
        );
        assert_eq!(row(&one)["settled"]["sections"][0]["heading"], "Finding");

        let kept = |key: &str| match key {
            "orders#12 settled" | "orders#12 settled f1" => Some(json!(true)),
            _ => None,
        };
        let held = row_with(&settled_card(), &json!({}), &kept);
        assert_eq!(held["settled"]["open"], true);
        assert_eq!(held["settled"]["sections"][0]["rows"][1]["open"], true);
        assert_eq!(held["settled"]["sections"][0]["rows"][0]["open"], false);

        let open_only = card(json!({"findings": [finding("f3", json!({}))]}), json!({}));
        assert_eq!(
            row(&open_only)["settled"],
            Value::Null,
            "nothing settled, no fold"
        );
    }

    fn opens(id: &str) -> Value {
        let drawn = row(&settled_card());
        let rows = drawn["settled"]["sections"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["rows"].as_array().unwrap().clone());
        let found = rows.into_iter().find(|r| r["id"] == id);
        found.unwrap()["opens"].clone()
    }

    #[test]
    fn a_settled_finding_opens_to_what_it_found_and_how() {
        let opens = opens("f1");
        assert_eq!(opens["kind"], "settledfinding");
        assert_eq!(opens["problem"], "Problem f1. More words.");
        assert_eq!(opens["how"], "agreed: fixed it", "the settle line first");
        assert_eq!(opens["fixed"], true);
        assert_eq!(opens["place"]["text"], "src/limits.rs:25");
        assert_eq!(opens["replies"]["summary"], "2 replies");
        assert_eq!(opens["replies"]["part"], "replies f1");
        assert_eq!(opens["replies"]["open"], false);
        assert_eq!(
            opens["replies"]["thread"]["newest"]
                .as_array()
                .unwrap()
                .len(),
            2,
            "every reply, not a cut of the newest"
        );
        assert_eq!(opens["mark"]["value"], "fixed");
        assert_eq!(
            opens["mark"]["label"], "Fixed",
            "a mark the box does not always list is listed once the finding holds it"
        );
        let choices = opens["mark"]["choices"].as_str().unwrap();
        assert!(
            choices.contains(r#""value":"fixed""#) && choices.contains(r#""value":"left as is""#),
            "{choices}"
        );

        let drawn = opens_of_second();
        assert_eq!(
            drawn["how"], "Marked not relevant",
            "no settle line, no reason"
        );
        assert_eq!(drawn["fixed"], false);
        assert_eq!(drawn["replies"], Value::Null, "no replies, no fold");

        let mut why = settled_card();
        why["review"]["findings"][0]["why"] = json!("it was already handled");
        why["settle"] = json!({});
        let drawn = row(&why);
        assert_eq!(
            drawn["settled"]["sections"][0]["rows"][1]["opens"]["how"],
            "it was already handled"
        );

        let kept = |key: &str| (key == "orders#12 replies f1").then_some(json!(true));
        let held = row_with(&settled_card(), &json!({}), &kept);
        assert_eq!(
            held["settled"]["sections"][0]["rows"][1]["opens"]["replies"]["open"],
            true
        );
    }

    fn opens_of_second() -> Value {
        opens("f2")
    }

    #[test]
    fn a_done_change_says_what_was_done_and_pushed() {
        let pushed = opens("h1");
        assert_eq!(pushed["kind"], "change");
        assert_eq!(pushed["done"], json!({"did": "renamed it", "pushed": true}));
        assert_eq!(pushed["said"], "Name the key.");
        let closed = opens("h2");
        assert_eq!(closed["done"], Value::Null, "a closed one was not done");
        let comment = opens("c1");
        assert_eq!(comment["kind"], "comment");
        assert_eq!(comment["first"]["who"], "lena");
    }

    #[test]
    fn the_page_no_longer_draws_the_review_row() {
        let dashboard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
        let read = |file: &str| fs::read_to_string(dashboard.join("ui").join(file)).unwrap();
        let gone = |file: &str, names: &[&str]| {
            let source = read(file);
            for name in names {
                assert!(!source.contains(name), "{file} still holds {name}");
            }
        };
        gone(
            "mineparts/mineparts.js",
            &[
                "function reviewFacts",
                "function reviewLine",
                "const doneOf",
                "const foundOf",
                "function reviewRow",
                "const opened",
            ],
        );
        assert!(
            !dashboard.join("ui/criteria/criteria.js").exists(),
            "criteria.js is gone"
        );
        assert!(
            dashboard.join("ui/findings/criteria.css").exists(),
            "its look stays, in the findings folder"
        );
        gone(
            "findings/findings.js",
            &[
                "function settled(",
                "function fixedList(",
                "function review(",
                "const fixedShown",
                "const chosen",
            ],
        );
        gone(
            "mineopen/mineopen.js",
            &[
                "const SETTLED",
                "SETTLED_BODIES",
                "function settled(",
                "const BODIES",
                "const handed",
                "const fold =",
            ],
        );
        gone("mineitems/mineitems.js", &["const settled"]);
        for file in ["handedwhat/handedwhat.js", "findings/findingsstates.js"] {
            assert!(!dashboard.join("ui").join(file).exists(), "{file} is gone");
        }
        assert!(
            dashboard.join("ui/mineopen/handedwhat.css").exists(),
            "its look stays: the files fold is prw's"
        );
        gone("cardsteps/cardsteps.js", &["function line("]);
        gone("sessionline/sessionline.js", &["function brief("]);
        gone("minecard/minecard.js", &["reviewRow", "next: pushNext"]);
        let page = fs::read_to_string(dashboard.join("index.html")).unwrap();
        assert!(
            !page.contains("function pushNext"),
            "the next push's words are prw's"
        );
        assert!(
            read("cardsteps/cardsteps.js").contains("function keep("),
            "What it did › keeps its pass"
        );
    }

    /// The band prw drew can be one status behind: a running review stopped, its session gone (`background` null), while
    /// the old band still holds the place for the steps. `fillReview` must not read the session then.
    #[test]
    fn a_band_one_status_behind_does_not_break_the_card() {
        let dashboard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
        let card = fs::read_to_string(dashboard.join("ui/minecard/minecard.js")).unwrap();
        let fill = card.split("function fillReview").nth(1).unwrap();
        let fill = fill.split("function onRow").next().unwrap();
        assert!(
            fill.contains(r#"steps && b && b.phase === "reviewing""#),
            "the steps are drawn only while the status has a running review: {fill}"
        );
        assert!(
            !fill.contains("if (steps) steps.outerHTML"),
            "a place for the steps alone does not draw them"
        );
    }
}

mod my_prs_band {
    use crate::common;
    use common::chatworld::serve_at;
    use common::ghworld::{node, open_prs};
    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{
        check as ticket_check, github, jira_of, sub, world as jira_world, T0,
    };
    use common::PRW;
    use prw_cards::{mineband::MineBand, minestate};
    use prw_core::clock;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const NOW: &str = "2026-11-02T10:00:00Z";

    /// The row of this `kind` in a card's opened fold.
    fn fold_row(card: &Value, kind: &str) -> Value {
        card["fold"]["rows"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["kind"] == kind))
            .cloned()
            .unwrap_or_else(|| panic!("no {kind} row in {}", card["fold"]))
    }

    /// A status with these entries of `myPrs` and `more` beside them, each entry with its state as `prw serve` adds it.
    fn status(prs: Value, more: Value) -> Value {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let mut answer = more;
        answer["myPrs"] = prs;
        minestate::on_cards(&mut answer, now());
        answer
    }

    fn now() -> i64 {
        clock::parse(NOW).unwrap()
    }

    /// An entry of `myPrs`: `number` of orders, last moved at `active`, with `more` over it.
    fn pr(number: u64, active: &str, more: Value) -> Value {
        let mut pr = json!({"repo": "orders", "number": number, "title": format!("PR {number}"), "lines": 40,
        "url": format!("https://github.example/acme/orders/pull/{number}"), "activeAt": active});
        for (key, value) in more.as_object().unwrap() {
            pr[key] = value.clone();
        }
        pr
    }

    /// What makes an entry's review one of its head that left `findings`.
    /// A review of the head; open findings are yours (Auto-fix off), so the card needs you.
    fn reviewed(findings: Value) -> Value {
        let missing = if findings.as_array().is_some_and(|found| !found.is_empty()) {
            json!([{"point": 1, "kind": "findings", "owner": "you"}])
        } else {
            json!([])
        };
        json!({"current": true, "review": {"findings": findings, "reviewedAt": "2026-11-02T09:22:00Z"}, "ready": {"missing": missing}})
    }

    fn band(answer: &Value) -> Value {
        MineBand::band(answer, &|_| None, now())
    }

    fn keys(band: &Value) -> Vec<&str> {
        let cards = band["cards"].as_array().unwrap();
        cards
            .iter()
            .map(|card| card["key"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn an_opened_card_carries_its_steps_and_a_folded_one_none() {
        let open = pr(1, "2026-11-02T09:00:00Z", reviewed(json!([{"id": "f1"}])));
        let clean = pr(2, "2026-11-02T08:00:00Z", reviewed(json!([])));
        let drawn = band(&status(json!([open, clean]), json!({})));
        let cards = drawn["cards"].as_array().unwrap();
        let names = |card: &Value| -> Vec<String> {
            let steps = card["steps"].as_array().unwrap();
            steps.iter().map(|step| step["name"].to_string()).collect()
        };
        assert_eq!(cards[0]["open"], true);
        assert_eq!(
            names(&cards[0]),
            ["\"Review\"", "\"Fix\"", "\"Push\"", "\"Merge\""]
        );
        assert_eq!(cards[1]["open"], false);
        assert_eq!(cards[1]["steps"], json!([]), "a folded card draws none");
    }

    /// The step bar template (`mine_steps.html`) written out for a card of `key` with the steps of `pr`.
    fn bar(pr: Value) -> String {
        let steps = prw_cards::minesteps::MineSteps::json(&pr, now());
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../features/pages/templates/mine_steps.html"
        );
        let mut env = minijinja::Environment::new();
        env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
        env.add_template_owned("mine_steps.html", std::fs::read_to_string(file).unwrap())
            .unwrap();
        let card = json!({"key": "orders#12", "steps": steps});
        let template = env.get_template("mine_steps.html").unwrap();
        template.render(json!({ "card": card })).unwrap()
    }

    #[test]
    fn a_session_a_clock_and_a_push_are_drawn_where_the_page_fills_them() {
        let owner = json!({"kind": "on it", "since": "2026-11-02T09:57:00Z"});
        let mut working = pr(12, "2026-11-02T09:00:00Z", reviewed(json!([{"id": "f1"}])));
        working["thread"] = json!({"owners": {"f1": owner}});
        working["live"] = json!([{"fix": true, "busy": true, "now": "running tests",
            "nowSince": "2026-11-02T09:58:00Z"}]);
        let html = bar(working);
        for part in [
            r#"<div class="mstage run active""#,
            r#"<span class="mfact">0 of 1 · on it <span data-tick="2026-11-02T09:57:00Z">3 min</span></span>"#,
            r#"<span class="mdoing" title="running tests">running tests · <span data-tick="2026-11-02T09:58:00Z">2 min</span></span>"#,
        ] {
            assert!(html.contains(part), "{part} in {html}");
        }

        let told = json!({"state": "telling", "name": "API-12-orders", "session": "API-12-orders",
            "told": {"status": "delivered", "at": "2026-11-02T09:55:00Z"}});
        let told = pr(
            12,
            "2026-11-02T09:00:00Z",
            json!({
            "current": true, "review": {"findings": [{"id": "f1"}], "reviewedAt": "2026-11-02T09:22:00Z"},
            "thread": {"tell": told}}),
        );
        let html = bar(told);
        assert!(
            html.contains(r#"0 of 1 · with <button type="button" class="seslink" data-session-view="API-12-orders""#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="slname">API-12</span></button></span>"#),
            "{html}"
        );

        let line = json!({"sha": "abcdef0123", "ids": ["f1", "f2"]});
        let pushed = pr(
            12,
            "2026-11-02T09:00:00Z",
            json!({
            "current": true, "head": "abcdef0123", "review": {"findings": [{"id": "f1", "mark": "done"}]},
            "fixPush": {"line": line}}),
        );
        let html = bar(pushed);
        for part in [
            r#"<span class="nb">· <span data-pushfix="orders#12"></span></span>"#,
            r#"<span class="mword"><span data-pushword="orders#12"></span></span>"#,
            r#"<div data-pushpanel="orders#12"></div>"#,
        ] {
            assert!(html.contains(part), "{part} in {html}");
        }
        assert!(!bar(pr(12, "2026-11-02T09:00:00Z", json!({}))).contains("data-pushpanel"));
    }

    #[test]
    fn the_band_puts_calls_first_then_rank_then_newest() {
        let call = json!({"calls": [{"key": "call:f2"}]});
        let open = reviewed(json!([{"id": "f1"}]));
        let prs = json!([
            pr(1, "2026-11-02T09:00:00Z", reviewed(json!([]))),
            pr(2, "2026-11-02T08:00:00Z", open.clone()),
            pr(3, "2026-11-02T07:00:00Z", call.clone()),
            pr(4, "2026-11-02T09:30:00Z", call),
            pr(5, "2026-11-02T09:50:00Z", open),
            pr(6, "2026-11-02T09:55:00Z", json!({"queued": {"place": 1}})),
        ]);
        let drawn = band(&status(prs.clone(), json!({})));
        assert_eq!(
            keys(&drawn),
            ["orders#4", "orders#3", "orders#5", "orders#2", "orders#6", "orders#1"],
            "your calls, newest first; then findings, the queue and the clean one"
        );
        assert_eq!(drawn["count"], 6);
        assert_eq!(
            drawn["counts"],
            json!([
                {"count": 2, "word": "need you", "strong": true},
                {"count": 1, "word": "queued", "strong": false},
                {"count": 2, "word": "not reviewed", "strong": false},
                {"count": 1, "word": "clean", "strong": false},
            ])
        );
        let none = band(&status(json!([]), json!({"autoRebase": {"on": true}})));
        assert_eq!((&none["count"], &none["counts"]), (&json!(0), &json!([])));
    }

    #[test]
    fn a_card_opens_by_the_rule_until_a_press_and_stays_when_its_word_changes() {
        let open = reviewed(json!([{"id": "f1"}]));
        let mut called = reviewed(json!([]));
        called["calls"] = json!([{"key": "call:f2"}]);
        let answer = status(
            json!([
                pr(1, "2026-11-02T09:00:00Z", reviewed(json!([]))),
                pr(2, "2026-11-02T08:00:00Z", open),
                pr(3, "2026-11-02T07:00:00Z", called),
            ]),
            json!({}),
        );
        let opens = |answer: &Value, kept: &dyn Fn(&str) -> Option<Value>| -> Vec<(String, bool)> {
            let drawn = MineBand::band(answer, kept, now());
            let cards = drawn["cards"].as_array().unwrap();
            let open = |card: &Value| {
                (
                    card["key"].as_str().unwrap().to_string(),
                    card["open"] == true,
                )
            };
            cards.iter().map(open).collect()
        };
        let said = |key: &str, open: bool| (key.to_string(), open);
        assert_eq!(
            opens(&answer, &|_| None),
            [
                said("orders#3", true),
                said("orders#2", true),
                said("orders#1", false)
            ],
            "a call and what needs you are open, the rest folded"
        );

        assert!(MineBand::has(&answer, "orders#2"));
        assert!(!MineBand::has(&answer, "orders#9"));
        let (folded, opened) = (json!(false), json!(true));
        let kept = |key: &str| match key {
            "orders#2" => Some(folded.clone()),
            "orders#1" => Some(opened.clone()),
            _ => None,
        };
        assert_eq!(
            opens(&answer, &kept),
            [
                said("orders#3", true),
                said("orders#2", false),
                said("orders#1", true)
            ],
            "your press is kept"
        );

        // the word changed: #2 is green now, and the press still holds
        let green = status(
            json!([pr(2, "2026-11-02T08:00:00Z", reviewed(json!([])))]),
            json!({}),
        );
        assert_eq!(
            opens(&green, &kept),
            [said("orders#2", false)],
            "the word changed, the press holds"
        );

        // an old row that holds a word reads as its open
        let old = |key: &str| {
            (key == "orders#2").then(|| json!({"open": false, "kind": "queued Queued"}))
        };
        assert_eq!(opens(&answer, &old)[1], said("orders#2", false));
    }

    #[test]
    fn a_row_says_its_mark_its_fact_and_its_age() {
        let ready = |state: &str, kind: &str| json!({"line": {"state": state, "left": 2, "checks": true, "items": [{"kind": kind}]}, "missing": []});
        let mut clean = reviewed(json!([]));
        clean["ready"] = ready("not", "approval");
        clean["head"] = json!("abc1234def");
        let mark = json!({"who": "Lena", "what": "an answer", "link": "https://chat.example/1", "linkName": "Slack"});
        let mut yours = reviewed(json!([{"id": "f1"}]));
        yours["wait"] = json!({"mark": {"who": "you", "yours": true, "what": "ask QA"}});
        let prs = json!([
            pr(1, "2026-11-02T06:59:00Z", clean),
            pr(
                2,
                "2026-11-02T09:58:00Z",
                json!({"queued": {"place": 1, "pushes": true, "quietUntil": "2026-11-02T10:07:00Z"}})
            ),
            pr(3, "2026-11-02T09:00:00Z", json!({"wait": {"mark": mark}})),
            pr(
                4,
                "2026-11-02T09:00:00Z",
                json!({"background": {"phase": "reviewing", "startedAt": "2026-11-02T09:41:00Z"},
            "ready": ready("not", "reviewing"), "draft": true})
            ),
            pr(5, "2026-11-02T09:00:00Z", yours),
            pr(
                6,
                "",
                json!({"behindMain": {"branch": "main"}, "stale": true})
            ),
        ]);
        let answer = status(prs, json!({}));
        let drawn = band(&answer);
        let card = |number: u64| {
            let cards = drawn["cards"].as_array().unwrap();
            let found = cards.iter().find(|card| card["number"] == number);
            found.unwrap().clone()
        };
        let none = json!({"text": "", "link": null, "linkName": null, "ready": null, "left": null, "checks": false,
        "quiet": null});
        let fact = |more: Value| {
            let mut fact = none.clone();
            for (key, value) in more.as_object().unwrap() {
                fact[key] = value.clone();
            }
            fact
        };

        let one = card(1);
        assert_eq!(
            one,
            json!({"key": "orders#1", "id": "mine-orders-1", "repo": "orders", "number": 1, "title": "PR 1",
            "url": "https://github.example/acme/orders/pull/1", "lines": 40, "draft": false, "head7": "abc1234",
            "stale": false, "colour": "green", "word": "Nothing found", "icon": null, "tip": "", "mark": "idle",
            "calls": 0, "activeAt": "2026-11-02T06:59:00Z", "age": "3 h", "old": true, "open": false,
            "fact": fact(json!({"ready": "not", "left": 2, "checks": true})), "steps": [], "fold": null, "review": null,
            "autoFix": false, "autoPush": false, "ticket": null, "plan": [], "needs": false}),
            "a folded card says how ready it is"
        );
        let two = card(2);
        assert_eq!(
            (&two["mark"], &two["age"], &two["old"]),
            (&json!("idle"), &json!("2 min"), &json!(false))
        );
        assert_eq!(
            two["fact"],
            fact(
                json!({"quiet": "2026-11-02T10:07:00Z", "text": "waits until you stop pushing · starts 10:07"})
            ),
            "the wait's end ticks on"
        );
        let three = card(3);
        assert_eq!(
            (&three["mark"], &three["colour"]),
            (&json!("you"), &json!("amber"))
        );
        assert_eq!(
            three["fact"],
            fact(
                json!({"text": "an answer", "link": "https://chat.example/1", "linkName": "Slack"})
            ),
            "a wait mark's own line"
        );
        let four = card(4);
        assert_eq!(
            (&four["mark"], &four["icon"], &four["draft"]),
            (&json!("run"), &json!("spinner"), &json!(true))
        );
        assert_eq!(
            four["fact"],
            fact(json!({"text": "since 09:41"})),
            "a review that runs says it itself"
        );
        let five = card(5);
        assert_eq!(
            (&five["word"], &five["open"], &five["fact"]),
            (&json!("Your go"), &json!(true), &Value::Null),
            "your own mark's line shows only while the card is folded"
        );
        let six = card(6);
        assert_eq!(
            (
                &six["mark"],
                &six["age"],
                &six["old"],
                &six["stale"],
                &six["fact"]
            ),
            (
                &json!("fix"),
                &Value::Null,
                &json!(false),
                &json!(true),
                &Value::Null
            ),
            "no time known, and nothing to say after its number"
        );

        // open, a ready line is the fold's under the row, not the row's
        let opened = MineBand::band(&answer, &|_| Some(json!(true)), now());
        let first = &opened["cards"].as_array().unwrap();
        let one = first.iter().find(|card| card["number"] == 1).unwrap();
        assert_eq!((&one["open"], &one["fact"]), (&json!(true), &Value::Null));
        let limit = status(
            json!([pr(1, "2026-11-02T06:59:00Z", json!({}))]),
            json!({"limits": {"ageOld": 86400}}),
        );
        assert_eq!(
            band(&limit)["cards"][0]["old"],
            false,
            "the status names the limit"
        );
    }

    /// A sandbox that watches orders, checked once with `prs` open.
    fn watching(prs: &[(u32, Value)]) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": false}}"#,
    );
        open_prs(&s, prs);
        check(&s);
        s
    }

    fn check(s: &Sandbox) {
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn a_band_read_inside_ten_seconds_shows_the_status_kept_not_a_new_read() {
        let s = watching(&[(401, node(401, "me", "Mine", json!({})))]);
        // A slowed clock: on a loaded Mac the real ten seconds never pass between the two reads, and the server's
        // db look (which keeps a newer status after the second check's write) never comes.
        let server = Server::start(&s, &[("PRW_NOW", T0), ("PRW_TIME_SCALE", "0.001")]);
        let first = server.page("/my-prs").body;
        assert_eq!(first.matches("card minecard").count(), 1, "{first}");
        open_prs(
            &s,
            &[
                (401, node(401, "me", "Mine", json!({}))),
                (402, node(402, "me", "Other", json!({}))),
            ],
        );
        check(&s);
        let again = server.page("/my-prs").body;
        assert_eq!(again.matches("card minecard").count(), 1, "{again}");
        server.stop();
    }

    #[test]
    fn a_repo_added_from_the_window_is_in_the_my_prs_answer_at_once() {
        let s = watching(&[(401, node(401, "me", "Mine", json!({})))]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let before = server.api("GET", "/api/my-prs", &Value::Null).json();
        let added = server.api("POST", "/api/repos/add", &json!({"repo": "acme/ledger"}));
        let after = server.api("GET", "/api/my-prs", &Value::Null).json();
        server.stop();
        assert_eq!(added.code, 200, "{}", added.body);
        let names = |answer: &Value| -> Vec<String> {
            answer["watched"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|repo| repo["name"].as_str().unwrap_or_default().to_string())
                .collect()
        };
        assert_eq!(names(&before), ["orders"]);
        assert_eq!(names(&after), ["orders", "ledger"]);
        assert_eq!(after["watched"][1]["waiting"], true, "not read yet");
    }

    #[test]
    fn the_window_reads_my_prs_from_serve() {
        let s = watching(&[(401, node(401, "me", "ORD-5 Mine", json!({})))]);
        let plan_dir = prw_core::statedir::StateDir::new(s.state()).ticket_work("ORD-5");
        std::fs::create_dir_all(&plan_dir).unwrap();
        std::fs::write(
            plan_dir.join("plan.md"),
            "Repo: orders\n\n- [planned] A event with ce_type `a-b.v1` adds it\n",
        )
        .unwrap();
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let reply = server.api("GET", "/api/my-prs", &Value::Null);
        server.stop();
        assert_eq!(reply.code, 200, "{}", reply.body);
        let parsed = prw_window::myprs::MyPrs::parse(&reply.body).expect("parse /api/my-prs");
        assert_eq!(parsed.band.count, 1);
        assert_eq!(parsed.band.cards.len(), 1);
        assert_eq!(parsed.band.cards[0].number, 401);
        assert_eq!(parsed.band.cards[0].word, "Not reviewed yet");
        assert!(parsed.cover.is_none());
        let raw: Value = serde_json::from_str(&reply.body).unwrap();
        let card = &raw["band"]["cards"][0];
        assert_eq!(card["open"], true, "each card carries its opened body");
        assert!(card["steps"].as_array().is_some_and(|s| !s.is_empty()));
        assert!(card["fold"].is_object());
        assert_eq!(card["autoFix"], false);
        assert_eq!(card["autoPush"], false);
        assert!(
            card.get("canPush").is_none(),
            "Push is offered by the Not ready row's press, not by a second rule on the card"
        );
        assert_eq!(card["ticket"], "ORD-5");
        assert_eq!(
            card["plan"][0]["pieces"][1],
            json!({"kind": "code", "text": "a-b.v1"})
        );
    }

    #[test]
    fn pressing_push_and_mark_ready_moves_the_pr() {
        // 1. Mark ready on a draft PR runs `gh pr ready`, clears `draft`, and leaves Draft.
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
            "auto_review": {"on": false}}"#,
        );
        let draft_node = node(402, "me", "ORD-6 Draft work", json!({"isDraft": true}));
        open_prs(&s, &[(402, draft_node)]);
        check(&s);
        s.world(
            &json!({"answers": [
                {"args": ["pr", "view", "402"], "stdout": r#"{"state":"OPEN","isDraft":true}"#},
                {"args": ["pr", "ready", "402"], "stdout": ""},
            ]})
            .to_string(),
        );

        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let before_ready = server.api("GET", "/api/my-prs", &Value::Null).json();
        let draft_row = fold_row(&before_ready["band"]["cards"][0], "draft");
        assert_eq!(draft_row["owner"]["again"]["do"], "pr-ready", "{draft_row}");
        assert_eq!(
            draft_row["owner"]["again"]["words"], "Mark it ready on GitHub",
            "{draft_row}"
        );
        assert_eq!(
            draft_row["title"], "It is a draft",
            "the act is the owner cell's blue word, said once: {draft_row}"
        );
        let ready = server.api(
            "POST",
            "/api/action",
            &json!({"action": "pr-ready", "repo": "orders", "pr": 402}),
        );
        assert_eq!(ready.code, 200, "{}", ready.body);
        assert_eq!(ready.json()["ok"], true, "{}", ready.body);
        let after_ready = server.api("GET", "/api/my-prs", &Value::Null).json();
        server.stop();

        assert_eq!(after_ready["band"]["cards"][0]["draft"], false);
        assert_eq!(
            common::gitworld::kept(&s, "orders#402")["state"],
            "in_review",
            "mark ready moves your unreviewed draft where the check's read of a ready draft sends it"
        );
        let calls = s.gh_calls();
        assert!(
            calls.iter().any(|c| {
                c.starts_with(&[
                    "pr".to_string(),
                    "ready".to_string(),
                    "402".to_string(),
                    "-R".to_string(),
                    "acme/orders".to_string(),
                ])
            }),
            "expected gh pr ready call, got: {calls:?}"
        );

        // 2. Push on a staged PR pushes the staged fix to the remote branch.
        let p = Sandbox::new(PRW);
        p.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
            "auto_review": {"on": false}}"#,
        );
        let remote = common::gitworld::remote(&p);
        let pic =
            common::gitworld::picture(&remote.head, json!({"threads": [], "teammate_comments": 0}));
        common::gitworld::send(&p, vec![pic]);
        let off = p.prw(&["switch", "orders#167", "auto_push", "off"]);
        assert_eq!(off.code, 0, "{}", off.err);
        let _folder = common::gitworld::stage(&p, "fix.txt", "pushed from card\n");
        let staged = p.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(staged.code, 0, "{}", staged.err);
        assert_eq!(common::gitworld::kept(&p, "orders#167")["state"], "staged");

        let server = Server::start(&p, &[("PRW_NOW", T0)]);
        let before = server.api("GET", "/api/my-prs", &Value::Null).json();
        let local_row = fold_row(&before["band"]["cards"][0], "local");
        assert_eq!(local_row["owner"]["again"]["do"], "pr-push", "{local_row}");
        assert_eq!(local_row["owner"]["again"]["words"], "Push", "{local_row}");
        assert_eq!(
            local_row["title"], "Fixes not pushed",
            "the act is the owner cell's blue word, said once: {local_row}"
        );
        let pushed = server.api(
            "POST",
            "/api/action",
            &json!({"action": "pr-push", "repo": "orders", "pr": 167}),
        );
        server.stop();
        assert_eq!(pushed.code, 200, "{}", pushed.body);
        assert_eq!(pushed.json()["ok"], true, "{}", pushed.body);
        assert_ne!(
            remote.branch_head(&p),
            remote.head,
            "pr-push pushed the staged fix to the remote branch"
        );
        assert_eq!(remote.file(&p, "fix.txt"), "pushed from card");
    }

    #[test]
    fn the_window_my_prs_keeps_row_fact_for_ready_and_shut_cards() {
        // 1. Unit check via MineBand::window: `ready` facts ("Not ready · 1 left", "Ready to merge") and a `shut`
        //    state ("Your go" wait mark) all keep `fact` alongside their opened body.
        let mut needs_fix = pr(1, "2026-11-02T09:00:00Z", reviewed(json!([{"id": "f1"}])));
        needs_fix["ready"] = json!({
            "missing": [{"point": 1, "kind": "findings", "say": "1 finding · you", "owner": "you"}],
            "line": {"state": "not", "left": 1, "checks": false, "items": [{"point": 1, "kind": "findings"}]}
        });
        let mut ready = pr(2, "2026-11-02T08:00:00Z", reviewed(json!([])));
        ready["ready"] = json!({
            "missing": [],
            "line": {"state": "ready", "left": 0, "checks": false, "items": []}
        });
        let mut shut = pr(3, "2026-11-02T07:00:00Z", reviewed(json!([])));
        shut["wait"] = json!({
            "mark": {"yours": true, "who": "me", "what": "run the migration", "pr": "orders#3"}
        });
        let window_band = MineBand::window(
            &status(json!([needs_fix, ready, shut]), json!({})),
            &|_| None,
            now(),
        );
        let cards = window_band["cards"].as_array().unwrap();
        let card1 = cards.iter().find(|c| c["number"] == 1).unwrap();
        let card2 = cards.iter().find(|c| c["number"] == 2).unwrap();
        let card3 = cards.iter().find(|c| c["number"] == 3).unwrap();
        assert_eq!(card1["fact"]["ready"], "not", "ready fact kept: {card1}");
        assert_eq!(card1["fact"]["left"], 1);
        assert!(card1["fold"].is_object());
        assert_eq!(card2["fact"]["ready"], "ready", "ready fact kept: {card2}");
        assert!(card2["fold"].is_object());
        assert_eq!(
            card3["fact"]["text"], "run the migration",
            "shut-state fact kept: {card3}"
        );

        // 2. End-to-end via GET /api/my-prs: a reviewed PR keeps its `Not ready` row fact and its opened detail body.
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
            "auto_review": {"on": false}}"#,
        );
        let pic = common::gitworld::picture("h167", json!({"private_head": "h167"}));
        common::gitworld::send(&s, vec![pic]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let reply = server.api("GET", "/api/my-prs", &Value::Null);
        server.stop();
        assert_eq!(reply.code, 200, "{}", reply.body);
        let parsed = prw_window::myprs::MyPrs::parse(&reply.body).expect("parse /api/my-prs");
        assert_eq!(parsed.band.cards.len(), 1);
        let card = &parsed.band.cards[0];
        assert!(
            card.fact_words()
                .as_deref()
                .is_some_and(|w| w.starts_with("Not ready")),
            "row fact must stay populated on /api/my-prs even when card body is included: {card:?}"
        );
        assert!(
            card.fold.is_some() && !card.steps.is_empty(),
            "opened detail body must still be populated alongside row fact"
        );
    }

    /// A reviewed PR of the sandbox, which the window and the web card both draw as `orders#167`.
    fn reviewed_sandbox() -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
            "auto_review": {"on": false}}"#,
        );
        let pic = common::gitworld::picture("h167", json!({"private_head": "h167"}));
        common::gitworld::send(&s, vec![pic]);
        s
    }

    /// What the page's small memory holds for a card's fold part (`fold.mine.<card> <part>`), none when never pressed.
    fn kept_fold(s: &Sandbox, card: &str, part: &str) -> Option<String> {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT value FROM memory WHERE key = ?1",
            [format!("fold.mine.{card} {part}")],
            |row| row.get(0),
        )
        .ok()
    }

    #[test]
    fn the_window_reads_the_folds_the_web_card_kept() {
        let s = reviewed_sandbox();
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let first = server.api("GET", "/api/my-prs", &Value::Null).json();
        assert_eq!(
            first["band"]["cards"][0]["fold"]["open"], true,
            "starts open"
        );
        assert_eq!(
            first["band"]["cards"][0]["review"]["open"], false,
            "starts folded"
        );
        for part in ["ready", "review"] {
            let pressed = server.form(
                "/my-prs/fold",
                &[
                    ("key", "orders#167"),
                    ("part", part),
                    ("open", if part == "ready" { "0" } else { "1" }),
                ],
            );
            assert_eq!(pressed.code, 200, "{}", pressed.body);
        }
        let read = server.api("GET", "/api/my-prs", &Value::Null).json();
        server.stop();
        let card = &read["band"]["cards"][0];
        assert_eq!(
            card["fold"]["open"], false,
            "the web card closed the Not ready fold: {card}"
        );
        assert_eq!(
            card["review"]["open"], true,
            "the web card opened the Review fold: {card}"
        );
    }

    #[test]
    fn a_fold_pressed_in_the_window_is_kept_where_the_web_card_keeps_it() {
        let s = reviewed_sandbox();
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let press = |part: &str, open: bool| {
            let body = json!({"key": "orders#167", "part": part, "open": open});
            server.api("POST", "/api/my-prs/fold", &body)
        };
        let shut = press("ready", false);
        assert_eq!(shut.code, 200, "{}", shut.body);
        assert_eq!(shut.json()["ok"], true, "{}", shut.body);
        assert_eq!(
            kept_fold(&s, "orders#167", "ready").as_deref(),
            Some("false")
        );
        let read = server.api("GET", "/api/my-prs", &Value::Null).json();
        assert_eq!(read["band"]["cards"][0]["fold"]["open"], false, "{read}");
        press("ready", true);
        assert_eq!(
            kept_fold(&s, "orders#167", "ready").as_deref(),
            Some("true")
        );
        // a press with no card or no part keeps nothing
        for body in [
            json!({"key": "", "part": "ready", "open": true}),
            json!({"key": "orders#167", "part": "", "open": true}),
            json!({"key": "orders#167", "part": "ready"}),
        ] {
            let refused = server.api("POST", "/api/my-prs/fold", &body);
            assert!(refused.code >= 400, "{body}: {}", refused.body);
        }
        server.stop();
        assert_eq!(kept_fold(&s, "orders#167", ""), None);
    }

    #[test]
    fn a_fold_pressed_for_a_card_the_status_lacks_keeps_nothing() {
        let s = reviewed_sandbox();
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let body = json!({"key": "orders#999", "part": "ready", "open": false});
        let refused = server.api("POST", "/api/my-prs/fold", &body);
        assert_eq!(refused.code, 404, "no such card: {}", refused.body);
        assert_eq!(refused.json()["ok"], false, "{}", refused.body);
        server.stop();
        assert_eq!(kept_fold(&s, "orders#999", "ready"), None);
    }

    /// What the page's small memory holds for a PR reviews band's fold (`fold.band.<name>`), none when never pressed.
    fn kept_band(s: &Sandbox, band: &str) -> Option<String> {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT value FROM memory WHERE key = ?1",
            [format!("fold.band.{band}")],
            |row| row.get(0),
        )
        .ok()
    }

    /// The names of the bands `GET /api/reviews` gave, and the one that holds PR `number`.
    fn bands_of(read: &Value, number: u64) -> (Vec<String>, Option<Value>) {
        let bands = read["band"]["bands"].as_array().unwrap();
        let names = bands
            .iter()
            .map(|band| band["name"].as_str().unwrap().to_string())
            .collect();
        let holds = |band: &&Value| {
            let rows = band["rows"].as_array().unwrap();
            rows.iter().any(|row| row["number"] == number)
        };
        (names, bands.iter().find(holds).cloned())
    }

    #[test]
    fn reviews_answers_the_bands() {
        let s = watching(&[
            (401, node(401, "me", "Mine", json!({}))),
            (301, node(301, "lena", "Cancel an order", json!({}))),
        ]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let reply = server.api("GET", "/api/reviews", &Value::Null);
        server.stop();
        assert_eq!(reply.code, 200, "{}", reply.body);
        let read = reply.json();
        let (names, held) = bands_of(&read, 301);
        assert_eq!(names.first().map(String::as_str), Some("me"), "{read}");
        let band = held.unwrap_or_else(|| panic!("no band holds PR 301: {read}"));
        let row = band["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["number"] == 301)
            .unwrap();
        assert_eq!(row["key"], "orders#301");
        assert_eq!(row["title"], "Cancel an order");
        assert_eq!(row["authorName"], "Name of lena");
        assert!(
            row["url"]
                .as_str()
                .unwrap()
                .ends_with("/acme/orders/pull/301"),
            "{row}"
        );
        assert!(
            band["closed"].is_boolean(),
            "a band says whether its cards open on a click: {band}"
        );
        let card = &row["card"];
        assert!(card["pills"].is_array(), "a row carries its card: {row}");
        assert!(
            card["approve"].is_null(),
            "nothing is ready for approval: {row}"
        );
        assert!(card["run"].is_null(), "no review runs on it: {row}");
        let mine = band["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["number"] == 401);
        assert!(!mine, "a PR of yours is on My PRs, not here: {read}");
        assert!(read["band"]["none"].is_null(), "a repo is watched: {read}");
        assert!(read["cover"].is_null(), "GitHub answered: {read}");
    }

    #[test]
    fn a_band_press_keeps_the_fold() {
        let s = watching(&[(301, node(301, "lena", "Cancel an order", json!({})))]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let first = server.api("GET", "/api/reviews", &Value::Null).json();
        let (_, held) = bands_of(&first, 301);
        let band = held.expect("a band holds PR 301");
        let (name, folded) = (
            band["name"].as_str().unwrap(),
            band["folded"].as_bool().unwrap(),
        );

        let press = |name: &str, open: bool| {
            server.api(
                "POST",
                "/api/reviews/band",
                &json!({"band": name, "open": open}),
            )
        };
        let flipped = press(name, folded);
        assert_eq!(flipped.code, 200, "{}", flipped.body);
        assert_eq!(flipped.json()["ok"], true, "{}", flipped.body);
        assert_eq!(kept_band(&s, name), Some(folded.to_string()));
        let read = server.api("GET", "/api/reviews", &Value::Null).json();
        let (_, held) = bands_of(&read, 301);
        assert_eq!(
            held.unwrap()["folded"],
            !folded,
            "the read shows the kept fold"
        );

        // a band the table lacks, or a press that does not say what it wants, keeps nothing
        let unknown = press("mine", true);
        assert_eq!(unknown.code, 400, "{}", unknown.body);
        assert_eq!(unknown.json()["message"], "No such band.");
        for body in [
            json!({"band": "", "open": true}),
            json!({"band": name}),
            json!({"open": true}),
        ] {
            let refused = server.api("POST", "/api/reviews/band", &body);
            assert_eq!(refused.code, 400, "{body}: {}", refused.body);
        }
        server.stop();
        assert_eq!(kept_band(&s, "mine"), None);
    }

    #[test]
    fn queue_answers_the_two_queues() {
        let s = watching(&[(301, node(301, "lena", "Cancel an order", json!({})))]);
        let queued = s.prw_with(&[("PRW_NOW", T0)], "", &["review-now", "orders", "301"]);
        assert_eq!(queued.code, 0, "{}", queued.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let reply = server.api("GET", "/api/queue", &Value::Null);
        server.stop();
        assert_eq!(reply.code, 200, "{}", reply.body);
        let read = reply.json();
        let names: Vec<&str> = read["queues"]
            .as_array()
            .unwrap()
            .iter()
            .map(|queue| queue["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["prs", "mine"], "{read}");
        let theirs = read["queues"][0]["rows"].as_array().unwrap();
        let row = theirs
            .iter()
            .find(|row| row["key"] == "orders#301")
            .unwrap_or_else(|| panic!("the queued PR is in PR reviews: {read}"));
        assert_eq!(row["opens"], "reviews", "{row}");
        assert_eq!(row["move"]["up"], Value::Null, "it stands alone: {row}");
        assert_eq!(read["placed"], false, "{read}");
        let workers = &read["queues"][0]["workers"];
        assert_eq!(
            workers["more"]["on"], true,
            "up to the status's most: {workers}"
        );
        assert_eq!(workers["less"]["tip"], "1 at least", "{workers}");
        assert!(read["queues"][1]["rows"].as_array().unwrap().is_empty());
        assert!(read["notes"].is_array(), "{read}");
    }

    #[test]
    fn panel_answers_the_icon_and_its_tiles() {
        let s = watching(&[(301, node(301, "lena", "Cancel an order", json!({})))]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let reply = server.api("GET", "/api/panel", &Value::Null);
        server.stop();
        assert_eq!(reply.code, 200, "{}", reply.body);
        let panel = reply.json();
        assert_eq!(panel["configured"], true, "{panel}");
        assert_eq!(panel["yourTurn"], 1, "lena's PR waits for you: {panel}");
        assert_eq!(panel["count"], 1, "{panel}");
        assert_eq!(panel["look"]["badge"], Value::Null, "{panel}");
        let ids: Vec<&str> = panel["tiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tile| tile["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["me", "reviewing", "queued", "mine"], "{panel}");
        assert_eq!(panel["tiles"][0]["rows"][0]["number"], 301, "{panel}");
        assert_eq!(panel["switches"].as_array().unwrap().len(), 4, "{panel}");
    }

    /// What the page's small memory holds for a group's fold (`fold.group.<key>`), none when never pressed.
    fn kept_group(s: &Sandbox, group: &str) -> Option<String> {
        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT value FROM memory WHERE key = ?1",
            [format!("fold.group.{group}")],
            |row| row.get(0),
        )
        .ok()
    }

    /// Jira signed in with the story PRJ-1 (subtasks PRJ-2 and PRJ-3) and the task PRJ-4, and an open PR of yours for
    /// each of PRJ-2, PRJ-3 and PRJ-4.
    fn grouped() -> (common::World, testkit::FakeJira, Server) {
        let family = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("In Progress", "indeterminate"), "PRJ-1"),
            sub("PRJ-3", ("In Progress", "indeterminate"), "PRJ-1"),
            issue("PRJ-4", "Alone", "Task", ("To Do", "new"), Some("active")),
        ];
        let jira = jira_of(&family);
        let w = jira_world(&jira);
        github(
            &w,
            &[
                (167, "PRJ-2", "open"),
                (168, "PRJ-3", "open"),
                (169, "PRJ-4", "open"),
            ],
        );
        ticket_check(&w, T0);
        let server = serve_at(&w, "groups", T0);
        (w, jira, server)
    }

    /// The band's group of this key in a `GET /api/my-prs` answer.
    fn group_of(read: &Value, key: &str) -> Value {
        read["band"]["groups"]
            .as_array()
            .and_then(|groups| groups.iter().find(|group| group["key"] == key))
            .cloned()
            .unwrap_or_else(|| panic!("no group {key} in {read}"))
    }

    #[test]
    fn a_group_fold_pressed_in_the_window_is_read_back_by_my_prs() {
        let (w, _jira, server) = grouped();
        let read = || server.api("GET", "/api/my-prs", &Value::Null).json();
        let first = read();
        let story = group_of(&first, "PRJ-1");
        assert_eq!(story["fold"], true, "{first}");
        assert_eq!(story["open"], true, "a fold never pressed is open");
        assert_eq!(story["count"], "2 PRs");
        assert_eq!(
            story["subs"][0]["key"], "PRJ-2",
            "its subtasks' PRs under their own lines"
        );
        assert_eq!(
            group_of(&first, "PRJ-4")["fold"],
            false,
            "one PR is a plain card"
        );

        let shut = server.api(
            "POST",
            "/api/my-prs/group",
            &json!({"group": "PRJ-1", "open": false}),
        );
        assert_eq!(shut.code, 200, "{}", shut.body);
        assert_eq!(shut.json()["ok"], true, "{}", shut.body);
        assert_eq!(kept_group(&w.s, "PRJ-1").as_deref(), Some("false"));
        assert_eq!(group_of(&read(), "PRJ-1")["open"], false, "kept closed");
        assert_eq!(
            group_of(&read(), "PRJ-4")["open"],
            true,
            "the others stay as they were"
        );
        server.stop();
    }

    #[test]
    fn a_group_fold_for_a_group_the_band_lacks_keeps_nothing() {
        let (w, _jira, server) = grouped();
        let press = |body: Value| server.api("POST", "/api/my-prs/group", &body);
        let missing = press(json!({"group": "PRJ-9", "open": false}));
        assert_eq!(missing.code, 404, "no such group: {}", missing.body);
        assert_eq!(missing.json()["ok"], false, "{}", missing.body);
        let plain = press(json!({"group": "PRJ-4", "open": false}));
        assert_eq!(plain.code, 404, "a plain card has no fold: {}", plain.body);
        for body in [json!({"open": false}), json!({"group": "PRJ-1"})] {
            let refused = press(body.clone());
            assert_eq!(refused.code, 400, "{body}: {}", refused.body);
        }
        server.stop();
        for group in ["PRJ-9", "PRJ-4", "PRJ-1"] {
            assert_eq!(kept_group(&w.s, group), None, "{group}");
        }
    }

    #[test]
    fn the_plan_fold_starts_open_and_is_kept_by_a_press() {
        let s = watching(&[(401, node(401, "me", "ORD-5 Mine", json!({})))]);
        let plan_dir = prw_core::statedir::StateDir::new(s.state()).ticket_work("ORD-5");
        std::fs::create_dir_all(&plan_dir).unwrap();
        std::fs::write(
            plan_dir.join("plan.md"),
            "Repo: orders\n\n- [planned] Adds it\n",
        )
        .unwrap();
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let read = || server.api("GET", "/api/my-prs", &Value::Null).json();
        assert_eq!(read()["band"]["cards"][0]["planOpen"], true, "starts open");
        let body = json!({"key": "orders#401", "part": "plan", "open": false});
        assert_eq!(server.api("POST", "/api/my-prs/fold", &body).code, 200);
        let shut = read();
        server.stop();
        assert_eq!(shut["band"]["cards"][0]["planOpen"], false, "{shut}");
    }

    #[test]
    fn push_held_leaves_the_pr_in_staged() {
        let p = Sandbox::new(PRW);
        let remote = common::gitworld::remote(&p);
        let folder = remote.teammate.to_string_lossy().to_string();
        p.config(
            &json!({
                "me": "me",
                "repos": [{"repo": "acme/orders", "name": "orders", "folder": folder}],
                "check_interval": 0,
                "auto_review": {"on": false},
            })
            .to_string(),
        );
        let pic =
            common::gitworld::picture(&remote.head, json!({"threads": [], "teammate_comments": 0}));
        common::gitworld::send(&p, vec![pic]);
        let off = p.prw(&["switch", "orders#167", "auto_push", "off"]);
        assert_eq!(off.code, 0, "{}", off.err);
        let _folder = common::gitworld::stage(&p, "fix.txt", "held fix\n");
        let staged = p.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(staged.code, 0, "{}", staged.err);
        assert_eq!(common::gitworld::kept(&p, "orders#167")["state"], "staged");

        // Dirty a tracked file in the local checkout on the PR branch so Push::held refuses the push.
        let tracked = common::gitworld::git(&p, &remote.teammate, &["ls-files"]);
        let first_file = tracked.lines().next().expect("a tracked file");
        std::fs::write(remote.teammate.join(first_file), "dirty uncommitted edit\n").unwrap();

        let server = Server::start(&p, &[("PRW_NOW", T0)]);
        let pushed = server.api(
            "POST",
            "/api/action",
            &json!({"action": "pr-push", "repo": "orders", "pr": 167}),
        );
        server.stop();
        assert_eq!(pushed.code, 409, "{}", pushed.body);
        assert_eq!(pushed.json()["ok"], false, "{}", pushed.body);
        assert_eq!(
            common::gitworld::kept(&p, "orders#167")["state"],
            "staged",
            "held push must leave the PR in Staged, never stuck in Pushing"
        );
    }

    #[test]
    fn a_pressed_act_is_the_owner_cells_word_and_not_said_twice_in_the_title() {
        let press = json!({"do": "pr-push", "words": "Push", "tip": "PR Watch pushes the staged fixes now"});
        let items = json!([
            {"point": 1, "kind": "local", "say": "Fixes not pushed · you", "owner": "you", "act": "Push", "again": press},
            {"point": 4, "kind": "draft", "say": "It is a draft · you", "owner": "you", "act": "Mark it ready on GitHub"}]);
        let line = json!({"state": "not", "left": 2, "checks": false, "items": items});
        let mut card = pr(1, "2026-11-02T09:00:00Z", reviewed(json!([])));
        card["ready"] = json!({"missing": items, "line": line});
        let drawn = band(&status(json!([card]), json!({})));
        let local = fold_row(&drawn["cards"][0], "local");
        assert_eq!(local["title"], "Fixes not pushed", "{local}");
        assert_eq!(local["owner"]["again"], press, "{local}");
        assert_eq!(
            local["owner"]["act"], "Push",
            "the owner cell keeps the act's words for a page that cannot press: {local}"
        );
        let draft = fold_row(&drawn["cards"][0], "draft");
        assert_eq!(
            draft["title"], "It is a draft: Mark it ready on GitHub",
            "an act with no press stays in the title: {draft}"
        );
        assert!(draft["owner"]["again"].is_null(), "{draft}");
    }

    #[test]
    fn mark_ready_refuses_a_closed_or_merged_draft_pr() {
        for (gh_state, number) in [("CLOSED", 405u32), ("MERGED", 406u32)] {
            let s = Sandbox::new(PRW);
            s.config(
                r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
                "auto_review": {"on": false}}"#,
            );
            let draft_node = node(number, "me", "ORD-9 Ended draft", json!({"isDraft": true}));
            open_prs(&s, &[(number, draft_node)]);
            check(&s);
            let num_str = number.to_string();
            s.world(
                &json!({"answers": [
                    {"args": ["pr", "view", num_str], "stdout": format!(r#"{{"state":"{gh_state}","isDraft":true}}"#)},
                ]})
                .to_string(),
            );

            let server = Server::start(&s, &[("PRW_NOW", T0)]);
            let ready = server.api(
                "POST",
                "/api/action",
                &json!({"action": "pr-ready", "repo": "orders", "pr": number}),
            );
            let after = server.api("GET", "/api/my-prs", &Value::Null).json();
            server.stop();

            assert_eq!(ready.code, 409, "{gh_state}: {}", ready.body);
            assert_eq!(ready.json()["ok"], false, "{gh_state}: {}", ready.body);
            assert_eq!(
                after["band"]["cards"][0]["draft"], true,
                "{gh_state}: must not clear draft"
            );
            assert_eq!(
                common::gitworld::kept(&s, &format!("orders#{number}"))["state"],
                "draft",
                "{gh_state}: must not move out of Draft"
            );
            assert!(
                !s.gh_calls()
                    .iter()
                    .any(|c| c.first().map(String::as_str) == Some("pr")
                        && c.get(1).map(String::as_str) == Some("ready")),
                "{gh_state}: must not run gh pr ready"
            );
        }
    }

    #[test]
    fn a_fold_press_is_kept_and_answers_the_band() {
        let s = watching(&[]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let empty = server.page("/my-prs");
        assert_eq!(empty.code, 200, "{}", empty.body);
        assert!(
            empty.body.contains(r#"<div class="band mine">"#),
            "{}",
            empty.body
        );
        assert!(
            empty
                .body
                .contains("No open PRs of yours in the watched repos"),
            "{}",
            empty.body
        );
        server.stop();

        open_prs(&s, &[(401, node(401, "me", "Mine", json!({})))]);
        check(&s);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let (folded, open) = (
            r#"class="card minecard s-grey" id="mine-orders-401" data-key="orders#401""#,
            r#"class="card minecard s-grey open" id="mine-orders-401" data-key="orders#401""#,
        );
        let cards = |html: &str| html.matches("card minecard").count();
        let first = server.page("/my-prs").body;
        assert!(first.contains(folded), "{first}");
        assert!(!first.contains("No open PRs of yours"), "{first}");
        assert!(
            first.contains(r#"aria-label="Open orders #401""#),
            "{first}"
        );
        assert!(
            first.contains(r#"<span class="state grey">Not reviewed yet</span>"#),
            "{first}"
        );
        for press in 1..=2 {
            let pressed = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "1")]);
            assert_eq!(pressed.code, 200, "press {press}: {}", pressed.body);
            assert!(
                pressed.body.contains(open),
                "press {press}: {}",
                pressed.body
            );
            assert_eq!(cards(&pressed.body), 1, "press {press}: {}", pressed.body);
        }
        let later = server.page("/my-prs").body;
        assert!(later.contains(open), "{later}");
        assert!(
            later.contains(r#"aria-label="Fold orders #401""#),
            "{later}"
        );
        assert_eq!(cards(&later), 1, "{later}");
        assert!(!first.contains("mstrip"), "a folded card draws no steps");
        for drawn in [
            r#"<b>Built</b>"#,
            r#"<b>Review</b><span class="mfact">new push</span>"#,
            r#"aria-label="Fix: ahead, after the review""#,
            r#"aria-label="Merge: ahead, after the push""#,
        ] {
            assert!(later.contains(drawn), "{drawn} in {later}");
        }
        let shut = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "0")]);
        assert!(shut.body.contains(folded), "{}", shut.body);

        // a press is kept as open or closed only; an old row with a word reads as its open
        let memory = |value: Option<&str>| -> String {
            let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
            let key = "fold.mine.orders#401";
            if let Some(value) = value {
                db.execute("UPDATE memory SET value = ?1 WHERE key = ?2", [value, key])
                    .unwrap();
            }
            db.query_row("SELECT value FROM memory WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(memory(None), "false");
        let old = r#"{"kind":"clean Nothing found","open":true}"#;
        memory(Some(old));
        let read = server.page("/my-prs").body;
        assert!(read.contains(open), "an old row reads as its open: {read}");
        assert_eq!(memory(None), old, "nothing forgotten");
        memory(Some("false"));

        let unknown = server.form("/my-prs/fold", &[("key", "orders#999"), ("open", "1")]);
        assert_eq!(unknown.code, 404, "{}", unknown.body);
        let bad = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "yes")]);
        assert_eq!(bad.code, 400, "{}", bad.body);
        assert!(
            server.page("/my-prs").body.contains(folded),
            "a refused press keeps nothing"
        );
        server.stop();
    }

    #[test]
    fn an_opened_card_carries_its_fold_and_a_folded_one_none() {
        let line = json!({"state": "not", "left": 2, "checks": false, "items": [
            {"point": 1, "kind": "findings", "say": "1 finding · you", "owner": "you", "n": 1},
            {"point": 7, "kind": "calls", "say": "Waits for your call · you", "owner": "you"}]});
        let found = json!([{"id": "f1", "severity": "major", "problem": "A fault.", "file": "a.rs", "line": 3},
            {"id": "f2", "severity": "minor", "problem": "A choice.", "file": "b.rs", "line": 9}]);
        let mut open = pr(1, "2026-11-02T09:00:00Z", reviewed(found));
        open["settle"] = json!({"findings": {"f2": {"kind": "call"}}});
        open["calls"] = json!([{"key": "call:f2"}]);
        open["ready"] = json!({"missing": line["items"], "line": line});
        let mut clean = pr(2, "2026-11-02T08:00:00Z", reviewed(json!([])));
        clean["ready"] = json!({"missing": [], "line": {"state": "ready", "left": 0, "items": []}});
        let drawn = band(&status(json!([open.clone(), clean]), json!({})));
        let cards = drawn["cards"].as_array().unwrap();
        let fold = &cards[0]["fold"];
        let rows = fold["rows"].as_array().unwrap();
        let by_id = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap();
        assert_eq!(cards[0]["open"], true);
        assert_eq!(fold["open"], true, "the fold starts open");
        assert_eq!(by_id("f1")["open"], false, "a row starts folded");
        assert_eq!(by_id("f2")["open"], true, "a call starts open");
        assert_eq!(cards[1]["open"], false);
        assert_eq!(cards[1]["fold"], json!(null), "a folded card draws none");

        let kept = |key: &str| match key {
            "orders#1 ready" => Some(json!(false)),
            "orders#1 row f1" => Some(json!(true)),
            "orders#1 row f2" => Some(json!(false)),
            _ => None,
        };
        let drawn = MineBand::band(&status(json!([open]), json!({})), &kept, now());
        let fold = &drawn["cards"][0]["fold"];
        let open: Vec<&Value> = fold["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| &row["open"])
            .collect();
        assert_eq!(
            (&fold["open"], open),
            (&json!(false), vec![&json!(true), &json!(false)])
        );
    }

    #[test]
    fn a_session_call_row_opens_on_its_reason() {
        let why = "The failure is outside the repo.";
        let point = json!({"point": 7, "kind": "sessioncall", "say": "The check session could not fix test",
            "owner": "you", "words": why});
        let line = json!({"state": "not", "left": 1, "checks": false, "items": [point.clone()]});
        let mut open = pr(1, "2026-11-02T09:00:00Z", reviewed(json!([])));
        open["calls"] = json!([{"key": "call:sessioncall"}]);
        open["ready"] = json!({"missing": [point], "line": line});
        let drawn = band(&status(json!([open]), json!({})));
        let rows = drawn["cards"][0]["fold"]["rows"].as_array().unwrap();
        let row = rows
            .iter()
            .find(|row| row["kind"] == "sessioncall")
            .expect("its row");
        assert_eq!(row["body"], true);
        assert_eq!(row["open"], true);
        assert_eq!(row["opens"]["text"], why);
    }

    #[test]
    fn a_press_on_a_fold_part_is_kept() {
        let s = watching(&[(401, node(401, "me", "Mine", json!({})))]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let press = |fields: &[(&str, &str)]| server.form("/my-prs/fold", fields);
        let opened = press(&[("key", "orders#401"), ("open", "1")]);
        assert_eq!(opened.code, 200, "{}", opened.body);
        let (open, shut) = (
            r#"<details class="rfold" data-mine-part="ready" open>"#,
            r#"<details class="rfold" data-mine-part="ready">"#,
        );
        assert!(
            opened.body.contains(open),
            "the fold starts open: {}",
            opened.body
        );

        let part = [("key", "orders#401"), ("open", "0"), ("part", "ready")];
        for press_no in 1..=2 {
            let pressed = press(&part);
            assert_eq!(pressed.code, 200, "press {press_no}: {}", pressed.body);
            assert!(
                pressed.body.contains(shut),
                "press {press_no}: {}",
                pressed.body
            );
        }
        assert!(
            server.page("/my-prs").body.contains(shut),
            "kept through a read"
        );

        let rows: Vec<&str> = opened.body.split(r#"data-moitem=""#).skip(1).collect();
        assert!(!rows.is_empty(), "a row to press: {}", opened.body);
        let id = rows[0]
            .split('"')
            .next()
            .unwrap()
            .trim_start_matches("orders#401 ");
        let part = format!("row {id}");
        let row = [
            ("key", "orders#401"),
            ("open", "1"),
            ("part", part.as_str()),
        ];
        let pressed = press(&row);
        assert_eq!(pressed.code, 200, "{}", pressed.body);
        let body = pressed.body.split(r#"data-mobody-id=""#).nth(1).unwrap();
        assert!(
            !body.split('>').next().unwrap().contains("hidden"),
            "the row opens: {body}"
        );

        let unknown = press(&[("key", "orders#999"), ("open", "1"), ("part", "ready")]);
        assert_eq!(unknown.code, 404, "{}", unknown.body);
        let bad = press(&[("key", "orders#401"), ("open", "yes"), ("part", "ready")]);
        assert_eq!(bad.code, 400, "{}", bad.body);
        server.stop();
    }

    /// The templates of the fold (`mine_fold.html`, which imports `mine_body.html`) in a strict environment.
    fn fold_env(read: &dyn Fn(&str) -> String) -> minijinja::Environment<'static> {
        let mut env = minijinja::Environment::new();
        env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
        for name in [
            "mine_fold.html",
            "mine_body.html",
            "mine_rows.html",
            "mine_review.html",
        ] {
            env.add_template_owned(name, read(&format!("templates/{name}")))
                .unwrap();
        }
        env
    }

    fn page_file(file: &str) -> String {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../features/pages");
        std::fs::read_to_string(format!("{dir}/{file}")).unwrap()
    }

    /// The fold template written out for a card of `key`, with what its finding and comment rows open to, on the
    /// Mac itself or not.
    fn fold_html(pr: Value, local: bool) -> String {
        let fold = prw_cards::minefold::MineFold::json(&pr, now());
        let fold = prw_cards::minefold::kept(&fold, "orders#12", &|_| None);
        let fold = prw_cards::mineopens::opened(fold, &pr, &json!({}), now(), &|_| None);
        let env = fold_env(&page_file);
        let card = json!({"key": "orders#12", "fold": fold});
        let template = env.get_template("mine_fold.html").unwrap();
        template
            .render(json!({"card": card, "local": local}))
            .unwrap()
    }

    #[test]
    fn the_ui_kits_fold_states_are_the_template_with_a_fold_as_prw_says_it() {
        let part: Value = serde_json::from_str(&page_file("ui-kit/mine_fold.json")).unwrap();
        let env = fold_env(&page_file);
        let states = part["states"].as_object().unwrap();
        assert!(states.len() >= 4, "{part}");
        for (state, fixture) in states {
            let template = env.get_template("mine_fold.html").unwrap();
            let html = template
                .render(fixture)
                .unwrap_or_else(|why| panic!("{state}: {why}"));
            assert!(html.contains("rfold"), "{state}: {html}");
        }
    }

    #[test]
    fn the_ui_kits_review_states_draw() {
        let part: Value = serde_json::from_str(&page_file("ui-kit/mine_review.json")).unwrap();
        let env = fold_env(&page_file);
        let states = part["states"].as_object().unwrap();
        assert!(states.len() >= 4, "{part}");
        for (state, fixture) in states {
            let template = env.get_template("mine_review.html").unwrap();
            let html = template
                .render(fixture)
                .unwrap_or_else(|why| panic!("{state}: {why}"));
            assert!(html.contains(r#"class="mreview""#), "{state}: {html}");
        }
    }

    /// The Review row template written out for a card of `key` at `NOW`, on the Mac itself or not.
    fn review_html(pr: &Value, local: bool, kept: &dyn Fn(&str) -> Option<Value>) -> String {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let review = prw_cards::minereview::MineReview::json(pr, &json!({}), now(), kept);
        let env = fold_env(&page_file);
        let card = json!({"key": "orders#12", "review": review});
        let template = env.get_template("mine_review.html").unwrap();
        template
            .render(json!({"card": card, "local": local}))
            .unwrap()
    }

    #[test]
    fn the_review_row_is_drawn_closed_with_what_it_did_and_open_as_kept() {
        let steps = json!([{"state": "done", "actions": 3}, {"state": "done", "actions": 2}]);
        let session = json!({"phase": "done", "reviewed": {"steps": steps, "startedAt": "2026-11-02T09:00:00Z",
            "endedAt": "2026-11-02T09:06:00Z"}});
        let past = json!({"at": "2026-11-02T08:00:00Z", "why": "its folder is gone"});
        let mut pr = pr(12, "2026-11-02T09:00:00Z", reviewed(json!([{"id": "f1"}])));
        pr["review"]["summary"] = json!("One finding is open.");
        pr["review"]["acs"] = json!([{"ac": "1", "says": "Retries.", "verdict": "met"}]);
        pr["background"] = session;
        let closed = review_html(&pr, true, &|_| None);
        for part in [
            r#"<div class="mreview"><div class="mrrow"><span class="mrhead">Review</span><button class="mrtoggle" data-mrfold="orders#12" aria-expanded="false"><span class="mrac">AC 1 of 1 met</span>"#,
            r#"data-csdid="orders#12" title="Every step and what it did, in a panel">What it did ›</button></div><div class="mrbody" hidden>"#,
            r#"<div class="fhead">One finding is open.</div>"#,
            r#"<div class="acrow ac-met"><span class="acn">1</span>"#,
            r#"<div class="csdone"><span class="csok">✓</span><span class="csline">Reviewed in 6 min · 2 steps · 5 actions"#,
        ] {
            assert!(closed.contains(part), "{part} in {closed}");
        }
        let kept = |key: &str| (key == "orders#12 review").then_some(json!(true));
        let open = review_html(&pr, true, &kept);
        assert!(
            open.contains(r#"aria-expanded="true""#)
                && open.contains(r#"<div class="mrbody"><div"#),
            "{open}"
        );

        pr["background"] = json!(null);
        pr["past"] = past;
        let (mac, phone) = (
            review_html(&pr, true, &|_| None),
            review_html(&pr, false, &|_| None),
        );
        assert!(
            mac.contains("Nothing to reopen: its folder is gone"),
            "{mac}"
        );
        assert!(!phone.contains("Nothing to reopen"), "{phone}");
    }

    #[test]
    fn the_band_draws_an_opened_cards_review_row_after_its_fold() {
        let mut open = pr(1, "2026-11-02T09:00:00Z", reviewed(json!([{"id": "f1"}])));
        open["review"]["summary"] = json!("One finding is open.");
        let clean = pr(2, "2026-11-02T08:00:00Z", reviewed(json!([])));
        let drawn = band(&status(json!([open, clean]), json!({})));
        assert_eq!(
            drawn["cards"][0]["review"]["summary"],
            "One finding is open."
        );
        assert_eq!(
            drawn["cards"][1]["review"],
            Value::Null,
            "a folded card draws none"
        );
        let mut env = minijinja::Environment::new();
        env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
        for name in [
            "my_prs.html",
            "mine_steps.html",
            "mine_fold.html",
            "mine_review.html",
            "mine_rows.html",
            "mine_body.html",
        ] {
            env.add_template_owned(name, page_file(&format!("templates/{name}")))
                .unwrap();
        }
        let template = env.get_template("my_prs.html").unwrap();
        let html = template
            .render(json!({"band": drawn, "local": true}))
            .unwrap();
        let (fold, review) = (
            html.find(r#"class="rfold"#),
            html.find(r#"<div class="mreview">"#),
        );
        assert!(
            fold.is_some() && review.is_some() && fold < review,
            "the Review row follows the fold: {html}"
        );
        assert_eq!(
            html.matches(r#"class="mreview""#).count(),
            1,
            "only the opened card has one"
        );
    }

    #[test]
    fn a_running_review_has_no_toggle_and_a_place_for_its_steps() {
        let running = json!({"phase": "reviewing", "model": "Opus"});
        let mut pr = pr(12, "2026-11-02T09:00:00Z", reviewed(json!([])));
        pr["background"] = running;
        let html = review_html(&pr, true, &|_| None);
        assert!(
            html.starts_with(r#"<div class="mreview"><div class="mrrow"><span class="mrhead">Review</span></div><div data-mine-steps></div>"#),
            "{html}"
        );
        assert!(
            !html.contains("mrtoggle") && html.contains(r#"<span class="meta" title="#),
            "{html}"
        );
    }

    #[test]
    fn the_settled_fold_is_drawn_with_its_rows_and_what_they_open_to() {
        let mut pr = pr(
            12,
            "2026-11-02T09:00:00Z",
            reviewed(json!([{"id": "f1", "mark": "done", "problem": "It looped.",
            "file": "src/a.rs", "line": 4}])),
        );
        pr["handed"] = json!([{"id": "h1", "what": "Name it.", "by": "API-10", "at": "2026-11-02T09:00:00Z",
            "done": {"did": "renamed it", "pushed": true}}]);
        let html = review_html(&pr, true, &|_| None);
        for part in [
            r#"<details class="mofold mosettled" data-mine-part="settled"><summary>Settled<span class="mocount"> · 2</span></summary>"#,
            r#"<div class="mosec">Finding</div><div class="moitem settled" data-moitem="orders#12 f1" data-mine-part="settled f1">"#,
            r#"<span class="momk ok" aria-hidden="true"></span>"#,
            r#"<span class="mostate">done</span>"#,
            r#"<div class="finding fsettled marked fixed" id="finding-orders-12-f1">"#,
            r#"<div class="fhow">Marked done</div>"#,
            r#"<div class="mosec">Change handed to the session</div>"#,
            "handed by API-10, 09:00 · done: renamed it · pushed</div>",
        ] {
            assert!(html.contains(part), "{part} in {html}");
        }
    }

    /// The class each kind of body draws first.
    const DRAWN: [(&str, &str); 8] = [
        ("finding", r#"class="finding""#),
        ("comment", r#"class="finding"#),
        ("check", r#"class="cifail"#),
        ("change", r#"class="meta">handed by"#),
        ("conflict", r#"class="behind"#),
        ("behind", r#"class="behind"#),
        ("wait", r#"class="wmline""#),
        ("merge", r#"class="mergeline ml-held""#),
    ];

    #[test]
    fn the_ui_kits_body_states_draw() {
        let part: Value = serde_json::from_str(&page_file("ui-kit/mine_body.json")).unwrap();
        let env = fold_env(&page_file);
        let states = part["states"].as_object().unwrap();
        assert!(states.len() >= 4, "{part}");
        for (state, fixture) in states {
            let template = env.get_template("mine_body.html").unwrap();
            let html = template
                .render(fixture)
                .unwrap_or_else(|why| panic!("{state}: {why}"));
            let kind = fixture["opened"]["kind"].as_str().unwrap();
            let (_, drawn) = DRAWN
                .iter()
                .find(|(of, _)| *of == kind)
                .unwrap_or_else(|| panic!("{state}: no class known for a {kind} row"));
            assert!(html.contains(drawn), "{state} draws no {drawn}: {html}");
        }
    }

    /// An entry whose finding f1 is told to API-12 who is stuck on it, and whose comment c1 is a teammate's.
    fn stuck_on_a_finding() -> Value {
        let line = json!({"state": "not", "left": 2, "items": [
            {"point": 1, "kind": "findings", "say": "1 finding · API-12", "owner": "API-12"},
            {"point": 2, "kind": "comments", "say": "1 comment · you", "owner": "you"}]});
        let mut stuck = pr(
            12,
            "2026-11-02T09:00:00Z",
            reviewed(json!([{"id": "f1", "severity": "major",
            "problem": "The retry never stops.", "file": "src/retry.rs", "line": 9, "fix": "stop at 3"}])),
        );
        stuck["review"]["head"] = json!("abc1234");
        stuck["url"] = json!("https://github.example/12");
        stuck["fromReviewers"] = json!({"threads": [{"id": "PRRT_1", "label": "c1", "by": "lena",
            "comments": [{"by": "lena", "at": "2026-11-02T09:30:00Z", "text": "Why not reuse it?"}]}]});
        stuck["thread"] = json!({"tell": {"state": "started", "name": "API-12-orders", "session": "s1",
            "menu": [{"session": "s2"}]},
            "owners": {"f1": {"kind": "stuck", "who": "API-12-orders", "since": "2026-11-02T08:30:00Z", "acts": "stuck",
                "ids": ["f1"]}}});
        stuck["ready"] = json!({"missing": line["items"], "line": line});
        stuck
    }

    #[test]
    fn send_and_the_owners_moves_show_only_on_the_mac() {
        let stuck = stuck_on_a_finding();
        let (mac, phone) = (fold_html(stuck.clone(), true), fold_html(stuck, false));
        for (what, mark) in [
            (
                "Send to my session",
                r#"data-thread-send="orders#12" data-id="f1""#,
            ),
            ("the owner's window", r#"data-owner-do="term""#),
            ("where to switch", "switch the session above"),
        ] {
            assert!(mac.contains(mark), "{what} on the Mac's page: {mac}");
            assert!(!phone.contains(mark), "{what} on the phone's: {phone}");
        }
        for both in [
            r#"class="finding" id="finding-orders-12-f1""#,
            r#"class="finding" id="team-orders-12-PRRT_1""#,
            r#"data-mine-part="fix abc1234 f1""#,
            r#"data-teammark="orders#12""#,
            "Why not reuse it?",
        ] {
            assert!(
                phone.contains(both),
                "the phone's page holds {both}: {phone}"
            );
        }
    }

    #[test]
    fn a_fix_session_is_started_only_from_the_mac_itself() {
        let line = json!({"state": "not", "left": 1, "items": [
            {"point": 7, "kind": "calls", "say": "Fix sessions ended, 1 comment still open · you", "owner": "you"}]});
        let thread = json!({"id": "PRRT_1", "label": "c1", "by": "lena", "comments": [{"text": "Why not reuse it?"}]});
        let mut stuck = pr(12, "2026-11-02T09:00:00Z", reviewed(json!([])));
        stuck["state"] = json!("your_call");
        stuck["fromReviewers"] = json!({"threads": [thread]});
        stuck["thread"] = json!({"tell": {"state": "none"}});
        stuck["ready"] = json!({"missing": line["items"], "line": line});
        let start = r#"data-owner-do="start" data-owner="orders#12""#;
        let (mac, phone) = (
            fold_html(stuck.clone(), true),
            fold_html(stuck.clone(), false),
        );
        assert!(mac.contains(start), "the Mac's page: {mac}");
        assert!(!phone.contains(start), "the phone's: {phone}");
        stuck["thread"]["tell"]["holds"] = json!("API-3");
        assert!(fold_html(stuck, true).contains("<span>API-3 holds it</span>"));
    }

    #[test]
    fn a_press_only_the_mac_can_make_is_still_said_in_words_on_the_phone() {
        let press = json!({"do": "pr-ready", "words": "Mark it ready on GitHub", "tip": "PR Watch marks it ready"});
        let line = json!({"state": "not", "left": 1, "items": [
            {"point": 4, "kind": "draft", "say": "It is a draft · you", "owner": "you",
             "act": "Mark it ready on GitHub", "again": press}]});
        let mut draft = pr(12, "2026-11-02T09:00:00Z", reviewed(json!([])));
        draft["ready"] = json!({"missing": line["items"], "line": line});
        let button = r#"data-owner-do="again" data-again="pr-ready""#;
        let words = "<span>Mark it ready on GitHub</span>";
        let (mac, phone) = (
            fold_html(draft.clone(), true),
            fold_html(draft.clone(), false),
        );
        assert!(mac.contains(button), "the Mac's page: {mac}");
        assert!(!mac.contains(words), "the Mac says it once: {mac}");
        assert!(!phone.contains(button), "the phone cannot press: {phone}");
        assert!(phone.contains(words), "the phone says what to do: {phone}");
    }

    /// The page keeps nothing of what `prw` now says. mineopen.js no longer points at the page's `mineOpen()`, which is
    /// gone, and scrollhold.js saves only the scroll and the folds through a reload, with no `kept()` for a part's own.
    #[test]
    fn the_page_keeps_no_card_fold_of_its_own() {
        let dashboard = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
        let read = |name: &str| std::fs::read_to_string(dashboard.join(name)).unwrap();
        let page = read("index.html");
        for gone in ["mineOpen", "mineFold", "foldKind", "scrollHold.kept"] {
            assert!(!page.contains(gone), "index.html still names {gone}");
        }
        assert!(
            !read("ui/mineopen/mineopen.js").contains("mineOpen"),
            "mineopen.js names the page's mineOpen(), which is gone"
        );
        let hold = read("ui/scrollhold/scrollhold.js");
        assert!(
            hold.contains("return {keep, moved, reloadWhenStill, restore, settings};"),
            "scrollHold gives no kept()"
        );
        assert!(
            hold.contains(
                "{at: Date.now(), y: scrollY, anchor: seen()[0] || null, open: openFolds()}"
            ),
            "the saved view is the scroll and the folds, nothing a part hands in"
        );
    }
}
