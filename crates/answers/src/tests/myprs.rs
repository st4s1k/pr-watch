use crate::myprs::{CardColour, CardMark, RowMark};
use crate::panel::PanelTone;

#[test]
fn every_colour_mark_and_tone_word_a_builder_gives_is_a_named_variant() {
    for word in ["amber", "red", "blue", "green", "grey"] {
        let parsed: CardColour =
            serde_json::from_value(serde_json::Value::String(word.into())).expect(word);
        assert_eq!(
            serde_json::to_value(parsed).unwrap(),
            serde_json::Value::String(word.into()),
            "colour {word}"
        );
    }
    for word in ["you", "fix", "run", "idle", "chk"] {
        let parsed: CardMark =
            serde_json::from_value(serde_json::Value::String(word.into())).expect(word);
        assert_eq!(
            serde_json::to_value(parsed).unwrap(),
            serde_json::Value::String(word.into()),
            "card mark {word}"
        );
    }
    for word in [
        "crit",
        "major",
        "minor",
        "comment",
        "check",
        "check-soft",
        "conflict",
        "run",
        "wait",
        "act",
        "ok",
    ] {
        let parsed: RowMark =
            serde_json::from_value(serde_json::Value::String(word.into())).expect(word);
        assert_eq!(
            serde_json::to_value(parsed).unwrap(),
            serde_json::Value::String(word.into()),
            "row mark {word}"
        );
    }
    for word in ["grey", "blue", "green", "amber", "red"] {
        let tone = PanelTone::of(word);
        assert_eq!(
            serde_json::to_value(tone).unwrap(),
            serde_json::Value::String(word.into()),
            "panel tone {word}"
        );
    }
}
