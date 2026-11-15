// The dev chat's settle-due Stop hook (src/settledue.rs): which DECISIONS lines name a topic as decided.
use prw_dev::settledue::SettleDue;

#[test]
fn a_line_names_the_topic_in_the_forms_the_decisions_use() {
    assert!(SettleDue::decided("see topic rust-file-shape for why", "rust-file-shape", None));
    assert!(SettleDue::decided("  Then (2026-11-13 02:56, rust-file-shape): a type's file", "rust-file-shape", Some("2026-11-13 02:26")));
    assert!(!SettleDue::decided("Then (2026-11-13 02:56, other)", "rust-file-shape", None));
}

#[test]
fn a_longer_name_is_another_topic() {
    assert!(!SettleDue::decided("topic rust-file-shape-two", "rust-file-shape", None));
    assert!(!SettleDue::decided("Then (2026-11-13 02:56, rust-file-shape-two)", "rust-file-shape", None));
}

#[test]
fn a_stamp_before_the_topic_opened_is_an_older_decision() {
    let line = "Then (2026-11-12 01:00, doctor): earlier";
    assert!(!SettleDue::decided(line, "doctor", Some("2026-11-13 02:26")));
    assert!(SettleDue::decided(line, "doctor", Some("2026-11-12 00:30")));
}
