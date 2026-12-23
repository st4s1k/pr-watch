use std::collections::BTreeMap;

use prw_types::PrNumber;

use super::MineTell;
use crate::cardthread::{CardThread, TellKind, TellState};
use crate::items::ListedFinding;
use crate::owncard::{OwnCard, OwnReview};

fn pr(tell: TellState, findings: Vec<ListedFinding>, told: BTreeMap<String, String>) -> OwnCard {
    OwnCard {
        repo: "api".into(),
        number: PrNumber::new(221),
        review: Some(OwnReview {
            findings,
            ..OwnReview::default()
        }),
        thread: Some(CardThread {
            tell: Some(tell),
            told,
            ..CardThread::default()
        }),
        ..OwnCard::calm()
    }
}

fn finding(id: &str, mark: &str) -> ListedFinding {
    ListedFinding {
        id: id.into(),
        mark: mark.into(),
        ..ListedFinding::default()
    }
}

fn moves(pr: &OwnCard) -> Vec<String> {
    MineTell::of(pr).typed().map_or_else(Vec::new, |tell| {
        tell.moves.into_iter().map(|one| one.word).collect()
    })
}

#[test]
fn a_session_that_is_told_can_be_stopped() {
    let tell = TellState {
        state: TellKind::Telling,
        name: Some("API-12-api-fix".into()),
        session: Some("s12".into()),
        ..TellState::default()
    };
    assert_eq!(moves(&pr(tell, Vec::new(), BTreeMap::new())), ["stop"]);
}

#[test]
fn a_session_stopped_can_be_told_again() {
    let tell = TellState {
        state: TellKind::Stopped,
        name: Some("API-12-api-fix".into()),
        session: Some("s12".into()),
        ..TellState::default()
    };
    assert_eq!(moves(&pr(tell, Vec::new(), BTreeMap::new())), ["again"]);
}

#[test]
fn leftovers_of_an_earlier_session_are_kept_or_set_aside() {
    let tell = TellState {
        state: TellKind::None,
        leftovers: vec!["src/upload.rs".into()],
        ..TellState::default()
    };
    assert_eq!(
        moves(&pr(tell, Vec::new(), BTreeMap::new())),
        ["keep", "throw"]
    );
}

#[test]
fn a_card_with_no_move_says_nothing_of_its_session() {
    let tell = TellState {
        state: TellKind::None,
        ..TellState::default()
    };
    assert!(MineTell::of(&pr(tell, Vec::new(), BTreeMap::new()))
        .typed()
        .is_none());
}

#[test]
fn send_all_waits_for_a_finding_that_is_open_and_not_told() {
    let findings = vec![finding("f1", ""), finding("f2", "done")];
    let tell = TellState {
        state: TellKind::Telling,
        ..TellState::default()
    };
    assert!(MineTell::of(&pr(tell.clone(), findings.clone(), BTreeMap::new())).send_all());
    let told = BTreeMap::from([("f1".to_string(), "x".to_string())]);
    assert!(!MineTell::of(&pr(tell.clone(), findings, told)).send_all());
    let marked = vec![finding("f2", "done")];
    assert!(!MineTell::of(&pr(tell, marked, BTreeMap::new())).send_all());
}
