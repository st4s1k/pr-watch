use prw_action::wire::Args;
use prw_types::statedir::StateDir;

use super::*;
use crate::comment::Comment;
use crate::Word;

fn refused(text: &str) -> String {
    Wiki::of(text).found().expect("refused")
}

#[test]
fn two_hash_lines_in_a_row_are_a_wiki_list() {
    assert_eq!(
        refused("# one\n# two\n"),
        "line 1: \"# one\" is a Jira wiki list. Markdown writes it as \"1. one\"."
    );
}

#[test]
fn each_wiki_form_is_refused_with_its_markdown_form() {
    for (text, line, instead) in [
        ("a\n{{code}}", 2, "`code`"),
        ("{code}", 1, "three backticks"),
        (
            "x [text|https://example.test]",
            1,
            "[text](https://example.test)",
        ),
        ("h2. Title", 1, "## Title"),
        ("||a||b||", 1, "| a | b |"),
    ] {
        let said = refused(text);
        assert!(said.starts_with(&format!("line {line}: ")), "{said}");
        assert!(said.contains(instead), "{said}");
    }
}

#[test]
fn markdown_is_not_refused() {
    let text = "# Title\n\ntext **bold** _it_ `{{x}}`\n\n1. a\n2. b\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n```\ncode\n```\n\n[text](https://example.test)\n";
    assert_eq!(Wiki::of(text).found(), None);
}

#[test]
fn a_fence_may_show_wiki_markup() {
    assert_eq!(Wiki::of("```\n{{x}}\n[a|b]\n# a\n# b\n```\n").found(), None);
}

#[test]
fn two_headings_with_text_between_are_legal() {
    assert_eq!(Wiki::of("# a\ntext\n# b\n").found(), None);
}

#[test]
fn every_word_that_reads_a_file_refuses_the_same_way() {
    let dir = std::env::temp_dir().join(format!("prw-wiki-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("f.md");
    std::fs::write(&file, "x\n# one\n# two\n").unwrap();
    let state = StateDir::new(&dir);
    let args = Args::parse(&["--dry-run".to_string()]).unwrap();
    let board = prw_core::ticketboard::MockTicketBoard::new();
    let word = Word::new(&state, &args, &board, None, None);
    let path = file.to_str().unwrap();
    let said = Comment::run(&word, "PRJ-1", path).unwrap_err().line;
    assert!(
        said.starts_with("line 2: \"# one\" is a Jira wiki list."),
        "{said}"
    );
    assert_eq!(Wiki::read(path).unwrap_err().line, said);
    let _ = std::fs::remove_dir_all(&dir);
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::Wiki;

    proptest! {
        #[test]
        fn a_text_is_checked_for_wiki_marks_without_stopping(
            text in Texts::new()
                .samples(&[
                    "use {{code}} and {{\u{e9}}} here\nh2. Title\n# one\n# two\n[text|https://x.test/a] and *bold* {code}x{code}\n",
                    "```\n# fenced\n```\n[a]\n[b|c]\n[[a|b] [c|d]\n",
                ])
                .strategy()
        ) {
            let found = Wiki::of(&text).found();
            prop_assert_eq!(found, Wiki::of(&text).found());
        }
    }
}
