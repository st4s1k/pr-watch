use prw_core::session::Kind;
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_sessions::options::{Job, Pass};

use crate::minefold::MineFold;
use crate::team::Team;
use prw_types::clock;
use serde_json::{json, Value};

fn session_id(kind: Kind, ticket: &str, repo: &str, pr: &str) -> String {
    Job {
        kind,
        repo,
        pr,
        ticket,
        folder: None,
        input: "",
        short: false,
        pass: Pass::Full,
        model: None,
    }
    .name()
}

const NOW: &str = "2026-11-02T10:00:00Z";

fn open_fold(pr: &Value) -> Value {
    open_answered(pr, &crate::pageheader::PageHeader::default())
}

fn open_answered(pr: &Value, header: &crate::pageheader::PageHeader) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let now = clock::parse(NOW).unwrap();
    serde_json::to_value(MineFold::of(pr, header, now)).unwrap()
}

fn card(findings: Value, items: Value, more: Value) -> Value {
    let mut pr = json!({"repo": "orders", "number": 12, "current": true, "head": "abcdef0123", "url": "https://github.example/12",
        "review": {"head": "abc1234", "reviewedAt": "2026-11-02T09:22:00Z"},
        "ready": {"line": {"state": "not", "left": 1}}});
    pr["review"]["findings"] = findings;
    pr["ready"]["line"]["items"] = items.clone();
    pr["ready"]["missing"] = items;
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            pr[key] = value;
        }
    }
    pr
}

fn point(number: u32, kind: &str, say: &str, owner: &str) -> Value {
    json!({"point": number, "kind": kind, "say": say, "owner": owner})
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

fn row<'a>(fold: &'a Value, id: &str) -> &'a Value {
    let rows = fold["rows"].as_array().unwrap();
    rows.iter()
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("no row {id}: {fold}"))
}

fn said(who: &str, minute: u32, text: &str) -> Value {
    json!({"who": who, "at": format!("2026-11-02T09:{minute:02}:00Z"), "parts": [{"kind": "text", "text": text}]})
}

fn opens_of(pr: &Value, id: &str) -> Value {
    row(&open_fold(pr), id)["opens"].clone()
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
    let fold = open_fold(&pr);
    let opens = &row(&fold, "f1")["opens"];
    assert_eq!(opens["kind"], "finding");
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
    let fold = open_fold(&pr);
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
    let fold = open_fold(&card(json!([finding("f1", json!({}))]), items, more));
    let opens = &row(&fold, "f1")["opens"];
    assert_eq!(opens["settle"]["call"], true);
    assert_eq!(opens["settle"]["review"], "keep it");
    assert_eq!(opens["settle"]["session"], "drop it");
    assert_eq!(
        opens["settle"]["by"],
        json!({"id": "s1", "name": "API-12-orders", "link": true})
    );
    let choices = opens["mark"]["choices"].as_array().unwrap();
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
    let fold = open_fold(&card(found, items, more));
    let send = |id: &str| row(&fold, id)["opens"]["send"].clone();
    assert_eq!(send("f1"), true);
    assert_eq!(send("f2"), false, "told by itself, no answer yet");
    assert_eq!(send("f3"), false, "a call goes to you");
}

#[test]
fn fix_carries_its_part_and_fields_with_no_open_field() {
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
    let fold = open_fold(&pr);
    let fix = |fold: &Value, id: &str| row(fold, id)["opens"]["fix"].clone();
    assert!(fix(&fold, "f3").get("open").is_none());
    assert!(fix(&fold, "f1").get("open").is_none());
    assert_eq!(fix(&fold, "f3")["part"], "fix abc1234 f3");
    assert_eq!(fix(&fold, "f3")["key"], "orders#12 abc1234 f3");
    assert_eq!(fix(&fold, "f3")["stays"], "the limit");
    assert_eq!(fix(&fold, "f1")["words"], "The fix");

    let plain = open_fold(&card(
        json!([finding("f2", json!({}))]),
        findings_point(),
        json!({}),
    ));
    assert_eq!(
        row(&plain, "f2")["opens"]["fix"],
        json!(null),
        "no fix, no fold"
    );
}

