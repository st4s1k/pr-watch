use super::*;

const STATE: StateDef = StateDef::waits(
    "fixing",
    "Fixing",
    Mover::Session {
        kind: Kind::Fix,
        limit: Limit::reread(70, "again"),
        to: "fixing",
    },
);

fn settings(minutes: i64) -> Settings {
    Settings::from(serde_json::json!({"auto_review": {"session_minutes": minutes}}))
}

#[test]
fn a_state_is_overdue_past_its_limit() {
    let none = settings(30);
    assert!(!STATE.overdue(1000, 1000 + 70 * 60, &none));
    assert!(STATE.overdue(1000, 1000 + 70 * 60 + 1, &none));
    for limit in [Limit::Remind, Limit::Wait("it takes a while")] {
        let waits = StateDef {
            limit: Some(limit),
            ..STATE
        };
        assert!(!waits.overdue(0, i64::MAX / 2, &none), "{limit:?}");
    }
}

#[test]
fn overdue_counts_awake_time() {
    let none = settings(30);
    uncounted::paused(true, 1000 + 600);
    uncounted::paused(false, 1000 + 600 + 20 * 60);
    assert!(!STATE.overdue(1000, 1000 + 70 * 60 + 1, &none));
    assert!(STATE.overdue(1000, 1000 + 90 * 60 + 1, &none));
}

#[test]
fn a_limit_in_a_setting_reads_the_settings_minutes() {
    let state = StateDef {
        limit: Some(Limit::After {
            minutes: Minutes::Setting(super::super::config::Settings::session_minutes),
            then: Then::Send("hung"),
        }),
        ..STATE
    };
    assert_eq!(state.minutes(&settings(20)), Some(20));
    assert!(!state.overdue(0, 20 * 60, &settings(20)));
    assert!(state.overdue(0, 20 * 60 + 1, &settings(20)));
    assert!(!state.overdue(0, 20 * 60 + 1, &settings(30)));
}

#[test]
fn only_a_remind_limit_reminds() {
    let with = |limit| StateDef {
        limit: Some(limit),
        ..STATE
    };
    assert!(with(Limit::Remind).reminds());
    assert!(!with(Limit::Wait("x")).reminds());
    assert!(!with(Limit::reread(5, "again")).reminds());
    assert!(!StateDef {
        limit: None,
        ..STATE
    }
    .reminds());
}

fn one_state_table(state: StateDef, rows: Vec<Row>) -> TableDef {
    TableDef {
        name: "t",
        states: vec![state],
        rows,
        ..TableDef::default()
    }
}

const BY_APP: &[Who] = &[Who::App];
const BY_YOU: &[Who] = &[Who::You];

fn row(from: Option<&'static str>, event: &'static str, by: &'static [Who<'static>]) -> Row {
    Row {
        from,
        event,
        to: "fixing",
        by,
        drawn: true,
    }
}

#[test]
fn a_working_state_with_no_limit_fails_check() {
    let state = StateDef {
        limit: None,
        ..STATE
    };
    let table = one_state_table(
        state,
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_YOU),
        ],
    );
    assert!(matches!(table.check(), Err(TableError::NoLimit { .. })));
}

#[test]
fn a_working_state_owned_by_nobody_fails_check() {
    let state = StateDef {
        owner: Owner::Nobody,
        ..STATE
    };
    let table = one_state_table(
        state,
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_YOU),
        ],
    );
    assert!(matches!(table.check(), Err(TableError::NobodyActs { .. })));
}

#[test]
fn a_limit_that_sends_a_move_no_app_sends_fails_check() {
    let state = StateDef {
        limit: Some(Limit::send(5, "again")),
        ..STATE
    };
    let table = one_state_table(
        state,
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_YOU),
        ],
    );
    assert!(matches!(
        table.check(),
        Err(TableError::LimitSendsNothing { .. })
    ));
    let named = one_state_table(
        state,
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "other", BY_APP),
        ],
    );
    assert!(matches!(
        named.check(),
        Err(TableError::LimitSendsNothing { .. })
    ));
    let sent = one_state_table(
        state,
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_APP),
        ],
    );
    sent.check().unwrap();
}

