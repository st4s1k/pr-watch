use prw_answers::myprs::Card;
use prw_types::clock;
use serde_json::{json, Value};

use crate::mineband::MineBand;
use crate::minefacts::Facts;
use crate::minereview::MineReview;
use crate::minestate::on_cards;

const NOW: &str = "2026-11-02T10:00:00Z";
const URL: &str = "https://github.example/12";

fn now() -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    clock::parse(NOW).unwrap()
}

fn with(mut whole: Value, more: Value) -> Value {
    if let Value::Object(fields) = more {
        for (key, value) in fields {
            whole[key] = value;
        }
    }
    whole
}

fn point(number: u32, kind: &str, say: &str, owner: &str) -> Value {
    json!({"point": number, "kind": kind, "say": say, "owner": owner})
}

fn pr(items: &Value, more: Value) -> Value {
    let whole = json!({"repo": "orders", "number": 12, "title": "Retry the upload", "url": URL, "lines": 40,
        "current": true, "head": "abcdef0123", "activeAt": "2026-11-02T09:00:00Z",
        "ready": {"missing": items, "line": {"state": "not", "left": 7, "items": items}}});
    with(whole, more)
}

fn drawn(pr: &Value) -> Card {
    let now = now();
    let header = crate::pageheader::PageHeader::default();
    let mut answer = json!({"myPrs": [pr]});
    on_cards(&header, &mut answer, now);
    let band = MineBand::window(&header, &answer, now);
    band.cards.into_iter().next().unwrap()
}

fn expected(more: Value) -> Card {
    let whole = json!({"key": "orders#12", "id": "mine-orders-12", "repo": "orders", "number": 12,
        "title": "Retry the upload", "url": URL, "lines": 40, "stale": false, "age": "1 h", "needs": false,
        "tip": ""});
    serde_json::from_value(with(whole, more)).unwrap()
}

fn finding(id: &str, severity: &str, more: Value) -> Value {
    let whole = json!({"id": id, "severity": severity, "problem": format!("Problem {id}. More words."),
        "file": "src/limits.rs", "line": 25, "link": "https://github.example/12/files#L25"});
    with(whole, more)
}

fn comment(id: &str, label: &str, more: Value) -> Value {
    let whole = json!({"id": id, "label": label, "by": "lena", "path": "src/a.rs", "line": 8,
        "url": "https://github.example/c1",
        "comments": [{"by": "lena", "at": "2026-11-02T09:30:00Z", "text": "Why not reuse it?"}]});
    with(whole, more)
}

fn step(name: &str, state: &str, word: &str, fact: &str) -> Value {
    json!({"name": name, "state": state, "word": word, "fact": fact, "lead": fact,
        "label": format!("{name}: {word}, {fact}")})
}

fn row(id: &str, kind: &str, mark: &str, title: &str, more: Value) -> Value {
    let whole = json!({"id": id, "kind": kind, "mark": mark, "severity": "", "title": title,
        "body": true, "part": format!("row {id}")});
    with(whole, more)
}

fn marks(choices: &[(&str, &str)], shown: usize) -> Value {
    let each: Vec<Value> = choices
        .iter()
        .map(|(value, label)| json!({"value": value, "label": label}))
        .collect();
    json!({"choices": each, "value": choices[shown].0, "label": choices[shown].1})
}

fn finding_opens(id: &str, more: Value) -> Value {
    let whole = json!({"kind": "finding", "id": id, "problem": format!("Problem {id}. More words."),
        "place": {"url": "https://github.example/12/files#L25", "text": "src/limits.rs:25",
            "title": "src/limits.rs, line 25, on GitHub at the head reviewed"}});
    with(whole, more)
}

fn comment_opens(id: &str, answered: &str) -> Value {
    json!({"kind": "comment", "id": id,
        "first": {"who": "lena", "at": "09:30", "key": format!("orders#12 {id} 0"),
            "parts": [{"kind": "text", "pieces": [{"kind": "text", "text": "Why not reuse it?"}]}]},
        "state": {"answered": answered},
        "place": {"url": "https://github.example/c1", "title": "This thread on GitHub", "text": "src/a.rs:8"},
        "mark": marks(&[("", "Mark"), ("done", "Done"), ("not relevant", "Not relevant"), ("left as is", "Left as is")], 0)})
}

