use std::collections::BTreeMap;

use prw_answers::cardrun::{DidEntry, ReviewedRun, RunStepInfo};
use prw_answers::cardsessions::{LiveSession, PastSession};
use prw_answers::did::DidPart;
use prw_answers::myprs::{Band, Count, StoppedInfo, TicketClaim};
use prw_pr::pr::Pr;
use prw_types::PrNumber;

use super::MineBand;
use crate::cardthread::{CardThread, TellKind, TellState, TellTold, ThreadOwner, ThreadOwnerKind};
use crate::items::{CardCall, ListedFinding};
use crate::merge_notes::WaitMarkState;
use crate::minestate::{Kind, MineState};
use crate::owncard::{OwnCan, OwnCard, OwnReview, OwnStopped};
use crate::pageheader::PageHeader;
use crate::ready::{ReadyKind, ReadyLine, ReadyLineState, ReadyOwner, ReadyPoint, ReadyState};
use crate::teammate::BehindMain;

fn behind_pr(number: u64) -> OwnCard {
    OwnCard {
        repo: "api".into(),
        number: PrNumber::new(number),
        title: "PR".into(),
        behind_main: Some(BehindMain {
            branch: "main".into(),
            main: "a2f10b0".parse().ok(),
            ..BehindMain::default()
        }),
        can: OwnCan {
            solve: false,
            rebase: true,
        },
        thread: Some(CardThread {
            tell: Some(TellState {
                state: TellKind::Stopped,
                name: Some("API-12-api".into()),
                session: Some("s12".into()),
                ..TellState::default()
            }),
            ..CardThread::default()
        }),
        review: Some(OwnReview::default()),
        ..OwnCard::default()
    }
}

fn answer() -> Vec<OwnCard> {
    vec![behind_pr(1), behind_pr(2)]
}

#[test]
fn the_window_band_carries_what_the_window_draws_on_each_card() {
    let band = MineBand::window(&PageHeader::calm(), &answer(), 0);
    let card = &band.cards[0];
    assert_eq!(card.go.as_ref().unwrap().word, "review-mine");
    assert_eq!(card.wait_ticket, "");
    assert!(!card.send_all);
    assert_eq!(card.tell.as_ref().unwrap().moves[0].word, "again");
}

#[test]
fn the_window_band_names_the_prs_rebase_all_behind_takes_when_there_are_two() {
    let band = MineBand::window(&PageHeader::calm(), &answer(), 0);
    assert_eq!(band.rebase_all, ["api#1", "api#2"]);
    let mut one = answer();
    one.pop();
    assert_eq!(
        MineBand::window(&PageHeader::calm(), &one, 0).rebase_all,
        Vec::<String>::new()
    );
}

#[test]
fn the_web_band_stays_as_it_was() {
    let band = MineBand::band(&PageHeader::calm(), &answer(), 0);
    assert!(band.cards[0].go.is_none());
    assert_eq!(band.rebase_all, Vec::<String>::new());
}

#[test]
fn a_card_with_a_finished_pass_carries_what_it_did_as_the_panel() {
    let mut one = answer();
    one[0].sessions.past = Some(PastSession::default());
    one[0].run.reviewed = Some(ReviewedRun {
        head: "9c5502d".into(),
        started_at: "2026-11-23T10:00:00Z".into(),
        ended_at: "2026-11-23T10:06:00Z".into(),
        title: "Reviewed".into(),
        steps: vec![RunStepInfo {
            name: "Code".into(),
            what: "reads the changed files".into(),
            state: "done".into(),
            why: None,
            actions: Some(2),
        }],
        did: vec![DidEntry {
            step: "Code".into(),
            what: "read `src/upload.rs`".into(),
            why: "to see the loop".into(),
            count: 2,
            kind: "read".into(),
        }],
    });
    let band = MineBand::window(&PageHeader::calm(), &one, 0);
    let panel = band.cards[0].did.as_ref().unwrap();
    assert_eq!(panel.title, "What the review did");
    assert_eq!(panel.steps[0].name, "Code");
    assert_eq!(
        panel.steps[0].rows[0].what[1],
        DidPart {
            t: "src/upload.rs".into(),
            code: true,
        }
    );
    assert!(band.cards[1].did.is_none());
}

