use crate::common;
use common::{drawn_from, fold, saved, settle, tall, H, WIDE};
use eframe::egui::{self, accesskit::Role};
use egui_kittest::kittest::Queryable;
use prw_dev::discuss::{Discuss, LABEL, OPEN_PICTURE};
use prw_dev::reader::items::{Kind, Size};
use prw_dev::reader::queue::QueueRow;
use prw_dev::topics::Topic;
use prw_dev::{Board, Links};
use serde_json::json;
use std::path::Path;

fn opened_urls(h: &H) -> Vec<String> {
    h.output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect()
}

fn board_with(mut b: Board) -> H {
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS", "REFACTOR",
    ] {
        b.folded.insert(k.to_string());
    }
    b.folded.remove("TOOLS");
    let mut h = drawn_from(b, WIDE);
    settle(&mut h);
    h
}

#[test]
fn prefill_includes_id_title_and_optional_mockup_path() {
    let with_pic = Discuss::new(
        "item-1",
        "Show buttons",
        Some("~/.pr-watch-dev/mockups/item-1/view.png".into()),
    );
    assert_eq!(
        with_pic.prefill(),
        "Discuss item-1 \u{2014} Show buttons\nMockup: ~/.pr-watch-dev/mockups/item-1/view.png"
    );

    let without_pic = Discuss::new("item-2", "Parked fix", None);
    assert_eq!(without_pic.prefill(), "Discuss item-2 \u{2014} Parked fix");

    let no_id = Discuss::new("", "Bare title", None);
    assert_eq!(no_id.prefill(), "Discuss Bare title");
}