fn check_opens(name: &str, required: bool, rerun: &str) -> Value {
    json!({"kind": "check", "name": name, "url": "https://github.example/job/1", "required": required,
        "at": "09:42", "key": "orders#12", "rerun": {"state": rerun}})
}

const OPEN: [(&str, &str); 4] = [
    ("", "Open"),
    ("done", "Done"),
    ("not relevant", "Not relevant"),
    ("left as is", "Left as is"),
];

fn busy_pr() -> Value {
    let check = |name: &str, required: bool| {
        json!({"name": name, "required": required, "url": "https://github.example/job/1",
            "at": "2026-11-02T09:42:00Z", "canRerun": required})
    };
    let items = json!([
        point(1, "findings", "1 finding · API-12", "API-12"),
        point(2, "comments", "1 comment · API-12", "API-12"),
        point(4, "wait", "Waits for Lena · Lena", "Lena"),
        point(6, "failing", "test failed · you", "you"),
        point(7, "calls", "1 call · you", "you"),
        point(8, "conflict", "Conflicts with main · you", "you"),
        point(9, "change", "1 change handed · API-12", "API-12")
    ]);
    let acs = json!([
        {"ac": "1", "says": "Says 1.", "verdict": "met", "file": "src/a.rs", "line": 4, "test": "retries",
            "link": "https://github.example/a#L4"},
        {"ac": "2", "says": "Says 2.", "verdict": "out of scope"},
        {"ac": "3", "says": "Says 3.", "verdict": "missed"}
    ]);
    let review = json!({"head": "abc1234", "reviewedAt": "2026-11-02T09:22:00Z", "summary": "It retries.",
        "previousHead": "1111111aaaa", "acs": acs, "acs_from": "Acceptance criteria", "acs_key": "ORD-5",
        "acs_numbered": true,
        "fixed": [finding("f8", "minor", json!({})),
            finding("f9", "minor", json!({"file": null, "line": null, "link": null, "where": "description"}))],
        "findings": [
            finding("f1", "major", json!({"since": "new", "fix": "Stop at 3.", "stays": "the limit"})),
            finding("f2", "critical", json!({"title": "It never stops"})),
            finding("f3", "minor", json!({"mark": "fixed", "why": "it was slow"}))]});
    let mark = json!({"who": "Lena", "what": "Which orders count?", "link": "https://chat.example/p1",
        "linkName": "Slack", "pr": "orders#12", "ticket": "ORD-5", "by": "Stan", "at": "2026-11-02T09:00:00Z",
        "conditions": [{"text": "Columns filled", "status": "met", "by": "ann", "at": "2026-11-02T09:40:00Z",
            "names": [], "pr": null, "check": null, "gone": false}]});
    let threads = json!([
        comment("PRRT_1", "c1", json!({})),
        comment("PRRT_2", "c2", json!({"resolved": true}))
    ]);
    let handed = json!([
        {"id": "h1", "open": true, "what": "Name the key. Run exactly: make key", "by": "API-10",
            "at": "2026-11-02T09:20:00Z", "why": "the lock waits"},
        {"id": "h2", "what": "Drop it.", "by": "API-10", "at": "2026-11-02T09:10:00Z",
            "done": {"did": "dropped it", "pushed": true}},
        {"id": "h3", "open": true, "what": "Stop at 3.", "by": "API-10", "finding": "f1",
            "at": "2026-11-02T09:20:00Z"}
    ]);
    let ended = json!({"head": "abc1234", "title": "Reviewed", "startedAt": "2026-11-02T09:00:00Z",
        "endedAt": "2026-11-02T09:06:00Z", "did": [],
        "steps": [{"name": "Code", "what": "reads the files", "state": "done", "why": null, "actions": 2}]});
    pr(
        &items,
        json!({
            "ticket": "ORD-5", "autoFix": {"on": true}, "review": review, "calls": [{"id": "f2"}],
            "ready": {"missing": items, "headsUp": ["the doc lags"],
                "line": {"state": "not", "left": 7, "items": items}},
            "settle": {"findings": {"f2": {"kind": "call", "text": "your call"}}},
            "fromReviewers": {"threads": threads}, "handed": handed,
            "ci": {"passed": 9, "failing": [check("test", true), check("lint", false)]},
            "behindMain": {"main": "a2f10b0", "conflicts": true}, "can": {"solve": true, "rebase": false},
            "conflict": {"files": ["src/a.rs", "src/b.rs"]}, "wait": {"ticket": "ORD-5", "mark": mark},
            "past": {"at": "2026-11-02T08:00:00Z", "head": "abc1234", "reviewed": ended},
            "live": [{"fix": true, "who": "API-12-orders", "name": "Retry", "busy": true, "now": "Editing",
                "nowSince": "2026-11-02T09:58:00Z", "said": "Two files left."}],
            "thread": {
                "tell": {"state": "telling", "name": "API-12-orders", "session": "s1",
                    "told": {"status": "told", "at": "2026-11-02T09:55:00Z"}},
                "owners": {"f1": {"kind": "on it", "who": "API-12-orders", "since": "2026-11-02T09:57:00Z"}},
                "threads": {"f1": [{"who": "review", "at": "2026-11-02T09:51:00Z",
                    "parts": [{"kind": "code", "text": "retry()"}]}]}
            }
        }),
    )
}

