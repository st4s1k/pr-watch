use std::collections::BTreeMap;

use prw_answers::cardrun::{ReviewedRun, RunStepInfo};
use prw_answers::cardsessions::{ChainSession, LiveSession, PastSession};
use prw_answers::myprs::Card;
use prw_answers::reviewnote::{BackgroundActivity, BackgroundNote};
use prw_pr::pr::Pr;
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use crate::cardthread::{
    CardThread, TellKind, TellState, TellTold, TellToldStatus, ThreadAnswer, ThreadAnswerPart,
    ThreadOwner, ThreadOwnerKind,
};
use crate::holdconditions::{HoldConditionState, HoldConditionStatus};
use crate::items::{
    CardCall, FixedFinding, HandedChange, HandedDone, ListedFinding, SettleKind, SettleLine,
    SettleState,
};
use crate::merge_notes::{WaitMarkState, WaitState};
use crate::mergeline::{MergeLineKind, MergeLineState};
use crate::mineband::MineBand;
use crate::minefacts::Facts;
use crate::minereview::MineReview;
use crate::minestate::attach;
use crate::owncard::{OwnCan, OwnCard, OwnEndedFix, OwnReview};
use crate::push_notes::ConflictPart;
use crate::ready::{
    ReadyAgain, ReadyKind, ReadyLine, ReadyLineState, ReadyOwner, ReadyPoint, ReadyPress,
    ReadyState,
};
use crate::review_notes::{CriteriaState, CriterionRow};
use crate::team::{FromReviewers, ReviewerThread, ThreadComment, ThreadLifecycle};
use crate::teammate::{BehindMain, CiSummary, FailingCheck};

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

fn point(number: u32, kind: ReadyKind, say: &str, owner: &str) -> ReadyPoint {
    ReadyPoint {
        point: number,
        kind,
        say: say.into(),
        owner: ReadyOwner::of(owner),
        ..ReadyPoint::default()
    }
}

fn pr(items: Vec<ReadyPoint>, edit: impl FnOnce(&mut OwnCard)) -> OwnCard {
    let mut card = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        title: "Retry the upload".into(),
        url: URL.into(),
        lines: 40,
        current: true,
        head: "abcdef0123".into(),
        active_at: clock::parse("2026-11-02T09:00:00Z"),
        ready: Some(ReadyState {
            missing: items.clone(),
            line: ReadyLine {
                state: ReadyLineState::Not,
                left: 7,
                checks: false,
                items,
                ..ReadyLine::default()
            },
            ..ReadyState::default()
        }),
        ..OwnCard::default()
    };
    edit(&mut card);
    card
}

fn drawn(pr: OwnCard) -> Card {
    let now = now();
    let header = crate::pageheader::PageHeader::default();
    let mut prs = vec![pr];
    attach(&header, &mut prs, now);
    let band = MineBand::window(&header, &prs, now);
    band.cards.into_iter().next().unwrap()
}

fn expected(more: Value) -> Card {
    let whole = json!({"key": "orders#12", "id": "mine-orders-12", "repo": "orders", "number": 12,
        "title": "Retry the upload", "url": URL, "lines": 40, "stale": false, "age": "1 h", "needs": false,
        "tip": ""});
    serde_json::from_value(with(whole, more)).unwrap()
}

fn listed(id: &str, severity: &str, edit: impl FnOnce(&mut ListedFinding)) -> ListedFinding {
    let mut found = ListedFinding {
        id: id.into(),
        severity: Some(severity.into()),
        problem: Some(format!("Problem {id}. More words.")),
        file: Some("src/limits.rs".into()),
        line: Some(25),
        link: Some("https://github.example/12/files#L25".into()),
        ..ListedFinding::default()
    };
    edit(&mut found);
    found
}

fn fixed_row(id: &str, edit: impl FnOnce(&mut FixedFinding)) -> FixedFinding {
    let mut found = FixedFinding {
        id: id.into(),
        problem: Some(format!("Problem {id}. More words.")),
        file: Some("src/limits.rs".into()),
        line: Some(25),
        link: Some("https://github.example/12/files#L25".into()),
        ..FixedFinding::default()
    };
    edit(&mut found);
    found
}

