use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use num_traits::ToPrimitive;
use prw_ui::theme::{self, Palette, SPRING_NIGHT};
use prw_ui::themes::SPRING;
use prw_window::chat::{Attached, AttachedUi, Message, Thread, ThreadAnswer};
use prw_window::chatcopy::{ChatCopy, GalleyKind, RecordedGalley, RecordedSpan, TableCell};
use prw_window::chatinput::{AddText, ChatInput, Row, BIGGEST, LONG};
use prw_window::chatlinks::ChatLinksUi;
use prw_window::chatmessage::{MessageGo, MessageView};
use prw_window::chatround::RoundState;
use prw_window::chattext::{Block, ChatText, ChatView, Span};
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
        "| File | Lines |\n|---|---|\n| LabelsTest | 11 |\n```\nlet a = 1;\n  b\n```",
    );
    assert_eq!(
        blocks,
        vec![
            Block::Table(
                vec![vec![plain("File")], vec![plain("Lines")]],
                vec![vec![vec![plain("LabelsTest")], vec![plain("11")]]]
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
        ChatText::spans("The job is `StocktakeJob`, **twice** or *once*."),
        vec![
            plain("The job is "),
            Span {
                code: true,
                ..plain("StocktakeJob")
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
fn a_paste_over_200_characters_becomes_a_text_row_and_keep_it_puts_it_back() {
    let mut input = ChatInput::default();
    assert_eq!(LONG, 200);
    assert!(
        !input.is_pasted_away(&"a".repeat(200)),
        "200 stay in the box"
    );
    assert!(input.is_pasted_away(&"a".repeat(201)), "201 make a row");
    input.rows.clear();
    let long = "word ".repeat(120);
    assert!(input.is_pasted_away(&long));
    assert_eq!(input.rows.len(), 1);
    assert_eq!(input.rows[0].title(), "Text: pasted text");
    assert_eq!(input.rows[0].note(), "600 characters");
    input.text = "my words".into();
    input.keep_in(0);
    assert_eq!(input.rows, []);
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
    let send = input.send_data();
    assert_eq!(send.text, "look at this");
    assert_eq!(
        send.texts
            .iter()
            .map(|t| (t.name.as_str(), t.text.as_str()))
            .collect::<Vec<_>>(),
        [("log", "line")]
    );
    assert_eq!(
        send.files
            .iter()
            .map(|f| (f.name.as_str(), f.b64.as_str()))
            .collect::<Vec<_>>(),
        [("shot.PNG", "YWJj")]
    );
    assert!(
        matches!(&input.rows[1], Row::File { picture: true, .. }),
        "a .PNG is a picture"
    );
    assert_eq!(input.rows[0].title(), "Text: log");
}

#[test]
fn shorter_text_with_line_breaks_is_typed_and_makes_no_row() {
    let mut input = ChatInput::default();
    assert!(!input.is_pasted_away("one\ntwo\n\nthree\n"));
    assert!(!input.is_pasted_away(&"line\n".repeat(40)));
    assert_eq!(input.rows, []);
}

#[test]
fn a_pasted_picture_is_a_png_file_named_pasted_picture_png() {
    let mut input = ChatInput::default();
    input.attach_picture(&egui::ColorImage::filled([3, 2], egui::Color32::RED));
    assert_eq!(input.why, "");
    assert_eq!(input.rows.len(), 1);
    assert_eq!(input.rows[0].title(), "pasted picture.png");
    let b64 = input.send_data().files[0].b64.clone();
    let png = STANDARD.decode(b64).unwrap();
    let read = image::load_from_memory_with_format(&png, image::ImageFormat::Png).unwrap();
    assert_eq!((read.width(), read.height()), (3, 2));
}

#[test]
fn a_picture_pasted_in_two_tabs_shows_its_own_bytes_in_each() {
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    let shown: Vec<(String, Vec<u8>)> = [egui::Color32::RED, egui::Color32::BLUE]
        .into_iter()
        .map(|colour| {
            let mut tab = ChatInput::default();
            tab.attach_picture(&egui::ColorImage::filled([2, 2], colour));
            match tab.rows[0].thumb() {
                Some(egui::ImageSource::Bytes { uri, bytes }) => {
                    ctx.include_bytes(uri.clone(), bytes.clone());
                    (uri.to_string(), bytes.to_vec())
                }
                other => panic!("no picture thumbnail: {other:?}"),
            }
        })
        .collect();
    assert_ne!(shown[0].1, shown[1].1);
    for (uri, bytes) in shown {
        match ctx.try_load_bytes(&uri) {
            Ok(egui::load::BytesPoll::Ready { bytes: loaded, .. }) => {
                assert_eq!(loaded.as_ref(), bytes.as_slice(), "{uri}");
            }
            Ok(egui::load::BytesPoll::Pending { .. }) => panic!("{uri} still loading"),
            Err(why) => panic!("{uri} not loaded: {why}"),
        }
    }
}

#[test]
fn a_png_row_and_a_kept_png_have_a_thumbnail_and_a_text_has_none() {
    let mut input = ChatInput::default();
    input.attach_file("shot.png", b"png");
    input.attach_file("clip.gif", b"gif");
    input.attach_file("photo.heic", b"heic");
    input.text = String::new();
    assert!(input.is_pasted_away(&"a".repeat(300)));
    let uris: Vec<Option<String>> = input
        .rows
        .iter()
        .map(|row| {
            row.thumb().map(|source| match source {
                egui::ImageSource::Bytes { uri, .. } => uri.to_string(),
                other => panic!("not bytes: {other:?}"),
            })
        })
        .collect();
    assert!(matches!(
        uris.as_slice(),
        [Some(png), Some(gif), None, None]
            if png.starts_with("bytes://chat-row/")
                && png.ends_with("/shot.png")
                && gif.starts_with("bytes://chat-row/")
                && gif.ends_with("/clip.gif")
    ));
    let kept = |path: &str| Attached {
        name: "shot.png".into(),
        path: path.into(),
    };
    assert!(matches!(
        kept("/chats/ab12/shot.png").thumb(),
        Some(egui::ImageSource::Uri(uri)) if uri == "file:///chats/ab12/shot.png"
    ));
    assert!(kept("/chats/ab12/notes.txt").thumb().is_none());
}

#[test]
fn a_file_over_8_mb_is_left_out_with_why() {
    let mut input = ChatInput::default();
    input.attach_file("big.zip", &vec![0; BIGGEST + 1]);
    assert_eq!(input.rows, []);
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
    assert_eq!(Row::count("a"), "1 character");
}

#[test]
fn a_thread_is_read_with_each_messages_blocks_and_time() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let body = json!({"messages": [
        {"n": 1, "at": "2026-11-23T14:31:00Z", "who": "session", "kind": "say", "text": "# Plan\n- one"}
    ]});
    let thread =
        Thread::from(serde_json::from_value::<ThreadAnswer>(body).expect("a valid thread"));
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
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(640.0, 200.0))
            .build_ui(move |ui| {
                let _ = ChatView { blocks: &blocks }.show(ui);
            });
    harness.run();
    harness.get_by_label("See the ticket, now\nand later");
}

fn pixel_at(at: f32) -> u32 {
    at.to_u32().unwrap_or_default()
}

fn bubble_harness(
    who: &str,
    text: &str,
    palette: &'static Palette,
) -> Harness<'static, Option<MessageGo>> {
    sized_bubble_harness(who, text, palette, 520.0)
}

fn sized_bubble_harness(
    who: &str,
    text: &str,
    palette: &'static Palette,
    width: f32,
) -> Harness<'static, Option<MessageGo>> {
    let body = json!({"messages": [
        {"n": 1, "at": "2026-11-23T14:31:00Z", "who": who, "kind": "say", "text": text}
    ]});
    let thread =
        Thread::from(serde_json::from_value::<ThreadAnswer>(body).expect("a valid thread"));
    let message: Message = thread.messages.into_iter().next().unwrap();
    let mut harness = prw_ui::kit_harness::builder(palette, crate::common::setup)
        .with_size(egui::vec2(width, 260.0))
        .build_ui_state(
            move |ui, last: &mut Option<MessageGo>| {
                let view = MessageView {
                    message: &message,
                    last: true,
                    run: false,
                    widget: None,
                    trace_open: false,
                    round: RoundState::Ready,
                };
                if let Some(go) = view.show(ui) {
                    *last = Some(go);
                }
            },
            None,
        );
    harness.run();
    harness
}

fn copied_texts(harness: &Harness<'static, Option<MessageGo>>) -> Vec<String> {
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::CopyText(words) => Some(words.clone()),
            _ => None,
        })
        .collect()
}

