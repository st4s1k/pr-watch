use proptest::prelude::*;
use prw_writing::{Check, SkillShape};
use testkit::Texts;

fn prose() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&[
            ". ", "! ", "? ", "... ", "\u{feff}", "Dr.", "e.g.", "i.e.", "it's", "you", "we", "I ", "very", "just", "```rust\n",
            "~~~", "    ", "<!--", "-->", "---\nname: x\n---\n", "\"", "\\n", "\\\"", "\\u00e9", "[", "](", "http://x.test/a.b",
        ])
        .samples(&[
            "# Title\n\nThe fix is simple. It takes the first line and cuts it. You can ask us later, e.g. on Monday.\n\n- one item\n- two items\n\n> a quote\n\n```\ncode here. not prose.\n```\n",
            "{\"title\": \"A short plain text.\", \"list\": [\"One sentence here. Two sentences here.\", {\"deep\": \"It is \\u00e9asy \\\"quoted\\\"\"}]}",
            "**Done**: done and dusted\n\n**\u{e9}\u{e9}\u{e9}**: \u{e9}\u{e9}\u{e9}x again\n",
            "---\nname: demo\ndescription: A demo.\n---\n\nUse it when asked. Never twice.\n",
        ])
        .strategy()
}

proptest! {
    #[test]
    fn a_text_is_checked_for_plain_writing_without_stopping(
        text in prose(),
        path in prop::sample::select(vec!["note.md", "note.json", "dir/SKILL.md"])
    ) {
        let first = Check { path, text: &text }.report();
        prop_assert_eq!(Check { path, text: &text }.report(), first);
    }

    #[test]
    fn a_skill_text_is_checked_for_its_shape_without_stopping(text in prose()) {
        let _ = SkillShape { path: "dir/SKILL.md", text: &text }.faults();
    }
}

#[test]
fn a_bold_label_and_its_text_that_start_with_the_same_long_word_of_two_byte_letters_is_checked() {
    let text = "**\u{e9}\u{e9}\u{e9}**: \u{e9}\u{e9}\u{e9}x again\n";
    let (lines, _) = Check {
        path: "note.md",
        text,
    }
    .report();
    assert_ne!(lines.len(), 0);
}
