use super::*;
use prw_core::door::Call;
use prw_core::session::Kind;
use prw_core::state::table_of;
use prw_core::table::Registry;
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
    assert!(
        !stoppable("finishing"),
        "a merged ticket has nothing to stop"
    );
    assert!(!stoppable("moving_jira"));
}

#[test]
fn a_merged_step_counts_its_merge() {
    assert_eq!(merged_of(&[], Some(Step::MovingJira)), 1);
    assert_eq!(merged_of(&[], Some(Step::Build)), 0);
    assert_eq!(merged_of(&[pr(true), pr(true)], Some(Step::Done)), 2);
    assert_eq!(merged_of(&[pr(true), pr(false)], Some(Step::Pr)), 1);
    assert_eq!(
        merged_of(&[pr(false)], Some(Step::Over)),
        0,
        "a closed PR also leads to Over"
    );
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
    let mut reg = Registry::default();
    reg.add(table_of::<Step>());
    for (event, by) in [
        ("plan", "session:PRJ-1-build"),
        ("written", "session:PRJ-1-build"),
        ("build_it", "you"),
    ] {
        let call = Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-1",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        };
        call.send(&mut conn, &reg, 1_000_000).unwrap();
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

#[test]
fn a_build_with_no_live_session_offers_stop() {
    let card = term_of_card(true);
    assert_eq!(card["term"], false);
    assert_eq!(card["stop"], true, "the step can stop, a session or none");
}