fn drag_select(
    harness: &mut Harness<'static, Option<MessageGo>>,
    from: egui::Pos2,
    to: egui::Pos2,
) {
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(from));
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(to));
    harness.step();
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(2);
}

#[test]
fn a_fenced_code_block_in_claudes_bubble_has_a_copy_button_that_copies_without_fences() {
    let mut harness = bubble_harness(
        "session",
        "Check this:\n```rust\nlet x = 1;\nlet y = 2;\n```",
        &SPRING_NIGHT,
    );
    harness.get_by_label("Copy code").click();
    harness.step();
    assert!(
        copied_texts(&harness).contains(&"let x = 1;\nlet y = 2;".to_string()),
        "copy outputs block without fences: {:?}",
        copied_texts(&harness)
    );
    harness.step();
    assert!(harness.query_by_label("Copied").is_some());
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn code_background_differs_from_claudes_and_your_bubbles() {
    for palette in [&SPRING_NIGHT, &SPRING] {
        let mut harness = bubble_harness("session", "Look:\n```rust\nlet x = 1;\n```", palette);
        let rect = harness.get_by_label("let x = 1;").rect();
        let ppp = harness.ctx.pixels_per_point();
        let image = harness.render().expect("render code block");
        let pixel = image
            .get_pixel(
                pixel_at((rect.left() - 2.0) * ppp),
                pixel_at(rect.center().y * ppp),
            )
            .0;
        assert_ne!(
            pixel,
            palette.raised.to_array(),
            "differs from Claude bubble"
        );
        assert_ne!(
            pixel,
            palette.blue_wash.to_array(),
            "differs from your bubble"
        );
        assert_ne!(pixel, palette.bg.to_array(), "differs from canvas");
    }
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn inline_code_renders_on_a_background_different_from_the_bubble() {
    let spans = ChatText::spans("Run `cargo test` now.");
    assert!(spans
        .iter()
        .any(|span| span.code && span.text == "cargo test"));
    let mut harness = bubble_harness("session", "Run `   ` now.", &SPRING_NIGHT);
    let node = harness
        .query_all_by_label_contains("Run ")
        .next()
        .expect("inline code paragraph");
    let rect = node.rect();
    let run_w = harness.ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(
                "Run ".into(),
                theme::regular(theme::BODY),
                SPRING_NIGHT.text,
            )
            .size()
            .x
    });
    let ppp = harness.ctx.pixels_per_point();
    let image = harness.render().expect("render inline code");
    let pixel = image
        .get_pixel(
            pixel_at((rect.left() + run_w + 4.0) * ppp),
            pixel_at(rect.center().y * ppp),
        )
        .0;
    assert_ne!(
        pixel,
        SPRING_NIGHT.raised.to_array(),
        "inline code background differs from Claude bubble fill"
    );
}

#[test]
fn dragging_over_your_bubble_and_claudes_bubble_selects_text_and_copies_on_cmd_c() {
    for who in ["you", "session"] {
        let mut harness =
            bubble_harness(who, "Alpha beta gamma\n\nSecond paragraph", &SPRING_NIGHT);
        let first = harness.get_by_label("Alpha beta gamma").rect();
        let second = harness.get_by_label("Second paragraph").rect();
        let from = egui::pos2(first.left() + 2.0, first.center().y);
        let to = egui::pos2(second.right() - 2.0, second.center().y);
        drag_select(&mut harness, from, to);
        harness.input_mut().events.push(egui::Event::Copy);
        harness.step();
        let copied = copied_texts(&harness);
        assert!(
            copied
                .iter()
                .any(|text| text.contains("Alpha") && text.contains("Second")),
            "{who}: Cmd+C copies cross-block selection: {copied:?}"
        );
        if who == "session" {
            let click_pos = egui::pos2(first.left() + 10.0, first.center().y);
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos: click_pos,
                button: egui::PointerButton::Secondary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            });
            harness.step();
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos: click_pos,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            });
            harness.run_steps(2);
            assert!(harness.query_by_label("Copy").is_some());
            harness.get_by_label("Quote").click();
            harness.step();
            assert!(
                matches!(harness.state(), Some(MessageGo::Quote(words)) if words.contains("Alpha")),
                "Quote uses the selected text: {:?}",
                harness.state()
            );
        }
    }
}

#[test]
fn an_indented_fence_under_a_list_item_becomes_a_code_block() {
    let blocks = ChatText::blocks("- Run:\n  ```sh\n  echo hi\n  ```");
    assert_eq!(
        blocks,
        vec![
            Block::Bullets(vec![vec![plain("Run:")]]),
            Block::Code(vec!["echo hi".into()]),
        ]
    );
}