#[test]
fn topic_parser_extracts_mockup_path_from_markdown() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("discuss-topic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("topics")).unwrap();
    std::fs::write(
        dir.join("topics/pic-topic.md"),
        "# Pic topic\n\nNeeds a yes.\n\nState: asking. Opened: 2026-12-13\n\nMockup: ~/.pr-watch-dev/mockups/pic-topic/shot.png\n",
    )
    .unwrap();
    let topics = prw_dev::topics::open(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(topics.len(), 1);
    assert_eq!(
        topics[0].picture.as_deref(),
        Some("~/.pr-watch-dev/mockups/pic-topic/shot.png")
    );
}

#[test]
fn drawn_queue_row_shows_discuss_and_open_picture_buttons() {
    let mut r = saved();
    let pic = "~/.pr-watch-dev/mockups/drawn-item/shot.png";
    common::queue(&mut r, "tools", |q| {
        q.rows = vec![
            QueueRow {
                id: "drawn-item".into(),
                title: "Drawn item title".into(),
                size: Some(Size::M),
                kind: Some(Kind::Feature),
                n: 1,
                picture: vec![pic.into()],
                drawn: true,
                ..QueueRow::default()
            },
            QueueRow {
                id: "plain-item".into(),
                title: "Plain item title".into(),
                size: Some(Size::S),
                kind: Some(Kind::Bug),
                n: 2,
                ..QueueRow::default()
            },
        ];
    });
    r["parked"]["tools"] = json!({"rows": []});
    let mut h = board_with(Board::new(r));
    tall(&mut h);

    assert_eq!(
        h.query_all_by_role_and_label(Role::Button, LABEL).count(),
        1
    );
    assert_eq!(
        h.query_all_by_role_and_label(Role::Button, OPEN_PICTURE)
            .count(),
        1
    );

    h.get_by_role_and_label(Role::Button, OPEN_PICTURE).click();
    h.step();
    let home = std::env::var("HOME").unwrap_or_default();
    let want_url = Discuss::picture_url(pic, Path::new(&home)).unwrap();
    assert!(
        opened_urls(&h).contains(&want_url),
        "expected {want_url}, got {:?}",
        opened_urls(&h)
    );

    h.get_by_role_and_label(Role::Button, LABEL).click();
    h.step();
    assert_eq!(
        h.state_mut().take_discuss(),
        Some(Discuss::new(
            "drawn-item",
            "Drawn item title",
            Some(pic.into())
        ))
    );
}

#[test]
fn parked_rows_show_discuss_and_open_picture_only_when_mockup_exists() {
    let mut r = saved();
    let pic = "~/.pr-watch-dev/mockups/parked-pic/view.png";
    common::queue(&mut r, "tools", |q| q.rows.clear());
    r["parked"]["tools"] = json!({"rows": [
        {
            "day": "12-13 10:00",
            "title": "Parked with picture",
            "why": "waits for your answer",
            "file": "parked/tools/parked-pic.json",
            "md": format!("Mockup: {pic}")
        },
        {
            "day": "12-13 09:00",
            "title": "Parked plain",
            "why": "waits for your answer",
            "file": "parked/tools/parked-plain.json",
            "md": "No mockup here."
        }
    ]});
    let mut h = board_with(Board::new(r));
    tall(&mut h);

    assert_eq!(
        h.query_all_by_role_and_label(Role::Button, LABEL).count(),
        2
    );
    assert_eq!(
        h.query_all_by_role_and_label(Role::Button, OPEN_PICTURE)
            .count(),
        1
    );

    h.get_by_role_and_label(Role::Button, OPEN_PICTURE).click();
    h.step();
    let home = std::env::var("HOME").unwrap_or_default();
    let want_url = Discuss::picture_url(pic, Path::new(&home)).unwrap();
    assert!(
        opened_urls(&h).contains(&want_url),
        "expected {want_url}, got {:?}",
        opened_urls(&h)
    );

    h.query_all_by_role_and_label(Role::Button, LABEL)
        .next()
        .unwrap()
        .click();
    h.step();
    assert_eq!(
        h.state_mut().take_discuss(),
        Some(Discuss::new(
            "parked-pic",
            "Parked with picture",
            Some(pic.into())
        ))
    );
}

#[test]
fn topics_needs_you_rows_show_discuss_and_open_picture() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("discuss-topics-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("topics")).unwrap();
    let pic = "~/.pr-watch-dev/mockups/ask-topic/shot.png";
    let mut b = Board::new(saved());
    b.tools = Some(dir.clone());
    b.topics = Some(vec![
        Topic {
            stem: "ask-topic".into(),
            name: "Ask topic".into(),
            line: "Needs your decision.".into(),
            state: "asking (needs a yes)".into(),
            picture: Some(pic.into()),
            tracks: vec![],
        },
        Topic {
            stem: "second-ask".into(),
            name: "Second ask topic".into(),
            line: "Needs your pick.".into(),
            state: "asking".into(),
            picture: None,
            tracks: vec![],
        },
        Topic {
            stem: "open-topic".into(),
            name: "Open topic".into(),
            line: "Still exploring.".into(),
            state: "open".into(),
            picture: Some(pic.into()),
            tracks: vec![],
        },
    ]);
    for k in [
        "RUNNERS", "JOBS", "SOURCES", "USAGE", "RELEASED", "FEATURES", "BUGS", "TESTS", "TOOLS",
        "REFACTOR",
    ] {
        b.folded.insert(k.to_string());
    }
    let mut h = drawn_from(b, WIDE);
    settle(&mut h);
    fold(&mut h, "Topics");
    tall(&mut h);
    fold(&mut h, "Open");
    tall(&mut h);

    assert_eq!(
        h.query_all_by_role_and_label(Role::Button, LABEL).count(),
        2
    );
    assert_eq!(
        h.query_all_by_role_and_label(Role::Button, OPEN_PICTURE)
            .count(),
        1
    );

    h.get_by_role_and_label(Role::Button, OPEN_PICTURE).click();
    h.step();
    let home = std::env::var("HOME").unwrap_or_default();
    let full = prw_dev::queue::pictures::placed(pic, Path::new(&home));
    let want_url = Links::file(&full.to_string_lossy()).unwrap();
    assert!(
        opened_urls(&h).contains(&want_url),
        "expected {want_url}, got {:?}",
        opened_urls(&h)
    );

    h.query_all_by_role_and_label(Role::Button, LABEL)
        .next()
        .unwrap()
        .click();
    h.step();
    assert_eq!(
        h.state_mut().take_discuss(),
        Some(Discuss::new("ask-topic", "Ask topic", Some(pic.into())))
    );
    let _ = std::fs::remove_dir_all(&dir);
}
