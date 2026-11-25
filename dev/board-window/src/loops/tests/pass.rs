use super::Pass;

#[test]
fn the_room_time_is_the_last_gate_note_after_the_ask() {
    let before = "Build waits for room: 80% of the week used. Room about 09:00\n";
    let log = format!("{before}2026-11-11 11:10 [tools] started\nBuild waits for room: Room about Thu 14:20\nBuild waits for room: the week is 91% used. Room about 11:31\n");
    assert_eq!(
        Pass::room_after(log.as_bytes(), before.len() as u64),
        "11:31"
    );
    assert_eq!(Pass::room_after(before.as_bytes(), before.len() as u64), ""); // the ask left no note
    assert_eq!(Pass::room_after(before.as_bytes(), 9000), "09:00"); // a log moved at midnight starts over
}
