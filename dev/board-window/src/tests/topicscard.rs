use super::*;

fn topic(state: &str) -> Topic {
    Topic {
        stem: "t".into(),
        name: "t".into(),
        line: String::new(),
        state: state.into(),
    }
}

#[test]
fn heading_counts_each_state_word_in_order() {
    let all = vec![
        topic("closed. Opened: 2026-11-01"),
        topic("settled, item queued"),
        topic("waiting"),
        topic("digging"),
        topic("waiting (for a yes)"),
        topic("zebra (custom)"),
        topic("follow-up (dug)"),
        topic("open"),
        topic("asking (needs a yes)"),
    ];
    let got: Vec<(String, String, Tone, bool)> = TopicsCard::heading_facts(&all)
        .into_iter()
        .map(|f| (f.value, f.what, f.tone, f.lit))
        .collect();
    let want = vec![
        ("1".to_string(), "asking".to_string(), Tone::Amber, true),
        ("1".to_string(), "open".to_string(), Tone::Plain, false),
        ("2".to_string(), "waiting".to_string(), Tone::Plain, false),
        ("1".to_string(), "digging".to_string(), Tone::Plain, false),
        ("1".to_string(), "follow-up".to_string(), Tone::Plain, false),
        ("1".to_string(), "zebra".to_string(), Tone::Plain, false),
        ("1".to_string(), "settled".to_string(), Tone::Plain, false),
        ("1".to_string(), "closed".to_string(), Tone::Plain, false),
    ];
    assert_eq!(got, want);
}

#[test]
fn heading_counts_high_first() {
    let all = vec![topic("waiting, high (a red main)"), topic("digging")];
    let got: Vec<(String, String, Tone)> = TopicsCard::heading_facts(&all)
        .into_iter()
        .map(|f| (f.value, f.what, f.tone))
        .collect();
    assert_eq!(got[0], ("1".to_string(), "high".to_string(), Tone::Violet));
    assert_eq!(got.len(), 3);
}

#[test]
fn heading_does_not_count_a_closed_high_topic() {
    let all = vec![topic("closed, high (a red main)"), topic("digging")];
    let got = TopicsCard::heading_facts(&all);
    assert!(got.iter().all(|f| f.what != "high"));
}

#[test]
fn heading_names_the_group_with_no_state_and_puts_it_last() {
    let all = vec![topic(""), topic("waiting"), topic("open")];
    let got: Vec<(String, String)> = TopicsCard::heading_facts(&all)
        .into_iter()
        .map(|f| (f.value, f.what))
        .collect();
    assert_eq!(
        got,
        vec![
            ("1".to_string(), "open".to_string()),
            ("1".to_string(), "waiting".to_string()),
            ("1".to_string(), "no state".to_string()),
        ]
    );
    assert!(got.iter().all(|(_, what)| !what.is_empty()));
}

#[test]
fn group_head_of_a_topic_without_a_state_is_not_empty() {
    let all = vec![
        topic(""),
        topic("closed. Opened: 2026-11-01"),
        topic("open"),
    ];
    let groups = TopicsCard::groups(all);
    let titles: Vec<String> = groups
        .iter()
        .map(|g| {
            let key = g.key();
            g.head(&key).title.to_string()
        })
        .collect();
    assert_eq!(titles, vec!["open", "closed", "no state"]);
    let last = groups.last().unwrap();
    let key = last.key();
    assert_eq!(last.head(&key).key, "TOPICS ");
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