#[test]
fn bare_addresses_keys_and_repo_numbers_become_links() {
    use prw_window::chatlinks::ChatLinks;
    let links = ChatLinks {
        jira: "https://j.example".into(),
        repos: [("accounts".into(), "https://github.com/o/accounts".into())].into(),
        projects: vec!["ABC".into()],
    };
    let linked = |line: &str| -> Vec<(String, String)> {
        links
            .spans(ChatText::spans(line))
            .into_iter()
            .filter_map(|span| span.link.map(|link| (span.text, link)))
            .collect()
    };
    let pair = |text: &str, link: &str| (text.to_string(), link.to_string());
    assert_eq!(
        linked("See https://example.com/a?b=1."),
        [pair(
            "https://example.com/a?b=1",
            "https://example.com/a?b=1"
        )]
    );
    assert_eq!(
        linked("ABC-12 and (accounts#197)."),
        [
            pair("ABC-12", "https://j.example/browse/ABC-12"),
            pair("accounts#197", "https://github.com/o/accounts/pull/197"),
        ]
    );
    let none = Vec::<(String, String)>::new();
    assert_eq!(linked("`https://example.com ABC-12 accounts#197`"), none);
    assert_eq!(linked("other#197 feature/ABC-12 ABC-12-fix"), none);
    assert_eq!(
        linked("[ABC-12](https://a.example)"),
        [pair("ABC-12", "https://a.example")]
    );
    assert_eq!(linked("XYZ-116 and docs/XYZ-116/"), none);
    let unread = ChatLinks {
        projects: Vec::new(),
        ..links.clone()
    };
    assert_eq!(unread.spans(ChatText::spans("ABC-12")), [plain("ABC-12")]);
    let no_jira = ChatLinks::default();
    assert_eq!(no_jira.spans(ChatText::spans("ABC-12")), [plain("ABC-12")]);
    let mut blocks = ChatText::blocks("```\nABC-12\n```\n- ABC-12");
    links.blocks(&mut blocks);
    assert_eq!(blocks[0], Block::Code(vec!["ABC-12".into()]));
    assert!(matches!(&blocks[1], Block::Bullets(items) if items[0][0].link.is_some()));
}

fn painted(shape: &egui::Shape, found: &mut Vec<std::sync::Arc<egui::Galley>>) {
    match shape {
        egui::Shape::Text(text) => found.push(std::sync::Arc::clone(&text.galley)),
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|one| painted(one, found)),
        _ => {}
    }
}

fn broken_words(harness: &Harness<'static, Option<MessageGo>>) -> Vec<String> {
    let mut galleys = Vec::new();
    for clipped in &harness.output().shapes {
        painted(&clipped.shape, &mut galleys);
    }
    galleys
        .iter()
        .filter(|galley| {
            galley.rows.windows(2).any(|pair| {
                let end = pair[0].row.glyphs.last();
                let start = pair[1].row.glyphs.first();
                !pair[0].ends_with_newline
                    && end.is_some_and(|glyph| !glyph.chr.is_whitespace())
                    && start.is_some_and(|glyph| !glyph.chr.is_whitespace())
            })
        })
        .map(|galley| galley.text().to_string())
        .collect()
}

#[test]
fn a_five_column_table_uses_the_bubbles_width_and_breaks_no_word() {
    let prose = "The acme service keeps each order and its notes for the shop team. ".repeat(3);
    let table = "| Service or job | Architecture | Latency budget | Owner today | Next step |\n\
        |---|---|---|---|---|\n\
        | the `OrderSweeper` job | one `worker` per shop | 20 to 100 ms | Lena and the team | split the `queue` first |";
    let harness = sized_bubble_harness(
        "session",
        &format!("{prose}\n\n{table}"),
        &SPRING_NIGHT,
        900.0,
    );
    assert_eq!(broken_words(&harness), Vec::<String>::new());
    let text = harness
        .query_all_by_label_contains("The acme service")
        .next()
        .expect("the prose")
        .rect();
    let last = harness.get_by_label("split the queue first").rect();
    assert!(
        last.right() > text.left() + text.width() * 0.85,
        "the table spreads over the text's width: {last:?} in {text:?}"
    );
}

#[test]
fn a_small_table_draws_and_a_narrow_bubble_keeps_words_whole() {
    let one = sized_bubble_harness("session", "| Shop |\n|---|\n| Acme |", &SPRING_NIGHT, 520.0);
    one.get_by_label("Acme");
    let narrow = sized_bubble_harness(
        "session",
        "| Shop | Owner | State | Notes |\n|---|---|---|---|\n\
         | Acmeinternational | Lena | reconciliation | `OrderSweeper` waits |",
        &SPRING_NIGHT,
        180.0,
    );
    assert_eq!(broken_words(&narrow), Vec::<String>::new());
}

fn message_links(text: &str) -> Vec<(String, String)> {
    let body = json!({"messages": [
        {"n": 1, "at": "2026-11-23T14:31:00Z", "who": "session", "kind": "say", "text": text}
    ]});
    let thread =
        Thread::from(serde_json::from_value::<ThreadAnswer>(body).expect("a valid thread"));
    let mut found = Vec::new();
    for block in &thread.messages[0].blocks {
        if let Block::Paragraph(lines) | Block::Bullets(lines) = block {
            for span in lines.iter().flatten() {
                assert!(
                    !span.text.contains("]("),
                    "raw markdown shown: {}",
                    span.text
                );
                if let Some(link) = &span.link {
                    found.push((span.text.clone(), link.clone()));
                }
            }
        }
    }
    found
}

#[test]
fn a_file_link_a_web_link_and_bare_paths_show_their_labels_as_links() {
    let found = message_links(
        "- [the folder](file:///tmp/x/)\n- [a page](https://example.com/a)\n- see /tmp/x/run.md\n- and ~/notes/run.md",
    );
    let labels: Vec<_> = found.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(
        labels,
        ["the folder", "a page", "/tmp/x/run.md", "~/notes/run.md"]
    );
    assert_eq!(found[0].1, "file:///tmp/x/");
    assert_eq!(found[3].1, "~/notes/run.md");
}

#[test]
fn text_that_only_looks_like_a_path_has_no_link() {
    assert_eq!(
        message_links("1/2 of it, and/or a lone / and `/tmp/x/run.md` too"),
        Vec::<(String, String)>::new()
    );
}

