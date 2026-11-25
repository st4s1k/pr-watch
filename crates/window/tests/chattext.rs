// A chat message's words as Jira shows them, and what you put into the box: the text read into blocks (headings, lists, a table,
// a quote, code, paragraphs with a single line break kept), the inline marks (`code`, **bold**, *bold*, links that are web
// addresses and nothing else), and the box's rows (a long paste becomes a text, a text added by hand, a file over 8 MB left out).
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::chat::Thread;
use prw_window::chatinput::{AddText, ChatInput, Row, BIGGEST, LONG};
use prw_window::chattext::{Block, ChatText, ChatView, Span};
use prw_window::window::Window;
use serde_json::json;

fn plain(text: &str) -> Span {
    Span {
        text: text.into(),
        ..Span::default()
    }
}

fn bold(text: &str) -> Span {
    Span {
        bold: true,
        ..plain(text)
    }
}

#[test]
fn a_heading_stands_alone_and_lines_of_one_kind_in_a_row_make_one_block() {
    let blocks = ChatText::blocks("# Plan\n- one\n- two\n\n1. first\n2. second\nplain\nmore");
    assert_eq!(
        blocks,
        vec![
            Block::Heading(1, vec![plain("Plan")]),
            Block::Bullets(vec![vec![plain("one")], vec![plain("two")]]),
            Block::Numbered(1, vec![vec![plain("first")], vec![plain("second")]]),
            Block::Paragraph(vec![vec![plain("plain")], vec![plain("more")]]),
        ]
    );
}

#[test]
fn a_numbered_list_keeps_its_first_number() {
    let blocks = ChatText::blocks("3. third\n4. fourth");
    assert!(matches!(blocks[0], Block::Numbered(3, _)));
}

#[test]
fn a_blank_line_ends_a_run_and_a_single_line_break_stays() {
    let blocks = ChatText::blocks("one\ntwo\n\nthree");
    assert_eq!(
        blocks,
        vec![
            Block::Paragraph(vec![vec![plain("one")], vec![plain("two")]]),
            Block::Paragraph(vec![vec![plain("three")]]),
        ]
    );
}

#[test]
fn a_table_drops_its_rule_line_and_a_fence_keeps_its_lines_as_they_are() {
    let blocks = ChatText::blocks(
        "| File | Lines |\n|---|---|\n| Sha256Test | 11 |\n```\nlet a = 1;\n  b\n```",
    );
    assert_eq!(
        blocks,
        vec![
            Block::Table(
                vec![vec![plain("File")], vec![plain("Lines")]],
                vec![vec![vec![plain("Sha256Test")], vec![plain("11")]]]
            ),
            Block::Code(vec!["let a = 1;".into(), "  b".into()]),
        ]
    );
}

#[test]
fn a_quote_loses_its_marker() {
    let blocks = ChatText::blocks("> 50 ms per try\n> 10 tries\nMake it 20.");
    assert_eq!(
        blocks,
        vec![
            Block::Quote(vec![vec![plain("50 ms per try")], vec![plain("10 tries")]]),
            Block::Paragraph(vec![vec![plain("Make it 20.")]]),
        ]
    );
}

#[test]
fn code_bold_and_single_stars_mark_their_words_and_an_unmated_backtick_stays_text() {
    assert_eq!(
        ChatText::spans("The job is `RetentionJob`, **twice** or *once*."),
        vec![
            plain("The job is "),
            Span {
                code: true,
                ..plain("RetentionJob")
            },
            plain(", "),
            bold("twice"),
            plain(" or "),
            bold("once"),
            plain("."),
        ]
    );
    assert_eq!(
        ChatText::spans("a ` b"),
        vec![plain("a `"), plain(" b")],
        "a mark with no mate is plain text"
    );
    assert_eq!(
        ChatText::spans("2 * 3 * 4"),
        vec![plain("2 * 3 * 4")],
        "stars with a space inside are not bold"
    );
}

