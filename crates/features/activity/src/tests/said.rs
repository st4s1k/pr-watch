use super::*;

#[test]
fn switch_and_pressed_lines_show_in_activity() {
    let switched = Said::of("card switch: Auto-fix off for orders#7 (you via chat)").unwrap();
    assert_eq!(switched.kind, "config");
    assert_eq!(switched.short, "Auto-fix off for orders#7 (you via chat)");
    let pressed = Said::of("pressed: prw press rebase-now orders#7 (you via chat)").unwrap();
    assert_eq!(pressed.kind, "press");
    assert_eq!(
        pressed.short,
        "prw press rebase-now orders#7 (you via chat)"
    );
    assert!(pressed.repo.is_none());
    assert!(Said::of("switch: not made: no old app").is_none());
}