fn busy_steps() -> Value {
    let fix = json!({"clock": "3 min", "since": "2026-11-02T09:57:00Z", "lead": "2 of 6 · on it ",
        "life": "active", "doing": "Editing", "doingSince": "2026-11-02T09:58:00Z", "doingClock": "2 min",
        "said": "Two files left.", "session": "API-12-orders", "sessionName": "Retry",
        "label": "Fix: running, 2 of 6 · on it 3 min, Editing · 2 min"});
    json!([
        step("Review", "done", "done", "09:22 · 2 found"),
        with(step("Fix", "run", "running", "2 of 6 · on it 3 min"), fix),
        step("Push", "wait", "ahead", "after the fixes"),
        step("Merge", "wait", "ahead", "after the push")
    ])
}

fn busy_fold() -> Value {
    let told = json!({"kind": "told", "name": "API-12", "said": "API-12 · Editing · 2 min",
        "title": "on it 3 min · told 09:55"});
    let you = json!({"kind": "you", "name": "You", "said": "You"});
    let thread = json!({"newest": [{"who": "review", "at": "09:51", "key": "orders#12 f1 0",
        "parts": [{"kind": "code", "text": "retry()"}]}]});
    let fix = json!({"words": "The fix", "text": "Stop at 3.", "stays": "the limit",
        "key": "orders#12 abc1234 f1", "part": "fix abc1234 f1"});
    let call = [
        ("", "Your call"),
        ("pick:review", "The review's fix"),
        ("pick:session", "API-12-orders's fix"),
        ("done", "Done"),
        ("not relevant", "Not relevant"),
        ("left as is", "Left as is"),
    ];
    let wait = json!({"kind": "wait", "key": "orders#12", "mark": {
        "ticket": "ORD-5", "who": "Lena", "what": "Which orders count?",
        "link": {"url": "https://chat.example/p1", "name": "Slack"},
        "by": "orders #12 and the PRs on it · set by Stan, 09:00",
        "conditions": [{"status": "met", "text": "Columns filled", "marked": "marked by ann, 09:40"}]}});
    let change = json!({"kind": "change", "id": "h1", "markDone": true, "said": "Name the key.",
        "command": {"text": "make key", "title": "make key"}, "part": "hand h1", "by": "API-10", "at": "09:20",
        "why": {"text": "the lock waits", "link": false}});
    let owner_f1 = json!({
        "pieces": [
            {"kind": "session", "text": "API-12-orders"},
            {"kind": "text", "text": " is on it · "},
            {"kind": "tick", "text": "3 min"}
        ],
        "tone": "",
        "since": "2026-11-02T09:57:00Z",
        "acts": []
    });
    let settle_f2 = json!({
        "kind": "call",
        "text": "your call",
        "call": true,
        "by": {"id": "s1", "name": "API-12-orders", "link": true},
        "review": "",
        "session": ""
    });
    json!({
        "line": {"state": "not", "left": 7}, "heads": ["the doc lags"], "green": "Criteria, questions: clear",
        "rows": [
            row("f1", "finding", "major", "Problem f1.", json!({"severity": "major", "owner": told,
                "opens": finding_opens("f1", json!({"owner": owner_f1, "thread": thread, "send": true, "mark": marks(&OPEN, 0), "fix": fix}))})),
            row("c1", "comment", "comment", "lena: “Why not reuse it?”", json!({"who": "lena",
                "words": "Why not reuse it?", "owner": told, "opens": comment_opens("PRRT_1", "")})),
            row("wait-Waits for Lena · Lena", "wait", "wait", "Waits for Lena",
                json!({"owner": {"kind": "plain", "name": "Lena", "said": "Lena"}, "opens": wait})),
            row("check:test", "check", "check", "test failed",
                json!({"owner": you, "opens": check_opens("test", true, "button")})),
            row("f2", "finding", "crit", "It never stops", json!({"severity": "critical", "call": true,
                "part": "row f2 PRRT_1", "owner": you,
                "opens": finding_opens("f2", json!({"settle": settle_f2, "mark": marks(&call, 0)}))})),
            row("conflict", "conflict", "conflict", "Conflicts with main", json!({"owner": you,
                "opens": {"kind": "conflict", "key": "orders#12", "what": "Conflicts with main",
                    "tail": " in src/a.rs, src/b.rs.", "solve": {"state": "button"}}})),
            row("h1", "change", "comment", "Name the key. Run exactly: make key",
                json!({"owner": told, "opens": change}))
        ],
        "soft": {"summary": "1 optional check failed · 9 passed", "rows": [
            row("check:lint", "check", "check-soft", "lint failed",
                json!({"owner": {"kind": "soft"}, "opens": check_opens("lint", false, "")}))]}
    })
}

