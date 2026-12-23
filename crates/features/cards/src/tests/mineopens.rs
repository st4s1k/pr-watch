use std::collections::BTreeMap;

use prw_answers::cardsessions::SolveSession;
use prw_answers::reviewnote::BackgroundNote;
use prw_core::session::Kind;
use prw_pr::picture::{Picture, StaleMain, Thread};
use prw_pr::pr::Pr;
use prw_sessions::options::{Job, Pass};
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use crate::card::ThreadSaid;
use crate::cardthread::{
    CardThread, TellKind, TellState, ThreadAnswer, ThreadAnswerPart, ThreadOwner, ThreadOwnerKind,
};
use crate::items::{HandedChange, ListedFinding, SettleKind, SettleLine, SettleState};
use crate::merge_notes::{WaitAfterState, WaitMarkState, WaitState};
use crate::mergeline::{MergeLineKind, MergeLineState};
use crate::minefold::MineFold;
use crate::owncard::{OwnCan, OwnCard, OwnEndedFix, OwnReview};
use crate::push_notes::{ConflictPart, RebasePart};
use crate::ready::{ReadyKind, ReadyLine, ReadyLineState, ReadyOwner, ReadyPoint, ReadyState};
use crate::team::{FromReviewers, ReviewerThread, Team, ThreadComment};
use crate::teammate::{BehindMain, CheckRerun, CheckSession, CiState, CiSummary, FailingCheck};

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

fn open_fold(pr: &OwnCard) -> Value {
    open_answered(pr, &crate::pageheader::PageHeader::default())
}

fn open_answered(pr: &OwnCard, header: &crate::pageheader::PageHeader) -> Value {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let now = clock::parse(NOW).unwrap();
    serde_json::to_value(MineFold::of(pr, header, now)).unwrap()
}

fn card(
    findings: Vec<ListedFinding>,
    items: Vec<ReadyPoint>,
    edit: impl FnOnce(&mut OwnCard),
) -> OwnCard {
    let mut pr = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(12),
        current: true,
        head: "abcdef0123".into(),
        url: "https://github.example/12".into(),
        review: Some(OwnReview {
            head: Some("abc1234".into()),
            reviewed_at: Some("2026-11-02T09:22:00Z".into()),
            findings,
            ..OwnReview::default()
        }),
        ready: Some(ReadyState {
            missing: items.clone(),
            line: ReadyLine {
                state: ReadyLineState::Not,
                left: 1,
                checks: false,
                items,
                ..ReadyLine::default()
            },
            ..ReadyState::default()
        }),
        ..OwnCard::default()
    };
    edit(&mut pr);
    pr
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

fn finding(id: &str, edit: impl FnOnce(&mut ListedFinding)) -> ListedFinding {
    let mut found = ListedFinding {
        id: id.into(),
        severity: Some("major".into()),
        problem: Some(format!("Problem {id}. More words.")),
        file: Some("src/limits.rs".into()),
        line: Some(25),
        link: Some("https://github.example/12/files#L25".into()),
        ..ListedFinding::default()
    };
    edit(&mut found);
    found
}

fn row<'a>(fold: &'a Value, id: &str) -> &'a Value {
    let rows = fold["rows"].as_array().unwrap();
    rows.iter()
        .find(|row| row["id"] == id)
        .unwrap_or_else(|| panic!("no row {id}: {fold}"))
}

fn said(who: &str, minute: u32, text: &str) -> ThreadAnswer {
    ThreadAnswer {
        who: who.into(),
        at: Some(format!("2026-11-02T09:{minute:02}:00Z")),
        parts: vec![ThreadAnswerPart::Text { text: text.into() }],
    }
}

fn opens_of(pr: &OwnCard, id: &str) -> Value {
    row(&open_fold(pr), id)["opens"].clone()
}

fn findings_point() -> Vec<ReadyPoint> {
    vec![point(1, ReadyKind::Findings, "findings · you", "you")]
}

