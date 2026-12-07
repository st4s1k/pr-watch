use super::*;
use prw_store::store;

#[test]
fn taken_clears_waits_on_for_stopped_states() {
    let conn = store::open(std::path::Path::new(":memory:")).unwrap();
    keep::Keep::on(&conn)
        .note_put(HELD_BY, "orders#206", "ORD-034-orders")
        .unwrap();

    for state in [Pr::BehindMain, Pr::ConflictsWithMain, Pr::CheckFailing] {
        assert_eq!(
            FixOwner::of(&conn, true)
                .waits_on("orders#206", state.id(), 1000)
                .as_deref(),
            Some("ORD-034-orders"),
            "{}",
            state.id()
        );
    }

    keep::Keep::on(&conn)
        .note_put(TAKEN, "orders#206", "1010")
        .unwrap();

    for state in [Pr::BehindMain, Pr::ConflictsWithMain, Pr::CheckFailing] {
        assert_eq!(
            FixOwner::of(&conn, true).waits_on("orders#206", state.id(), 1000),
            None,
            "{}",
            state.id()
        );
    }

    assert_eq!(
        FixOwner::of(&conn, true)
            .waits_on("orders#206", Pr::BehindMain.id(), 1020)
            .as_deref(),
        Some("ORD-034-orders")
    );
}
