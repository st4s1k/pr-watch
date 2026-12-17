use proptest::prelude::*;
use testkit::Texts;

use super::Cut;

fn answers() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&["?t=", "&token=", "?", "&", "{", "}", "\"password\":", "\"token\": \"x\"", "\"name\": ", "[", "]", ",", "\"", "\\"])
        .samples(&[
            "{\"name\": \"a\", \"api_key\": \"k-1\", \"list\": [{\"password\": \"p\"}], \"url\": \"https://x.test/a?t=abc&x=1\"}",
            "https://x.test/a?token=abc-1_2&t=\u{e9}\u{2014}&page=2",
            "[\"?token=abc\", 1, null]",
        ])
        .strategy()
}

proptest! {
    #[test]
    fn an_answer_is_cut_of_its_secrets_without_stopping(text in answers(), prefix in answers()) {
        let _ = Cut(&text).body();
        let secret = format!("{prefix} ?token=SECRETVALUE9&page=2");
        prop_assert!(!Cut(&secret).body().contains("SECRETVALUE9") || serde_json::from_str::<serde_json::Value>(&secret).is_ok());
    }
}