#[test]
fn a_finding_opens_to_its_debate_owner_and_newest_three_replies() {
    let mut lines: Vec<ThreadAnswer> = (1..=5)
        .map(|n| said("review", 50 + n, &format!("reply {n}")))
        .collect();
    lines[4] = said("API-12", 57, "use `retry()` and **stop** at 3");
    let pr = card(vec![finding("f1", |_| {})], findings_point(), |pr| {
        pr.settle = SettleState {
            findings: BTreeMap::from([(
                "f1".to_string(),
                SettleLine {
                    kind: SettleKind::Agreed,
                    text: "agreed: fix it".into(),
                    review: String::new(),
                    session: String::new(),
                },
            )]),
            top: String::new(),
        };
        pr.thread = Some(CardThread {
            threads: BTreeMap::from([("f1".to_string(), lines)]),
            owners: BTreeMap::from([(
                "f1".to_string(),
                ThreadOwner {
                    kind: ThreadOwnerKind::OnIt,
                    who: "API-12-orders".into(),
                    since: Some("2026-11-02T09:57:00Z".into()),
                    ..ThreadOwner::default()
                },
            )]),
            ..CardThread::default()
        });
    });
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
    let pr = card(vec![finding("f1", |_| {})], findings_point(), |pr| {
        pr.thread = Some(CardThread {
            threads: BTreeMap::from([("f1".to_string(), lines)]),
            ..CardThread::default()
        });
    });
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
    let items = vec![point(7, ReadyKind::Calls, "1 call · you", "you")];
    let fold = open_fold(&card(vec![finding("f1", |_| {})], items, |pr| {
        pr.settle = SettleState {
            findings: BTreeMap::from([(
                "f1".to_string(),
                SettleLine {
                    kind: SettleKind::Call,
                    text: "your call".into(),
                    review: "keep it".into(),
                    session: "drop it".into(),
                },
            )]),
            top: String::new(),
        };
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::Telling,
                name: Some("API-12-orders".into()),
                session: Some("s1".into()),
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    }));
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
    let found = vec![
        finding("f1", |_| {}),
        finding("f2", |_| {}),
        finding("f3", |_| {}),
    ];
    let items = vec![
        point(1, ReadyKind::Findings, "findings · you", "you"),
        point(7, ReadyKind::Calls, "1 call · you", "you"),
    ];
    let fold = open_fold(&card(found, items, |pr| {
        pr.settle = SettleState {
            findings: BTreeMap::from([(
                "f3".to_string(),
                SettleLine {
                    kind: SettleKind::Call,
                    text: "your call".into(),
                    review: String::new(),
                    session: String::new(),
                },
            )]),
            top: String::new(),
        };
        pr.thread = Some(CardThread {
            told: BTreeMap::from([("f2".to_string(), "2026-11-02T09:55:00Z".to_string())]),
            ..CardThread::default()
        });
    }));
    let send = |id: &str| row(&fold, id)["opens"]["send"].clone();
    assert_eq!(send("f1"), true);
    assert_eq!(send("f2"), false, "told by itself, no answer yet");
    assert_eq!(send("f3"), false, "a call goes to you");
}

#[test]
fn fix_carries_its_part_and_fields_with_no_open_field() {
    let found = vec![
        finding("f1", |f| f.fix = Some("stop at 3".into())),
        finding("f3", |f| {
            f.fix = Some("stop at 5".into());
            f.fallback = Some("return".into());
            f.stays = Some("the limit".into());
        }),
    ];
    let items = vec![
        point(1, ReadyKind::Findings, "findings · you", "you"),
        point(7, ReadyKind::Calls, "1 call · you", "you"),
    ];
    let pr = card(found, items, |pr| {
        pr.settle = SettleState {
            findings: BTreeMap::from([(
                "f3".to_string(),
                SettleLine {
                    kind: SettleKind::Call,
                    text: "your call".into(),
                    review: String::new(),
                    session: String::new(),
                },
            )]),
            top: String::new(),
        };
    });
    let fold = open_fold(&pr);
    let fix = |fold: &Value, id: &str| row(fold, id)["opens"]["fix"].clone();
    assert!(fix(&fold, "f3").get("open").is_none());
    assert!(fix(&fold, "f1").get("open").is_none());
    assert_eq!(fix(&fold, "f3")["part"], "fix abc1234 f3");
    assert_eq!(fix(&fold, "f3")["key"], "orders#12 abc1234 f3");
    assert_eq!(fix(&fold, "f3")["stays"], "the limit");
    assert_eq!(fix(&fold, "f1")["words"], "The fix");

    let plain = open_fold(&card(vec![finding("f2", |_| {})], findings_point(), |_| {}));
    assert_eq!(
        row(&plain, "f2")["opens"]["fix"],
        json!(null),
        "no fix, no fold"
    );
}