#[test]
fn detail_names_one_owner_when_fixing_and_when_your_call() {
    let finding_point = ReadyPoint {
        point: 1,
        kind: ReadyKind::Findings,
        say: "1 finding · API-10-api-191-fix".into(),
        owner: ReadyOwner::of("API-10-api-191-fix"),
        n: Some(1),
        ..ReadyPoint::default()
    };
    let mut pr = OwnCard {
        repo: "api".into(),
        number: PrNumber::new(191),
        title: "Fix it".into(),
        state: Pr::Fixing,
        url: "https://github.com/acme/api/pull/191".into(),
        branch: "feat".into(),
        current: true,
        review: Some(OwnReview {
            reviewed_at: Some("2026-11-23T09:00:00Z".into()),
            findings: vec![
                ListedFinding {
                    id: "f1".into(),
                    title: Some("One".into()),
                    severity: Some("major".into()),
                    state: "open".into(),
                    ..ListedFinding::default()
                },
                ListedFinding {
                    id: "f2".into(),
                    title: Some("Two".into()),
                    severity: Some("minor".into()),
                    state: "done".into(),
                    mark: "done".into(),
                    ..ListedFinding::default()
                },
            ],
            ..OwnReview::default()
        }),
        calls: vec![CardCall {
            key: String::new(),
            id: "f1".into(),
            text: "f1: no agreement".into(),
        }],
        ready: Some(ReadyState {
            ready: false,
            missing: vec![finding_point.clone()],
            line: ReadyLine {
                state: ReadyLineState::Not,
                left: 1,
                checks: false,
                items: vec![finding_point],
                ..ReadyLine::default()
            },
            ..ReadyState::default()
        }),
        ..OwnCard::default()
    };
    pr.own_flags.auto_fix = true;
    pr.fix_push.on = true;
    pr.sessions.live = vec![LiveSession {
        fix: true,
        who: "API-10-api-191-fix".into(),
        busy: true,
        now: "Editing".into(),
        now_since: Some("2026-11-23T10:00:00Z".into()),
        text: "Editing".into(),
        ..LiveSession::default()
    }];
    pr.thread = Some(CardThread {
        owners: BTreeMap::from([(
            "f1".to_string(),
            ThreadOwner {
                kind: ThreadOwnerKind::OnIt,
                who: "API-10-api-191-fix".into(),
                since: Some("2026-11-23T10:00:00Z".into()),
                ..ThreadOwner::default()
            },
        )]),
        tell: Some(TellState {
            state: TellKind::Started,
            session: Some("API-10-api-191-fix".into()),
            name: Some("API-10-api-191-fix".into()),
            told: Some(TellTold {
                at: "2026-11-23T09:59:00Z".into(),
                ..TellTold::default()
            }),
            ..TellState::default()
        }),
        ..CardThread::default()
    });
    let now = prw_types::clock::parse("2026-11-23T10:02:00Z").unwrap();
    let mut prs = vec![pr.clone()];
    crate::minestate::attach(&PageHeader::calm(), &mut prs, now);
    let band = MineBand::window(&PageHeader::calm(), &prs, now);
    let card = &band.cards[0];
    assert_eq!(
        card.calls, 0,
        "live fix owns it, no needs your call: {card:?}"
    );
    assert_ne!(
        card.steps[1].state, "you",
        "Fix cell must not say your call: {:?}",
        card.steps[1]
    );
    assert!(
        card.fold
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .all(|row| row.owner.kind != "you" && row.owner.kind != "call"),
        "Fixing must not name you/call as owner: {:?}",
        card.fold
    );

    let call_point = ReadyPoint {
        point: 7,
        kind: ReadyKind::Calls,
        say: "Waits for your call · you".into(),
        owner: ReadyOwner::You,
        ..ReadyPoint::default()
    };
    pr.state = Pr::YourCall;
    pr.sessions.live.clear();
    pr.thread = Some(CardThread {
        tell: Some(TellState {
            state: TellKind::None,
            ..TellState::default()
        }),
        ..CardThread::default()
    });
    let ready = pr.ready.as_mut().unwrap();
    ready.missing = vec![call_point.clone()];
    ready.line.items = vec![call_point];
    let mut prs = vec![pr];
    crate::minestate::attach(&PageHeader::calm(), &mut prs, now);
    let band = MineBand::window(&PageHeader::calm(), &prs, now);
    let card = &band.cards[0];
    assert_eq!(card.calls, 1, "{card:?}");
    assert_eq!(card.steps[1].state, "you", "{:?}", card.steps[1]);
    assert_eq!(card.steps[1].fact, "1 of 2 · your call");
    assert_eq!(card.fold.as_ref().unwrap().rows[0].owner.kind, "call");
}

fn stopped_pr() -> OwnCard {
    OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(14),
        title: "Retry on bank timeout".into(),
        state: Pr::Stopped,
        current: true,
        stopped: Some(OwnStopped {
            left: "conflicts_with_main".into(),
            left_word: "Conflicts with main".into(),
        }),
        thread: Some(CardThread {
            tell: Some(TellState {
                state: TellKind::None,
                ..TellState::default()
            }),
            ..CardThread::default()
        }),
        review: Some(OwnReview {
            findings: vec![ListedFinding {
                id: "f1".into(),
                severity: Some("major".into()),
                state: "open".into(),
                ..ListedFinding::default()
            }],
            ..OwnReview::default()
        }),
        ..OwnCard::default()
    }
}

