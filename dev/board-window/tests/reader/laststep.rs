use prw_dev::reader::laststep::{said, LastStep};

#[test]
fn a_step_line_gives_its_time_and_its_short_words() {
    assert_eq!(
        said("15:54 read   pr-watch/dev/a/items.rs"),
        Some(("15:54", "read items.rs".to_string()))
    );
    assert_eq!(
        said("15:55 run    the tests of the oak"),
        Some(("15:55", "run the tests of the oak".to_string()))
    );
    assert_eq!(
        said("15:56 note   I will fix a/b now"),
        Some(("15:56", "note I will fix a/b now".to_string()))
    );
    assert_eq!(
        said("              ok"),
        None,
        "a line under a step is no step"
    );
    assert_eq!(said("75:10x read a"), None);
}

#[test]
fn the_line_counts_the_quiet_from_five_minutes() {
    let line = |age| {
        LastStep {
            words: "read items.rs".into(),
            age,
        }
        .line()
    };
    assert_eq!(line(20), ("read items.rs · 20 s ago".to_string(), false));
    assert_eq!(
        line(4 * 60 + 59),
        ("read items.rs · 4 min ago".to_string(), false),
        "not at 4 minutes"
    );
    assert_eq!(
        line(5 * 60),
        ("quiet 5 min · read items.rs".to_string(), true),
        "amber at 5 minutes"
    );
    assert_eq!(
        line(7 * 60 + 30),
        ("quiet 7 min · read items.rs".to_string(), true)
    );
}
