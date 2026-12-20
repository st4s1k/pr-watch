use proptest::prelude::*;
use testkit::Texts;

use super::{moment, time};

#[test]
fn moment_reads_z_offset_and_rfc2822_times() {
    let z = moment("2026-12-17T10:00:00.000Z").expect("reads .000Z");
    let plus = moment("2026-12-17T12:00:00.000+0200").expect("reads +0200");
    assert_eq!(z.timestamp(), plus.timestamp());
    assert!(moment("Thu, 17 Dec 2026 10:00:00 +0000").is_some());
}

proptest! {
    #[test]
    fn a_time_text_is_read_or_refused_without_stopping(
        text in Texts::new()
            .pieces(&[".", "+", "-", "T", ":", "2026-01-02T03:04:05.123+0100", "+0100"])
            .samples(&["2026-01-02T03:04:05.123+0100", "Fri, 02 Jan 2026 03:04:05 +0100"])
            .strategy()
    ) {
        prop_assert_eq!(time(&text), moment(&text).map(|when| when.timestamp()));
    }
}
