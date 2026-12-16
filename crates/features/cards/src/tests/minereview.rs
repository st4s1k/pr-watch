use crate::minereview::MineReview;
use prw_types::clock;
use serde_json::{json, Value};

const NOW: &str = "2026-11-02T10:00:00Z";

fn row_with(pr: &Value, answer: &Value) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    MineReview::json(pr, answer, clock::parse(NOW).unwrap())
}

fn row(pr: &Value) -> Value {
    row_with(pr, &json!({}))
}

fn card(review: Value, more: Value) -> Value {
    let mut pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123",
        "url": "https://github.example/12", "mineState": {"kind": "clean"},
        "review": {"head": "abc1234", "findings": []}});
    if let Value::Object(fields) = review {
        for (key, value) in fields {
            pr["review"][key] = value;
        }
    }
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            pr[key] = value;
        }
    }
    pr
}

fn finding(id: &str, more: Value) -> Value {
    let mut found = json!({"id": id, "severity": "major", "problem": format!("Problem {id}. More words."),
        "file": "src/limits.rs", "line": 25, "link": "https://github.example/12/files#L25"});
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            found[key] = value;
        }
    }
    found
}

fn criterion(ac: &str, verdict: &str, more: Value) -> Value {
    let mut row = json!({"ac": ac, "says": format!("Says {ac}."), "verdict": verdict});
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            row[key] = value;
        }
    }
    row
}

fn said(line: &Value) -> Vec<String> {
    let facts = line["facts"].as_array().unwrap();
    facts
        .iter()
        .map(|fact| {
            let pieces = fact["pieces"].as_array().unwrap();
            pieces
                .iter()
                .map(|piece| {
                    let text = piece["text"].as_str().unwrap();
                    if piece["b"] == true {
                        format!("*{text}*")
                    } else {
                        text.to_string()
                    }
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
    assert_eq!(row(&named)["count"], "2 of 3 met · 1 out of scope");

    let done = json!([
        criterion("a", "met", json!({})),
        criterion("b", "met", json!({}))
    ]);
    for from in ["Acceptance criteria", "Definition of done"] {
        let listed = card(
            json!({"acs": done, "acs_from": from, "acs_key": "ABC-7559"}),
            json!({}),
        );
        assert_eq!(row(&listed)["count"], "2 of 2 met", "{from}");
        assert_eq!(
            row(&listed)["criteria"]["source"],
            json!({"ticket": "ABC-7559", "from": from})
        );
    }
    let before = card(json!({"acs": done}), json!({}));
    assert_eq!(row(&before)["count"], "2 of 2 met");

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
    assert!(list.get("open").is_none());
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

    let next = card(
        json!({"previousHead": "1111111aaaa", "head": "abc9999", "fixed": [finding("f1", json!({}))]}),
        json!({}),
    );
    assert_eq!(row(&next)["fixed"]["part"], "fixed abc9999");
    let first = card(json!({"fixed": [finding("f1", json!({}))]}), json!({}));
    assert_eq!(
        row(&first)["fixed"],
        Value::Null,
        "no earlier head, nothing fixed since"
    );
}

fn mac(pr: &Value, answer: &Value) -> Vec<String> {
    said(&row_with(pr, answer)["facts"]["mac"])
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
        if let Value::Object(fields) = more {
            for (key, value) in fields {
                pr[key] = value;
            }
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
    let mut pass = json!({"title": "4 steps done, 2 skipped", "startedAt": "2026-11-02T09:00:00Z",
        "endedAt": "2026-11-02T09:06:00Z"});
    pass["steps"] = steps;
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            pass[key] = value;
        }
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

    let past = json!({"at": "2026-11-02T08:00:00Z", "reviewed": pass(steps(2, 0, 1), json!({}))});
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
    let line = row_with(pr, answer)["facts"]["mac"].clone();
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
    let switched_off = card(
        json!({"findings": [finding("f1", json!({}))]}),
        json!({"lines": 40, "autoReview": {"on": false}}),
    );
    assert_eq!(
        hint(&switched_off, &on),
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
    let spent = json!({"background": {"active": true}, "autoReview": {"maxPerDay": 3, "today": 3}});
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
fn the_review_row_carries_no_open_field() {
    let pr = card(json!({"summary": "It retries."}), json!({}));
    assert!(row(&pr).get("open").is_none());
}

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
    assert!(settled.get("open").is_none());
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
        (first["part"].as_str(), first["mark"].as_str()),
        (Some("settled f1"), Some("ok"))
    );
    assert!(first.get("open").is_none());

    let one = card(
        json!({"findings": [finding("f1", json!({"mark": "done"}))]}),
        json!({}),
    );
    assert_eq!(row(&one)["settled"]["sections"][0]["heading"], "Finding");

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
    assert!(opens["replies"].get("open").is_none());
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
fn every_found_finding_is_a_review_row() {
    let old = |id: &str| finding(id, json!({"severity": "critical", "existing": true}));
    let rows = |findings: Value| {
        let drawn = row(&card(json!({"findings": findings}), json!({})));
        drawn["rows"].as_array().cloned().unwrap_or_default()
    };
    let two = rows(json!([old("f1"), old("f2")]));
    assert_eq!(two.len(), 2, "{two:#?}");
    for one in &two {
        assert_eq!(one["mark"], "crit");
        assert!(
            one["title"].as_str().unwrap().contains("limits.rs:25"),
            "{one:#}"
        );
        assert_eq!(one["owner"]["said"], "Already there");
    }
    let three = rows(json!([old("f1"), old("f2"), finding("f3", json!({}))]));
    assert_eq!(three.len(), 3);
    assert_eq!(three[2]["id"], "f3");
    assert_eq!(three[2]["owner"], json!({"kind": "plain"}));
}

#[test]
fn no_review_no_fold() {
    let mut pr = card(json!({}), json!({"settled": [{"id": "s1"}]}));
    pr["review"] = Value::Null;
    assert_eq!(row(&pr), Value::Null);
}

#[test]
fn review_count_prepends_findings_when_rows_are_present() {
    let old = |id: &str| finding(id, json!({"severity": "critical", "existing": true}));
    let acs = json!([
        criterion("1", "met", json!({})),
        criterion("2", "met", json!({})),
        criterion("3", "met", json!({}))
    ]);
    let one_with_acs = card(json!({"acs": acs, "findings": [old("f1")]}), json!({}));
    assert_eq!(row(&one_with_acs)["count"], "1 finding · 3 of 3 met");

    let two_with_acs = card(
        json!({"acs": acs, "findings": [old("f1"), old("f2")]}),
        json!({}),
    );
    assert_eq!(row(&two_with_acs)["count"], "2 findings · 3 of 3 met");

    let one_no_acs = card(json!({"findings": [old("f1")]}), json!({}));
    assert_eq!(row(&one_no_acs)["count"], "1 finding");
}