#[test]
fn a_markdown_link_is_one_linked_span_and_a_trailing_mark_stays_out_of_a_path() {
    use prw_window::chatlinks::ChatLinks;
    let links = ChatLinks::default();
    let linked = |text: &str, link: &str| Span {
        link: Some(link.into()),
        ..plain(text)
    };
    assert_eq!(
        links.spans(ChatText::spans("Open [the folder](file:///tmp/x/) now")),
        [
            plain("Open "),
            linked("the folder", "file:///tmp/x/"),
            plain(" now"),
        ]
    );
    assert_eq!(
        links.spans(ChatText::spans("Wrote /tmp/x/run.md.")),
        [
            plain("Wrote "),
            linked("/tmp/x/run.md", "/tmp/x/run.md"),
            plain("."),
        ]
    );
}

fn pressed(
    text: &str,
    label: &str,
    home: &std::path::Path,
) -> (String, Vec<String>, Option<MessageGo>) {
    let log = home.join("open.log");
    std::env::set_var("HOME", home);
    std::env::set_var("PRW_OPEN_LOG", &log);
    let mut harness = bubble_harness("session", text, &SPRING_NIGHT);
    harness.get_by_label(label).click();
    harness.step();
    let urls = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect();
    let go = harness.state().clone();
    (std::fs::read_to_string(&log).unwrap_or_default(), urls, go)
}

#[test]
fn a_press_on_a_path_hands_it_out_and_a_press_on_a_web_link_opens_the_browser() {
    let home = std::env::temp_dir().join(format!("prw-chatpress-{}", std::process::id()));
    std::fs::create_dir_all(home.join("notes")).unwrap();
    std::fs::write(home.join("notes/run.md"), "x").unwrap();
    let (opened, urls, go) = pressed("~/notes/run.md", "~/notes/run.md", &home);
    assert_eq!(go, Some(MessageGo::File(home.join("notes/run.md"))));
    assert_eq!(opened, "");
    assert!(urls.is_empty(), "{urls:?}");
    let (opened, urls, go) = pressed("[a page](https://example.com/a)", "a page", &home);
    assert_eq!(opened, "");
    assert_eq!(urls, ["https://example.com/a"]);
    assert_eq!(go, None);
}

#[test]
fn a_link_whose_label_is_code_is_one_code_styled_link() {
    let spans = ChatText::spans("[`Foo.bar`](https://example.com/Foo.java)");
    assert_eq!(
        spans,
        vec![Span {
            code: true,
            link: Some("https://example.com/Foo.java".into()),
            ..plain("Foo.bar")
        }]
    );
}

#[test]
fn the_preview_and_the_ticket_body_show_the_same_text_and_links() {
    let bodies = [
        "See [`Foo.bar`](https://example.com/Foo.java) now",
        "See [the page](https://example.com/p) now",
        "See **bold** now",
        "See *italic* now",
        "See `code` now",
        "See [https://example.com/x](https://example.com/x) now",
    ];
    for body in bodies {
        let spans = ChatText::spans(body);
        let doc = prw_core::jira::adf::to_adf(body);
        let links: Vec<_> = spans
            .iter()
            .filter_map(|span| span.link.as_deref())
            .collect();
        assert_eq!(
            ChatText::plain(&spans),
            prw_core::jira::adf::plain(&doc).trim_end(),
            "{body}"
        );
        assert_eq!(links, prw_core::jira::adf::links(&doc), "{body}");
    }
}

#[test]
fn compacted_message_draws_line_with_time() {
    let message = Message {
        n: 1,
        who: "app".into(),
        kind: "compacted".into(),
        text: "Conversation compacted".into(),
        time: "01:46".into(),
        ..Message::default()
    };
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(480.0, 120.0))
        .build_ui(move |ui| {
            let view = MessageView {
                message: &message,
                last: true,
                run: false,
                widget: None,
                trace_open: false,
                round: RoundState::Ready,
            };
            view.show(ui);
        });
    harness.run();
    assert!(harness
        .query_by_label("Conversation compacted · 01:46")
        .is_some());
}

#[test]
fn heading_has_more_top_breathing_room_than_a_paragraph_and_blocks_keep_clean_gaps() {
    let blocks = ChatText::blocks(
        "First paragraph\n\nSecond paragraph\n\n## Section head\n\nThird paragraph",
    );
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(520.0, 260.0))
        .build_ui(move |ui| {
            let _ = ChatView { blocks: &blocks }.show(ui);
        });
    harness.run();
    let first = harness.get_by_label("First paragraph").rect();
    let second = harness.get_by_label("Second paragraph").rect();
    let head = harness.get_by_label("Section head").rect();
    let para_gap = second.top() - first.bottom();
    let head_gap = head.top() - second.bottom();
    assert!(
        para_gap >= theme::SMALL_GAP - 0.5,
        "paragraph gap ({para_gap}) should be at least SMALL_GAP"
    );
    assert!(
        head_gap >= para_gap + theme::ROW_GAP - 0.5,
        "heading top gap ({head_gap}) should exceed paragraph gap ({para_gap}) by ROW_GAP"
    );
}

#[test]
fn chat_bubble_uses_card_pad_within_bubble_share() {
    fn walk(
        shape: &egui::Shape,
        fill: egui::Color32,
        bubble: &mut Option<egui::Rect>,
        text_rect: &mut Option<egui::Rect>,
    ) {
        match shape {
            egui::Shape::Rect(r) if r.fill == fill && r.rect.width() > 40.0 => {
                *bubble = Some(r.rect);
            }
            egui::Shape::Text(t) if t.galley.text().contains("Hello from the session.") => {
                *text_rect = Some(egui::Rect::from_min_size(t.pos, t.galley.size()));
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    walk(s, fill, bubble, text_rect);
                }
            }
            _ => {}
        }
    }

    let message = Message {
        n: 1,
        who: "session".into(),
        kind: "say".into(),
        text: "Hello from the session.".into(),
        blocks: ChatText::blocks("Hello from the session."),
        time: "14:00".into(),
        ..Message::default()
    };
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(500.0, 140.0))
        .build_ui(move |ui| {
            let view = MessageView {
                message: &message,
                last: true,
                run: false,
                widget: None,
                trace_open: false,
                round: RoundState::Ready,
            };
            view.show(ui);
        });
    harness.run();
    let mut bubble = None;
    let mut text_rect = None;
    for clipped in &harness.output().shapes {
        walk(
            &clipped.shape,
            SPRING_NIGHT.raised,
            &mut bubble,
            &mut text_rect,
        );
    }
    let bubble = bubble.expect("session bubble rect");
    let text = text_rect.expect("bubble body text rect");
    let left_pad = text.left() - bubble.left();
    let top_pad = text.top() - bubble.top();
    assert!(
        (left_pad - 12.0).abs() <= 1.5,
        "chat bubble left padding should be 12 px, got {left_pad} (bubble={bubble:?}, text={text:?})"
    );
    assert!(
        (top_pad - 10.0).abs() <= 1.5,
        "chat bubble top padding should be 10 px, got {top_pad} (bubble={bubble:?}, text={text:?})"
    );
    assert!(
        bubble.width() <= 500.0 * 0.88 + 2.0,
        "bubble width {} exceeds BUBBLE_SHARE",
        bubble.width()
    );
}

