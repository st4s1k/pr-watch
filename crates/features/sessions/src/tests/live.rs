use super::*;
use crate::page::Page;
use crate::record::Record;
use prw_core::cli::Cli;
use prw_core::session::Kind;
use prw_types::clock;

#[test]
fn reads_newest_tool_description_and_time_from_log() {
    let log = [
        r#"{"type":"assistant","timestamp":"2026-11-23T14:40:00Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"cargo test","description":"Running older tests"}}]}}"#,
        r#"{"type":"assistant","timestamp":"2026-11-23T14:45:20Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"t2","name":"Bash","input":{"command":"cargo nextest run orders","description":"Running the orders tests"}}]}}"#,
    ]
    .join("\n");

    let live = Live::from_entries(
        &SessionLog::parse(Cli::Claude, &log),
        clock::parse("2026-11-23T14:30:00Z").unwrap(),
    );
    assert_eq!(live.now, "Running the orders tests");
    assert_eq!(live.now_at, clock::parse("2026-11-23T14:45:20Z").unwrap());
}

#[test]
fn falls_back_to_doing_words_when_tool_has_no_description() {
    let log = [
        r#"{"type":"assistant","timestamp":"2026-11-23T14:45:20Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Edit","input":{"file_path":"/Users/dev/work/api/src/upload.rs"}}]}}"#,
    ]
    .join("\n");

    let live = Live::from_entries(&SessionLog::parse(Cli::Claude, &log), 0);
    assert_eq!(live.now, "editing upload.rs");
    assert_eq!(live.now_at, clock::parse("2026-11-23T14:45:20Z").unwrap());
}

#[test]
fn cuts_newest_assistant_sentence_at_eighty_chars_and_shortens_paths() {
    let log = [
        r#"{"type":"assistant","timestamp":"2026-11-23T14:45:00Z","message":{"role":"assistant","content":[{"type":"text","text":"Checking /Users/dev/work/api/src/upload.rs and https://example.com/a/b/c for the retry cap that holds on 504 responses in production"}]}}"#,
    ]
    .join("\n");

    let live = Live::from_entries(&SessionLog::parse(Cli::Claude, &log), 0);
    assert!(live.said.contains("src/upload.rs"), "{}", live.said);
    assert!(!live.said.contains("/Users/dev"), "{}", live.said);
    assert!(
        live.said.contains("https://example.com/a/b/c"),
        "{}",
        live.said
    );
    assert!(live.said.ends_with('…'), "{}", live.said);
    assert!(live.said.chars().count() <= 81, "{}", live.said);
}

#[test]
fn page_line_includes_said_and_falls_back_to_record_tool_without_log() {
    let sid: prw_types::SessionId = "API-12-api-221-fix".parse().unwrap();
    let mut record = Record::new(sid);
    record.kind = Kind::Fix;
    record.state = "working".into();
    record.tool = "Running the orders tests".into();
    record.tool_at = clock::parse("2026-11-23T14:45:20Z").unwrap();

    let line = Page::line(&record);
    assert_eq!(line["now"], "Running the orders tests");
    assert_eq!(line["nowSince"], "2026-11-23T14:45:20Z");
    assert_eq!(line["said"], "");
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::Live;
    use crate::event::Event;

    proptest! {
        #[test]
        fn a_said_text_is_shortened_and_cut_without_stopping(
            text in Texts::new()
                .pieces(&["/Users/x/Workspace/pr-watch/src/a.rs", "`", "(", ")", "\"", "'", "[", "]", ",", ";", ".", "://", "/", "a/b/c/d,"])
                .samples(&["see (/Users/x/Workspace/pr-watch/crates/core/src/lib.rs), then `a/b/c/d.rs`.", "\u{201c}/\u{e9}/\u{2014}/\u{65e5}\u{672c}/x\u{201d}"])
                .strategy(),
            limit in 0usize..40
        ) {
            let shortened = Live::shorten_paths(&text);
            prop_assert!(shortened.chars().count() <= text.chars().count());
            let cut = Event::cut(&text, limit);
            prop_assert!(cut.chars().count() <= limit + 1 || text.split_whitespace().count() == 0);
            let _ = Event::one_line(&text);
        }
    }
}
