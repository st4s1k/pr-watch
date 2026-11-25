use super::*;

#[test]
fn every_button_has_a_word_or_a_reason() {
    let (rows, reasons): (Vec<_>, Vec<_>) = ButtonWord::ALL
        .iter()
        .map(|button| (*button, Steer::of(*button)))
        .partition(|(_, said)| said.is_ok());
    assert_eq!(rows.len(), 22);
    assert_eq!(reasons.len(), 16);
    for (button, said) in &rows {
        let steer = said.expect("a row");
        assert!(!steer.does.is_empty(), "{button:?}");
        let own = ["review-now", "review-mine", "review-stop", "queue-order"];
        let word = button.as_str();
        if !own.contains(&word) {
            assert!(
                steer.call.starts_with(&format!("`prw press {word}")),
                "{word}: {}",
                steer.call
            );
        }
    }
    for (button, said) in &reasons {
        assert!(!said.expect_err("a reason").is_empty(), "{button:?}");
    }
}

#[test]
fn the_lines_name_each_word_once() {
    let lines = Steer::lines();
    assert_eq!(lines.lines().count(), 22);
    assert!(lines.lines().all(|line| line.starts_with("- `prw ")));
    assert!(!lines.contains("reveal-log"));
}
