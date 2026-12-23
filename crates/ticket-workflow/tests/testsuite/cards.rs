mod cards_calls {
    use crate::common;
    use crate::common::fixworld::{
        at, found, mine_github_of, mine_github_with, my_card, thread, told, told_on, B,
    };

    use common::gitworld::kept;
    use common::server::Server;
    use serde_json::{json, Value};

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
        let w = told_on(|w| mine_github_with(w, &[thread("PRRT_me", "me", "rename it")]));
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
        let w = told_on(|w| mine_github_with(w, &[thread("PRRT_me", "me", "rename it")]));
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
        let w = told_on(|w| mine_github_with(w, &[thread("PRRT_me", "me", "rename it")]));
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

    fn sends(w: &common::World) -> Value {
        let server = Server::start(&w.s, &[("PRW_NOW", B)]);
        let raw = server.api("GET", "/api/my-prs", &Value::Null).json();
        server.stop();
        let card = &raw["band"]["cards"][0];
        let rows = card["fold"]["rows"].as_array().cloned().unwrap_or_default();
        let each: serde_json::Map<String, Value> = rows
            .iter()
            .filter(|row| row["kind"] == "finding")
            .map(|row| {
                let id = row["id"].as_str().unwrap().to_string();
                (id, row["opens"]["send"].clone())
            })
            .collect();
        json!({"send": each, "sendAll": card["sendAll"]})
    }

    #[test]
    fn only_a_finding_your_session_was_not_told_of_offers_send() {
        let w = told_on(|w| {
            let review = json!({"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "a000167"}});
            let comment = thread("t-1", "ann", "why?");
            let fields =
                json!({"reviews": {"nodes": [review]}, "reviewThreads": {"nodes": [comment]}});
            mine_github_of(w, &fields);
        });
        assert_eq!(sends(&w), json!({"send": {"f1": false}, "sendAll": false}));
        found(&w, "f2", B);
        assert_eq!(
            sends(&w),
            json!({"send": {"f1": false, "f2": true}, "sendAll": true})
        );
    }

    #[test]
    fn send_on_f2_leaves_f1_without_send() {
        let w = told_on(|w| {
            let review = json!({"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "a000167"}});
            let comment = thread("t-1", "ann", "why?");
            let fields =
                json!({"reviews": {"nodes": [review]}, "reviewThreads": {"nodes": [comment]}});
            mine_github_of(w, &fields);
        });
        found(&w, "f2", B);
        let server = Server::start(&w.s, &[("PRW_NOW", B)]);
        let sent = server
            .press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::Send {
                    pr: Server::pr("orders", 167),
                    ids: vec!["f2"],
                },
            ))
            .json();
        server.stop();
        assert_eq!(sent["ok"], true, "{sent}");
        assert_eq!(
            sends(&w),
            json!({"send": {"f1": false, "f2": false}, "sendAll": false})
        );
    }

    #[test]
    fn a_your_call_card_lists_the_open_handed_change_and_marking_it_done_moves_the_card() {
        let w = told_on(|w| mine_github_with(w, &[thread("PRRT_me", "me", "rename it")]));
        finding_to(&w, "f1", "mark_done");
        assert_eq!(
            at(&w, B, &["change", "orders", "167", "use the new name"]).code,
            0
        );
        let moved = [
            "state",
            "move",
            "pr",
            "orders#167",
            "your_call",
            "--by",
            "app",
        ];
        let run = at(&w, B, &moved);
        assert_eq!(run.code, 0, "{}", run.err);
        let fold = my_card(&w, B)["mineFold"].clone();
        let rows = fold["rows"].as_array().cloned().unwrap_or_default();
        let change = rows
            .iter()
            .find(|row| row["id"] == "h1")
            .unwrap_or_else(|| panic!("no h1 row: {fold}"));
        assert_eq!(change["owner"]["kind"], "you", "{change}");
        assert!(
            !rows.iter().any(|row| row["title"] == "Waits for your call"),
            "the change is the call: {fold}"
        );
        assert!(
            rows.iter().any(|row| row["opens"]["markDone"] == true),
            "{fold}"
        );

        let server = Server::start(&w.s, &[("PRW_NOW", B)]);
        let said = server
            .press_button(prw_action::action::Button::Review(
                prw_action::action::ReviewButton::MarkFinding {
                    pr: Server::pr("orders", 167),
                    id: "h1",
                    mark: "done",
                    why: "",
                },
            ))
            .json();
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        let card = my_card(&w, B);
        assert_ne!(card["state"], "your_call", "{card}");
        assert_eq!(card["handed"][0]["done"]["pushed"], false, "{card}");
        let fold = card["mineFold"].clone();
        let rows = fold["rows"].as_array().cloned().unwrap_or_default();
        assert!(!rows.iter().any(|row| row["id"] == "h1"), "{fold}");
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

    fn pr(number: u32, contexts: &Value) -> (u32, Value) {
        let rollup = json!({"totalCount": 1, "nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": contexts}}}}]});
        (
            number,
            node(number, "me", "T", &json!({ "commits": rollup })),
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
                pr(401, &json!([])),
                pr(402, &json!([stale])),
                pr(403, &json!([run("test", "COMPLETED", "SUCCESS", true)])),
                pr(404, &json!([run("test", "COMPLETED", "FAILURE", true)])),
                pr(405, &json!([run("test", "IN_PROGRESS", "", true)])),
                pr(406, &json!([run("lint", "COMPLETED", "SUCCESS", false)])),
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
            &[
                pr(409, &json!([test.clone(), scan])),
                pr(410, &json!([test])),
            ],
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
        assert_eq!(card["state"], plain["state"]);
        assert_eq!(card["owner"], plain["owner"]);
    }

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
                pr(407, &json!([red_stale_main("Stale main")])),
                pr(408, &json!([red_stale_main("STALE main"), test])),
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
    use crate::common;

    use common::ghworld::{base_tip, compared, node, open_prs_with};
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
        card_with(bodies, &json!({}))
    }

    fn world_with(bodies: &[&str], extra: &Value) -> World {
        let w = World::new(CONFIG);
        let threads: Vec<Value> = bodies
            .iter()
            .enumerate()
            .map(|(n, body)| thread(&format!("t-{n}"), body))
            .collect();
        let mut fields = json!({"headRefOid": "a000167", "reviewThreads": {"nodes": threads}});
        for (name, value) in extra.as_object().expect("extra") {
            fields[name] = value.clone();
        }
        open_prs_with(
            &w.s,
            &[(167, node(167, "me", TITLE, &fields))],
            vec![
                base_tip("aaaa1111234"),
                compared("aaaa1111234", "a000167", 0),
            ],
        );
        let run = w.run(&[], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        w
    }

    fn card_with(bodies: &[&str], extra: &Value) -> Value {
        let w = world_with(bodies, extra);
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
        let w = world_with(&[], &json!({}));
        w.s.config(
            r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}], "auto_review": {"mine": {"on": true}}}"#,
        );
        let server = Server::start(&w.s, &[]);
        let shown = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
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
        json!({"author": {"login": by}, "state": state, "commit": {"oid": "a000167"},
        "url": "https://github.com/acme/orders/pull/167#pullrequestreview-1"})
    }

    fn failing(name: &str) -> Value {
        json!({"__typename": "CheckRun", "name": name, "status": "COMPLETED", "conclusion": "FAILURE",
        "completedAt": "2026-11-02T08:00:00Z", "isRequired": true})
    }

    #[test]
    fn the_line_counts_each_open_comment_and_each_failing_check_and_says_not_ready() {
        let shown = card(&["a", "b", "c", "d"]);
        assert_eq!(line(&shown), ("not".to_string(), 5));
        let mine = review("me", "COMMENTED");
        let rollup = json!({"totalCount": 2, "nodes": [{"commit": {"statusCheckRollup": {"contexts":
        {"nodes": [failing("build"), failing("lint")]}}}}]});
        let shown = card_with(
            &[],
            &json!({"reviews": {"nodes": [mine]}, "commits": rollup}),
        );
        assert_eq!(line(&shown), ("not".to_string(), 3));
    }

    #[test]
    fn only_a_teammates_approval_left_says_review_and_nothing_left_says_ready() {
        let mine = review("me", "COMMENTED");
        let shown = card_with(&[], &json!({"reviews": {"nodes": [mine.clone()]}}));
        assert_eq!(line(&shown), ("review".to_string(), 1), "{shown:#}");
        let approved = review("lena", "APPROVED");
        let shown = card_with(
            &[],
            &json!({"reviews": {"nodes": [mine, approved]}, "reviewDecision": "APPROVED"}),
        );
        assert_eq!(line(&shown), ("ready".to_string(), 0), "{shown:#}");
    }
}