fn busy_review() -> Value {
    let fact = |words: &str| json!({"pieces": [{"text": words}]});
    let settled = |id: &str, kind: &str, title: &str, more: Value| {
        with(
            json!({"id": id, "kind": kind, "mark": "ok", "title": title, "body": true,
                "part": format!("settled {id}")}),
            more,
        )
    };
    let held = [
        ("", "Open"),
        ("done", "Done"),
        ("fixed", "Fixed"),
        ("not relevant", "Not relevant"),
        ("left as is", "Left as is"),
    ];
    let how = with(
        finding_opens("f3", json!({})),
        json!({"kind": "settledfinding", "how": "it was slow", "fixed": true, "mark": marks(&held, 2)}),
    );
    let dropped = json!({"kind": "change", "id": "h2", "said": "Drop it.", "part": "hand h2", "by": "API-10",
        "at": "09:10", "done": {"did": "dropped it", "pushed": true}});
    json!({
        "count": "2 findings · 1 of 3 met · 1 out of scope", "summary": "It retries.",
        "criteria": {"rows": [{"n": "1", "says": "Says 1.", "verdict": "met"},
            {"n": "3", "says": "Says 3.", "verdict": "missed"},
            {"n": "2", "says": "Says 2.", "verdict": "out of scope"}]},
        "facts": {"mac": {"mode": "done", "facts": [
            json!({"pieces": [{"text": "at abc1234: 3 findings, 2 open"}, {"text": " · "},
                {"text": "since 1111111: 2 fixed, 1 new"}]}), fact("08:00")]}},
        "fixed": {"summary": "Fixed since 1111111: 2", "files": [
            {"head": {"dir": "src/", "name": "limits.rs"},
                "items": [{"line": "25", "problem": "Problem f8. More words."}]},
            {"head": {"text": "The PR description"}, "items": [{"problem": "Problem f9. More words."}]}]},
        "settled": {"summary": "Settled", "count": 3, "sections": [
            {"heading": "Finding", "rows": [settled("f3", "finding", "Problem f3.", json!({"opens": how}))]},
            {"heading": "Comment", "rows": [settled("c2", "comment", "lena: “Why not reuse it?”",
                json!({"who": "lena", "words": "Why not reuse it?", "opens": comment_opens("PRRT_2", "resolved")}))]},
            {"heading": "Change handed to the session", "rows": [
                settled("h2", "change", "Drop it.", json!({"opens": dropped}))]}]},
        "rows": [
            row("f2", "finding", "crit", "It never stops · limits.rs:25", json!({"severity": "critical",
                "call": true, "body": false, "part": "review f2", "owner": {"kind": "plain"}})),
            row("f1", "finding", "major", "Problem f1. · limits.rs:25", json!({"severity": "major",
                "body": false, "part": "review f1", "owner": {"kind": "plain"}}))]
    })
}

