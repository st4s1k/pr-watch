use super::*;

#[test]
fn heads_up_and_ask_architect_sort_doc_lag_and_against_once() {
    let standing = vec![
        json!({"id": "d1", "text": "Use pure rules", "link": "https://doc/d1", "at": "2026-12-01T00:00:00Z"}),
        json!({"id": "d2", "text": "One port per host", "link": "https://doc/d2", "at": "2026-12-02T00:00:00Z"}),
    ];
    let verdicts = vec![
        json!({"id": "d1", "verdict": "doc lag"}),
        json!({"id": "d2", "verdict": "against", "says": "Two ports exist", "link": "https://doc/new"}),
    ];
    let lag = ForReviewRule::heads_up(&standing, &verdicts);
    assert_eq!(lag, vec!["architecture not yet updated for Use pure rules"]);

    let outcome = ForReviewRule::ask_architect(
        ArchitectSnap {
            pr: "orders#7",
            standing: &standing,
            asked: HashSet::new(),
            existing: Vec::new(),
            now: 1_762_074_000,
        },
        &verdicts,
    )
    .unwrap();
    assert_eq!(outcome.added_ids, vec!["q1"]);
    assert_eq!(outcome.all_questions[0]["decision"], "d2");
}

#[test]
fn the_start_lines_give_the_rules_indented_then_the_story_decisions() {
    assert_eq!(ForReviewRule::start_lines(&[], &[]), Vec::<String>::new());
    let rules = vec!["No new title\nKeep the layout  ".to_string()];
    let story = vec!["d1: Use pure rules".to_string()];
    assert_eq!(
        ForReviewRule::start_lines(&rules, &[]),
        vec![
            format!("{RULES}:"),
            "  No new title".into(),
            "  Keep the layout".into(),
        ]
    );
    assert_eq!(
        ForReviewRule::start_lines(&[], &story),
        vec![HEAD.to_string(), "d1: Use pure rules".into()]
    );
    assert_eq!(ForReviewRule::start_lines(&rules, &story).len(), 5);
}

#[test]
fn a_link_is_a_web_address_with_no_space_in_it() {
    assert!(ForReviewRule::linked("https://doc/d1"));
    assert!(ForReviewRule::linked("http://doc/d1"));
    assert!(!ForReviewRule::linked("ftp://doc/d1"));
    assert!(!ForReviewRule::linked("https://doc/d1 and more"));
    assert!(!ForReviewRule::linked("see the doc"));
}

#[test]
fn an_architect_question_links_the_new_architecture_only_when_the_verdict_gives_a_web_link() {
    let decision = json!({"id": "d2", "text": "One port per host", "link": "https://doc/d2", "at": "2026-12-02T00:00:00Z"});
    let pr: PrKey = "orders#7".parse().unwrap();
    let linked = ForReviewRule::parts(
        &json!({"says": "Two ports exist", "link": " https://doc/new "}),
        &decision,
        &pr,
    );
    assert_eq!(linked["rules"][0]["link"], "https://doc/new");
    assert_eq!(linked["rules"][1]["link"], "https://doc/d2");
    let case = linked["case"].as_str().unwrap();
    assert!(case.contains("#7"), "{case}");
    assert!(case.contains("2026-12-02"), "{case}");
    assert!(!case.contains("T00"), "{case}");

    let unlinked = ForReviewRule::parts(
        &json!({"says": "Two ports exist", "link": "the wiki"}),
        &decision,
        &pr,
    );
    assert_eq!(unlinked["rules"][0]["link"], "https://doc/d2");
}