mod cards_mine_state {
    use crate::common;

    use common::fixworld::{at, my_card, told, LATE, STUCK};
    use common::ghworld::{node, open_prs};
    use common::server::Server;
    use common::shape::reads;
    use common::ticketworld::T0;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    #[test]
    fn the_status_carries_the_state_on_each_card() {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": false}}"#,
    );
        open_prs(&s, &[(401, node(401, "me", "Mine", &json!({})))]);
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let status = server.api("GET", "/api/status", &json!({})).json();
        reads(&status, "status");
        assert_eq!(
            status["myPrs"][0]["mineState"],
            json!({"kind": "unreviewed", "word": "Not reviewed yet", "icon": null, "colour": "grey", "rank": 4,
            "needs": false, "when": "#401", "mark": null, "line": null, "title": ""}),
            "{status:#}"
        );
        server.stop();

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

mod cards_pills {
    use crate::common;

    use common::ghworld::{base_tip, compared, node, open_prs, open_prs_with};
    use common::server::Server;
    use common::ticketworld::T0;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
    "auto_review": {"on": false}}"#;

    fn rollup(contexts: &Value) -> Value {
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
        "commit": {"oid": "a000301"}})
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
                    &json!({"commits": rollup(&json!([red])), "reviews": reviews}),
                ),
            ),
            (
                302,
                node(
                    302,
                    "me",
                    "Green",
                    &json!({"commits": rollup(&json!([green]))}),
                ),
            ),
            (
                303,
                node(
                    303,
                    "me",
                    "None",
                    &json!({"commits": {"totalCount": 1, "nodes": [{"commit": {"statusCheckRollup": null}}]}}),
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
        rollup(&json!(contexts))
    }

    #[test]
    fn a_card_has_its_ticket_from_the_description_what_it_lacks_of_main_and_the_checks_it_never_ran(
    ) {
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
                        &json!({"body": "Relates to ORD-77, see there", "mergeStateStatus": "BEHIND"}),
                    ),
                ),
                (
                    302,
                    node(
                        302,
                        "me",
                        "Blocked",
                        &json!({"mergeStateStatus": "BLOCKED", "commits": ran(&["build"])}),
                    ),
                ),
                (
                    303,
                    node(
                        303,
                        "ann",
                        "Other",
                        &json!({"commits": ran(&["build", "e2e", "Stale main"])}),
                    ),
                ),
            ],
            vec![
                base_tip("aaaa1111234"),
                compared("aaaa1111234", "a000301", 3),
                compared("aaaa1111234", "a000302", 0),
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
            json!({"branch": "main", "main": "aaaa111", "forked": "abcdef1", "behind": 3, "pr": null, "conflicts": false, "onMain": true})
        );
        assert_eq!(blocked["behindMain"], Value::Null);
        assert_eq!(blocked["mergeState"], "BLOCKED");
        assert_eq!(blocked["missingChecks"], json!(["e2e"]));
    }
}

