use super::*;

const KEY: &str = "orders#301";

#[test]
fn a_mark_writes_its_words_and_the_reviewed_head_and_clears_the_review() {
    for (why, kind) in [
        (Why::Edited, "ticket-edited-at"),
        (Why::Decided, "ticket-decided-at"),
    ] {
        let note = |kind, value: &str| Change::NoteText {
            kind,
            key: KEY.into(),
            value: value.into(),
        };
        let clear = |kind| Change::Clear {
            kind,
            key: KEY.into(),
        };
        assert_eq!(
            TicketMark::put(KEY, "ORD-5 edited", why, "abc1230"),
            vec![
                note("ticket-changed", "ORD-5 edited"),
                note(kind, "abc1230"),
                clear("privreviewed"),
                clear("privreviewed-on"),
            ]
        );
    }
}
