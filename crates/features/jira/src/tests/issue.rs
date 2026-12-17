use proptest::prelude::*;
use testkit::Texts;

use super::{moment, time};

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
