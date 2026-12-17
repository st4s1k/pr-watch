use proptest::prelude::*;
use testkit::Texts;

use crate::clock::{day, parse, parse_ms, short_date, stamp_ms, weekday};
use crate::inline::{inline, Inline};
use crate::settings::{hours_of, Repo};
use crate::version::Version;
use crate::{CommitSha, RepoRef, RepoSlug, TicketKey};

fn stamps() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&[
            "2026-12-17T10:20:3",
            "\u{e9}",
            ".12Z",
            "2026-12-17",
            "T",
            "Z",
            "-",
            ":",
            "12",
            ".123",
            "0",
        ])
        .samples(&[
            "2026-12-17T10:20:30Z",
            "2026-12-17T10:20:30.123Z",
            "2026-12-17",
            "2026-12-17T10:20:3\u{e9}.12Z",
            "2026-12-17T10:20:\u{2014}.12Z",
        ])
        .strategy()
}

fn words() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&["``", "`", "**", "\u{e000}"])
        .samples(&[
            "mix **bold \u{e9}** and **b `x`** end",
            "run `cargo test` and ``a ` b`` then `x`",
            "`\u{e9}\u{2014}` and ``\u{65e5}\u{672c}``",
        ])
        .strategy()
}

proptest! {
    #[test]
    fn a_stamp_is_read_or_refused_without_stopping(text in prop_oneof![stamps(), prop::sample::select(vec!["2026-12-17T10:20:3\u{e9}.12Z".to_string(), "2026-12-17T10:20:\u{2014}.12Z".to_string()])]) {
        let _ = parse_ms(&text);
        let _ = weekday(&text);
        let _ = short_date(&text, 1_800_000_000);
        if let Some(secs) = parse(&text) {
            prop_assert_eq!(day(secs).len(), 10);
        }
    }

    #[test]
    fn a_stamp_written_is_read_back(ms in 0i64..4_000_000_000_000) {
        prop_assert_eq!(parse_ms(&stamp_ms(ms)), Some(ms));
    }

    #[test]
    fn a_text_with_code_marks_is_cut_into_pieces_without_stopping(text in words()) {
        let pieces = inline(&text);
        prop_assert_eq!(Inline::pieces(&text), pieces.clone());
        let joined: String = pieces
            .iter()
            .map(|piece| piece["text"].as_str().unwrap_or_default())
            .collect();
        prop_assert!(joined.chars().count() <= text.chars().count());
    }

    #[test]
    fn a_link_a_tag_and_a_name_are_read_or_refused_without_stopping(
        text in Texts::new()
            .pieces(&["https://", "://", "/pull/", "github.com/", "acme/orders", "PRJ-12", "v1.2.3", "abcdef0", "/"])
            .samples(&["https://github.com/acme/orders/pull/12", "v1.2.3-rc1", "PRJ-12", "abcdef0123456"])
            .strategy()
    ) {
        let _ = Repo::pull_of(&text);
        let _ = Version::parse(&text);
        let _ = Version::lead(&text);
        let _ = text.parse::<TicketKey>();
        let _ = text.parse::<RepoSlug>();
        let _ = text.parse::<RepoRef>();
        if let Ok(sha) = text.parse::<CommitSha>() {
            prop_assert!(sha.short().as_str().len() <= 7);
        }
    }

    #[test]
    fn a_setting_for_hours_is_read_or_refused_without_stopping(text in stamps()) {
        let _ = hours_of(&serde_json::json!(text));
        let _ = hours_of(&serde_json::json!([text.clone(), text]));
    }
}
