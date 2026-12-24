use eframe::egui;
use prw_dev::links::Links;
use prw_dev::topics::Topic;
use prw_dev::topicscard::*;
use prw_dev::Board;
use prw_ui::theme::Tone;
use std::path::PathBuf;

fn topic(state: &str) -> Topic {
    Topic {
        stem: "t".into(),
        name: "t".into(),
        line: String::new(),
        state: state.into(),
        picture: None,
        tracks: vec![],
    }
}

#[test]
fn heading_counts_fixed_two_buckets_in_order_and_skips_invalid_states() {
    let all = vec![
        topic("closed. Opened: 2026-11-01"),
        topic("settled, item queued"),
        topic("waiting"),
        topic("done"),
        topic(""),
        topic("open"),
        topic("open (multi-step)"),
        topic("asking (needs a yes)"),
    ];
    let got: Vec<(String, String, Tone, bool)> = TopicsCard::heading_facts(&all)
        .into_iter()
        .map(|f| (f.value, f.what, f.tone, f.lit))
        .collect();
    let want = vec![
        ("1".to_string(), "Needs you".to_string(), Tone::Amber, true),
        ("2".to_string(), "Open".to_string(), Tone::Plain, false),
    ];
    assert_eq!(got, want);
}

#[test]
fn heading_counts_high_first() {
    let all = vec![topic("asking, high (a red main)"), topic("open")];
    let got: Vec<(String, String, Tone)> = TopicsCard::heading_facts(&all)
        .into_iter()
        .map(|f| (f.value, f.what, f.tone))
        .collect();
    assert_eq!(got[0], ("1".to_string(), "high".to_string(), Tone::Violet));
    assert_eq!(got.len(), 3);
}

#[test]
fn heading_does_not_count_an_invalid_state_high_topic() {
    let all = vec![topic("closed, high (a red main)"), topic("open")];
    let got = TopicsCard::heading_facts(&all);
    assert!(got.iter().all(|f| f.what != "high"));
}

#[test]
fn groups_only_emit_needs_you_and_open_buckets() {
    let all = vec![
        topic(""),
        topic("closed. Opened: 2026-11-01"),
        topic("waiting"),
        topic("open"),
        topic("asking (needs pick)"),
    ];
    let groups = TopicsCard::groups(all);
    let titles: Vec<(String, String)> = groups
        .iter()
        .map(|g| {
            let key = g.key();
            (key.clone(), g.head(&key).title.to_string())
        })
        .collect();
    assert_eq!(
        titles,
        vec![
            ("TOPICS asking".to_string(), "Needs you".to_string()),
            ("TOPICS open".to_string(), "Open".to_string()),
        ]
    );
}

#[test]
fn opened_topic_path_is_a_link_that_opens_the_file() {
    use egui_kittest::{kittest::Queryable, Harness};
    use serde_json::json;

    let home = PathBuf::from("/fake/dev-home");
    let mut board = Board::new(json!({}));
    board.tools = Some(home.clone());
    let topic = Topic {
        stem: "my-topic".into(),
        name: "My topic".into(),
        line: "Summary".into(),
        state: "open".into(),
        picture: None,
        tracks: vec![],
    };
    board.opened = Some((TopicsCard::KEY.into(), "my-topic".into()));

    let mut harness = Harness::new_ui_state(
        move |ui, b: &mut Board| {
            Board::set_up(ui.ctx());
            TopicsCard::row(ui, b, &topic);
        },
        board,
    );
    harness.run();
    harness
        .get_by_label("~/.pr-watch-dev/topics/my-topic.md")
        .click();
    harness.step();

    let want = Links::file(&home.join("topics/my-topic.md").to_string_lossy()).unwrap();
    let opened = harness
        .output()
        .platform_output
        .commands
        .iter()
        .any(|cmd| match cmd {
            egui::OutputCommand::OpenUrl(open) => open.url == want,
            _ => false,
        });
    assert!(opened, "expected OpenUrl({want})");
}