mod cards_ready {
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
                (401, node(401, "me", "Draft", &json!({"isDraft": true}))),
                (
                    402,
                    node(
                        402,
                        "me",
                        "On top",
                        &json!({"baseRefName": "feature/x-401"}),
                    ),
                ),
                (403, node(403, "me", "Marked", &json!({}))),
                (404, node(404, "me", "Free", &json!({}))),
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
        assert_eq!(missing(&status, 404), []);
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
                    &json!({"headRefName": "feature/API-12-marked"}),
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
            "yours": false, "conditions": [], "met": 0, "of": 0,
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
            "yours": false, "conditions": [], "met": 0, "of": 0,
            "ticket": "API-12", "pr": null})
        );
    }

    #[test]
    fn a_wait_on_you_says_your_go_from_the_kept_mark() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        open_prs(&s, &[(403, node(403, "me", "Marked", &json!({})))]);
        let now = [("PRW_NOW", T0)];
        let run = s.prw_with(&now, "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let mark = s.prw_with(&now, "", &["wait", "orders", "403", "you", "ask QA"]);
        assert_eq!(mark.code, 0, "{}{}", mark.out, mark.err);
        let server = Server::start(&s, &now);
        let status = server.api("GET", "/api/status", &json!({})).json();
        server.stop();
        let card = status["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["number"] == 403)
            .unwrap_or_else(|| panic!("no card 403 in {status:#}"));
        assert_eq!(
            card["mineState"]["word"], "Your go",
            "{:#}",
            card["mineState"]
        );
    }

    fn your_call_card(starts: Option<u32>) -> Value {
        use crate::fix::pr_fix::{github, prw, CONFIG as FIX_CONFIG, T0};
        use common::gitworld::{kept, remote};
        let w = common::World::new(FIX_CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, &json!({}));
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
            "--why",
            prw_pr::call::ENDED_FIXES,
        ]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        if let Some(count) = starts {
            let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            db.write(|tx| {
                tx.exec(
                    "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                    prw_store::store::params![format!("note:fixstarts:{job}"), count.to_string()],
                )
            })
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
        assert_eq!(call_says(&card), "2 fix sessions ended");
    }

    #[test]
    fn the_call_row_says_one_fix_session_and_never_a_number_it_cannot_know() {
        assert_eq!(call_says(&your_call_card(Some(1))), "1 fix session ended");
        assert_eq!(call_says(&your_call_card(None)), "Fix sessions ended");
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
                    node(401, "me", "Under", &json!({"commits": green_stale_main()})),
                ),
                (402, node(402, "me", "ORD-5 On top", &on_top)),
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
    use crate::common;

    use common::ghworld::{again, mine, open_prs_with};
    use common::gitworld::BRANCH;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    use common::loopworld::{get, serve};

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    #[test]
    fn my_prs_are_listed_by_their_last_activity_on_github_newest_first() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let mut first = mine(167, ("a000167", BRANCH, "main"), "clean");
        first.1["updatedAt"] = json!("2026-11-02T07:00:00Z");
        let mut second = mine(168, ("a000168", "feature/y-168", "main"), "clean");
        second.1["updatedAt"] = json!("2026-11-02T09:00:00Z");
        open_prs_with(&s, &[first, second], vec![]);
        assert_eq!(
            s.prw_at("2026-11-02T10:00:00Z", &["check", "--once"]).code,
            0
        );
        let server = serve(&s, &[]);
        let status = get(&server, "/api/status");
        let listed: Vec<_> = status["myPrs"]
            .as_array()
            .expect("myPrs")
            .iter()
            .map(|card| (card["number"].as_u64(), card["activeAt"].as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                (Some(168), Some("2026-11-02T09:00:00Z")),
                (Some(167), Some("2026-11-02T07:00:00Z")),
            ],
            "{status}"
        );
    }

    #[test]
    fn the_switches_of_a_pr_are_told_as_lines_and_as_json() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let (number, node) = mine(167, ("a000167", BRANCH, "main"), "clean");
        let view = again(&json!({"state": "OPEN", "author": {"login": "me"}}));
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

    #[test]
    fn the_switches_of_a_repo_that_is_no_repo_name_it() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let shown = s.prw(&["switches", "a b", "167"]);
        assert_eq!(shown.code, 1, "{}", shown.err);
        assert!(shown.err.contains("a b"), "{}", shown.err);
    }
}

mod cards_rounds {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::server::Server;
    use common::World;
    use serde_json::json;

    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn github(w: &World) {
        let prs = [(301, node(301, "ann", "Fix a thing", &json!({})))];
        w.s.world(
        &json!({"answers": [
            common::ghworld::open_list("acme/orders", &[301]),
            answer(&["api", "graphql"], &["name=orders"], &world_for(&prs).to_string()),
            json!({"call": format!("GET {REVIEWS}/9001"), "body": {"state": "CHANGES_REQUESTED"}}),
            common::ghworld::pr_facts("acme/orders", 301, "open", "a000301", "ann", "main", "main"),
            json!({"call": format!("POST {REVIEWS}"), "has": ["event=REQUEST_CHANGES"], "body": {"id": 9001}}),
            json!({"call": format!("PUT {REVIEWS}/9001/dismissals"), "body": {}}),
            json!({"call": format!("PUT {REVIEWS}/9001"), "body": {}}),
            common::ghworld::user("me"),
        ]})
        .to_string(),
    );
    }