fn thread(edit: impl FnOnce(&mut ReviewerThread)) -> ReviewerThread {
    let mut thread = ReviewerThread {
        id: "PRRT_1".into(),
        label: Some("c1".into()),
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

fn comment_fold(thread: ReviewerThread) -> Value {
    let items = vec![point(2, ReadyKind::Comments, "1 comment · you", "you")];
    open_fold(&card(Vec::new(), items, |pr| {
        pr.from_reviewers = FromReviewers {
            threads: vec![thread],
            ..FromReviewers::default()
        };
    }))
}

#[test]
fn a_comments_reply_is_posted_only_once_its_fix_is_pushed() {
    let word = |pushed: Option<&str>, posted: Option<&str>| ThreadSaid {
        state: "fixed".into(),
        why: "it reuses it now".into(),
        reply: "Reused it.".into(),
        pushed: pushed.map(str::to_string),
        posted: posted.map(str::to_string),
        unsure: false,
    };
    let draft = |thread: ReviewerThread| row(&comment_fold(thread), "c1")["opens"]["draft"].clone();

    let staged = draft(thread(|t| t.said = Some(word(None, None))));
    assert_eq!(staged["head"], "reply to post once the fix is pushed");
    assert_eq!(staged["post"], json!(null), "no Post yet");

    let pushed = draft(thread(|t| t.said = Some(word(Some("4a1b2c3d4e"), None))));
    assert_eq!(pushed["head"], "reply to post");
    assert_eq!(pushed["post"]["thread"], "PRRT_1");
    assert_eq!(pushed["text"], "Reused it.");

    let posted = draft(thread(|t| {
        t.said = Some(word(Some("4a1b2c3d4e"), Some("2026-11-02T09:40:00Z")));
    }));
    assert_eq!(posted["head"], "your reply, posted 09:40");
    assert_eq!(posted["post"], json!(null));

    let answered = comment_fold(thread(|t| {
        t.said = Some(word(None, None));
        t.answered = true;
    }));
    assert!(
        answered["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|one| one["id"] != "c1"),
        "you replied last: the comment is answered, no row, no draft, no Post"
    );
    assert_eq!(draft(thread(|_| {})), json!(null), "nothing drafted");

    let shown = comment_fold(thread(|t| {
        t.said = Some(word(Some("4a1b2c3d4e"), None));
        t.outdated = true;
    }));
    let words = &row(&shown, "c1")["opens"]["state"];
    assert_eq!(words["outdated"], true);
    assert_eq!(
        words["said"],
        json!({"look": "fixed", "text": "fixed, pushed 4a1b2c3 · it reuses it now"})
    );

    let moved = comment_fold(thread(|t| {
        t.said = Some(word(None, None));
        t.outdated = true;
    }));
    assert_eq!(
        row(&moved, "c1")["opens"]["state"]["said"]["text"],
        "fixed, staged · it reuses it now",
        "a word is staged until it is pushed, whatever head it was said at"
    );
}

#[test]
fn a_comment_opens_in_full_with_its_place_and_the_newest_replies_after_its_first() {
    let comments: Vec<ThreadComment> = (0..3)
        .map(|n| ThreadComment {
            by: "lena".into(),
            at: format!("2026-11-02T09:3{n}:00Z"),
            text: format!("Comment {n}"),
            ..ThreadComment::default()
        })
        .collect();
    let fold = comment_fold(thread(|t| t.comments = comments));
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
    let call = ReviewerThread {
        id: "PRRT_1".into(),
        label: Some("c1".into()),
        by: "lena".into(),
        said: Some(ThreadSaid {
            state: "your call".into(),
            ..ThreadSaid::default()
        }),
        comments: vec![ThreadComment {
            by: "lena".into(),
            text: "Why not reuse it?".into(),
            ..ThreadComment::default()
        }],
        ..ReviewerThread::default()
    };
    let plain = ReviewerThread {
        id: "PRRT_2".into(),
        label: Some("c2".into()),
        by: "sam".into(),
        comments: vec![ThreadComment {
            by: "sam".into(),
            text: "Rename it.".into(),
            ..ThreadComment::default()
        }],
        ..ReviewerThread::default()
    };
    let answered = ReviewerThread {
        id: "PRRT_3".into(),
        label: Some("c3".into()),
        by: "kim".into(),
        answered: true,
        comments: vec![ThreadComment {
            by: "kim".into(),
            text: "Done?".into(),
            ..ThreadComment::default()
        }],
        ..ReviewerThread::default()
    };
    let items = vec![
        point(2, ReadyKind::Comments, "1 comment · you", "you"),
        point(7, ReadyKind::Calls, "Fix sessions ended · you", "you"),
    ];
    let fold = open_fold(&card(Vec::new(), items, |pr| {
        pr.state = Pr::YourCall;
        pr.from_reviewers = FromReviewers {
            threads: vec![call, plain, answered],
            ..FromReviewers::default()
        };
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::None,
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    }));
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
    let call = thread(|t| {
        t.id = "PRRT_1".into();
        t.label = Some("c1".into());
        t.url = "https://github.com/acme/api/pull/191#discussion_r1".into();
        t.said = Some(ThreadSaid {
            state: "your call".into(),
            why: "Did anyone change the org by hand?".into(),
            ..ThreadSaid::default()
        });
    });
    let plain = thread(|t| {
        t.id = "PRRT_2".into();
        t.label = Some("c2".into());
        t.url = "https://github.com/acme/api/pull/191#discussion_r2".into();
        t.comments = vec![ThreadComment {
            by: "sam".into(),
            at: "2026-11-02T09:32:00Z".into(),
            text: "Rename it.".into(),
            ..ThreadComment::default()
        }];
    });
    let items = vec![point(
        7,
        ReadyKind::Calls,
        "1 fix session ended · you",
        "you",
    )];

    let one_comment = open_fold(&card(Vec::new(), items.clone(), |pr| {
        pr.state = Pr::YourCall;
        pr.from_reviewers = FromReviewers {
            threads: vec![call.clone()],
            ..FromReviewers::default()
        };
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::None,
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    }));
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

    let two_comments = open_fold(&card(Vec::new(), items, |pr| {
        pr.state = Pr::YourCall;
        pr.from_reviewers = FromReviewers {
            threads: vec![call, plain],
            ..FromReviewers::default()
        };
        pr.ended_fix = vec![OwnEndedFix {
            id: "PRJ-191-api-191-fix".into(),
            ended_at: Some("2026-11-02T09:50:00Z".into()),
        }];
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::None,
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    }));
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
    let answered = thread(|t| {
        t.id = "PRRT_3".into();
        t.answered = true;
    });
    let items = vec![point(
        7,
        ReadyKind::Calls,
        "Fix sessions ended · you",
        "you",
    )];
    let fold = open_fold(&card(Vec::new(), items, |pr| {
        pr.state = Pr::YourCall;
        pr.from_reviewers = FromReviewers {
            threads: vec![answered],
            ..FromReviewers::default()
        };
        pr.thread = Some(CardThread {
            tell: Some(TellState {
                state: TellKind::None,
                ..TellState::default()
            }),
            ..CardThread::default()
        });
    }));
    let ended = row(&fold, "ended");
    assert_eq!(ended["title"], "Fix sessions ended");
    assert_eq!(ended["body"], false);
    assert!(ended["opens"].is_null());
}

#[test]
fn a_stuck_owner_offers_its_window_only_for_a_session_it_started() {
    let owner = ThreadOwner {
        kind: ThreadOwnerKind::Stuck,
        who: "API-12-orders".into(),
        since: Some("2026-11-02T09:38:00Z".into()),
        acts: Some(ThreadOwnerKind::Stuck),
        ids: vec!["f1".into(), "f2".into()],
        nudged: Some("2026-11-02T09:48:00Z".into()),
        ..ThreadOwner::default()
    };
    let line = |state: TellKind| {
        let fold = open_fold(&card(vec![finding("f1", |_| {})], findings_point(), |pr| {
            pr.thread = Some(CardThread {
                tell: Some(TellState {
                    state,
                    session: Some("s1".into()),
                    name: Some("API-12-orders".into()),
                    ..TellState::default()
                }),
                owners: BTreeMap::from([("f1".to_string(), owner.clone())]),
                ..CardThread::default()
            });
        }));
        row(&fold, "f1")["opens"]["owner"].clone()
    };
    let started = line(TellKind::Started);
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
        line(TellKind::Telling)["acts"],
        json!([]),
        "a window it did not start cannot be opened here"
    );
}

fn failing_card(check: FailingCheck, edit: impl FnOnce(&mut OwnCard)) -> OwnCard {
    let items = vec![point(6, ReadyKind::Failing, "1 failing check · you", "you")];
    card(Vec::new(), items, |pr| {
        pr.ci = CiSummary {
            state: CiState::Red,
            failing: vec![check],
            ..CiSummary::default()
        };
        edit(pr);
    })
}

fn red_test(edit: impl FnOnce(&mut FailingCheck)) -> FailingCheck {
    let mut check = FailingCheck {
        name: "test".into(),
        required: true,
        url: "https://github.example/job/1".into(),
        at: "2026-11-02T09:42:00Z".into(),
        run: Some("1".into()),
        can_rerun: true,
        ..FailingCheck::default()
    };
    edit(&mut check);
    check
}

#[test]
fn a_failing_check_opens_to_its_line_rerun_owner_word_and_reading() {
    let shown = failing_card(red_test(|_| {}), |pr| {
        pr.head = "abc1234".into();
        pr.review = Some(OwnReview {
            head: Some("old0000".into()),
            ..OwnReview::default()
        });
        pr.thread = Some(CardThread {
            threads: BTreeMap::from([(
                "check:test".to_string(),
                vec![said("API-12", 55, "noted, no change")],
            )]),
            owners: BTreeMap::from([(
                "check:test".to_string(),
                ThreadOwner {
                    kind: ThreadOwnerKind::OnIt,
                    who: "API-12-orders".into(),
                    since: Some("2026-11-02T09:57:00Z".into()),
                    ..ThreadOwner::default()
                },
            )]),
            ..CardThread::default()
        });
    });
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
        red_test(|c| {
            c.required = false;
            c.run = None;
            c.can_rerun = false;
        }),
        |_| {},
    );
    let soft = &open_fold(&optional)["soft"]["rows"][0]["opens"];
    assert_eq!(soft["required"], false);
    assert_eq!(soft["rerun"]["state"], "", "no run to run again, no button");
}

#[test]
fn a_rerun_says_who_ran_it_and_how_it_ended() {
    let at = "2026-11-02T09:50:00Z";
    let run = |rerun: CheckRerun, check_at: Option<&str>| -> Value {
        let check = red_test(|c| {
            if let Some(ts) = check_at {
                c.at = ts.into();
            }
            c.rerun = Some(rerun);
        });
        let fold = open_fold(&failing_card(check, |_| {}));
        row(&fold, "check:test")["opens"].clone()
    };
    let yours = run(
        CheckRerun {
            at: at.into(),
            ok: true,
            why: String::new(),
            by: "you".into(),
        },
        None,
    );
    assert_eq!(yours["rerun"]["state"], "running", "your re-run runs");
    assert_eq!(yours["rerun"]["started"], "09:50");
    assert!(yours["ran"].is_null(), "yours is on the check's line only");

    let app = run(
        CheckRerun {
            at: at.into(),
            ok: true,
            why: String::new(),
            by: "app".into(),
        },
        None,
    );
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
        CheckRerun {
            at: "2026-11-02T09:30:00Z".into(),
            ok: true,
            why: String::new(),
            by: "app".into(),
        },
        Some("2026-11-02T09:42:00Z"),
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
        CheckRerun {
            at: at.into(),
            ok: false,
            why: String::new(),
            by: "app".into(),
        },
        None,
    );
    assert_eq!(
        refused["ran"]["text"],
        "PR Watch could not run it again: GitHub refused"
    );
    assert_eq!(refused["ran"]["tone"], "amber");
    let said_why = run(
        CheckRerun {
            at: at.into(),
            ok: false,
            why: "too old".into(),
            by: "app".into(),
        },
        None,
    );
    assert_eq!(
        said_why["ran"]["text"],
        "PR Watch could not run it again: too old"
    );
}

