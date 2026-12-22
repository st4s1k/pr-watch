use super::*;
use serde_json::json;

#[test]
fn a_note_reads_into_its_holder() {
    let read = |note: Value| Claim::read(&note).holder;
    assert_eq!(
        read(json!({"by": "ORD-734-orders", "who": "session", "at": "t"})),
        Holder::Session("ORD-734-orders".into())
    );
    assert_eq!(
        read(json!({"by": "the board", "who": "tool", "at": "t"})),
        Holder::Tool("the board".into())
    );
    assert_eq!(
        read(json!({"by": "a terminal", "who": "terminal", "at": "t"})),
        Holder::Terminal
    );
    assert_eq!(
        read(json!({"by": "a terminal", "at": "t"})),
        Holder::Terminal
    );
    assert_eq!(read(json!({"at": "t"})), Holder::Terminal);
    assert_eq!(
        read(json!({"by": "ORD-734-orders", "at": "t"})),
        Holder::Session("ORD-734-orders".into())
    );
    assert_eq!(
        read(json!({"by": "ORD-734-orders", "at": "t", "own": "needs a DBA"})),
        Holder::Own {
            by: "ORD-734-orders".into(),
            why: "needs a DBA".into()
        }
    );
}

#[test]
fn a_claim_is_kept_and_read_back_the_same() {
    for holder in [
        Holder::Session("ORD-734-orders".into()),
        Holder::Tool("the board".into()),
        Holder::Terminal,
        Holder::Own {
            by: "ORD-734-orders".into(),
            why: "needs a DBA".into(),
        },
    ] {
        let claim = Claim {
            holder,
            at: "2026-11-19T14:02:00Z".into(),
        };
        assert_eq!(Claim::read(&claim.note()), claim);
    }
}

#[test]
fn a_claim_names_its_holder() {
    let claim = |holder| Claim {
        holder,
        at: String::new(),
    };
    assert_eq!(claim(Holder::Terminal).name(), "a terminal");
    assert_eq!(claim(Holder::Tool("the board".into())).name(), "the board");
    assert_eq!(claim(Holder::Session("ORD-1-x".into())).own(), None);
}

#[test]
fn only_a_sessions_claim_names_a_session() {
    let own = Holder::Own {
        by: "ORD-1-x".into(),
        why: "needs a DBA".into(),
    };
    for (holder, session) in [
        (Holder::Session("ORD-1-x".into()), Some("ORD-1-x")),
        (Holder::Tool("the board".into()), None),
        (Holder::Terminal, None),
        (own, None),
    ] {
        let claim = Claim {
            holder,
            at: String::new(),
        };
        assert_eq!(claim.session(), session, "{claim:?}");
    }
}