    fn review(w: &World, words: &[&str]) {
        let run = w.run(
            &[(
                "PR_WATCH_BACKGROUND",
                session_id(Kind::Review, "", "orders", "301"),
            )],
            "",
            words,
        );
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
                    "a000301",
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
        assert_eq!(one("PRJ-4")["label"], "Not started", "{story}");
    }
}

mod maps_look {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, prompted, CONFIG, T1, T1_5};
    use common::World;
    use serde_json::{json, Value};

    use crate::common::reviewsworld::serve;

    fn the_id() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }

    fn get(server: &common::server::Server, path: &str) -> common::server::Reply {
        server.api("GET", path, &json!({}))
    }

    fn ended_pass() -> World {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        prompted(&w, the_id());
        let stop = w.run(&[], "", &["review-stop", "orders", "201"]);
        assert_eq!(stop.code, 0, "{}", stop.err);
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
        server.stop();
        assert_eq!(map["review"], "orders#201");
        assert_eq!(map["repo"], "orders");
        assert_eq!(map["number"], 201);
        assert_eq!(map["author"], "ann");
        assert_eq!(states(&map, "done"), ["Queued", "Reviewing now"]);
        assert_eq!(map["now"]["state"], "Your turn");
        assert_eq!(map["now"]["part"], "review");
        assert_eq!(map["partial"], false);
    }
}

mod my_prs_band {
    use crate::common;
    use common::chatworld::serve_at;
    use common::ghworld::{node, open_prs};
    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{check as ticket_check, jira_of, sub, world as jira_world, T0};
    use common::PRW;
    use prw_cards::{mineband::MineBand, minestate};
    use prw_types::clock;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const NOW: &str = "2026-11-02T10:00:00Z";

