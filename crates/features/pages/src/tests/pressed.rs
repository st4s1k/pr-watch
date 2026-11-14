use super::Pressed;

#[test]
fn a_row_stays_busy_until_every_press_ended() {
    let mut pressed = Pressed::default();
    pressed.began("gh");
    pressed.began("gh");
    pressed.ended("gh", None);
    assert_eq!(pressed.shown(&["gh"])["busy"], serde_json::json!(["gh"]));
    pressed.ended("gh", None);
    assert_eq!(pressed.shown(&["gh"])["busy"], serde_json::json!([]));
}