#[test]
fn inline_link_underlines_only_on_hover() {
    fn inspect_rest(
        shape: &egui::Shape,
        blue: egui::Color32,
        underlines: &mut usize,
        first_x: &mut Option<(f32, f32)>,
        second_x: &mut Option<(f32, f32)>,
        text_pos: &mut egui::Pos2,
    ) {
        match shape {
            egui::Shape::Text(t) if t.galley.text().contains("See first and second now") => {
                *text_pos = t.pos;
                for section in &t.galley.job.sections {
                    assert_eq!(
                        section.format.underline,
                        egui::Stroke::NONE,
                        "inline chat link must not carry a permanent underline at rest"
                    );
                }
                let row = &t.galley.rows[0];
                let first_start = row.row.glyphs[4].pos.x;
                let first_end = row.row.glyphs[8].pos.x + row.row.glyphs[8].advance_width;
                let second_start = row.row.glyphs[14].pos.x;
                let second_end = row.row.glyphs[19].pos.x + row.row.glyphs[19].advance_width;
                *first_x = Some((t.pos.x + first_start, t.pos.x + first_end));
                *second_x = Some((t.pos.x + second_start, t.pos.x + second_end));
            }
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == blue && (points[0].y - points[1].y).abs() < 0.5 =>
            {
                *underlines += 1;
            }
            egui::Shape::Vec(all) => {
                for s in all {
                    inspect_rest(s, blue, underlines, first_x, second_x, text_pos);
                }
            }
            _ => {}
        }
    }
    fn collect_blue_lines(shape: &egui::Shape, blue: egui::Color32, lines: &mut Vec<(f32, f32)>) {
        match shape {
            egui::Shape::LineSegment { points, stroke }
                if stroke.color == blue && (points[0].y - points[1].y).abs() < 0.5 =>
            {
                lines.push((points[0].x.min(points[1].x), points[0].x.max(points[1].x)));
            }
            egui::Shape::Vec(all) => {
                for s in all {
                    collect_blue_lines(s, blue, lines);
                }
            }
            _ => {}
        }
    }

    let blocks = ChatText::blocks("See [first](https://a.test) and [second](https://b.test) now");
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(520.0, 120.0))
        .build_ui(move |ui| {
            let _ = ChatView { blocks: &blocks }.show(ui);
        });
    harness.run();
    let mut rest_underlines = 0usize;
    let mut first_link_x = None;
    let mut second_link_x = None;
    let mut text_pos = egui::Pos2::ZERO;
    for clipped in &harness.output().shapes {
        inspect_rest(
            &clipped.shape,
            SPRING_NIGHT.blue,
            &mut rest_underlines,
            &mut first_link_x,
            &mut second_link_x,
            &mut text_pos,
        );
    }
    assert_eq!(
        rest_underlines, 0,
        "inline link must paint no underline at rest"
    );
    let (fx0, fx1) = first_link_x.expect("first link span");
    let (sx0, _sx1) = second_link_x.expect("second link span");
    let hover_pos = egui::pos2(f32::midpoint(fx0, fx1), text_pos.y + 8.0);
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(hover_pos));
    harness.run();
    let mut hover_lines: Vec<(f32, f32)> = Vec::new();
    for clipped in &harness.output().shapes {
        collect_blue_lines(&clipped.shape, SPRING_NIGHT.blue, &mut hover_lines);
    }
    assert_eq!(
        hover_lines.len(),
        1,
        "hovering first link must paint exactly one underline, got {hover_lines:?}"
    );
    let (lx0, lx1) = hover_lines[0];
    assert!(
        (lx0 - fx0).abs() <= 2.0 && (lx1 - fx1).abs() <= 2.0 && lx1 < sx0,
        "hover underline ({lx0}..{lx1}) must cover only first link ({fx0}..{fx1}), not second ({sx0})"
    );
}

#[test]
fn list_items_and_blocks_use_section_gap() {
    let blocks =
        ChatText::blocks("Intro line\n\n- Bullet one\n- Bullet two\n\n1. Num one\n2. Num two");
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(520.0, 260.0))
        .build_ui(move |ui| {
            let _ = ChatView { blocks: &blocks }.show(ui);
        });
    harness.run();
    let intro = harness.get_by_label("Intro line").rect();
    let b1 = harness.get_by_label("Bullet one").rect();
    let b2 = harness.get_by_label("Bullet two").rect();
    let n1 = harness.get_by_label("Num one").rect();
    let n2 = harness.get_by_label("Num two").rect();
    let block_gap = b1.top() - intro.bottom();
    let bullet_gap = b2.top() - b1.bottom();
    let num_gap = n2.top() - n1.bottom();
    assert!(
        block_gap >= theme::SECTION_GAP - 0.5,
        "block gap ({block_gap}) should be at least SECTION_GAP ({})",
        theme::SECTION_GAP
    );
    assert!(
        bullet_gap >= theme::SECTION_GAP - 0.5,
        "bullet gap ({bullet_gap}) should be at least SECTION_GAP ({})",
        theme::SECTION_GAP
    );
    assert!(
        num_gap >= theme::SECTION_GAP - 0.5,
        "numbered list gap ({num_gap}) should be at least SECTION_GAP ({})",
        theme::SECTION_GAP
    );
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn inline_code_is_a_borderless_wash_and_entities_decode_as_plain_text() {
    let spans = ChatText::spans("a &#42;b&#42; c and [x &#42;y&#42;](https://example.com)");
    assert_eq!(
        spans,
        vec![
            plain("a *b* c and "),
            Span {
                link: Some("https://example.com".into()),
                ..plain("x *y*")
            },
        ]
    );
    let mut harness = bubble_harness("session", "Run `   ` now.", &SPRING_NIGHT);
    let rect = harness
        .query_all_by_label_contains("Run ")
        .next()
        .expect("inline code paragraph")
        .rect();
    let run_w = harness.ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(
                "Run ".into(),
                theme::regular(theme::BODY),
                SPRING_NIGHT.text,
            )
            .size()
            .x
    });
    let ppp = harness.ctx.pixels_per_point();
    let image = harness.render().expect("render inline code");
    let row = pixel_at(rect.center().y * ppp);
    let at = |dx: f32| {
        image
            .get_pixel(pixel_at((rect.left() + run_w + dx) * ppp), row)
            .0
    };
    let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).take(3).all(|(x, y)| x.abs_diff(y) <= 2);
    let ground = SPRING_NIGHT.raised;
    let wash = theme::over(theme::code_wash(&SPRING_NIGHT), ground);
    assert!(
        near(at(12.0), wash.to_array()),
        "the inside of an inline code piece is the wash over the bubble"
    );
    let away = |pixel: [u8; 4]| -> u32 {
        pixel
            .iter()
            .zip(ground.to_array())
            .take(3)
            .map(|(x, y)| u32::from(x.abs_diff(y)))
            .sum()
    };
    assert!(
        (0..9u8).all(|dx| away(at(f32::from(dx))) <= away(wash.to_array()) + 3),
        "borderless inline code must not draw an edge stronger than its wash"
    );
    assert_ne!(
        at(12.0),
        SPRING_NIGHT.code_bg.to_array(),
        "inline code does not use the block's code_bg"
    );
}