#[test]
fn the_check_session_that_looked_and_told_you_is_named() {
    let session = CheckSession {
        name: session_id(Kind::Check, "ORD-5", "orders", "167"),
        at: "2026-11-02T09:10:00Z".into(),
    };
    let fold = open_fold(&failing_card(
        red_test(|c| c.session = Some(session)),
        |_| {},
    ));
    let told = &row(&fold, "check:test")["opens"]["told"];
    assert_eq!(
        told["name"],
        session_id(Kind::Check, "ORD-5", "orders", "167")
    );
    assert_eq!(told["at"], "09:10");
    let fold = open_fold(&failing_card(red_test(|_| {}), |_| {}));
    assert!(row(&fold, "check:test")["opens"]["told"].is_null());
}

fn handed_card(change: HandedChange) -> OwnCard {
    let items = vec![point(9, ReadyKind::Change, "1 change handed · you", "you")];
    card(Vec::new(), items, |pr| pr.handed = vec![change])
}

const SOLVE: &str = "Rebase on main and solve the conflicts. It conflicts in src/a/one.rs, src/b/two.rs. Keep both tests. Run exactly: git rebase 0123456789abcdef0123456789abcdef01234567";

#[test]
fn a_handed_change_opens_to_its_words_files_and_command() {
    let change = HandedChange {
        id: "h1".into(),
        closed: None,
        what: SOLVE.into(),
        why: "https://chat.example/p1".into(),
        by: "API-10-orders".into(),
        finding: String::new(),
        at: "2026-11-02T09:20:00Z".into(),
        open: true,
        done: None,
    };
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
    let change = HandedChange {
        id: "h2".into(),
        closed: None,
        what: "Name the key after the order".into(),
        why: "the lock waits".into(),
        by: "API-10-orders".into(),
        finding: String::new(),
        at: "2026-11-02T09:20:00Z".into(),
        open: true,
        done: None,
    };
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
    let bare = HandedChange {
        id: "h3".into(),
        closed: None,
        what: "Drop it".into(),
        why: String::new(),
        by: "API-10-orders".into(),
        finding: String::new(),
        at: "2026-11-02T09:20:00Z".into(),
        open: true,
        done: None,
    };
    let fold = open_fold(&handed_card(bare));
    assert!(row(&fold, "h3")["opens"]["why"].is_null());
}