#[test]
fn a_stopped_pr_counts_under_stopped_and_carries_stays_and_left() {
    let mut prs = vec![stopped_pr()];
    crate::minestate::attach(&PageHeader::calm(), &mut prs, 0);
    let band = MineBand::band(&PageHeader::calm(), &prs, 0);
    assert_eq!(
        band.counts,
        vec![Count {
            count: 1,
            word: "stopped".into(),
            strong: false,
        }]
    );
    assert_eq!(
        band.cards[0].stopped,
        Some(StoppedInfo {
            left: "Conflicts with main".into(),
            stays: "Its rebase stays where it stopped, with the files solved so far.".into(),
            gated: false,
        })
    );
}

#[test]
fn a_stopped_pr_shows_where_it_left_even_with_ready_and_wait_mark() {
    let mut pr = stopped_pr();
    pr.wait.mark = Some(WaitMarkState {
        who: "Lena".into(),
        what: "Waiting note".into(),
        ..WaitMarkState::default()
    });
    let point = ReadyPoint {
        point: 1,
        kind: ReadyKind::Findings,
        say: "1 finding".into(),
        owner: ReadyOwner::You,
        n: Some(1),
        ..ReadyPoint::default()
    };
    pr.ready = Some(ReadyState {
        ready: false,
        missing: vec![point.clone()],
        line: ReadyLine {
            state: ReadyLineState::Not,
            left: 1,
            checks: false,
            items: vec![point],
            ..ReadyLine::default()
        },
        ..ReadyState::default()
    });
    let mut prs = vec![pr];
    crate::minestate::attach(&PageHeader::calm(), &mut prs, 0);
    let band = MineBand::band(&PageHeader::calm(), &prs, 0);
    let fact = band.cards[0].fact.as_ref().unwrap();
    assert_eq!(fact.text, "left at Conflicts with main · 1 finding open");
    assert_eq!(fact.ready, None);
}

#[test]
fn last_read_reaches_mine_card_and_grows_with_now() {
    let now = prw_types::clock::parse("2026-11-23T12:00:00Z").unwrap();
    let at = now - 12 * 60;
    let mut one = answer();
    one[0].last_read = Some(at);
    let band = MineBand::window(&PageHeader::calm(), &one, now);
    let last_read = band.cards[0].last_read.as_ref().unwrap();
    assert_eq!(last_read.age, "12 min");
    assert_eq!(last_read.when, prw_types::clock::when(at, now));
    assert_eq!(band.cards[1].last_read, None);

    let later = MineBand::window(&PageHeader::calm(), &one, at + 3600);
    assert_eq!(later.cards[0].last_read.as_ref().unwrap().age, "1 h");
}

fn pills(cards: Vec<MineState>) -> Band {
    let rows: Vec<OwnCard> = cards
        .into_iter()
        .enumerate()
        .map(|(at, state)| OwnCard {
            repo: "orders".into(),
            number: PrNumber::new(at as u64 + 1),
            mine_state: Some(state),
            ..OwnCard::default()
        })
        .collect();
    MineBand::band(&PageHeader::calm(), &rows, 0)
}

fn shaped(kind: Kind, needs: bool) -> MineState {
    MineState {
        kind,
        needs,
        ..MineState::default()
    }
}

#[test]
fn every_card_lands_in_a_pill_whatever_its_kind_and_whether_it_needs_you() {
    for kind in Kind::ALL {
        for needs in [false, true] {
            let band = pills(vec![shaped(kind, needs)]);
            let sum: usize = band.counts.iter().map(|pill| pill.count).sum();
            assert_eq!(sum, band.count, "{} needs {needs}", kind.name());
        }
    }
}

#[test]
fn a_calm_findings_card_is_a_pill_of_its_own() {
    let band = pills(vec![shaped(Kind::Findings, false)]);
    assert_eq!(
        band.counts,
        vec![Count {
            count: 1,
            word: "findings".into(),
            strong: false,
        }]
    );
}

#[test]
fn the_pills_keep_their_order() {
    let band = pills(vec![
        shaped(Kind::Clean, false),
        shaped(Kind::Stopped, true),
        shaped(Kind::Findings, true),
    ]);
    let words: Vec<&str> = band.counts.iter().map(|pill| pill.word.as_str()).collect();
    assert_eq!(words, ["needs you", "stopped", "clean"]);
}

#[test]
fn needs_you_uses_singular_at_one_and_plural_at_two() {
    let one = pills(vec![shaped(Kind::Findings, true)]);
    assert_eq!(
        one.counts,
        vec![Count {
            count: 1,
            word: "needs you".into(),
            strong: true,
        }]
    );
    let two = pills(vec![
        shaped(Kind::Findings, true),
        shaped(Kind::Findings, true),
    ]);
    assert_eq!(
        two.counts,
        vec![Count {
            count: 2,
            word: "need you".into(),
            strong: true,
        }]
    );
}

