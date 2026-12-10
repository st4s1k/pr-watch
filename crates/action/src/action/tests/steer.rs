use super::*;

#[test]
fn every_button_has_a_word_or_a_reason() {
    let (rows, reasons): (Vec<_>, Vec<_>) = ButtonWord::ALL
        .iter()
        .map(|button| (*button, Steer::of(*button)))
        .partition(|(_, said)| said.is_ok());
    assert_eq!(rows.len(), 24);
    assert_eq!(reasons.len(), 19);
    for (button, said) in &rows {
        let steer = said.expect("a row");
        assert!(!steer.does.is_empty(), "{button:?}");
        let own = ["review-now", "review-mine", "review-stop", "queue-order"];
        let word = button.as_str();
        if !own.contains(&word) {
            assert!(
                steer
                    .call
                    .starts_with(&format!("`ticket-workflow press {word}")),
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
fn every_ticket_press_has_a_word_or_a_reason() {
    let (rows, reasons): (Vec<_>, Vec<_>) = TicketWord::ALL
        .iter()
        .map(|word| (*word, Steer::ticket(*word)))
        .partition(|(_, said)| said.is_ok());
    assert_eq!(rows.len(), 12);
    assert_eq!(reasons.len(), 4);
    let presses = rows
        .iter()
        .filter(|(word, said)| {
            let press = format!("`ticket-workflow press {} <KEY>", word.as_str());
            said.expect("a row").call.starts_with(&press)
        })
        .count();
    assert_eq!(presses, 10);
    for (word, said) in &reasons {
        assert!(!said.expect_err("a reason").is_empty(), "{word:?}");
    }
    for word in TicketWord::ALL {
        assert_eq!(ButtonWord::parse(word.as_str()), None, "{word:?}");
    }
}

#[test]
fn the_lines_name_each_word_once() {
    let lines = Steer::lines();
    assert_eq!(lines.lines().count(), 36);
    assert!(lines
        .lines()
        .all(|line| line.starts_with("- `ticket-workflow ")));
    assert!(!lines.contains("reveal-log"));
}
