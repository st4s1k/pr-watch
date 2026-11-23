use super::*;

fn claim(holder: Holder) -> Claim {
    Claim {
        holder,
        at: "2026-11-19T14:02:00Z".into(),
    }
}

fn session(name: &str, busy: bool) -> Listed {
    Listed {
        pid: 1,
        session: "s".into(),
        name: name.into(),
        folder: "/work".into(),
        busy,
        waiting: false,
        socket: String::new(),
        started: 0,
        updated: 4000,
    }
}

fn row(claim: &Claim, records: &[Record], running: &[Listed]) -> String {
    Claimer {
        key: "ABC-101",
        claim,
        records,
        running,
    }
    .row()
}

#[test]
fn the_row_names_the_session_working_or_idle() {
    let claim = claim(Holder::Session("ORD-034-orders".into()));
    let busy = [session("ORD-034-orders", true)];
    let idle = [session("ORD-034-orders", false)];
    assert_eq!(
        row(&claim, &[], &busy),
        "Claimed by ORD-034-orders · working"
    );
    assert_eq!(row(&claim, &[], &idle), "Claimed by ORD-034-orders · idle");
    assert_eq!(
        row(&claim, &[], &[session("another", true)]),
        "Claimed by ORD-034-orders · not running"
    );
}

#[test]
fn a_session_of_pr_watch_that_has_not_ended_is_working() {
    let claim = claim(Holder::Session("ORD-034-orders".into()));
    let record = |state: &str| Record {
        id: "ORD-034-orders".into(),
        state: state.into(),
        ..Record::default()
    };
    assert_eq!(
        row(&claim, &[record("working")], &[]),
        "Claimed by ORD-034-orders · working"
    );
    for waits in ["idle", "waits_for_approval", "starting"] {
        assert_eq!(
            row(&claim, &[record(waits)], &[]),
            "Claimed by ORD-034-orders · idle",
            "{waits} is not working"
        );
    }
    assert_eq!(
        row(&claim, &[record("ended")], &[]),
        "Claimed by ORD-034-orders · not running"
    );
}

#[test]
fn an_unnamed_session_is_named_without_a_state() {
    let claim = claim(Holder::Session(Owner::UNNAMED.into()));
    assert_eq!(
        row(&claim, &[], &[session("", true), session("", false)]),
        "Claimed by an unnamed session"
    );
}

#[test]
fn a_tool_and_a_terminal_are_named_without_a_state() {
    assert_eq!(
        row(&claim(Holder::Tool("the board".into())), &[], &[]),
        "Claimed by the board"
    );
    assert_eq!(
        row(&claim(Holder::Terminal), &[], &[]),
        "Claimed by a terminal"
    );
}

#[test]
fn start_in_my_session_names_its_record() {
    let claim = claim(Holder::Session(mysession::BY.into()));
    let mine = |id: &str, key: &str, began: i64| Record {
        id: id.into(),
        kind: Kind::Mine,
        key: key.into(),
        began,
        state: "working".into(),
        ..Record::default()
    };
    let records = [
        mine("old-session", "ABC-101", 1),
        mine("new-session", "ABC-101", 2),
        mine("other-ticket", "ABC-202", 3),
    ];
    assert_eq!(
        row(&claim, &records, &[]),
        "Claimed by new-session · working"
    );
    assert_eq!(
        row(&claim, &[], &[]),
        "Claimed by Start in my session · not running",
        "no record yet: the word stands"
    );
}