#[test]
fn a_card_with_every_kind_of_open_item_and_a_finished_review_reaches_the_window_whole() {
    let card = drawn(&busy_pr());
    let whole = expected(json!({
        "colour": "amber", "word": "Waits for Lena", "mark": "you", "calls": 1,
        "tip": "Which orders count?\norders #12 and the PRs on it wait for Lena, set by Stan at 09:00. Merge holds them until it is cleared.",
        "fact": {"text": "Which orders count?", "link": "https://chat.example/p1", "linkName": "Slack"},
        "steps": busy_steps(), "fold": busy_fold(), "review": busy_review(),
        "autoFix": true, "autoPush": false, "ticket": "ORD-5", "waitTicket": "ORD-5", "sendAll": true,
        "go": {"do": "review-mine", "words": "Review now", "off": true,
            "tip": "Private reviews run in the background: they are off"},
        "tell": {"name": "API-12-orders", "session": "s1", "moves": [{"do": "stop", "words": "Stop telling",
            "tip": "pr-watch tells this session nothing more about this PR, and says so to it"}]},
        "did": {"key": "orders#12", "title": "What the review did", "head": "review of abc1234 · 09:06 · 6 min",
            "at": "2026-11-02T09:06:00Z", "summary": ["1 step done", "2 actions"], "steps": [
                {"name": "Code", "state": "done", "says": "reads the files", "count": "2 actions",
                    "empty": "Nothing recorded in this step."}]}
    }));
    assert_eq!(card.steps, whole.steps);
    assert_eq!(card.fold, whole.fold);
    assert_eq!(card.review, whole.review);
    assert_eq!(card, whole);
}

#[test]
fn a_card_with_its_review_running_reaches_the_window_whole() {
    let card = drawn(&pr(
        &json!([point(
            1,
            "reviewing",
            "The review runs · the review",
            "the review"
        )]),
        json!({"background": {"phase": "reviewing", "asking": true, "model": "Opus", "session": "r1",
                "attach": "prw attach r1", "startedAt": "2026-11-02T09:50:00Z",
                "queuedAt": "2026-11-02T09:40:00Z", "begunAt": "2026-11-02T09:45:00Z"},
            "claim": {"session": "0123456789", "at": "2026-11-02T09:50:00Z"}, "current": false}),
    ));
    let owner = json!({"kind": "plain", "name": "the review", "said": "the review"});
    let fact = |words: &str| json!({"pieces": [{"text": words}]});
    let waits = |name: &str| json!({"name": name, "state": "wait"});
    let mut steps = vec![
        json!({"name": "Next check", "state": "done", "words": "seen 09:40"}),
        json!({"name": "Queue", "state": "done", "words": "waited 5 min"}),
        json!({"name": "Get code", "state": "now", "words": "starting the reviewer"}),
    ];
    steps.extend(prw_pr::lockline::STEPS.iter().map(|name| waits(name)));
    let whole = expected(json!({
        "colour": "blue", "word": "Reviewing", "icon": "spinner", "mark": "run", "needs": true,
        "fact": {"text": "since 09:50"},
        "steps": [step("Review", "run", "running", "may ask you"), step("Fix", "wait", "ahead", "after the review"),
            step("Push", "wait", "ahead", "after the fixes"), step("Merge", "wait", "ahead", "after the push")],
        "fold": {"line": {"state": "not", "left": 7},
            "green": "Comments, criteria, waits, questions, checks, your call: clear",
            "rows": [row("reviewing-The review runs · the review", "reviewing", "wait", "The review runs",
                json!({"body": false, "owner": owner}))]},
        "review": {"running": true, "steps": steps, "session": {"id": "r1", "name": "orders #12: its review session"},
            "presses": [{"do": "review-stop", "words": "Stop", "tip": "End this review now: its session closes",
                "ask": {"title": "Stop the review of orders #12?",
                    "sub": prw_action::action::ButtonWord::REVIEW_STOP_MINE}}],
            "facts": {"mac": {"mode": "line", "facts": [fact("may be waiting for your answer"), fact("Opus"),
                fact("open the terminal to answer"), fact("by session 01234567")]}}}
    }));
    assert_eq!(card.fold, whole.fold);
    assert_eq!(card.review, whole.review);
    assert_eq!(card, whole);
}