#[test]
fn a_sender_reads_back_from_the_text_the_rows_keep() {
    let senders = [Who::You, Who::App, Who::Check, Who::Session("fix-7")];
    let kept: Vec<String> = senders.iter().map(Who::to_string).collect();
    assert_eq!(kept, ["you", "app", "check", "session:fix-7"]);
    for (who, text) in senders.iter().zip(&kept) {
        assert_eq!(Who::of(text), Some(*who));
    }
    assert_eq!(Who::of("session"), Some(Who::ANY_SESSION));
    assert_eq!(Who::of("nobody"), None);
}

#[test]
fn a_session_is_among_the_senders_by_its_kind_whatever_its_id() {
    let sessions = &[Who::App, Who::ANY_SESSION];
    assert!(Who::Session("fix-7").is_among(sessions));
    assert!(Who::App.is_among(sessions));
    assert!(!Who::You.is_among(sessions));
    assert!(!Who::Session("fix-7").is_among(&[Who::You, Who::Check]));
}

#[test]
fn a_broken_table_is_caught() {
    let none: &[Who] = &[];
    let mut table = TableDef {
        name: "t",
        states: vec![STATE],
        rows: vec![Row {
            from: None,
            event: "go",
            to: "fixing",
            by: none,
            drawn: true,
        }],
        ..TableDef::default()
    };
    assert!(table
        .check()
        .unwrap_err()
        .to_string()
        .contains("no way out"));
    table.rows.push(Row {
        from: Some("fixing"),
        event: "x",
        to: "gone",
        by: none,
        drawn: true,
    });
    assert!(table.check().unwrap_err().to_string().contains("no state"));
}

#[test]
fn a_reread_limit_whose_last_stop_no_app_sends_fails_check() {
    let state = StateDef {
        limit: Some(Limit::reread(5, "again")),
        ..STATE
    };
    let by_you = one_state_table(
        state,
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_YOU),
        ],
    );
    assert!(matches!(
        by_you.check(),
        Err(TableError::LimitSendsNothing { .. })
    ));
    let by_app = one_state_table(
        state,
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_APP),
        ],
    );
    by_app.check().unwrap();
}

#[test]
fn only_a_reread_limit_rereads() {
    assert!(Limit::reread(5, "again").rereads());
    assert!(!Limit::send(5, "hung").rereads());
    assert!(!Limit::Remind.rereads());
    assert!(!Limit::Wait("x").rereads());
}

#[test]
fn mover_checks_catch_missing_or_mismatched_movers() {
    let no_mover = one_state_table(
        StateDef {
            mover: Mover::End,
            ..STATE
        },
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_APP),
        ],
    );
    assert!(matches!(no_mover.check(), Err(TableError::NoMover { .. })));
    let end_with_mover = one_state_table(
        StateDef { end: true, ..STATE },
        vec![row(None, "go", BY_APP)],
    );
    assert!(matches!(
        end_with_mover.check(),
        Err(TableError::EndHasMover { .. })
    ));
    let mismatch = one_state_table(
        StateDef {
            owner: Owner::App,
            ..STATE
        },
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_APP),
        ],
    );
    assert!(matches!(
        mismatch.check(),
        Err(TableError::OwnerMismatch { .. })
    ));
    let bad_target = one_state_table(
        StateDef {
            mover: Mover::Session {
                kind: Kind::Fix,
                limit: Limit::reread(70, "again"),
                to: "missing",
            },
            ..STATE
        },
        vec![
            row(None, "go", BY_APP),
            row(Some("fixing"), "again", BY_APP),
        ],
    );
    assert!(matches!(
        bad_target.check(),
        Err(TableError::MoverNamesNoState { .. })
    ));
}

#[test]
fn an_owner_is_named_as_people_know_it() {
    for (owner, name) in [
        (Owner::You, "you"),
        (Owner::App, "PR Watch"),
        (Owner::Github, "GitHub"),
        (Owner::Teammates, "teammates"),
        (Owner::Nobody, ""),
    ] {
        assert_eq!(owner.name(), name);
    }
}
