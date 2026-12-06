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
        ("1".to_string(), "asking".to_string(), Tone::Warn, true),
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
    assert_eq!(got[0], ("1".to_string(), "high".to_string(), Tone::Vip));
    assert_eq!(got.len(), 3);
}

#[test]
fn heading_does_not_count_a_closed_high_topic() {
    let all = vec![topic("closed, high (a red main)"), topic("digging")];
    let got = TopicsCard::heading_facts(&all);
    assert!(got.iter().all(|f| f.what != "high"));
}