#[test]
fn a_card_with_nobody_at_work_reaches_the_window_whole() {
    let mut push = point(5, "push", "Push stopped · you", "you");
    push["act"] = json!("Push again");
    push["again"] = json!({"do": "push-again", "words": "Push again", "tip": "Pushes the fixes"});
    let mut asked = point(7, "sessioncall", "Its session asks · you", "you");
    asked["words"] = json!("May I drop the column?");
    let card = drawn(&pr(
        &json!([
            point(7, "calls", "Fix sessions ended · you", "you"),
            point(6, "running", "test runs · GitHub", "GitHub"),
            push,
            asked,
            point(8, "merge", "Merge · GitHub", "GitHub")
        ]),
        json!({"state": "your_call", "current": false, "fromReviewers": {"threads": [comment("PRRT_1", "c1", json!({}))]},
            "endedFix": [{"id": "ORD-5-orders-12-fix", "endedAt": "2026-11-02T09:50:00Z"}],
            "merge": {"kind": "held", "text": "held: waits for Lena"}, "draft": true,
            "thread": {"tell": {"state": "none", "holds": "API-7"}}}),
    ));
    let you =
        |kind: &str, more: Value| with(json!({"kind": kind, "name": "You", "said": "You"}), more);
    let github = json!({"kind": "plain", "name": "GitHub", "said": "GitHub"});
    let whole = json!({
        "line": {"state": "not", "left": 7}, "green": "Review, comments, criteria, waits: clear",
        "rows": [
            row("ended", "ended", "act", "Fix sessions ended", json!({"call": true, "part": "row ended PRRT_1",
                "owner": you("call", json!({"start": true, "holds": "API-7", "act": ""})),
                "opens": {"kind": "ended", "parts": [
                    {"kind": "session", "id": "ORD-5-orders-12-fix", "name": "ORD-5-orders-12-fix", "endedAt": "09:50"},
                    comment_opens("PRRT_1", "")]}})),
            row("running-test runs · GitHub", "running", "run", "test runs", json!({"body": false, "owner": github})),
            row("push-Push stopped · you", "push", "act", "Push stopped", json!({"body": false,
                "owner": you("call", json!({"act": "Push again",
                    "again": {"do": "push-again", "words": "Push again", "tip": "Pushes the fixes"}}))})),
            row("sessioncall-Its session asks · you", "sessioncall", "act", "Its session asks", json!({"call": true,
                "part": "row sessioncall-Its session asks · you PRRT_1", "owner": you("you", json!({})),
                "opens": {"kind": "sessioncall", "text": "May I drop the column?"}})),
            row("merge-Merge · GitHub", "merge", "act", "Merge", json!({"owner": github,
                "opens": {"kind": "merge", "line": {"kind": "held", "text": "held: waits for Lena"}}}))
        ]
    });
    let whole = expected(json!({"fold": whole})).fold;
    assert_eq!(card.fold, whole);
    assert_eq!(card.review, None);
}

#[test]
fn a_card_with_no_review_has_a_review_part_only_when_its_mac_line_says_something() {
    let both = crate::pageheader::PageHeader {
        providers: crate::pageheader::ProvidersState {
            both: true,
            ..crate::pageheader::ProvidersState::default()
        },
        ..crate::pageheader::PageHeader::default()
    };
    let headers = [crate::pageheader::PageHeader::default(), both];
    let backgrounds = [
        json!(null),
        json!({"phase": "waiting"}),
        json!({"phase": "waiting", "model": "Opus"}),
        json!({"phase": "waiting", "asking": true, "attach": "prw attach r1"}),
        json!({"phase": "waiting", "cliName": "Claude"}),
        json!({"phase": "waiting", "sessions": [{"cliName": "Claude"}, {"cliName": "Antigravity"}]}),
    ];
    let pasts = [
        json!(null),
        json!({"at": "2026-11-02T08:00:00Z"}),
        json!({"at": "2026-11-02T08:00:00Z", "why": "its folder is gone", "cliName": "Claude"}),
        json!({"reviewed": {"steps": []}}),
        json!({"reviewed": {"steps": [{"state": "done"}]}}),
    ];
    let claims = [json!(null), json!({"session": "0123456789"})];
    let (mut bare, mut said) = (0, 0);
    for header in &headers {
        for background in &backgrounds {
            for past in &pasts {
                for claim in &claims {
                    let pr = json!({"repo": "orders", "number": 12, "background": background,
                        "past": past, "claim": claim});
                    let line = Facts::of(&pr, header, now()).typed().mac.mode;
                    let drawn = MineReview::of(&pr, header, now());
                    assert_eq!(
                        drawn.is_none(),
                        line == "none",
                        "{header:?} {pr}: {drawn:?}"
                    );
                    if drawn.is_none() {
                        bare += 1;
                    } else {
                        said += 1;
                    }
                }
            }
        }
    }
    assert!(bare > 0 && said > 0, "{bare} bare, {said} with a line");
}
