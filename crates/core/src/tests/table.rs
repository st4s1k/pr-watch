use super::*;

const STATE: StateDef = StateDef {
    id: "fixing",
    word: "Fixing",
    owner: Owner::Session(Kind::Fix),
    limit: Some(70),
    end: false,
};

#[test]
fn a_state_is_overdue_past_its_limit() {
    assert!(!STATE.overdue(1000, 1000 + 70 * 60));
    assert!(STATE.overdue(1000, 1000 + 70 * 60 + 1));
    let waits = StateDef {
        limit: None,
        ..STATE
    };
    assert!(!waits.overdue(0, i64::MAX / 2));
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