    fn fold_row(card: &Value, kind: &str) -> Value {
        card["fold"]["rows"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["kind"] == kind))
            .cloned()
            .unwrap_or_else(|| panic!("no {kind} row in {}", card["fold"]))
    }

    fn status(
        mut cards: Vec<prw_cards::OwnCard>,
        auto_rebase: bool,
    ) -> (prw_cards::PageHeader, Vec<prw_cards::OwnCard>) {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let mut header = prw_cards::PageHeader::default();
        header.auto_rebase.on = auto_rebase;
        minestate::attach(&header, &mut cards, now());
        (header, cards)
    }

    fn now() -> i64 {
        clock::parse(NOW).unwrap()
    }

    fn pr(
        number: u64,
        active: &str,
        edit: impl FnOnce(&mut prw_cards::OwnCard),
    ) -> prw_cards::OwnCard {
        let mut card = prw_cards::OwnCard {
            repo: "orders".into(),
            number: prw_types::PrNumber::new(number),
            title: format!("PR {number}"),
            lines: 40,
            url: format!("https://github.example/acme/orders/pull/{number}"),
            active_at: (!active.is_empty()).then(|| clock::parse(active)).flatten(),
            ..prw_cards::OwnCard::default()
        };
        edit(&mut card);
        card
    }

    fn set_reviewed(card: &mut prw_cards::OwnCard, findings: &[&str]) {
        card.current = true;
        card.review = Some(prw_cards::OwnReview {
            reviewed_at: Some("2026-11-02T09:22:00Z".into()),
            findings: findings
                .iter()
                .map(|id| prw_cards::ListedFinding {
                    id: (*id).into(),
                    ..prw_cards::ListedFinding::default()
                })
                .collect(),
            ..prw_cards::OwnReview::default()
        });
        let missing = if findings.is_empty() {
            Vec::new()
        } else {
            vec![prw_cards::ReadyPoint {
                point: 1,
                kind: prw_cards::ReadyKind::Findings,
                owner: prw_cards::ReadyOwner::You,
                ..prw_cards::ReadyPoint::default()
            }]
        };
        card.ready = Some(prw_cards::ReadyState {
            missing,
            ..prw_cards::ReadyState::default()
        });
    }

    fn band(answer: &(prw_cards::PageHeader, Vec<prw_cards::OwnCard>)) -> Value {
        serde_json::to_value(MineBand::band(&answer.0, &answer.1, now())).unwrap()
    }

    fn keys(band: &Value) -> Vec<&str> {
        let cards = band["cards"].as_array().unwrap();
        cards
            .iter()
            .map(|card| card["key"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn every_card_carries_its_steps_with_no_open_field() {
        let open = pr(1, "2026-11-02T09:00:00Z", |c| set_reviewed(c, &["f1"]));
        let clean = pr(2, "2026-11-02T08:00:00Z", |c| set_reviewed(c, &[]));
        let drawn = band(&status(vec![open, clean], false));
        let cards = drawn["cards"].as_array().unwrap();
        let names = |card: &Value| -> Vec<String> {
            let steps = card["steps"].as_array().unwrap();
            steps.iter().map(|step| step["name"].to_string()).collect()
        };
        assert!(cards[0].get("open").is_none());
        assert_eq!(
            names(&cards[0]),
            ["\"Review\"", "\"Fix\"", "\"Push\"", "\"Merge\""]
        );
        assert!(cards[1].get("open").is_none());
        assert_eq!(
            names(&cards[1]),
            ["\"Review\"", "\"Fix\"", "\"Push\"", "\"Merge\""]
        );
    }

    #[test]
    fn the_band_puts_calls_first_then_rank_then_newest() {
        let add_call = |c: &mut prw_cards::OwnCard| {
            c.calls.push(prw_cards::CardCall {
                key: "call:f2".into(),
                id: String::new(),
                text: String::new(),
            });
        };
        let prs = vec![
            pr(1, "2026-11-02T09:00:00Z", |c| set_reviewed(c, &[])),
            pr(2, "2026-11-02T08:00:00Z", |c| set_reviewed(c, &["f1"])),
            pr(3, "2026-11-02T07:00:00Z", add_call),
            pr(4, "2026-11-02T09:30:00Z", add_call),
            pr(5, "2026-11-02T09:50:00Z", |c| set_reviewed(c, &["f1"])),
            pr(6, "2026-11-02T09:55:00Z", |c| {
                c.note.queued = Some(prw_answers::reviewnote::QueuedNote {
                    place: Some(1),
                    ..prw_answers::reviewnote::QueuedNote::default()
                });
            }),
        ];
        let drawn = band(&status(prs, false));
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
        let none = band(&status(Vec::new(), true));
        assert_eq!((&none["count"], &none["counts"]), (&json!(0), &json!([])));
    }

    #[test]
    fn a_row_says_its_mark_its_fact_and_its_age() {
        let ready = |kind: prw_cards::ReadyKind| prw_cards::ReadyState {
            line: prw_cards::ReadyLine {
                state: prw_cards::ReadyLineState::Not,
                left: 2,
                checks: true,
                items: vec![prw_cards::ReadyPoint {
                    kind,
                    ..prw_cards::ReadyPoint::default()
                }],
                ..prw_cards::ReadyLine::default()
            },
            missing: Vec::new(),
            ..prw_cards::ReadyState::default()
        };
        let prs = vec![
            pr(1, "2026-11-02T06:59:00Z", |c| {
                set_reviewed(c, &[]);
                c.ready = Some(ready(prw_cards::ReadyKind::Approval));
                c.head = "abc1234def".into();
            }),
            pr(2, "2026-11-02T09:58:00Z", |c| {
                c.note.queued = Some(prw_answers::reviewnote::QueuedNote {
                    place: Some(1),
                    wait: prw_answers::reviewnote::QueuedWaitFlags {
                        pushes: Some(true),
                        ..prw_answers::reviewnote::QueuedWaitFlags::default()
                    },
                    quiet_until: Some("2026-11-02T10:07:00Z".into()),
                    ..prw_answers::reviewnote::QueuedNote::default()
                });
            }),
            pr(3, "2026-11-02T09:00:00Z", |c| {
                c.wait.mark = Some(prw_cards::WaitMarkState {
                    who: "Lena".into(),
                    what: "an answer".into(),
                    link: "https://chat.example/1".into(),
                    ..prw_cards::WaitMarkState::default()
                });
            }),
            pr(4, "2026-11-02T09:00:00Z", |c| {
                c.note.background = Some(prw_answers::reviewnote::BackgroundNote {
                    phase: "reviewing".into(),
                    started_at: "2026-11-02T09:41:00Z".into(),
                    ..prw_answers::reviewnote::BackgroundNote::default()
                });
                c.ready = Some(ready(prw_cards::ReadyKind::Reviewing));
                c.flags.draft = true;
            }),
            pr(5, "2026-11-02T09:00:00Z", |c| {
                set_reviewed(c, &["f1"]);
                c.wait.mark = Some(prw_cards::WaitMarkState {
                    who: "you".into(),
                    yours: true,
                    what: "ask QA".into(),
                    ..prw_cards::WaitMarkState::default()
                });
            }),
            pr(6, "", |c| {
                c.behind_main = Some(prw_cards::BehindMain {
                    branch: "main".into(),
                    ..prw_cards::BehindMain::default()
                });
            }),
        ];
        let answer = status(prs, false);
        let drawn = band(&answer);
        let card = |number: u64| {
            let cards = drawn["cards"].as_array().unwrap();
            let found = cards.iter().find(|card| card["number"] == number);
            found.unwrap().clone()
        };
        let none = json!({"text": "", "link": null, "linkName": null, "ready": null, "left": null, "checks": false,
        "quiet": null, "say": ""});
        let fact = |more: Value| {
            let mut fact = none.clone();
            for (key, value) in more.as_object().unwrap() {
                fact[key] = value.clone();
            }
            fact
        };

        let one = card(1);
        assert_eq!(
            (
                &one["key"],
                &one["id"],
                &one["repo"],
                &one["number"],
                &one["title"],
                &one["url"],
                &one["lines"],
                &one["draft"],
                &one["stale"],
            ),
            (
                &json!("orders#1"),
                &json!("mine-orders-1"),
                &json!("orders"),
                &json!(1),
                &json!("PR 1"),
                &json!("https://github.example/acme/orders/pull/1"),
                &json!(40),
                &json!(false),
                &json!(false),
            ),
        );
        assert!(one.get("head7").is_none(), "{one}");
        assert_eq!(
            (
                &one["colour"],
                &one["word"],
                &one["mark"],
                &one["calls"],
                &one["age"],
                &one["old"],
                &one["fact"],
                &one["autoFix"],
                &one["autoPush"],
                &one["needs"],
            ),
            (
                &json!("green"),
                &json!("Nothing found"),
                &json!("idle"),
                &json!(0),
                &json!("3 h"),
                &json!(true),
                &fact(json!({"ready": "not", "left": 2, "checks": true})),
                &json!(false),
                &json!(false),
                &json!(false),
            ),
            "a card carries how ready it is in its fact"
        );
        assert!(one.get("open").is_none());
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
            fact(json!({"text": "an answer", "link": "https://chat.example/1"})),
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
            (&five["word"], &five["fact"]["text"]),
            (&json!("Your go"), &json!("ask QA")),
        );
        assert!(five.get("open").is_none());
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
                &json!(false),
                &Value::Null
            ),
            "no time known, and nothing to say after its number"
        );
    }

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
    fn a_repo_added_from_the_window_is_in_the_my_prs_answer_at_once() {
        let s = watching(&[(401, node(401, "me", "Mine", &json!({})))]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let before = server.api("GET", "/api/my-prs", &Value::Null).json();
        let added = server.repo_add("acme/ledger");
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
        let s = watching(&[(401, node(401, "me", "ORD-5 Mine", &json!({})))]);
        let plan_dir =
            prw_types::statedir::StateDir::new(s.state()).ticket_work(&"ORD-5".parse().unwrap());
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
        let raw: Value = serde_json::from_str(&reply.body).unwrap();
        assert_eq!(raw["band"]["count"], 1);
        let cards = raw["band"]["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 1);
        let card = &cards[0];
        assert_eq!(card["number"], 401);
        assert_eq!(card["word"], "Not reviewed yet");
        assert!(raw["cover"].is_null());
        assert!(card.get("open").is_none());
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
        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
            "auto_review": {"on": false}}"#,
        );
        let draft_node = node(402, "me", "ORD-6 Draft work", &json!({"isDraft": true}));
        open_prs(&s, &[(402, draft_node)]);
        check(&s);
        s.world(
            &json!({"answers": [
                {"call": "POST graphql", "has": ["markPullRequestReadyForReview"], "body": {}},
                common::ghworld::again(&json!({"id": "PR_402", "state": "OPEN", "isDraft": true})),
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
        let ready = server.press_button(prw_action::action::Button::Fix(
            prw_action::action::FixButton::MarkReady(Server::pr("orders", 402)),
        ));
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
        let calls = s.github_seen();
        assert!(
            calls
                .iter()
                .any(|call| call.contains("markPullRequestReadyForReview")
                    && call.contains(r#""id":"PR_402""#)),
            "expected markPullRequestReadyForReview call, got: {calls:?}"
        );

        let p = Sandbox::new(PRW);
        p.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
            "auto_review": {"on": false}}"#,
        );
        let remote = common::gitworld::remote(&p);
        let pic = common::gitworld::picture(
            &remote.head,
            &json!({"threads": [], "teammate_comments": 0}),
        );
        common::gitworld::send(&p, &[pic]);
        common::gitworld::keep_auto_push(&p, false);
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
        let pushed = server.press_button(prw_action::action::Button::Fix(
            prw_action::action::FixButton::Push(Server::pr("orders", 167)),
        ));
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
        let needs_fix = pr(1, "2026-11-02T09:00:00Z", |c| {
            set_reviewed(c, &["f1"]);
            c.ready = Some(prw_cards::ReadyState {
                missing: vec![prw_cards::ReadyPoint {
                    point: 1,
                    kind: prw_cards::ReadyKind::Findings,
                    say: "1 finding · you".into(),
                    owner: prw_cards::ReadyOwner::You,
                    ..prw_cards::ReadyPoint::default()
                }],
                line: prw_cards::ReadyLine {
                    state: prw_cards::ReadyLineState::Not,
                    left: 1,
                    checks: false,
                    items: vec![prw_cards::ReadyPoint {
                        point: 1,
                        kind: prw_cards::ReadyKind::Findings,
                        ..prw_cards::ReadyPoint::default()
                    }],
                    ..prw_cards::ReadyLine::default()
                },
                ..prw_cards::ReadyState::default()
            });
        });
        let ready = pr(2, "2026-11-02T08:00:00Z", |c| {
            set_reviewed(c, &[]);
            c.ready = Some(prw_cards::ReadyState {
                missing: Vec::new(),
                line: prw_cards::ReadyLine {
                    state: prw_cards::ReadyLineState::Ready,
                    left: 0,
                    checks: false,
                    items: Vec::new(),
                    ..prw_cards::ReadyLine::default()
                },
                ..prw_cards::ReadyState::default()
            });
        });
        let shut = pr(3, "2026-11-02T07:00:00Z", |c| {
            set_reviewed(c, &[]);
            c.wait.mark = Some(prw_cards::WaitMarkState {
                yours: true,
                who: "me".into(),
                what: "run the migration".into(),
                pr: Some("orders#3".into()),
                ..prw_cards::WaitMarkState::default()
            });
        });
        let state = status(vec![needs_fix, ready, shut], false);
        let window_band =
            serde_json::to_value(MineBand::window(&state.0, &state.1, now())).unwrap();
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

        let s = Sandbox::new(PRW);
        s.config(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
            "auto_review": {"on": false}}"#,
        );
        let pic = common::gitworld::picture("a000167", &json!({"private_head": "a000167"}));
        common::gitworld::send(&s, &[pic]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let reply = server.api("GET", "/api/my-prs", &Value::Null);
        server.stop();
        assert_eq!(reply.code, 200, "{}", reply.body);
        let raw: Value = serde_json::from_str(&reply.body).unwrap();
        let cards = raw["band"]["cards"].as_array().unwrap();
        assert_eq!(cards.len(), 1);
        let card = &cards[0];
        assert_eq!(
            card["fact"]["ready"], "not",
            "row fact must stay populated on /api/my-prs even when card body is included: {card}"
        );
        assert!(
            card["fold"].is_object() && card["steps"].as_array().is_some_and(|s| !s.is_empty()),
            "opened detail body must still be populated alongside row fact"
        );
    }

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
            (401, node(401, "me", "Mine", &json!({}))),
            (301, node(301, "lena", "Cancel an order", &json!({}))),
        ]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let reply = server.api("GET", "/api/reviews", &Value::Null);
        server.stop();
        assert_eq!(reply.code, 200, "{}", reply.body);
        let read = reply.json();
        let (names, held) = bands_of(&read, 301);
        assert_eq!(
            names.first().map(String::as_str),
            Some("review_requested"),
            "{read}"
        );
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
    fn queue_answers_the_two_queues() {
        let s = watching(&[(301, node(301, "lena", "Cancel an order", &json!({})))]);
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
        assert_eq!(
            row["move"],
            json!({"up": false, "down": false}),
            "it stands alone: {row}"
        );
        assert_eq!(read["placed"], false, "{read}");
        let workers = &read["queues"][0]["workers"];
        assert_eq!(
            workers["more"]["on"], true,
            "up to the status's most: {workers}"
        );
        assert_eq!(workers["less"]["tip"], "1 at least", "{workers}");
        assert_eq!(
            *read["queues"][1]["rows"].as_array().unwrap(),
            Vec::<Value>::new()
        );
        assert!(read["notes"].is_array(), "{read}");
    }

    #[test]
    fn panel_answers_the_icon_and_its_tiles() {
        let s = watching(&[(301, node(301, "lena", "Cancel an order", &json!({})))]);
        for word in ["review-now", "review-stop"] {
            let run = s.prw_with(&[("PRW_NOW", T0)], "", &[word, "orders", "301"]);
            assert_eq!(run.code, 0, "{}", run.err);
        }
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
        let switch_ids: Vec<&str> = panel["switches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            switch_ids,
            ["auto-review", "notify", "working-hours"],
            "{panel}"
        );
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
        let pic = common::gitworld::picture(
            &remote.head,
            &json!({"threads": [], "teammate_comments": 0}),
        );
        common::gitworld::send(&p, &[pic]);
        common::gitworld::keep_auto_push(&p, false);
        let _folder = common::gitworld::stage(&p, "fix.txt", "held fix\n");
        let staged = p.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(staged.code, 0, "{}", staged.err);
        assert_eq!(common::gitworld::kept(&p, "orders#167")["state"], "staged");

        let tracked = common::gitworld::git(&p, &remote.teammate, &["ls-files"]);
        let first_file = tracked.lines().next().expect("a tracked file");
        std::fs::write(remote.teammate.join(first_file), "dirty uncommitted edit\n").unwrap();

        let server = Server::start(&p, &[("PRW_NOW", T0)]);
        let pushed = server.press_button(prw_action::action::Button::Fix(
            prw_action::action::FixButton::Push(Server::pr("orders", 167)),
        ));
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
        let items = vec![
            prw_cards::ReadyPoint {
                point: 1,
                kind: prw_cards::ReadyKind::Local,
                say: "Fixes not pushed · you".into(),
                owner: prw_cards::ReadyOwner::You,
                act: Some("Push".into()),
                again: prw_cards::ReadyAgain::Press(prw_cards::ReadyPress {
                    word: "pr-push",
                    words: "Push",
                    tip: "PR Watch pushes the staged fixes now",
                }),
                ..prw_cards::ReadyPoint::default()
            },
            prw_cards::ReadyPoint {
                point: 4,
                kind: prw_cards::ReadyKind::Draft,
                say: "It is a draft · you".into(),
                owner: prw_cards::ReadyOwner::You,
                act: Some("Mark it ready on GitHub".into()),
                ..prw_cards::ReadyPoint::default()
            },
        ];
        let card = pr(1, "2026-11-02T09:00:00Z", |c| {
            set_reviewed(c, &[]);
            c.ready = Some(prw_cards::ReadyState {
                missing: items.clone(),
                line: prw_cards::ReadyLine {
                    state: prw_cards::ReadyLineState::Not,
                    left: 2,
                    checks: false,
                    items,
                    ..prw_cards::ReadyLine::default()
                },
                ..prw_cards::ReadyState::default()
            });
        });
        let drawn = band(&status(vec![card], false));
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
            let draft_node = node(number, "me", "ORD-9 Ended draft", &json!({"isDraft": true}));
            open_prs(&s, &[(number, draft_node)]);
            check(&s);
            s.world(
                &json!({"answers": [
                    common::ghworld::again(&json!({"state": gh_state, "isDraft": true, "mergeCommit": null})),
                ]})
                .to_string(),
            );

            let server = Server::start(&s, &[("PRW_NOW", T0)]);
            let ready = server.press_button(prw_action::action::Button::Fix(
                prw_action::action::FixButton::MarkReady(Server::pr("orders", u64::from(number))),
            ));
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
                !s.github_seen()
                    .iter()
                    .any(|c| c.contains("markPullRequestReadyForReview")),
                "{gh_state}: must not mark PR ready"
            );
        }
    }

    #[test]
    fn a_session_call_row_opens_on_its_reason() {
        let why = "The failure is outside the repo.";
        let point = prw_cards::ReadyPoint {
            point: 7,
            kind: prw_cards::ReadyKind::SessionCall,
            say: "The check session could not fix test".into(),
            owner: prw_cards::ReadyOwner::You,
            words: Some(why.into()),
            ..prw_cards::ReadyPoint::default()
        };
        let open = pr(1, "2026-11-02T09:00:00Z", |c| {
            set_reviewed(c, &[]);
            c.calls.push(prw_cards::CardCall {
                key: "call:sessioncall".into(),
                id: String::new(),
                text: String::new(),
            });
            c.ready = Some(prw_cards::ReadyState {
                missing: vec![point.clone()],
                line: prw_cards::ReadyLine {
                    state: prw_cards::ReadyLineState::Not,
                    left: 1,
                    checks: false,
                    items: vec![point],
                    ..prw_cards::ReadyLine::default()
                },
                ..prw_cards::ReadyState::default()
            });
        });
        let drawn = band(&status(vec![open], false));
        let rows = drawn["cards"][0]["fold"]["rows"].as_array().unwrap();
        let row = rows
            .iter()
            .find(|row| row["kind"] == "sessioncall")
            .expect("its row");
        assert_eq!(row["body"], true);
        assert_eq!(row["call"], true);
        assert!(row.get("open").is_none());
        assert_eq!(row["opens"]["text"], why);
    }

    #[test]
    fn serve_answers_hold_no_kept_fold_state_and_fold_posts_are_not_found() {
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
        let none = common::ghworld::answer(
            &["api", "graphql"],
            &["refPrefix"],
            &json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        );
        let optional_check = json!({
            "totalCount": 1,
            "nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [{
                "__typename": "CheckRun",
                "name": "lint",
                "status": "COMPLETED",
                "conclusion": "FAILURE",
                "startedAt": "2026-11-02T08:30:00Z",
                "isRequired": false,
            }]}}}}]
        });
        common::ghworld::open_prs_with(
            &w.s,
            &[
                (
                    167,
                    node(
                        167,
                        "me",
                        "PRJ-2 Do the thing",
                        &json!({"commits": optional_check}),
                    ),
                ),
                (168, node(168, "me", "PRJ-3 Do the thing", &json!({}))),
                (169, node(169, "me", "PRJ-4 Do the thing", &json!({}))),
                (301, node(301, "lena", "Cancel an order", &json!({}))),
            ],
            vec![none],
        );
        ticket_check(&w, T0);

        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        for (key, value) in [
            ("fold.mine.orders#167", "false"),
            ("fold.mine.orders#167 ready", "false"),
            ("fold.mine.orders#167 soft", "true"),
            ("fold.mine.orders#167 plan", "false"),
            ("fold.mine.orders#167 review", "true"),
            ("fold.group.PRJ-1", "false"),
            ("fold.band.me", "false"),
        ] {
            db.write(|tx| {
                tx.exec(
                    "INSERT OR REPLACE INTO memory (key, value, at) VALUES (?1, ?2, 100)",
                    [key, value],
                )
            })
            .unwrap();
        }
        db.write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO serve (name, value) VALUES (?1, ?2)",
                [
                    "note:criteria:orders#167",
                    r#"{"ticket":"PRJ-2","noCriteria":true}"#,
                ],
            )
        })
        .unwrap();
        drop(db);

        let server = serve_at(&w, "no-kept-folds", T0);

        let my_prs = server.api("GET", "/api/my-prs", &Value::Null);
        assert_eq!(my_prs.code, 200, "{}", my_prs.body);
        let my_prs_json = my_prs.json();
        let cards = my_prs_json["band"]["cards"].as_array().unwrap();
        assert_ne!(*cards, Vec::<Value>::new());
        let mut saw_fold = false;
        let mut saw_soft = false;
        for card in cards {
            assert!(card.get("open").is_none(), "{card}");
            assert!(card.get("planOpen").is_none(), "{card}");
            if card["fold"].is_object() {
                saw_fold = true;
                let fold = &card["fold"];
                assert!(fold.get("open").is_none(), "{fold}");
                for row in fold["rows"].as_array().unwrap() {
                    assert!(row.get("open").is_none(), "{row}");
                }
                if fold["soft"].is_object() {
                    saw_soft = true;
                    let soft = &fold["soft"];
                    assert!(soft.get("open").is_none(), "{soft}");
                    let soft_rows = soft["rows"].as_array().unwrap();
                    assert!(!soft_rows.is_empty(), "{soft}");
                    for row in soft_rows {
                        assert!(row.get("open").is_none(), "{row}");
                    }
                }
            }
            if card["review"].is_object() {
                assert!(card["review"].get("open").is_none(), "{}", card["review"]);
            }
        }
        assert!(
            saw_fold,
            "expected at least one card with a fold: {cards:?}"
        );
        assert!(
            saw_soft,
            "expected at least one card with optional checks: {cards:?}"
        );
        let groups = my_prs_json["band"]["groups"].as_array().unwrap();
        assert_ne!(*groups, Vec::<Value>::new());
        for group in groups {
            assert!(group.get("open").is_none(), "{group}");
        }

        let reviews = server.api("GET", "/api/reviews", &Value::Null);
        assert_eq!(reviews.code, 200, "{}", reviews.body);
        let reviews_json = reviews.json();
        let me_band = reviews_json["band"]["bands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["name"] == "review_requested")
            .unwrap();
        assert_eq!(me_band["folded"], false);

        let tickets = server.api("GET", "/api/tickets", &Value::Null);
        assert_eq!(tickets.code, 200, "{}", tickets.body);
        let tickets_json = tickets.json();
        let status_groups: Vec<&Value> = tickets_json["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["sprints"].as_array().into_iter().flatten())
            .filter(|g| g["id"].as_str().is_some_and(|id| id.starts_with("status:")))
            .collect();
        assert_ne!(status_groups, Vec::<&Value>::new());
        for group in status_groups {
            assert!(group["open"].is_boolean(), "{group}");
        }

        let post_fold = server.get("/api/my-prs/fold");
        assert_eq!(post_fold.code, 404, "{}", post_fold.body);
        let post_group = server.get("/api/my-prs/group");
        assert_eq!(post_group.code, 404, "{}", post_group.body);
        let post_band = server.get("/api/reviews/band");
        assert_eq!(post_band.code, 404, "{}", post_band.body);

        server.stop();
    }
}