fn recorded_galley(spans: &[Span], kind: GalleyKind) -> RecordedGalley {
    let mut text = String::new();
    let mut recorded = Vec::new();
    for span in spans {
        let start = text.len();
        text.push_str(&span.text);
        let end = text.len();
        recorded.push(RecordedSpan {
            start,
            end,
            bold: span.bold,
            code: span.code,
            link: span.link.clone(),
        });
    }
    RecordedGalley {
        text,
        spans: recorded,
        kind,
        rect: egui::Rect::ZERO,
    }
}

fn right_click(harness: &mut Harness<'static, Option<MessageGo>>, pos: egui::Pos2) {
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(pos));
    harness.step();
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.step();
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(2);
}

#[test]
fn chat_copy_restores_inline_code_bold_and_links_and_has_no_thin_spaces() {
    let spans = ChatText::spans(
        "Run `cargo test` for **fast** [docs](https://example.com/d) and [`Foo.bar`](https://example.com/f).",
    );
    let galley = recorded_galley(&spans, GalleyKind::Plain);
    let full = ChatCopy::rewrite(std::slice::from_ref(&galley), &galley.text, None).unwrap();
    assert_eq!(
        full,
        "Run `cargo test` for **fast** [docs](https://example.com/d) and [`Foo.bar`](https://example.com/f)."
    );
    let inner_code = ChatCopy::rewrite(std::slice::from_ref(&galley), "cargo test", None).unwrap();
    assert_eq!(inner_code, "`cargo test`");
    let partial_code = ChatCopy::rewrite(std::slice::from_ref(&galley), "cargo", None).unwrap();
    assert_eq!(partial_code, "cargo");
    let partial_link = ChatCopy::rewrite(std::slice::from_ref(&galley), "Foo", None).unwrap();
    assert_eq!(partial_link, "Foo");
}

#[test]
fn chat_copy_restores_headings_lists_quotes_fences_and_tables() {
    let mut quote = recorded_galley(&ChatText::spans("first **line**"), GalleyKind::Quote);
    quote.text.push('\n');
    let line2_start = quote.text.len();
    quote.text.push_str("code");
    quote.spans.push(RecordedSpan {
        start: line2_start,
        end: quote.text.len(),
        bold: false,
        code: true,
        link: None,
    });
    let galleys = vec![
        recorded_galley(&ChatText::spans("Plan"), GalleyKind::Heading(2)),
        recorded_galley(&ChatText::spans("one `a`"), GalleyKind::Bullet),
        recorded_galley(&ChatText::spans("two"), GalleyKind::Bullet),
        recorded_galley(&ChatText::spans("step"), GalleyKind::Numbered(1)),
        quote,
        RecordedGalley {
            text: "let x = 1;".into(),
            spans: Vec::new(),
            kind: GalleyKind::CodeBlock,
            rect: egui::Rect::ZERO,
        },
        recorded_galley(
            &ChatText::spans("File"),
            GalleyKind::TableCell(TableCell {
                table: 0,
                row: 0,
                col: 0,
                cols: 2,
                header: true,
            }),
        ),
        recorded_galley(
            &ChatText::spans("Lines"),
            GalleyKind::TableCell(TableCell {
                table: 0,
                row: 0,
                col: 1,
                cols: 2,
                header: true,
            }),
        ),
        recorded_galley(
            &ChatText::spans("`app.rs`"),
            GalleyKind::TableCell(TableCell {
                table: 0,
                row: 1,
                col: 0,
                cols: 2,
                header: false,
            }),
        ),
        recorded_galley(
            &ChatText::spans("12"),
            GalleyKind::TableCell(TableCell {
                table: 0,
                row: 1,
                col: 1,
                cols: 2,
                header: false,
            }),
        ),
    ];
    let alone_code = ChatCopy::rewrite(&galleys, "let x = 1;", None).unwrap();
    assert_eq!(alone_code, "let x = 1;");
    let mixed = ChatCopy::rewrite(
        &galleys,
        "Plan\n\none a\ntwo\nstep\nfirst line\ncode\n\nlet x = 1;",
        None,
    )
    .unwrap();
    assert_eq!(
        mixed,
        "## Plan\n\n- one `a`\n- two\n1. step\n> first **line**\n> `code`\n\n```\nlet x = 1;\n```"
    );
    let table = ChatCopy::rewrite(&galleys, "File Lines\napp.rs 12", None).unwrap();
    assert_eq!(table, "| File | Lines |\n| --- | --- |\n| `app.rs` | 12 |");
}

#[test]
fn mouse_select_cmd_c_and_context_menu_preserve_inline_markdown() {
    let selected_source = "Run `cargo test` with **bold** and [docs](https://example.com/d)";
    let full_source = format!("{selected_source}\n\nTail");
    let mut harness = sized_bubble_harness("session", &full_source, &SPRING_NIGHT, 720.0);
    let rect = harness
        .get_by_label("Run cargo test with bold and docs")
        .rect();
    let from = egui::pos2(rect.left() + 1.0, rect.center().y);
    let to = egui::pos2(rect.right() - 1.0, rect.center().y);
    drag_select(&mut harness, from, to);
    harness.input_mut().events.push(egui::Event::Copy);
    harness.step();
    assert_eq!(
        copied_texts(&harness),
        vec![selected_source.to_string()],
        "Cmd+C restores inline code, bold, and link markdown"
    );

    let click_pos = egui::pos2(rect.left() + 12.0, rect.center().y);
    right_click(&mut harness, click_pos);
    harness.get_by_label("Copy").click();
    harness.step();
    assert_eq!(
        copied_texts(&harness),
        vec![selected_source.to_string()],
        "right-click Copy matches Cmd+C"
    );

    drag_select(&mut harness, from, to);
    right_click(&mut harness, click_pos);
    harness.get_by_label("Quote").click();
    harness.step();
    assert_eq!(
        harness.state(),
        &Some(MessageGo::Quote(selected_source.to_string())),
        "right-click Quote matches Cmd+C"
    );
}

