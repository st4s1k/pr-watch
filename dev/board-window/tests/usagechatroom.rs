// The dev chat's room on each prompt (src/cmds/usage/chatroom.rs): the week used, the week's line and the room it climbs
// to the next 07:00. Fixed clock Wed 2026-07-15 14:00 Berlin; the reset is Monday 07:00, 113 h on.
mod usagecase;

use prw_dev::cmds::usage::chatroom::ChatRoom;
use serde_json::Value;
use usagecase::{now, Case};

const RESET: &str = "2026-07-20T07:00:00+02:00";

fn reset() -> i64 {
    RESET.parse::<jiff::Timestamp>().unwrap().as_millisecond()
}

#[test]
fn the_room_is_the_line_s_climb_to_the_next_seven() {
    let c = Case::new("chatroom-room");
    c.reading(47.0, reset(), Value::Null);
    let said = ChatRoom::words(&c.world(|| Ok(Value::Null)), now());
    let (per_day, room) = (53.0 / 113.0 * 24.0, 53.0 * 17.0 / 113.0);
    assert_eq!(
        said.as_deref(),
        Some(format!("Week used 47.0 %, line 47.0 % now and {per_day:.1} % a day to Monday 07:00, room {room:.1} % until tomorrow 07:00 for everything. Start agents only within it.").as_str())
    );
}

#[test]
fn a_full_week_has_no_room() {
    let c = Case::new("chatroom-full");
    c.reading(100.0, reset(), Value::Null);
    let said = ChatRoom::words(&c.world(|| Ok(Value::Null)), now()).unwrap();
    assert!(
        said.contains("room 0.0 % until tomorrow 07:00")
            && said.ends_with(" Start no agent the maintainer did not ask for."),
        "{said}"
    );
}

#[test]
fn no_calibration_says_nothing() {
    let c = Case::new("chatroom-none");
    assert_eq!(ChatRoom::words(&c.world(|| Ok(Value::Null)), now()), None);
}