fn comment_thread(id: &str, label: &str, edit: impl FnOnce(&mut ReviewerThread)) -> ReviewerThread {
    let mut thread = ReviewerThread {
        id: id.into(),
        label: Some(label.into()),
        by: "lena".into(),
        path: "src/a.rs".into(),
        line: 8,
        url: "https://github.example/c1".into(),
        comments: vec![ThreadComment {
            by: "lena".into(),
            at: "2026-11-02T09:30:00Z".into(),
            text: "Why not reuse it?".into(),
            ..ThreadComment::default()
        }],
        ..ReviewerThread::default()
    };
    edit(&mut thread);
    thread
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

fn busy_pr() -> OwnCard {
    let check = |name: &str, required: bool| FailingCheck {
        name: name.into(),
        required,
        url: "https://github.example/job/1".into(),
        at: "2026-11-02T09:42:00Z".into(),
        can_rerun: required,
        ..FailingCheck::default()
    };
    let items = vec![
        point(1, ReadyKind::Findings, "1 finding · API-12", "API-12"),
        point(2, ReadyKind::Comments, "1 comment · API-12", "API-12"),
        point(4, ReadyKind::Wait, "Waits for Lena · Lena", "Lena"),
        point(6, ReadyKind::Failing, "test failed · you", "you"),
        point(7, ReadyKind::Calls, "1 call · you", "you"),
        point(8, ReadyKind::Conflict, "Conflicts with main · you", "you"),
        point(9, ReadyKind::Change, "1 change handed · API-12", "API-12"),
    ];
    let ended = ReviewedRun {
        head: "abc1234".into(),
        title: "Reviewed".into(),
        started_at: "2026-11-02T09:00:00Z".into(),
        ended_at: "2026-11-02T09:06:00Z".into(),
        did: Vec::new(),
        steps: vec![RunStepInfo {
            name: "Code".into(),
            what: "reads the files".into(),
            state: "done".into(),
            why: None,
            actions: Some(2),
        }],
    };
    pr(items.clone(), |card| {
        card.ticket = Some("ORD-5".into());
        card.own_flags.auto_fix = true;
        card.review = Some(OwnReview {
            head: Some("abc1234".into()),
            reviewed_at: Some("2026-11-02T09:22:00Z".into()),
            summary: "It retries.".into(),
            previous_head: Some("1111111aaaa".into()),
            criteria: CriteriaState {
                has_acs: true,
                acs: vec![
                    CriterionRow {
                        ac: "1".into(),
                        says: "Says 1.".into(),
                        verdict: "met".into(),
                        file: Some("src/a.rs".into()),
                        line: Some(4),
                        link: Some("https://github.example/a#L4".into()),
                        ..CriterionRow::default()
                    },
                    CriterionRow {
                        ac: "2".into(),
                        says: "Says 2.".into(),
                        verdict: "out of scope".into(),
                        ..CriterionRow::default()
                    },
                    CriterionRow {
                        ac: "3".into(),
                        says: "Says 3.".into(),
                        verdict: "missed".into(),
                        ..CriterionRow::default()
                    },
                ],
                acs_from: Some("Acceptance criteria".into()),
                acs_key: Some("ORD-5".into()),
                acs_numbered: Some(true),
                ..CriteriaState::default()
            },
            fixed: vec![
                fixed_row("f8", |_| {}),
                fixed_row("f9", |f| {
                    f.file = None;
                    f.line = None;
                    f.link = None;
                    f.area = Some("description".into());
                }),
            ],
            findings: vec![
                listed("f1", "major", |f| {
                    f.since = Some("new".into());
                    f.fix = Some("Stop at 3.".into());
                    f.stays = Some("the limit".into());
                }),
                listed("f2", "critical", |f| {
                    f.title = Some("It never stops".into());
                }),
                listed("f3", "minor", |f| {
                    f.mark = "fixed".into();
                    f.why = "it was slow".into();
                }),
            ],
            ..OwnReview::default()
        });
        card.calls = vec![CardCall {
            key: String::new(),
            id: "f2".into(),
            text: String::new(),
        }];
        card.ready.as_mut().unwrap().heads_up = vec!["the doc lags".into()];
        card.settle = SettleState {
            findings: BTreeMap::from([(
                "f2".to_string(),
                SettleLine {
                    kind: SettleKind::Call,
                    text: "your call".into(),
                    review: String::new(),
                    session: String::new(),
                },
            )]),
            top: String::new(),
        };
        card.from_reviewers = FromReviewers {
            threads: vec![
                comment_thread("PRRT_1", "c1", |_| {}),
                comment_thread("PRRT_2", "c2", |t| {
                    t.lifecycle = ThreadLifecycle {
                        resolved: true,
                        ..ThreadLifecycle::default()
                    };
                }),
            ],
            ..FromReviewers::default()
        };
        card.handed = vec![
            HandedChange {
                id: "h1".into(),
                closed: None,
                what: "Name the key. Run exactly: make key".into(),
                why: "the lock waits".into(),
                by: "API-10".into(),
                finding: String::new(),
                at: "2026-11-02T09:20:00Z".into(),
                open: true,
                done: None,
            },
            HandedChange {
                id: "h2".into(),
                closed: None,
                what: "Drop it.".into(),
                why: String::new(),
                by: "API-10".into(),
                finding: String::new(),
                at: "2026-11-02T09:10:00Z".into(),
                open: false,
                done: Some(HandedDone {
                    did: "dropped it".into(),
                    pushed: true,
                }),
            },
            HandedChange {
                id: "h3".into(),
                closed: None,
                what: "Stop at 3.".into(),
                why: String::new(),
                by: "API-10".into(),
                finding: "f1".into(),
                at: "2026-11-02T09:20:00Z".into(),
                open: true,
                done: None,
            },
        ];
        card.ci = CiSummary {
            passed: 9,
            failing: vec![check("test", true), check("lint", false)],
            ..CiSummary::default()
        };
        card.behind_main = Some(BehindMain {
            main: "a2f10b0".parse().ok(),
            conflicts: true,
            ..BehindMain::default()
        });
        card.can = OwnCan {
            solve: true,
            rebase: false,
        };
        card.conflict = Some(ConflictPart {
            files: vec!["src/a.rs".into(), "src/b.rs".into()],
        });
        card.wait = WaitState {
            mark: Some(WaitMarkState {
                who: "Lena".into(),
                what: "Which orders count?".into(),
                link: "https://chat.example/p1".into(),
                pr: Some("orders#12".into()),
                ticket: "ORD-5".into(),
                by: "Stan".into(),
                at: "2026-11-02T09:00:00Z".into(),
                conditions: vec![HoldConditionState {
                    text: "Columns filled".into(),
                    status: HoldConditionStatus::Met,
                    by: "ann".into(),
                    at: "2026-11-02T09:40:00Z".into(),
                    ..HoldConditionState::default()
                }],
                ..WaitMarkState::default()
            }),
            ..WaitState::default()
        };
        card.sessions.past = Some(PastSession {
            at: Some("2026-11-02T08:00:00Z".into()),
            head: Some("abc1234".into()),
            ..PastSession::default()
        });
        card.run.reviewed = Some(ended);
        card.sessions.live = vec![LiveSession {
            fix: true,
            who: "API-12-orders".into(),
            name: "Retry".into(),
            busy: true,
            now: "Editing".into(),
            now_since: Some("2026-11-02T09:58:00Z".into()),
            said: "Two files left.".into(),
            ..LiveSession::default()
        }];
        card.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::Telling,
                name: Some("API-12-orders".into()),
                session: Some("s1".into()),
                told: Some(TellTold {
                    status: TellToldStatus::Told,
                    at: "2026-11-02T09:55:00Z".into(),
                    ..TellTold::default()
                }),
                ..TellState::default()
            }),
            owners: BTreeMap::from([(
                "f1".to_string(),
                ThreadOwner {
                    kind: ThreadOwnerKind::OnIt,
                    who: "API-12-orders".into(),
                    since: Some("2026-11-02T09:57:00Z".into()),
                    ..ThreadOwner::default()
                },
            )]),
            threads: BTreeMap::from([(
                "f1".to_string(),
                vec![ThreadAnswer {
                    who: "review".into(),
                    at: Some("2026-11-02T09:51:00Z".into()),
                    parts: vec![ThreadAnswerPart::Code {
                        text: "retry()".into(),
                    }],
                }],
            )]),
            ..CardThread::default()
        });
    })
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
        "link": {"url": "https://chat.example/p1", "name": "link"},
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
    let card = drawn(busy_pr());
    let whole = expected(json!({
        "colour": "amber", "word": "Waits for Lena", "mark": "you", "calls": 1,
        "tip": "Which orders count?\norders #12 and the PRs on it wait for Lena, set by Stan at 09:00. Merge holds them until it is cleared.",
        "fact": {"text": "Which orders count?", "link": "https://chat.example/p1"},
        "steps": busy_steps(), "fold": busy_fold(), "review": busy_review(),
        "autoFix": true, "autoPush": false, "ticket": "ORD-5", "waitTicket": "", "sendAll": true,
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
    let card = drawn(pr(
        vec![point(
            1,
            ReadyKind::Reviewing,
            "The review runs · the review",
            "the review",
        )],
        |c| {
            c.note.background = Some(BackgroundNote {
                phase: "reviewing".into(),
                activity: BackgroundActivity {
                    asking: true,
                    ..BackgroundActivity::default()
                },
                model: Some("Opus".into()),
                session: Some("r1".into()),
                attach: Some("prw attach r1".into()),
                started_at: "2026-11-02T09:50:00Z".into(),
                queued_at: Some("2026-11-02T09:40:00Z".into()),
                begun_at: Some("2026-11-02T09:45:00Z".into()),
                ..BackgroundNote::default()
            });
            c.current = false;
        },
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
                fact("open the terminal to answer")]}}}
    }));
    assert_eq!(card.fold, whole.fold);
    assert_eq!(card.review, whole.review);
    assert_eq!(card, whole);
}