#[test]
fn mouse_select_preserves_list_prefixes_and_inline_formatting() {
    let source =
        "- First `one`\n- Second **two**\n\n1. Step [three](https://example.com/3)\n\nTail";
    let mut harness = sized_bubble_harness("session", source, &SPRING_NIGHT, 640.0);
    let first = harness.get_by_label("First one").rect();
    let last = harness.get_by_label("Step three").rect();
    let from = egui::pos2(first.left() + 1.0, first.center().y);
    let to = egui::pos2(last.right() - 1.0, last.center().y);
    drag_select(&mut harness, from, to);
    harness.input_mut().events.push(egui::Event::Copy);
    harness.step();
    let copied = copied_texts(&harness);
    assert_eq!(copied.len(), 1, "{copied:?}");
    assert!(
        copied[0].contains("- First `one`")
            && copied[0].contains("- Second **two**")
            && copied[0].contains("1. Step [three](https://example.com/3)"),
        "Cmd+C preserves list prefixes and inline markdown: {:?}",
        copied[0]
    );
    assert!(
        !copied[0].contains('\u{2009}') && !copied[0].contains('\u{2022}'),
        "no thin spaces or bullet glyphs copied: {:?}",
        copied[0]
    );

    let click_pos = egui::pos2(first.left() + 10.0, first.center().y);
    right_click(&mut harness, click_pos);
    assert!(harness.query_by_label("Copy message").is_some());
    harness.get_by_label("Quote").click();
    harness.step();
    assert_eq!(
        harness.state(),
        &Some(MessageGo::Quote(copied[0].clone())),
        "right-click Quote matches Cmd+C for lists"
    );
}

fn opened_by_a_press_at(
    text: &str,
    label: &str,
    dx: &dyn Fn(&egui::Context) -> f32,
) -> Vec<String> {
    let mut harness = bubble_harness("session", text, &SPRING_NIGHT);
    let rect = harness
        .query_all_by_label_contains(label)
        .next()
        .expect("the paragraph")
        .rect();
    let pos = egui::pos2(rect.left() + dx(&harness.ctx), rect.top() + 6.0);
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(pos));
    harness.step();
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_link_after_a_code_piece_opens_on_its_own_words_only() {
    let words = |ctx: &egui::Context, text: &str, font: egui::FontId| {
        ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(text.into(), font, SPRING_NIGHT.text)
                .size()
                .x
        })
    };
    let before = |ctx: &egui::Context| {
        let room = theme::CODE_PAD_X + theme::CODE_GAP_X;
        words(ctx, "Run ", theme::regular(theme::BODY))
            + room
            + words(
                ctx,
                "cargo test",
                egui::FontId::monospace(theme::INLINE_CODE_SIZE),
            )
            + room
            + words(ctx, " then ", theme::regular(theme::BODY))
    };
    let text = "Run `cargo test` then [the docs](https://example.com/d)";
    let on_link = opened_by_a_press_at(text, "Run ", &|ctx| before(ctx) + 2.0);
    assert_eq!(on_link, ["https://example.com/d"]);
    let on_code = opened_by_a_press_at(text, "Run ", &|ctx| before(ctx) - 40.0);
    assert!(
        on_code.is_empty(),
        "a press on the code opens nothing: {on_code:?}"
    );
    let before_link = opened_by_a_press_at(text, "Run ", &|ctx| before(ctx) - 8.0);
    assert!(
        before_link.is_empty(),
        "a press just before the link opens nothing: {before_link:?}"
    );
}

fn quote_bars(shape: &egui::Shape, found: &mut Vec<(f32, f32, f32)>) {
    match shape {
        egui::Shape::LineSegment { points, stroke } if stroke.width >= 2.0 => {
            if (points[0].x - points[1].x).abs() < 0.01 {
                found.push((
                    points[0].x,
                    points[0].y.min(points[1].y),
                    points[0].y.max(points[1].y),
                ));
            }
        }
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|one| quote_bars(one, found)),
        _ => {}
    }
}

#[test]
fn a_quotes_bar_stands_left_of_the_quote_only_and_covers_no_letter() {
    let harness = bubble_harness(
        "session",
        "An opening paragraph before the quote.\n\n> Quoted words here\n\nA closing paragraph.",
        &SPRING_NIGHT,
    );
    let mut bars = Vec::new();
    for clipped in &harness.output().shapes {
        quote_bars(&clipped.shape, &mut bars);
    }
    assert_eq!(bars.len(), 1, "one bar for one quote: {bars:?}");
    let (x, top, bottom) = bars[0];
    let before = harness.get_by_label("An opening paragraph before the quote.");
    let quoted = harness.get_by_label("Quoted words here").rect();
    let after = harness.get_by_label("A closing paragraph.");
    assert!(
        x < quoted.left(),
        "the bar at {x} is left of the quote's first letter at {}",
        quoted.left()
    );
    assert!(
        top >= before.rect().bottom() - 1.0,
        "the bar starts at {top}, below the paragraph before it ({})",
        before.rect().bottom()
    );
    assert!(
        bottom <= after.rect().top() + 1.0,
        "the bar ends at {bottom}, above the paragraph after it ({})",
        after.rect().top()
    );
}

#[test]
fn bold_with_code_inside_shows_no_stars_and_keeps_both_marks() {
    let code = |text: &str| Span {
        code: true,
        bold: true,
        ..plain(text)
    };
    assert_eq!(
        ChatText::spans("Use **the `Sweeper` job** now."),
        vec![
            plain("Use "),
            bold("the "),
            code("Sweeper"),
            bold(" job"),
            plain(" now.")
        ]
    );
    assert_eq!(
        ChatText::spans("**a** and `b` and **c**"),
        vec![
            bold("a"),
            plain(" and "),
            Span {
                code: true,
                ..plain("b")
            },
            plain(" and "),
            bold("c"),
        ],
        "bold words and code apart stay apart"
    );
}

fn blocks_harness(text: &str) -> Harness<'static> {
    let blocks = ChatText::blocks(text);
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(320.0, 400.0))
        .build_ui(move |ui| {
            let _ = ChatView { blocks: &blocks }.show(ui);
        });
    harness.run();
    harness
}

