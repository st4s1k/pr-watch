use prw_window::panel::{PanelChip, PanelChipUi};
use std::time::Duration;

fn chip(at: i64) -> PanelChip {
    PanelChip {
        text: "2 min ago".into(),
        at: Some(at),
        ..PanelChip::default()
    }
}

#[test]
fn the_age_counts_on_with_the_clock_and_no_new_read() {
    let chip = chip(1000);
    assert_eq!(chip.words(1023), "23 s ago");
    assert_eq!(chip.words(1024), "24 s ago");
    assert_eq!(chip.words(1005), "just now");
    assert_eq!(chip.words(1000 + 120), "2 min ago");
}

#[test]
fn a_chip_without_a_time_says_the_words_prw_gave() {
    let chip = PanelChip {
        text: "Checking".into(),
        ..PanelChip::default()
    };
    assert_eq!(chip.words(5000), "Checking");
    assert_eq!(chip.next_change(5000), None);
}

#[test]
fn it_asks_for_a_repaint_no_later_than_the_next_change() {
    let chip = chip(1000);
    assert_eq!(chip.next_change(1023), Some(Duration::from_secs(1)));
    assert_eq!(chip.next_change(1000 + 60), Some(Duration::from_secs(30)));
    assert_eq!(chip.next_change(1000 + 90), Some(Duration::from_secs(60)));
    assert_eq!(chip.next_change(1000 + 100), Some(Duration::from_secs(50)));
}
