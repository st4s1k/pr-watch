use super::*;

#[test]
fn a_subtask_says_its_place_before_and_after_the_press() {
    assert_eq!(
        turn(1, None, false, None),
        json!({"place": "1st", "text": "Starts first, with the story"})
    );
    assert_eq!(
        turn(2, None, false, Some("S-1")),
        json!({"place": "2nd", "text": "Waits for S-1"})
    );
    assert_eq!(
        turn(2, Some("waits"), true, Some("S-1")),
        json!({"place": "next", "text": "Starts when S-1's PR opens"})
    );
    assert_eq!(
        turn(3, Some("waits"), false, Some("S-2")),
        json!({"place": "3rd", "text": "Waits for S-2"})
    );
    assert_eq!(turn(1, Some("plan"), false, None)["text"], "");
}