#[test]
fn a_lists_marks_stand_on_one_line_and_apart_from_words_that_start_at_the_same_x() {
    let numbered =
        blocks_harness("1. one\n2. two\n3. three\n4. four\n5. five\n6. six\n7. seven\n8. eight\n9. **nine**\n10. **ten**");
    let words = [("1.", "one"), ("9.", "nine"), ("10.", "ten")];
    let one = numbered.get_by_label("1.").rect();
    let left = numbered.get_by_label("one").rect().left();
    for (mark, item) in words {
        let mark_rect = numbered.get_by_label(mark).rect();
        let item_rect = numbered.get_by_label(item).rect();
        assert!(
            item_rect.left() - mark_rect.right() >= theme::SMALL_GAP - 0.5,
            "{mark} touches its words: {mark_rect:?}, {item_rect:?}"
        );
        assert!(
            (item_rect.left() - left).abs() < 0.5,
            "{item} starts at {}, not at {left}",
            item_rect.left()
        );
        assert!(
            (mark_rect.height() - one.height()).abs() < 0.5,
            "{mark} breaks over two lines"
        );
    }
    let bullets = blocks_harness("- one");
    let gap =
        bullets.get_by_label("one").rect().left() - bullets.get_by_label("\u{2022}").rect().right();
    assert!(gap >= theme::SMALL_GAP - 0.5, "a bullet's gap: {gap}");
}

fn message_of(body: &serde_json::Value) -> Message {
    let thread = serde_json::from_value::<ThreadAnswer>(json!({"messages": [body]}));
    let thread = Thread::from(thread.expect("a valid thread"));
    thread.messages.into_iter().next().unwrap()
}

fn messages_harness(messages: Vec<Message>, width: f32) -> Harness<'static> {
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, crate::common::setup)
        .with_size(egui::vec2(width, 400.0))
        .build_ui(move |ui| {
            for message in &messages {
                let view = MessageView {
                    message,
                    last: false,
                    run: message.run,
                    widget: None,
                    trace_open: true,
                    round: RoundState::Ready,
                };
                view.show(ui);
            }
        });
    harness.run();
    harness
}

fn filled(harness: &Harness<'static>, fill: egui::Color32) -> Vec<egui::Rect> {
    let shapes = &harness.output().shapes;
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(drawn) if drawn.fill == fill => Some(drawn.rect),
            _ => None,
        })
        .collect()
}

#[test]
fn the_places_an_answer_was_read_in_are_a_sentence() {
    let link = "https://example.test/browse/SHOP-1";
    let read = message_of(
        &json!({"n": 1, "who": "session", "kind": "say", "text": "Done.",
        "fields": {"sources": [{"label": "SHOP-1", "link": link}, {"label": "SHOP-2", "link": link},
            {"label": "Stocktake:88", "link": ""}]}}),
    );
    let harness = messages_harness(vec![read], 600.0);
    let first = harness.get_by_label("SHOP-1").rect();
    let comma = harness.get_by_label(",").rect();
    let second = harness.get_by_label("SHOP-2").rect();
    assert!(
        comma.left() - first.right() < 1.0,
        "the comma stands apart: {first:?}, {comma:?}"
    );
    let last = harness.get_by_label("and").rect();
    let gaps = [
        second.left() - comma.right(),
        last.left() - second.right(),
        harness.get_by_label("Stocktake:88").rect().left() - last.right(),
    ];
    assert!(
        gaps.iter().all(|gap| (gap - theme::ROW_GAP).abs() < 1.0),
        "{gaps:?}"
    );
}

#[test]
fn bubbles_stand_4_px_apart_in_a_run_and_14_px_between_senders() {
    let says = |n: i64, run: bool| {
        message_of(
            &json!({"n": n, "who": "session", "kind": "say", "run": run, "text": format!("Line {n}")}),
        )
    };
    let harness = messages_harness(vec![says(1, false), says(2, true), says(3, false)], 400.0);
    let bubbles = filled(&harness, SPRING_NIGHT.raised);
    let [one, two, three] = bubbles[..] else {
        panic!("three bubbles: {bubbles:?}");
    };
    assert!(
        (two.top() - one.bottom() - 4.0).abs() < 0.5,
        "{one:?} {two:?}"
    );
    assert!(
        (three.top() - two.bottom() - 14.0).abs() < 0.5,
        "{two:?} {three:?}"
    );
}

#[test]
fn a_dividers_words_stand_on_the_threads_own_ground() {
    let compacted =
        message_of(&json!({"n": 1, "who": "app", "kind": "compacted", "text": "Compacted"}));
    let harness = messages_harness(vec![compacted], 400.0);
    let patches: Vec<_> = filled(&harness, SPRING_NIGHT.bg)
        .into_iter()
        .filter(|rect| rect.width() < 200.0)
        .collect();
    assert!(patches.is_empty(), "a patch behind the words: {patches:?}");
    let words = harness.get_by_label("Compacted").rect();
    let crossed = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::LineSegment { points, .. }
            if points[0].x < words.center().x && points[1].x > words.center().x)
    });
    assert!(!crossed, "the line runs through the words");
}

#[test]
fn a_cards_buttons_wrap_inside_a_narrow_chat() {
    let card = message_of(
        &json!({"n": 1, "who": "session", "kind": "ticket-needed", "text": "A ticket is needed.",
        "buttons": ["Open a ticket\u{2026}", "Chat about it", "Not needed"]}),
    );
    let width = 240.0;
    let harness = messages_harness(vec![card], width);
    let last = harness.get_by_label("Not needed").rect();
    assert!(
        last.right() <= width - theme::SMALL_GAP,
        "{last:?} in {width}"
    );
}

fn traced(files: usize) -> Message {
    message_of(
        &json!({"n": 1, "who": "session", "kind": "say", "text": "Done.", "fields": {"activity": {
        "durationSecs": 74,
        "commands": [{"command": "git status", "failed": false}],
        "files": vec![json!({"path": "/w/a.rs", "name": "a.rs", "edited": false}); files]}}}),
    )
}

#[test]
fn a_commands_dot_stands_apart_from_the_command() {
    let harness = messages_harness(vec![traced(1)], 400.0);
    let command = harness.get_by_label("git status").rect();
    let dot = harness
        .get_all_by_label("\u{b7}")
        .map(|node| node.rect())
        .find(|dot| (dot.center().y - command.center().y).abs() < 4.0)
        .expect("the command's dot");
    assert!(
        command.left() - dot.right() >= theme::SMALL_GAP - 0.5,
        "{dot:?} {command:?}"
    );
}

#[test]
fn a_cut_summary_of_the_work_shows_whole_on_hover() {
    let summary = "Thought 1m 14s \u{b7} 1 command \u{b7} 2 files";
    for (width, labels) in [(140.0, 2), (400.0, 1)] {
        let mut harness = messages_harness(vec![traced(2)], width);
        harness.get_by_label(summary).hover();
        for _ in 0..60 {
            harness.step();
        }
        let shown = harness.query_all_by_label(summary).count();
        assert_eq!(shown, labels, "the summary and its hover at {width}");
    }
}