#[test]
fn the_keys_are_the_keys_of_the_window_cards() {
    let mut window_keys: Vec<String> = MineBand::window(&PageHeader::calm(), &answer(), 0)
        .cards
        .into_iter()
        .map(|card| card.key)
        .collect();
    window_keys.sort();
    let mut keys = MineBand::keys(&answer());
    keys.sort();
    assert_eq!(keys, ["api#1", "api#2"]);
    assert_eq!(keys, window_keys);
}

#[test]
fn no_prs_of_mine_have_no_keys() {
    assert_eq!(MineBand::keys(&[]), Vec::<String>::new());
}

fn ordered_three() -> Vec<OwnCard> {
    let pr = |number: u64, active: &str, hover: &str, tell: TellState, step: &str| OwnCard {
        repo: "api".into(),
        number: PrNumber::new(number),
        title: "PR".into(),
        active_at: prw_types::clock::parse(active),
        ticket_claim: Some(TicketClaim {
            hover: hover.into(),
            ..TicketClaim::default()
        }),
        thread: Some(CardThread {
            tell: Some(tell),
            ..CardThread::default()
        }),
        review: Some(OwnReview::default()),
        sessions: prw_answers::cardsessions::CardSessions {
            past: Some(PastSession::default()),
            ..prw_answers::cardsessions::CardSessions::default()
        },
        run: prw_answers::cardrun::CardRunState {
            reviewed: Some(ReviewedRun {
                head: "9c5502d".into(),
                started_at: "2026-11-23T10:00:00Z".into(),
                ended_at: "2026-11-23T10:06:00Z".into(),
                title: "Reviewed".into(),
                steps: vec![RunStepInfo {
                    name: step.into(),
                    what: "reads the changed files".into(),
                    state: "done".into(),
                    why: None,
                    actions: Some(1),
                }],
                did: vec![DidEntry {
                    step: step.into(),
                    what: "read `src/main.rs`".into(),
                    why: "to see it".into(),
                    count: 1,
                    kind: "read".into(),
                }],
            }),
            ..prw_answers::cardrun::CardRunState::default()
        },
        ..OwnCard::default()
    };
    vec![
        pr(
            1,
            "2026-11-23T10:00:00Z",
            "first stored",
            TellState {
                state: TellKind::None,
                ..TellState::default()
            },
            "Code",
        ),
        pr(
            2,
            "2026-11-23T12:00:00Z",
            "second stored",
            TellState {
                state: TellKind::Stopped,
                ..TellState::default()
            },
            "Tests",
        ),
        pr(
            3,
            "2026-11-23T11:00:00Z",
            "third stored",
            TellState {
                state: TellKind::Started,
                session: Some("api-3".into()),
                ..TellState::default()
            },
            "Ticket",
        ),
    ]
}

#[test]
fn each_window_card_carries_the_extras_of_its_own_pr_when_the_sort_moves_them() {
    let prs = ordered_three();
    let now = prw_types::clock::parse("2026-11-23T13:00:00Z").unwrap();
    let header = PageHeader::calm();
    let band = MineBand::window(&header, &prs, now);
    let keys: Vec<&str> = band.cards.iter().map(|card| card.key.as_str()).collect();
    assert_eq!(keys, ["api#2", "api#3", "api#1"]);
    let card_of = |key: &str| {
        let pr = prs
            .iter()
            .find(|pr| crate::minerow::Row::of(pr).key() == key)
            .unwrap();
        crate::minerow::Row::of(pr).card(&header, now, true)
    };
    let singles: Vec<_> = keys.iter().map(|key| card_of(key)).collect();
    assert!(singles[0].go != singles[1].go && singles[1].go != singles[2].go);
    assert!(singles[0].tell != singles[1].tell && singles[1].tell != singles[2].tell);
    assert!(singles[0].did != singles[1].did && singles[1].did != singles[2].did);
    for (card, single) in band.cards.iter().zip(&singles) {
        assert_eq!(card.go, single.go, "go of {}", card.key);
        assert_eq!(card.tell, single.tell, "tell of {}", card.key);
        assert_eq!(card.did, single.did, "did of {}", card.key);
    }
}

#[test]
fn a_card_says_its_age_without_a_copy_of_when_it_moved() {
    let now = prw_types::clock::parse("2026-11-23T13:00:00Z").unwrap();
    let band = MineBand::window(&PageHeader::calm(), &ordered_three(), now);
    let card = band.cards.iter().find(|card| card.key == "api#1").unwrap();
    assert_eq!(card.age.as_deref(), Some("3 h"));
}