fn behind_card(kind: ReadyKind, behind: BehindMain, edit: impl FnOnce(&mut OwnCard)) -> OwnCard {
    let items = vec![point(8, kind, "behind · you", "you")];
    let can = if kind == ReadyKind::Conflict {
        OwnCan {
            solve: true,
            rebase: false,
        }
    } else {
        OwnCan {
            solve: false,
            rebase: true,
        }
    };
    card(Vec::new(), items, |pr| {
        pr.state = Pr::BehindMain;
        pr.can = can;
        pr.behind_main = Some(behind);
        edit(pr);
    })
}

fn behind_of(shown: &OwnCard, header: &crate::pageheader::PageHeader, id: &str) -> Value {
    row(&open_answered(shown, header), id)["opens"].clone()
}

#[test]
fn the_conflict_and_behind_rows_open_to_the_branch_line() {
    let default = crate::pageheader::PageHeader::default();
    let conflict = BehindMain {
        main: "a2f10b0".parse().ok(),
        conflicts: true,
        ..BehindMain::default()
    };
    let shown = behind_card(ReadyKind::Conflict, conflict.clone(), |pr| {
        pr.conflict = Some(ConflictPart {
            files: vec!["src/a.rs".into(), "src/b.rs".into()],
        });
        pr.stale_main = Some(StaleMain {
            state: "red".into(),
            text: "Stale main".into(),
            ..StaleMain::default()
        });
        pr.url = "https://github.example/12".into();
    });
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

    let solving = behind_card(ReadyKind::Conflict, conflict, |pr| {
        pr.sessions.solve = Some(SolveSession {
            who: "API-3-orders".into(),
            at: Some("2026-11-02T09:00:00Z".into()),
        });
    });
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
    let behind = BehindMain {
        main: "a2f10b0".parse().ok(),
        behind: 3,
        ..BehindMain::default()
    };
    let shown = behind_card(ReadyKind::Behind, behind, |pr| pr.commits = Some(2));
    let opens = behind_of(&shown, &default, "behind-behind · you");
    assert_eq!(opens["what"], "Behind main");
    assert_eq!(
        opens["tail"],
        " (a2f10b0): 3 commits of main are not in this branch."
    );
    assert_eq!(opens["commits"], "2 commits: fold them into one");
    assert_eq!(opens["quiet"], false);
    assert!(opens["solve"].is_null());

    let one = BehindMain {
        main: "a2f10b0".parse().ok(),
        behind: 1,
        branch: "feature/x".into(),
        pr: Some(PrNumber::new(72)),
        ..BehindMain::default()
    };
    let opens = behind_of(
        &behind_card(ReadyKind::Behind, one, |pr| pr.commits = Some(1)),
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

    let none = BehindMain {
        main: "a2f10b0".parse().ok(),
        ..BehindMain::default()
    };
    let opens = behind_of(
        &behind_card(ReadyKind::Behind, none, |_| {}),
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
    let behind = BehindMain {
        main: "a2f10b0".parse().ok(),
        behind: 3,
        ..BehindMain::default()
    };
    let id = "behind-behind · you";
    let shown = behind_card(ReadyKind::Behind, behind.clone(), |_| {});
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

    let reviewing = behind_card(ReadyKind::Behind, behind.clone(), |pr| {
        pr.note.background = Some(BackgroundNote {
            phase: "reviewing".into(),
            ..BackgroundNote::default()
        });
    });
    let now = &behind_of(&reviewing, &default, id)["now"];
    assert_eq!(now["disabled"], true);
    assert_eq!(
        now["title"],
        "Its private review runs now: rebase it once that is done"
    );

    let fork = behind_card(ReadyKind::Behind, behind, |pr| {
        pr.own_flags.fork = true;
        pr.can = OwnCan {
            solve: false,
            rebase: false,
        };
    });
    assert!(
        behind_of(&fork, &default, id)["now"].is_null(),
        "a fork's is not rebased here"
    );
}

#[test]
fn a_skipped_rebase_says_why_with_its_details_and_auto_rebase_says_when_it_comes() {
    let default = crate::pageheader::PageHeader::default();
    let behind = BehindMain {
        main: "a2f10b0".parse().ok(),
        behind: 3,
        ..BehindMain::default()
    };
    let id = "behind-behind · you";
    let shown = behind_card(ReadyKind::Behind, behind.clone(), |pr| {
        pr.rebase = Some(RebasePart {
            state: "skipped".into(),
            text: "not rebased: the check failed".into(),
            at: "2026-11-02T09:30:00Z".into(),
            detail: "last lines".into(),
            ..RebasePart::default()
        });
        pr.head = "abcdef0123".into();
    });
    let fold = open_answered(&shown, &default);
    let note = &row(&fold, id)["opens"]["note"];
    assert_eq!(note["kind"], "skipped");
    assert_eq!(note["text"], "the check failed");
    assert_eq!(note["at"], "09:30");
    assert_eq!(note["detail"], "last lines");
    assert_eq!(note["part"], "rebase abcdef0123");
    assert!(note.get("open").is_none());

    let plain = behind_card(ReadyKind::Behind, behind, |_| {});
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

fn wait_card(kind: ReadyKind, wait: WaitState) -> OwnCard {
    let items = vec![point(4, kind, "waits · Lena", "Lena")];
    card(Vec::new(), items, |pr| pr.wait = wait)
}

#[test]
fn a_wait_row_opens_to_the_mark_with_clear_and_a_closed_after() {
    let mark = WaitMarkState {
        who: "Lena".into(),
        what: "which orders count as gifts?".into(),
        link: "https://chat.example/p1".into(),
        pr: Some("orders#12".into()),
        ticket: "ORD-5".into(),
        by: "Stan".into(),
        at: "2026-11-02T09:00:00Z".into(),
        ..WaitMarkState::default()
    };
    let shown = wait_card(
        ReadyKind::Wait,
        WaitState {
            mark: Some(mark),
            after: None,
        },
    );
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
        json!({"url": "https://chat.example/p1", "name": "link"})
    );
    assert_eq!(
        line["by"],
        "orders #12 and the PRs on it · set by Stan, 09:00"
    );

    let shown = wait_card(
        ReadyKind::Go,
        WaitState {
            mark: Some(WaitMarkState {
                yours: true,
                ticket: "ORD-5".into(),
                link: "https://chat.example/p2".into(),
                ..WaitMarkState::default()
            }),
            ..WaitState::default()
        },
    );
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

    let open_after = WaitState {
        after: Some(WaitAfterState {
            pr: "orders#11".into(),
        }),
        ..WaitState::default()
    };
    let opens = &opens_of(
        &wait_card(ReadyKind::After, open_after),
        "after-waits · Lena",
    );
    assert!(
        opens.is_null(),
        "a kind with no body of its own stays empty"
    );
}

#[test]
fn a_merge_row_opens_to_merges_line() {
    let items = vec![point(8, ReadyKind::Merge, "Merge · GitHub", "GitHub")];
    let shown = card(Vec::new(), items.clone(), |pr| {
        pr.merge = Some(MergeLineState {
            kind: MergeLineKind::Held,
            text: "held: waits for Lena".into(),
            ..MergeLineState::default()
        });
    });
    let opens = &opens_of(&shown, "merge-Merge · GitHub");
    assert_eq!(
        opens,
        &json!({"kind": "merge", "line": {"kind": "held", "text": "held: waits for Lena"}})
    );
    let quiet = card(Vec::new(), items, |pr| {
        pr.merge = Some(MergeLineState {
            kind: MergeLineKind::Held,
            text: String::new(),
            ..MergeLineState::default()
        });
    });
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
        ThreadSaid {
            state: "fixed".into(),
            why: "it reuses it now".into(),
            reply: "Reused it.".into(),
            posted: None,
            pushed: Some("4a1b2c3d4e".into()),
            unsure: false,
        },
    );
    let items = vec![point(2, ReadyKind::Comments, "1 comment · you", "you")];
    open_fold(&card(Vec::new(), items, |pr| {
        pr.from_reviewers = Team::new(&made).build();
    }))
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
        let check = red_test(|c| {
            c.at = ended.into();
            c.rerun = Some(CheckRerun {
                at: asked.into(),
                ok: true,
                why: String::new(),
                by: "you".into(),
            });
        });
        let fold = open_fold(&failing_card(check, |_| {}));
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
    for since in [None, Some(""), Some("garbage")] {
        let owner = ThreadOwner {
            kind: ThreadOwnerKind::Stuck,
            who: "API-12-orders".into(),
            since: since.map(str::to_string),
            acts: Some(ThreadOwnerKind::Stuck),
            ids: vec!["f1".into()],
            nudged: Some("2026-11-02T09:48:00Z".into()),
            ..ThreadOwner::default()
        };
        let pr = card(vec![finding("f1", |_| {})], findings_point(), |pr| {
            pr.thread = Some(CardThread {
                tell: Some(TellState {
                    state: TellKind::Started,
                    session: Some("s1".into()),
                    name: Some("API-12-orders".into()),
                    ..TellState::default()
                }),
                owners: BTreeMap::from([("f1".to_string(), owner)]),
                ..CardThread::default()
            });
        });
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
    let stuck = |id: &str, since: &str| ThreadOwner {
        kind: ThreadOwnerKind::Stuck,
        who: "API-12-orders".into(),
        since: Some(since.into()),
        acts: Some(ThreadOwnerKind::Stuck),
        ids: vec![id.into()],
        ..ThreadOwner::default()
    };
    for (since, words) in [
        ("2026-11-02T09:31:00Z", "29 min"),
        ("2026-11-02T09:00:00Z", "1 h"),
        ("2026-10-30T10:00:00Z", "3 d"),
        ("2026-10-24T10:00:00Z", "1 w"),
    ] {
        let owners = BTreeMap::from([
            ("f1".to_string(), stuck("f1", "2026-11-02T09:55:00Z")),
            ("f2".to_string(), stuck("f2", since)),
        ]);
        let fold = open_fold(&card(
            vec![finding("f1", |_| {}), finding("f2", |_| {})],
            findings_point(),
            |pr| {
                pr.thread = Some(CardThread {
                    tell: Some(TellState {
                        state: TellKind::Started,
                        session: Some("s1".into()),
                        name: Some("API-12-orders".into()),
                        ..TellState::default()
                    }),
                    owners,
                    ..CardThread::default()
                });
            },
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
    let items = vec![point(1, ReadyKind::Finding, "missing · you", "you")];
    let pr = card(Vec::new(), items, |_| {});
    let fold = open_fold(&pr);
    let missing = row(&fold, "finding-missing · you");
    assert_eq!(missing["body"], false);
    assert!(missing["opens"].is_null());
}

#[test]
fn every_fold_opens_variant_round_trips_through_json_identically() {
    use prw_answers::foldopens::FoldOpens;

    let mut session_call_pt = point(7, ReadyKind::SessionCall, "session asks · you", "you");
    session_call_pt.words = Some("Which branch?".into());
    let cases: Vec<(&str, Value)> = vec![
        (
            "finding",
            opens_of(
                &card(
                    vec![finding("f1", |f| {
                        f.fix = Some("stop at 3".into());
                        f.why = "limit".into();
                    })],
                    vec![point(7, ReadyKind::Calls, "1 call · you", "you")],
                    |pr| {
                        pr.settle = SettleState {
                            findings: BTreeMap::from([(
                                "f1".to_string(),
                                SettleLine {
                                    kind: SettleKind::Call,
                                    text: "your call".into(),
                                    review: "keep".into(),
                                    session: "drop".into(),
                                },
                            )]),
                            top: String::new(),
                        };
                        pr.thread = Some(CardThread {
                            tell: Some(TellState {
                                state: TellKind::Started,
                                name: Some("API-12-orders".into()),
                                session: Some("s1".into()),
                                ..TellState::default()
                            }),
                            threads: BTreeMap::from([(
                                "f1".to_string(),
                                vec![said("review", 55, "use `x` and **y**")],
                            )]),
                            owners: BTreeMap::from([(
                                "f1".to_string(),
                                ThreadOwner {
                                    kind: ThreadOwnerKind::OnIt,
                                    who: "API-12-orders".into(),
                                    since: Some("2026-11-02T09:57:00Z".into()),
                                    ..ThreadOwner::default()
                                },
                            )]),
                            ..CardThread::default()
                        });
                    },
                ),
                "f1",
            ),
        ),
        (
            "settledfinding",
            serde_json::to_value(crate::mineopens::settled_body(
                &card(
                    vec![finding("f1", |f| f.mark = "fixed".into())],
                    Vec::new(),
                    |pr| {
                        pr.settle = SettleState {
                            findings: BTreeMap::from([(
                                "f1".to_string(),
                                SettleLine {
                                    kind: SettleKind::Agreed,
                                    text: "agreed: fixed".into(),
                                    review: String::new(),
                                    session: String::new(),
                                },
                            )]),
                            top: String::new(),
                        };
                    },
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
                &comment_fold(thread(|t| {
                    t.said = Some(ThreadSaid {
                        state: "fixed".into(),
                        why: "done".into(),
                        reply: "Done.".into(),
                        pushed: Some("4a1b2c3d4e".into()),
                        posted: None,
                        unsure: false,
                    });
                })),
                "c1",
            )["opens"]
                .clone(),
        ),
        (
            "ended",
            row(
                &open_fold(&card(
                    Vec::new(),
                    vec![point(
                        7,
                        ReadyKind::Calls,
                        "1 fix session ended · you",
                        "you",
                    )],
                    |pr| {
                        pr.state = Pr::YourCall;
                        pr.from_reviewers = FromReviewers {
                            threads: vec![thread(|_| {})],
                            ..FromReviewers::default()
                        };
                        pr.ended_fix = vec![OwnEndedFix {
                            id: "s1".into(),
                            ended_at: Some("2026-11-02T09:50:00Z".into()),
                        }];
                        pr.thread = Some(CardThread {
                            tell: Some(TellState {
                                state: TellKind::None,
                                ..TellState::default()
                            }),
                            ..CardThread::default()
                        });
                    },
                )),
                "ended",
            )["opens"]
                .clone(),
        ),
        (
            "check",
            row(
                &open_fold(&failing_card(
                    red_test(|c| {
                        c.session = Some(CheckSession {
                            name: "s1".into(),
                            at: "2026-11-02T09:10:00Z".into(),
                        });
                    }),
                    |pr| {
                        pr.thread = Some(CardThread {
                            threads: BTreeMap::from([(
                                "check:test".to_string(),
                                vec![said("API-12", 55, "noted")],
                            )]),
                            owners: BTreeMap::from([(
                                "check:test".to_string(),
                                ThreadOwner {
                                    kind: ThreadOwnerKind::OnIt,
                                    who: "API-12-orders".into(),
                                    since: Some("2026-11-02T09:57:00Z".into()),
                                    ..ThreadOwner::default()
                                },
                            )]),
                            ..CardThread::default()
                        });
                    },
                )),
                "check:test",
            )["opens"]
                .clone(),
        ),
        (
            "conflict",
            behind_of(
                &behind_card(
                    ReadyKind::Conflict,
                    BehindMain {
                        main: "a2f10b0".parse().ok(),
                        conflicts: true,
                        ..BehindMain::default()
                    },
                    |pr| {
                        pr.conflict = Some(ConflictPart {
                            files: vec!["src/a.rs".into()],
                        });
                        pr.stale_main = Some(StaleMain {
                            state: "red".into(),
                            text: "Stale main".into(),
                            ..StaleMain::default()
                        });
                    },
                ),
                &crate::pageheader::PageHeader::default(),
                "conflict",
            ),
        ),
        (
            "behind",
            behind_of(
                &behind_card(
                    ReadyKind::Behind,
                    BehindMain {
                        main: "a2f10b0".parse().ok(),
                        behind: 3,
                        ..BehindMain::default()
                    },
                    |pr| pr.commits = Some(2),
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
                    ReadyKind::Wait,
                    WaitState {
                        mark: Some(WaitMarkState {
                            who: "Lena".into(),
                            what: "hold".into(),
                            ticket: "ORD-5".into(),
                            ..WaitMarkState::default()
                        }),
                        ..WaitState::default()
                    },
                ),
                "wait-waits · Lena",
            ),
        ),
        (
            "change",
            row(
                &open_fold(&handed_card(HandedChange {
                    id: "h1".into(),
                    closed: None,
                    what: SOLVE.into(),
                    why: "https://chat.example/p1".into(),
                    by: "API-10".into(),
                    finding: String::new(),
                    at: "2026-11-02T09:20:00Z".into(),
                    open: true,
                    done: None,
                })),
                "h1",
            )["opens"]
                .clone(),
        ),
        (
            "merge",
            opens_of(
                &card(
                    Vec::new(),
                    vec![point(8, ReadyKind::Merge, "Merge · GitHub", "GitHub")],
                    |pr| {
                        pr.merge = Some(MergeLineState {
                            kind: MergeLineKind::Held,
                            text: "held: waits for Lena".into(),
                            ..MergeLineState::default()
                        });
                    },
                ),
                "merge-Merge · GitHub",
            ),
        ),
        (
            "sessioncall",
            opens_of(
                &card(Vec::new(), vec![session_call_pt], |_| {}),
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