#[test]
fn a_card_with_nobody_at_work_reaches_the_window_whole() {
    let mut push = point(5, ReadyKind::Push, "Push stopped · you", "you");
    push.act = Some("Push again".into());
    push.again = ReadyAgain::Press(ReadyPress {
        word: "push-again",
        words: "Push again",
        tip: "Pushes the fixes",
    });
    let mut asked = point(7, ReadyKind::SessionCall, "Its session asks · you", "you");
    asked.words = Some("May I drop the column?".into());
    let card = drawn(pr(
        vec![
            point(7, ReadyKind::Calls, "Fix sessions ended · you", "you"),
            point(6, ReadyKind::Running, "test runs · GitHub", "GitHub"),
            push,
            asked,
            point(8, ReadyKind::Merge, "Merge · GitHub", "GitHub"),
        ],
        |c| {
            c.state = Pr::YourCall;
            c.current = false;
            c.from_reviewers = FromReviewers {
                threads: vec![comment_thread("PRRT_1", "c1", |_| {})],
                ..FromReviewers::default()
            };
            c.ended_fix = vec![OwnEndedFix {
                id: "ORD-5-orders-12-fix".into(),
                ended_at: Some("2026-11-02T09:50:00Z".into()),
            }];
            c.merge = Some(MergeLineState {
                kind: MergeLineKind::Held,
                text: "held: waits for Lena".into(),
                ..MergeLineState::default()
            });
            c.flags.draft = true;
            c.thread = Some(CardThread {
                tell: Some(TellState {
                    state: TellKind::None,
                    holds: Some("API-7".into()),
                    ..TellState::default()
                }),
                ..CardThread::default()
            });
        },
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
    let backgrounds: [(Option<BackgroundNote>, Vec<ChainSession>); 6] = [
        (None, Vec::new()),
        (
            Some(BackgroundNote {
                phase: "waiting".into(),
                ..BackgroundNote::default()
            }),
            Vec::new(),
        ),
        (
            Some(BackgroundNote {
                phase: "waiting".into(),
                model: Some("Opus".into()),
                ..BackgroundNote::default()
            }),
            Vec::new(),
        ),
        (
            Some(BackgroundNote {
                phase: "waiting".into(),
                activity: BackgroundActivity {
                    asking: true,
                    ..BackgroundActivity::default()
                },
                attach: Some("prw attach r1".into()),
                ..BackgroundNote::default()
            }),
            Vec::new(),
        ),
        (
            Some(BackgroundNote {
                phase: "waiting".into(),
                cli_name: Some("Claude".into()),
                ..BackgroundNote::default()
            }),
            Vec::new(),
        ),
        (
            Some(BackgroundNote {
                phase: "waiting".into(),
                ..BackgroundNote::default()
            }),
            vec![
                ChainSession {
                    cli_name: "Claude".into(),
                    ..ChainSession::default()
                },
                ChainSession {
                    cli_name: "Antigravity".into(),
                    ..ChainSession::default()
                },
            ],
        ),
    ];
    let pasts: [(Option<PastSession>, Option<ReviewedRun>); 5] = [
        (None, None),
        (
            Some(PastSession {
                at: Some("2026-11-02T08:00:00Z".into()),
                ..PastSession::default()
            }),
            None,
        ),
        (
            Some(PastSession {
                at: Some("2026-11-02T08:00:00Z".into()),
                why: Some("its folder is gone".into()),
                cli_name: "Claude".into(),
                ..PastSession::default()
            }),
            None,
        ),
        (Some(PastSession::default()), Some(ReviewedRun::default())),
        (
            Some(PastSession::default()),
            Some(ReviewedRun {
                steps: vec![RunStepInfo {
                    state: "done".into(),
                    ..RunStepInfo::default()
                }],
                ..ReviewedRun::default()
            }),
        ),
    ];
    let (mut bare, mut said) = (0, 0);
    for header in &headers {
        for (background, chain) in &backgrounds {
            for (past, reviewed) in &pasts {
                let mut pr = OwnCard {
                    repo: "orders".into(),
                    number: PrNumber::new(12),
                    ..OwnCard::default()
                };
                pr.note.background = background.clone();
                if !chain.is_empty() {
                    pr.sessions.provider = Some(prw_answers::cardsessions::SessionProvider {
                        sessions: chain.clone(),
                        ..prw_answers::cardsessions::SessionProvider::default()
                    });
                }
                pr.sessions.past = past.clone();
                pr.run.reviewed = reviewed.clone();
                let line = Facts::of(&pr, header, now()).typed().mac.mode;
                let drawn = MineReview::of(&pr, header, now());
                assert_eq!(drawn.is_none(), line == "none", "{header:?}: {drawn:?}");
                if drawn.is_none() {
                    bare += 1;
                } else {
                    said += 1;
                }
            }
        }
    }
    assert!(bare > 0 && said > 0, "{bare} bare, {said} with a line");
}