fn thread(more: Value) -> Value {
    let mut thread = json!({"id": "PRRT_1", "label": "c1", "by": "lena", "path": "src/a.rs", "line": 8,
        "url": "https://github.example/c1", "comments": [{"by": "lena", "at": "2026-11-02T09:30:00Z", "text": "Why not reuse it?"}]});
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            thread[key] = value;
        }
    }
    thread
}

fn comment_fold(thread: Value) -> Value {
    let items = json!([point(2, "comments", "1 comment · you", "you")]);
    let mut more = json!({"fromReviewers": {}});
    more["fromReviewers"]["threads"] = Value::Array(vec![thread]);
    open_fold(&card(json!([]), items, more))
}

#[test]
fn a_comments_reply_is_posted_only_once_its_fix_is_pushed() {
    let word = |more: Value| {
        let mut word = json!({"state": "fixed", "why": "it reuses it now", "reply": "Reused it."});
        if let Value::Object(fields) = more {
            for (key, value) in fields {
                word[key] = value;
            }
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

    let answered = comment_fold(thread(json!({"said": word(json!({})), "answered": true})));
    assert!(
        answered["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|one| one["id"] != "c1"),
        "you replied last: the comment is answered, no row, no draft, no Post"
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

    let moved = comment_fold(thread(
        json!({"said": word(json!({"head": "old0000"})), "outdated": true}),
    ));
    assert_eq!(
        row(&moved, "c1")["opens"]["state"]["said"]["text"],
        "fixed, staged · it reuses it now",
        "a word is staged until it is pushed, whatever head it was said at"
    );
}

#[test]
fn a_comment_opens_in_full_with_its_place_and_the_newest_replies_after_its_first() {
    let comments: Vec<Value> = (0..3)
        .map(|n| json!({"by": "lena", "at": format!("2026-11-02T09:3{n}:00Z"), "text": format!("Comment {n}")}))
        .collect();
    let fold = comment_fold(thread(json!({"comments": comments})));
    let opens = &row(&fold, "c1")["opens"];
    assert_eq!(opens["first"]["who"], "lena");
    assert_eq!(opens["first"]["key"], "orders#12 PRRT_1 0");
    assert_eq!(
        opens["thread"]["newest"].as_array().unwrap().len(),
        2,
        "its first is not a reply"
    );
    assert_eq!(opens["place"]["text"], "src/a.rs:8");
    assert_eq!(opens["mark"]["value"], "");
    assert_eq!(opens["mark"]["label"], "Mark");
}

#[test]
fn the_call_row_opens_to_each_open_comment() {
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
    let fold = open_fold(&card(json!([]), items, more));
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
        [&json!("PRRT_1"), &json!("PRRT_2")],
        "both open comments, including the call, are listed while the answered one stays out"
    );
}

#[test]
fn an_ended_call_row_lists_a_your_call_comment_and_its_text_has_no_count() {
    let call = thread(json!({
        "id": "PRRT_1",
        "label": "c1",
        "url": "https://github.com/acme/api/pull/191#discussion_r1",
        "said": {"state": "your call", "why": "Did anyone change the org by hand?"},
    }));
    let plain = thread(json!({
        "id": "PRRT_2",
        "label": "c2",
        "url": "https://github.com/acme/api/pull/191#discussion_r2",
        "comments": [{"by": "sam", "at": "2026-11-02T09:32:00Z", "text": "Rename it."}],
    }));
    let items = json!([point(7, "calls", "1 fix session ended · you", "you")]);

    let one_comment = open_fold(&card(
        json!([]),
        items.clone(),
        json!({
            "state": "your_call",
            "fromReviewers": {"threads": [call.clone()]},
            "thread": {"tell": {"state": "none"}},
        }),
    ));
    let opens = &row(&one_comment, "ended")["opens"];
    let parts = opens["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0]["id"], "PRRT_1");
    assert_eq!(
        parts[0]["place"]["url"],
        "https://github.com/acme/api/pull/191#discussion_r1"
    );
    assert!(
        parts[0]["state"]["said"]["text"]
            .as_str()
            .unwrap_or("")
            .contains("your call"),
        "{}",
        parts[0]
    );

    let two_comments = open_fold(&card(
        json!([]),
        items,
        json!({
            "state": "your_call",
            "fromReviewers": {"threads": [call, plain]},
            "endedFix": [{"id": "PRJ-191-api-191-fix", "endedAt": "2026-11-02T09:50:00Z"}],
            "thread": {"tell": {"state": "none"}},
        }),
    ));
    let ended = row(&two_comments, "ended");
    assert_eq!(ended["title"], "1 fix session ended");
    let parts = ended["opens"]["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0]["kind"], "session");
    assert_eq!(parts[0]["id"], "PRJ-191-api-191-fix");
    assert_eq!(parts[0]["endedAt"], "09:50");
    assert_eq!(parts[1]["id"], "PRRT_1");
    assert_eq!(parts[2]["id"], "PRRT_2");
}

#[test]
fn a_call_row_whose_only_comment_is_answered_is_not_counted_and_has_no_chevron() {
    let answered = thread(json!({"id": "PRRT_3", "answered": true}));
    let items = json!([point(7, "calls", "Fix sessions ended · you", "you")]);
    let fold = open_fold(&card(
        json!([]),
        items,
        json!({
            "state": "your_call",
            "fromReviewers": {"threads": [answered]},
            "thread": {"tell": {"state": "none"}},
        }),
    ));
    let ended = row(&fold, "ended");
    assert_eq!(ended["title"], "Fix sessions ended");
    assert_eq!(ended["body"], false);
    assert!(ended["opens"].is_null());
}

#[test]
fn a_stuck_owner_offers_its_window_only_for_a_session_it_started() {
    let owner = json!({"kind": "stuck", "who": "API-12-orders", "since": "2026-11-02T09:38:00Z", "acts": "stuck",
        "ids": ["f1", "f2"], "nudged": "2026-11-02T09:48:00Z"});
    let tell = |state: &str| json!({"state": state, "session": "s1", "name": "API-12-orders",});
    let line = |state: &str| {
        let more = json!({"thread": {"tell": tell(state), "owners": {"f1": owner}}});
        let fold = open_fold(&card(
            json!([finding("f1", json!({}))]),
            findings_point(),
            more,
        ));
        row(&fold, "f1")["opens"]["owner"].clone()
    };
    let started = line("started");
    assert_eq!(started["tone"], "red");
    assert!(
        started.get("where").is_none(),
        "no session list to switch in"
    );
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

fn failing_card(check: Value, more: Value) -> Value {
    let items = json!([point(6, "failing", "1 failing check · you", "you")]);
    let mut shown = json!({"ci": {"state": "red"}});
    shown["ci"]["failing"] = Value::Array(vec![check]);
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            shown[key] = value;
        }
    }
    card(json!([]), items, shown)
}

fn red_test(more: Value) -> Value {
    let mut check = json!({"name": "test", "required": true, "url": "https://github.example/job/1",
        "at": "2026-11-02T09:42:00Z", "run": "1", "canRerun": true});
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            check[key] = value;
        }
    }
    check
}

#[test]
fn a_failing_check_opens_to_its_line_rerun_owner_word_and_reading() {
    let more = json!({"head": "abc1234", "review": {"head": "old0000", "findings": []},
        "thread": {"threads": {"check:test": [said("API-12", 55, "noted, no change")]}, "waiting": {},
            "owners": {"check:test": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:57:00Z"}}}});
    let shown = failing_card(red_test(json!({})), more);
    let fold = open_fold(&shown);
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

    let optional = failing_card(
        red_test(json!({"required": false, "run": null, "canRerun": false})),
        json!({}),
    );
    let soft = &open_fold(&optional)["soft"]["rows"][0]["opens"];
    assert_eq!(soft["required"], false);
    assert_eq!(soft["rerun"]["state"], "", "no run to run again, no button");
}

#[test]
fn a_rerun_says_who_ran_it_and_how_it_ended() {
    let at = "2026-11-02T09:50:00Z";
    let run = |rerun: Value, check: Value| -> Value {
        let mut check = red_test(check);
        check["rerun"] = rerun;
        let fold = open_fold(&failing_card(check, json!({})));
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
    let fold = open_fold(&failing_card(
        red_test(json!({"session": session})),
        json!({}),
    ));
    let told = &row(&fold, "check:test")["opens"]["told"];
    assert_eq!(
        told["name"],
        session_id(Kind::Check, "ORD-5", "orders", "167")
    );
    assert_eq!(told["at"], "09:10");
    let fold = open_fold(&failing_card(red_test(json!({})), json!({})));
    assert!(row(&fold, "check:test")["opens"]["told"].is_null());
}

fn handed_card(change: Value) -> Value {
    let items = json!([point(9, "change", "1 change handed · you", "you")]);
    let mut more = json!({});
    more["handed"] = Value::Array(vec![change]);
    card(json!([]), items, more)
}

const SOLVE: &str = "Rebase on main and solve the conflicts. It conflicts in src/a/one.rs, src/b/two.rs. Keep both tests. Run exactly: git rebase 0123456789abcdef0123456789abcdef01234567";

#[test]
fn a_handed_change_opens_to_its_words_files_and_command() {
    let change = json!({"id": "h1", "open": true, "what": SOLVE, "by": "API-10-orders", "at": "2026-11-02T09:20:00Z", "why": "https://chat.example/p1"});
    let fold = open_fold(&handed_card(change));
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
    assert!(opens.get("open").is_none());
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
    let change = json!({"id": "h2", "open": true, "what": "Name the key after the order", "by": "API-10-orders",
        "at": "2026-11-02T09:20:00Z", "why": "the lock waits"});
    let fold = open_fold(&handed_card(change));
    let opens = &row(&fold, "h2")["opens"];
    assert_eq!(opens["said"], "Name the key after the order");
    assert_eq!(opens["files"], json!([]));
    assert!(opens["command"].is_null());
    assert_eq!(
        opens["why"],
        json!({"text": "the lock waits", "link": false})
    );
    assert!(opens.get("open").is_none());
    let bare = json!({"id": "h3", "open": true, "what": "Drop it", "by": "API-10-orders", "at": "2026-11-02T09:20:00Z"});
    let fold = open_fold(&handed_card(bare));
    assert!(row(&fold, "h3")["opens"]["why"].is_null());
}

fn behind_card(kind: &str, behind: Value, more: Value) -> Value {
    let items = json!([point(8, kind, "behind · you", "you")]);
    let can = if kind == "conflict" {
        json!({"solve": true, "rebase": false})
    } else {
        json!({"solve": false, "rebase": true})
    };
    let mut shown = json!({"state": "behind_main", "can": can});
    shown["behindMain"] = behind;
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            shown[key] = value;
        }
    }
    card(json!([]), items, shown)
}

fn behind_of(shown: &Value, header: &crate::pageheader::PageHeader, id: &str) -> Value {
    row(&open_answered(shown, header), id)["opens"].clone()
}

#[test]
fn the_conflict_and_behind_rows_open_to_the_branch_line() {
    let default = crate::pageheader::PageHeader::default();
    let conflict = json!({"main": "a2f10b0", "conflicts": true});
    let shown = behind_card(
        "conflict",
        conflict.clone(),
        json!({"conflict": {"files": ["src/a.rs", "src/b.rs"]},
        "staleMain": {"state": "red", "text": "Stale main"}, "url": "https://github.example/12"}),
    );
    let opens = behind_of(&shown, &default, "conflict");
    assert_eq!(opens["kind"], "conflict");
    assert_eq!(opens["what"], "Conflicts with main");
    assert_eq!(opens["tail"], " in src/a.rs, src/b.rs.");
    assert_eq!(
        opens["stale"],
        json!({"url": "https://github.example/12", "title": "Stale main"})
    );
    assert_eq!(opens["solve"]["state"], "button");
    assert_eq!(opens["key"], "orders#12");

    let solving = behind_card(
        "conflict",
        conflict,
        json!({"solve": {"who": "API-3-orders", "at": "2026-11-02T09:00:00Z"}}),
    );
    let opens = behind_of(&solving, &default, "conflict");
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
    let default = crate::pageheader::PageHeader::default();
    let behind = json!({"main": "a2f10b0", "behind": 3});
    let shown = behind_card("behind", behind, json!({"commits": 2}));
    let opens = behind_of(&shown, &default, "behind-behind · you");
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
        &default,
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
        &default,
        "behind-behind · you",
    );
    assert_eq!(
        opens["tail"],
        " (a2f10b0): main has commits that are not in this branch."
    );
}

#[test]
fn rebase_now_says_what_it_does_and_when_it_cannot() {
    let default = crate::pageheader::PageHeader::default();
    let behind = json!({"main": "a2f10b0", "behind": 3});
    let id = "behind-behind · you";
    let shown = behind_card("behind", behind.clone(), json!({}));
    let now = &behind_of(&shown, &default, id)["now"];
    assert_eq!(now["state"], "button");
    assert_eq!(now["disabled"], false);
    assert_eq!(
        now["title"],
        "Rebase the branch on main and push it, now (asks first): CI reruns, approvals may drop"
    );
    let mut running = crate::pageheader::PageHeader::default();
    running.auto_rebase.running = vec!["orders#12".into()];
    assert_eq!(behind_of(&shown, &running, id)["now"]["state"], "running");

    let reviewing = behind_card(
        "behind",
        behind.clone(),
        json!({"background": {"phase": "reviewing"}}),
    );
    let now = &behind_of(&reviewing, &default, id)["now"];
    assert_eq!(now["disabled"], true);
    assert_eq!(
        now["title"],
        "Its private review runs now: rebase it once that is done"
    );

    let fork = behind_card(
        "behind",
        behind,
        json!({"fork": true, "can": {"solve": false, "rebase": false}}),
    );
    assert!(
        behind_of(&fork, &default, id)["now"].is_null(),
        "a fork's is not rebased here"
    );
}

#[test]
fn a_skipped_rebase_says_why_with_its_details_and_auto_rebase_says_when_it_comes() {
    let default = crate::pageheader::PageHeader::default();
    let behind = json!({"main": "a2f10b0", "behind": 3});
    let id = "behind-behind · you";
    let skipped = json!({"state": "skipped", "text": "not rebased: the check failed", "at": "2026-11-02T09:30:00Z", "detail": "last lines"});
    let shown = behind_card(
        "behind",
        behind.clone(),
        json!({"rebase": skipped, "head": "abcdef0123"}),
    );
    let fold = open_answered(&shown, &default);
    let note = &row(&fold, id)["opens"]["note"];
    assert_eq!(note["kind"], "skipped");
    assert_eq!(note["text"], "the check failed");
    assert_eq!(note["at"], "09:30");
    assert_eq!(note["detail"], "last lines");
    assert_eq!(note["part"], "rebase abcdef0123");
    assert!(note.get("open").is_none());

    let plain = behind_card("behind", behind, json!({}));
    let auto =
        |header: crate::pageheader::PageHeader| behind_of(&plain, &header, id)["note"].clone();
    assert!(
        auto(crate::pageheader::PageHeader::default()).is_null(),
        "Auto-rebase off says nothing"
    );
    let mut on = crate::pageheader::PageHeader::calm();
    on.auto_rebase.on = true;
    assert_eq!(
        auto(on.clone())["text"],
        "Auto-rebase is on: rebased at the next check."
    );
    let mut off_h = on.clone();
    off_h.watcher.off_since = Some(1);
    let off = auto(off_h);
    assert_eq!(off["text"], "Auto-rebase is on: rebased once you power on.");
    let mut hours_h = on.clone();
    hours_h.auto_review.hours.active = false;
    hours_h.auto_review.hours.from = "09:00".into();
    assert_eq!(
        auto(hours_h)["text"],
        "Auto-rebase is on: rebased when the working hours start (09:00)."
    );
    let mut manual_h = on.clone();
    manual_h.watcher.manual = true;
    let manual = auto(manual_h);
    assert_eq!(
        manual["text"],
        "Auto-rebase is on: rebased at the next Check now."
    );
    let mut running = on;
    running.auto_rebase.running = vec!["orders#12".into()];
    assert!(auto(running).is_null(), "it runs already");
}

fn wait_card(kind: &str, wait: Value) -> Value {
    let items = json!([point(4, kind, "waits · Lena", "Lena")]);
    let mut more = json!({});
    more["wait"] = wait;
    card(json!([]), items, more)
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

fn produced_fold(kind: &str) -> Value {
    let pic = Picture {
        threads: vec![Thread {
            id: "PRRT_1".into(),
            by: "Lena".into(),
            path: "src/a.rs".into(),
            line: 8,
            url: "https://github.example/c1".into(),
            kind: kind.into(),
            body: "Why not reuse it?".into(),
            ..Thread::default()
        }],
        teammate_comments: 1,
        ..Picture::default()
    };
    let mut made = crate::onecard::card(Pr::InReview, "", pic);
    made.said.insert(
        "PRRT_1".into(),
        crate::card::ThreadSaid {
            state: "fixed".into(),
            why: "it reuses it now".into(),
            reply: "Reused it.".into(),
            posted: None,
            pushed: Some("4a1b2c3d4e".into()),
            unsure: false,
        },
    );
    let items = json!([point(2, "comments", "1 comment · you", "you")]);
    let more = json!({"fromReviewers": Team::new(&made).json()});
    open_fold(&card(json!([]), items, more))
}

#[test]
fn a_reply_to_a_comment_on_a_line_of_code_says_it_goes_to_the_comments_thread() {
    let opens = row(&produced_fold(""), "c1")["opens"].clone();
    assert_eq!(
        opens["draft"]["post"]["title"],
        "Posts this reply on GitHub in your name, in this comment's thread"
    );
    assert_eq!(opens["place"]["title"], "This thread on GitHub");
}

#[test]
fn a_reply_to_a_comment_in_the_conversation_or_a_review_says_it_goes_to_the_conversation() {
    for kind in ["conversation", "review"] {
        let opens = row(&produced_fold(kind), "c1")["opens"].clone();
        assert_eq!(
            opens["draft"]["post"]["title"],
            "Posts this reply on GitHub in your name, in the PR's conversation",
            "{kind}"
        );
        assert_eq!(opens["place"]["title"], "This comment on GitHub", "{kind}");
    }
}

#[test]
fn a_rerun_ends_by_time_whatever_the_form_of_the_stamps() {
    let state = |asked: &str, ended: &str| -> Value {
        let mut check = red_test(json!({"at": ended}));
        check["rerun"] = json!({"at": asked, "ok": true, "by": "you"});
        let fold = open_fold(&failing_card(check, json!({})));
        row(&fold, "check:test")["opens"]["rerun"]["state"].clone()
    };
    assert_eq!(
        state("2026-12-17T10:00:00Z", "2026-12-17T12:30:00+02:00"),
        "button",
        "10:30 in UTC is after 10:00"
    );
    assert_eq!(
        state("2026-12-17T10:00:00Z", "2026-12-17T11:30:00+02:00"),
        "running",
        "09:30 in UTC is before 10:00"
    );
    assert_eq!(
        state("2026-12-17T10:00:00Z", "2026-12-17T09:59:59.500Z"),
        "running"
    );
    assert_eq!(
        state("2026-12-17T10:00:05.123Z", "2026-12-17T10:00:05Z"),
        "running",
        "the same second is not after"
    );
    assert_eq!(
        state("2026-12-17T10:00:05Z", "2026-12-17T10:00:06.100Z"),
        "button"
    );
    assert_eq!(state("2026-12-17T10:00:05Z", "garbage"), "running");
}

#[test]
fn a_stuck_owner_with_no_known_start_says_no_minutes() {
    for since in [json!(null), json!(""), json!("garbage")] {
        let owner = json!({"kind": "stuck", "who": "API-12-orders", "since": since, "acts": "stuck",
            "ids": ["f1"], "nudged": "2026-11-02T09:48:00Z"});
        let more = json!({"thread": {"tell": {"state": "started", "session": "s1", "name": "API-12-orders"},
            "owners": {"f1": owner}}});
        let pr = card(json!([finding("f1", json!({}))]), findings_point(), more);
        let fold = open_fold(&pr);
        let line = row(&fold, "f1")["opens"]["owner"].to_string();
        assert!(!line.contains("29"), "{line}");
        assert!(!line.to_lowercase().contains(" min"), "{line}");
        assert!(!line.contains("\"text\":\"\""), "{line}");
        let shown = fold.to_string();
        assert!(!shown.contains("min"), "{shown}");
        assert!(!shown.contains("  "), "{shown}");
        assert!(!shown.contains("told  "), "{shown}");
    }
}

#[test]
fn a_long_stuck_owner_reads_in_hours_days_and_weeks() {
    let stuck = |id: &str, since: &str| json!({"kind": "stuck", "who": "API-12-orders", "since": since, "acts": "stuck", "ids": [id]});
    for (since, words) in [
        ("2026-11-02T09:31:00Z", "29 min"),
        ("2026-11-02T09:00:00Z", "1 h"),
        ("2026-10-30T10:00:00Z", "3 d"),
        ("2026-10-24T10:00:00Z", "1 w"),
    ] {
        let owners = json!({"f1": stuck("f1", "2026-11-02T09:55:00Z"), "f2": stuck("f2", since)});
        let fold = open_fold(&card(
            json!([finding("f1", json!({})), finding("f2", json!({}))]),
            findings_point(),
            json!({"thread": {"tell": {"state": "started", "session": "s1", "name": "API-12-orders"},
                "owners": owners}}),
        ));
        let late = row(&fold, "f2");
        let hover = format!("told 09:55 · no answer · stuck {words}");
        assert_eq!(late["owner"]["title"], hover);
        let line = &late["opens"]["owner"]["pieces"][0]["text"];
        assert_eq!(*line, format!("Stuck {words}: "));
    }
}

#[test]
fn a_finding_whose_card_lacks_the_finding_gives_no_body() {
    let items = json!([point(1, "finding", "missing · you", "you")]);
    let pr = card(json!([]), items, json!({}));
    let fold = open_fold(&pr);
    let missing = row(&fold, "finding-missing · you");
    assert_eq!(missing["body"], false);
    assert!(missing["opens"].is_null());
}

#[test]
fn every_fold_opens_variant_round_trips_through_json_identically() {
    use prw_answers::foldopens::FoldOpens;

    let cases: Vec<(&str, Value)> = vec![
        (
            "finding",
            opens_of(
                &card(
                    json!([finding("f1", json!({"fix": "stop at 3", "why": "limit"}))]),
                    json!([point(7, "calls", "1 call · you", "you")]),
                    json!({
                        "settle": {"findings": {"f1": {"kind": "call", "text": "your call", "review": "keep", "session": "drop"}}},
                        "thread": {
                            "tell": {"state": "started", "name": "API-12-orders", "session": "s1"},
                            "threads": {"f1": [said("review", 55, "use `x` and **y**")]},
                            "waiting": {},
                            "owners": {"f1": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:57:00Z"}},
                        }
                    }),
                ),
                "f1",
            ),
        ),
        (
            "settledfinding",
            serde_json::to_value(crate::mineopens::settled_body(
                &card(
                    json!([finding("f1", json!({"mark": "fixed"}))]),
                    json!([]),
                    json!({"settle": {"findings": {"f1": {"kind": "agreed", "text": "agreed: fixed"}}}}),
                ),
                clock::parse(NOW).unwrap(),
                "finding",
                "f1",
            ))
            .unwrap(),
        ),
        (
            "comment",
            row(
                &comment_fold(thread(json!({
                    "said": {"state": "fixed", "why": "done", "reply": "Done.", "pushed": "4a1b2c3d4e"}
                }))),
                "c1",
            )["opens"]
                .clone(),
        ),
        (
            "ended",
            row(
                &open_fold(&card(
                    json!([]),
                    json!([point(7, "calls", "1 fix session ended · you", "you")]),
                    json!({
                        "state": "your_call",
                        "fromReviewers": {"threads": [thread(json!({}))]},
                        "endedFix": [{"id": "s1", "endedAt": "2026-11-02T09:50:00Z"}],
                        "thread": {"tell": {"state": "none"}},
                    }),
                )),
                "ended",
            )["opens"]
                .clone(),
        ),
        (
            "check",
            row(
                &open_fold(&failing_card(
                    red_test(json!({"session": {"name": "s1", "at": "2026-11-02T09:10:00Z"}})),
                    json!({
                        "thread": {
                            "threads": {"check:test": [said("API-12", 55, "noted")]},
                            "waiting": {},
                            "owners": {"check:test": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:57:00Z"}},
                        }
                    }),
                )),
                "check:test",
            )["opens"]
                .clone(),
        ),
        (
            "conflict",
            behind_of(
                &behind_card(
                    "conflict",
                    json!({"main": "a2f10b0", "conflicts": true}),
                    json!({"conflict": {"files": ["src/a.rs"]}, "staleMain": {"state": "red", "text": "Stale main"}}),
                ),
                &crate::pageheader::PageHeader::default(),
                "conflict",
            ),
        ),
        (
            "behind",
            behind_of(
                &behind_card(
                    "behind",
                    json!({"main": "a2f10b0", "behind": 3}),
                    json!({"commits": 2}),
                ),
                &{
                    let mut h = crate::pageheader::PageHeader::default();
                    h.auto_rebase.on = true;
                    h
                },
                "behind-behind · you",
            ),
        ),
        (
            "wait",
            opens_of(
                &wait_card(
                    "wait",
                    json!({"mark": {"who": "Lena", "what": "hold", "ticket": "ORD-5"}}),
                ),
                "wait-waits · Lena",
            ),
        ),
        (
            "change",
            row(
                &open_fold(&handed_card(json!({
                    "id": "h1", "open": true, "what": SOLVE, "by": "API-10", "at": "2026-11-02T09:20:00Z", "why": "https://chat.example/p1"
                }))),
                "h1",
            )["opens"]
                .clone(),
        ),
        (
            "merge",
            opens_of(
                &card(
                    json!([]),
                    json!([point(8, "merge", "Merge · GitHub", "GitHub")]),
                    json!({"merge": {"kind": "held", "text": "held: waits for Lena"}}),
                ),
                "merge-Merge · GitHub",
            ),
        ),
        (
            "sessioncall",
            opens_of(
                &card(
                    json!([]),
                    json!([{"point": 7, "kind": "sessioncall", "say": "session asks · you", "owner": "you", "words": "Which branch?"}]),
                    json!({}),
                ),
                "sessioncall-session asks · you",
            ),
        ),
    ];

    for (name, raw) in cases {
        let parsed: FoldOpens = serde_json::from_value(raw.clone())
            .unwrap_or_else(|err| panic!("{name}: decode failed: {err}\n{raw}"));
        let encoded = serde_json::to_value(&parsed).unwrap();
        assert_eq!(encoded, raw, "{name}: JSON round-trip mismatch");
        let reparsed: FoldOpens = serde_json::from_value(encoded).unwrap();
        assert_eq!(reparsed, parsed, "{name}: typed round-trip mismatch");
    }
}
