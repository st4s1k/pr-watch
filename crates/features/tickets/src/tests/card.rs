use super::*;
use prw_core::session::Kind;
use prw_sessions::record::Record;

fn pr(merged: bool) -> Pr {
    Pr {
        repo: "trading".into(),
        number: "214".into(),
        merged,
        closed: false,
    }
}

#[test]
fn a_done_ticket_has_no_stop_and_a_build_has() {
    assert!(!stoppable("done"), "Done has no Stop row");
    assert!(stoppable("build"));
}

#[test]
fn a_ticket_whose_prs_all_merged_is_over() {
    assert_eq!(merged_of(&[pr(true)], &[]), (1, true));
    assert_eq!(merged_of(&[pr(true), pr(false)], &[]), (1, false));
    assert_eq!(merged_of(&[], &[]), (0, false));
    assert_eq!(merged_of(&[pr(true)], &["API-2".to_string()]), (1, false));
}

fn term_of_card(ended: bool) -> Value {
    let path = std::env::temp_dir().join(format!("prw-card-term-{}-{ended}", std::process::id()));
    let dir = StateDir::new(&path);
    let mut conn = prw_core::store::open(&dir.join("pr-watch.db")).unwrap();
    Work {
        repo: "trading".into(),
        folder: "/work/trading".into(),
        branch: String::new(),
    }
    .keep(&mut conn, "PRJ-1")
    .unwrap();
    let record = Record {
        id: "PRJ-1-build".into(),
        kind: Kind::Build,
        key: "PRJ-1".into(),
        host: "PRJ-1-build".into(),
        ..Record::default()
    };
    Record::claim(&mut conn, &record, false).unwrap();
    if ended {
        Record::set_state(&mut conn, "PRJ-1-build", prw_sessions::Session::Ended).unwrap();
    }
    let subtasks: Vec<String> = Vec::new();
    let family = Family::new("PRJ-1", &subtasks);
    let card = Card {
        state_dir: &dir,
        family: &family,
        prs: &[],
    }
    .of(&conn);
    drop(conn);
    drop(std::fs::remove_dir_all(path));
    card
}

#[test]
fn a_card_offers_the_window_while_a_session_runs_and_not_after() {
    assert_eq!(term_of_card(false)["term"], true);
    assert_eq!(term_of_card(true)["term"], false);
}