#[test]
fn only_a_web_address_is_a_link() {
    let spans = ChatText::spans(
        "See [the ticket](https://example.test/SHOP-1) or [this](javascript:alert(1)).",
    );
    let links: Vec<_> = spans
        .iter()
        .filter_map(|span| span.link.as_deref())
        .collect();
    assert_eq!(links, vec!["https://example.test/SHOP-1"]);
    assert_eq!(
        ChatText::plain(&spans),
        "See the ticket or [this](javascript:alert(1))."
    );
}

#[test]
fn a_paste_over_500_characters_becomes_a_text_row_and_keep_it_puts_it_back() {
    let mut input = ChatInput::default();
    assert!(
        !input.is_pasted_away(&"a".repeat(LONG)),
        "500 stay in the box"
    );
    let long = "word ".repeat(120);
    assert!(input.is_pasted_away(&long));
    assert_eq!(input.rows.len(), 1);
    assert_eq!(input.rows[0].title(), "Text: pasted text");
    assert_eq!(input.rows[0].note(), "600 characters");
    input.text = "my words".into();
    input.keep_in(0);
    assert!(input.rows.is_empty());
    assert_eq!(input.text, format!("my words\n{long}"));
}

#[test]
fn a_send_has_the_words_trimmed_the_texts_and_the_files() {
    let mut input = ChatInput {
        text: "  look at this  ".into(),
        adding: Some(AddText {
            name: " log ".into(),
            text: "line".into(),
        }),
        ..ChatInput::default()
    };
    input.attach_text();
    input.attach_file("shot.PNG", b"abc");
    assert_eq!(
        input.body(),
        serde_json::json!({"text": "look at this",
            "texts": [{"name": "log", "text": "line"}],
            "files": [{"name": "shot.PNG", "b64": "YWJj"}]})
    );
    assert!(
        matches!(&input.rows[1], Row::File { picture: true, .. }),
        "a .PNG is a picture"
    );
    assert_eq!(input.rows[0].title(), "Text: log");
}

#[test]
fn a_file_over_8_mb_is_left_out_with_why() {
    let mut input = ChatInput::default();
    input.attach_file("big.zip", &vec![0; BIGGEST + 1]);
    assert!(input.rows.is_empty());
    assert_eq!(input.why, "big.zip is over 8 MB: send it another way.");
}

#[test]
fn send_waits_for_words_or_a_row_and_never_while_the_box_is_off_or_a_send_runs() {
    let mut input = ChatInput::default();
    assert!(!input.ready(false, false), "empty");
    input.text = " ".into();
    assert!(!input.ready(false, false), "blank");
    input.text = "hi".into();
    assert!(input.ready(false, false));
    assert!(!input.ready(true, false), "off");
    assert!(!input.ready(false, true), "a send runs");
}

#[test]
fn a_quote_goes_into_the_box_line_by_line_after_what_you_typed() {
    let mut input = ChatInput {
        text: "Yes".into(),
        ..ChatInput::default()
    };
    input.quote("50 ms per try\n10 tries");
    assert_eq!(input.text, "Yes\n> 50 ms per try\n> 10 tries\n");
}

#[test]
fn characters_are_counted_with_a_comma() {
    assert_eq!(Row::count(&"x".repeat(1234)), "1,234 characters");
    assert_eq!(Row::count("abc"), "3 characters");
}

#[test]
fn a_thread_is_read_with_each_messages_blocks_and_time() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let body = json!({"messages": [
        {"n": 1, "at": "2026-11-23T14:31:00Z", "who": "session", "kind": "say", "text": "# Plan\n- one"}
    ]});
    let thread = Thread::parse(&body).expect("a valid thread");
    let message = &thread.messages[0];
    assert_eq!(
        message.blocks,
        vec![
            Block::Heading(1, vec![plain("Plan")]),
            Block::Bullets(vec![vec![plain("one")]]),
        ]
    );
    assert_eq!(message.time, "14:31");
}

#[test]
fn a_run_of_text_is_named_by_its_plain_words() {
    let blocks =
        ChatText::blocks("See [the ticket](https://example.test/SHOP-1), **now**\nand `later`");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(640.0, 200.0))
        .with_context_setup(Window::setup)
        .build_ui(move |ui| ChatView { blocks: &blocks }.show(ui));
    harness.run();
    harness.get_by_label("See the ticket, now\nand later");
}
