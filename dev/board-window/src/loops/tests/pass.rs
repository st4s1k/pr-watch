use super::Pass;

#[test]
fn the_room_time_is_the_last_gate_note_of_the_refusal() {
    let words = "2026-11-11 11:10 [tools] started\nBuild waits for room: Room about Thu 14:20\nBuild waits for room: the week is 91% used. Room about 11:31\n";
    assert_eq!(Pass::room_of(words), "11:31");
    assert_eq!(Pass::room_of(""), "");
    assert_eq!(Pass::room_of("Room about 09:00"), "");
}
