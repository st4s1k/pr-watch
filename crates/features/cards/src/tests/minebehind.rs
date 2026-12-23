use prw_pr::pr::Pr;
use prw_types::PrNumber;

use super::BehindBody;
use crate::owncard::{OwnCan, OwnCard};
use crate::pageheader::PageHeader;
use crate::teammate::BehindMain;

#[test]
fn a_conflict_on_main_with_no_tip_has_no_rebase_now() {
    let pr = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(301),
        behind_main: Some(BehindMain {
            branch: "main".into(),
            on_main: true,
            conflicts: true,
            ..BehindMain::default()
        }),
        can: OwnCan {
            solve: true,
            rebase: false,
        },
        ..OwnCard::calm()
    };
    let header = PageHeader::default();
    let body = BehindBody::of(&pr, &header, 0);
    let built = serde_json::to_value(body.build("conflict")).unwrap();
    assert!(built["now"].is_null());
}

#[test]
fn rebase_all_takes_the_cards_behind_main_that_no_rebase_runs_on() {
    let behind = |repo: &str, number: u64| OwnCard {
        repo: repo.into(),
        number: PrNumber::new(number),
        behind_main: Some(BehindMain {
            branch: "main".into(),
            main: "a2f10b0".parse().ok(),
            ..BehindMain::default()
        }),
        can: OwnCan {
            solve: false,
            rebase: true,
        },
        ..OwnCard::calm()
    };
    let mut fork = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(9),
        behind_main: Some(BehindMain {
            branch: "main".into(),
            main: "a2f10b0".parse().ok(),
            ..BehindMain::default()
        }),
        ..OwnCard::calm()
    };
    fork.own_flags.fork = true;
    let level = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(8),
        ..OwnCard::calm()
    };
    let (one, two, running) = (behind("api", 1), behind("api", 2), behind("web", 3));
    let mut header = PageHeader::calm();
    header.auto_rebase.running = vec!["web#3".into()];
    let all = vec![one, two, running, fork, level];
    assert_eq!(BehindBody::all_behind(&all, &header), ["api#1", "api#2"]);
}

#[test]
fn auto_rebase_line_stays_in_fixing_without_live_session_and_hides_on_a_fork() {
    let mut header = PageHeader::calm();
    header.auto_rebase.on = true;
    let fixing = OwnCard {
        repo: "orders".into(),
        number: PrNumber::new(301),
        state: Pr::Fixing,
        behind_main: Some(BehindMain {
            branch: "main".into(),
            main: "a2f10b0".parse().ok(),
            ..BehindMain::default()
        }),
        ..OwnCard::calm()
    };
    let body = serde_json::to_value(BehindBody::of(&fixing, &header, 0).build("behind")).unwrap();
    assert_eq!(body["note"]["kind"], "auto");
    assert!(body["now"].is_null());

    let mut fork = fixing;
    fork.own_flags.fork = true;
    let body = serde_json::to_value(BehindBody::of(&fork, &header, 0).build("behind")).unwrap();
    assert!(body["note"].is_null());
}
