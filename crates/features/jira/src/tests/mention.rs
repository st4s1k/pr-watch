use mockall::predicate::eq;
use prw_core::jira::adf;
use prw_core::jira::ticket::Person;
use prw_core::ticketboard::MockTicketBoard;

use super::*;

fn knows(found: &[(&'static str, Vec<Person>)]) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    for (query, people) in found {
        let people = people.clone();
        board
            .expect_find_people()
            .with(eq(*query))
            .returning(move |_| Ok(people.clone()));
    }
    board
}

fn person(id: &str, name: &str) -> Person {
    Person {
        account_id: id.parse().ok(),
        display_name: name.into(),
        active: true,
        ..Person::default()
    }
}

fn filled(board: &MockTicketBoard, markdown: &str) -> Result<Vec<Value>, Failure> {
    let mut doc = adf::to_adf(markdown);
    Mentions::of(board).fill(&mut doc)?;
    Ok(doc["content"][0]["content"]
        .as_array()
        .cloned()
        .unwrap_or_default())
}

fn part(id: &str, text: &str) -> Value {
    json!({"type": "mention", "attrs": {"id": id, "text": text}})
}

fn text(words: &str) -> Value {
    json!({"type": "text", "text": words})
}

#[test]
fn a_name_found_in_jira_goes_out_as_a_mention_part() {
    let board = knows(&[("AnnLee", vec![person("a-1", "AnnLee")])]);
    assert_eq!(
        filled(&board, "Ask @AnnLee today").unwrap(),
        vec![text("Ask "), part("a-1", "@AnnLee"), text(" today")]
    );
}

#[test]
fn a_name_close_but_not_exact_is_refused_and_names_the_nearest() {
    let board = knows(&[("Ann", vec![person("a-1", "AnnLee")])]);
    let refused = filled(&board, "@Ann Lee").unwrap_err();
    assert!(refused.line.contains("'@Ann'"), "{}", refused.line);
    assert!(refused.line.contains("Nearest: AnnLee"), "{}", refused.line);
}

#[test]
fn a_name_with_a_space_is_matched_whole_and_the_longer_name_wins() {
    let board = knows(&[(
        "Dora",
        vec![person("d-1", "Dora"), person("d-2", "Dora Stone")],
    )]);
    assert_eq!(
        filled(&board, "@Dora Stone said yes").unwrap(),
        vec![part("d-2", "@Dora Stone"), text(" said yes")]
    );
}

#[test]
fn a_name_nobody_has_is_refused_and_says_the_name() {
    let board = knows(&[("Zed", vec![])]);
    let refused = filled(&board, "Ask @Zed").unwrap_err();
    assert!(refused.line.contains("'@Zed'"), "{}", refused.line);
    assert!(!refused.line.contains("Nearest"), "{}", refused.line);
}

#[test]
fn two_people_with_one_name_are_refused_and_both_ids_are_named() {
    let board = knows(&[(
        "Ann",
        vec![person("a-1", "Ann Lee"), person("a-2", "Ann Lee")],
    )]);
    let refused = filled(&board, "@Ann Lee").unwrap_err();
    for word in ["Ann Lee", "a-1", "a-2"] {
        assert!(refused.line.contains(word), "{word}: {}", refused.line);
    }
}

#[test]
fn an_at_in_code_or_in_an_email_is_left_alone_with_no_lookup() {
    let mut doc = adf::to_adf("Mail ann@acme.test and run `@Test`\n\n```java\n@Override\n```\n");
    let before = doc.clone();
    Mentions::of(&MockTicketBoard::new())
        .fill(&mut doc)
        .unwrap();
    assert_eq!(doc, before);
}

#[test]
fn two_names_in_one_line_both_go_out_and_a_closed_account_or_a_link_is_no_name() {
    let board = knows(&[
        ("AnnLee", vec![person("a-1", "AnnLee")]),
        (
            "Bo",
            vec![
                Person {
                    account_id: "b-0".parse().ok(),
                    display_name: "Bo".into(),
                    active: false,
                    ..Person::default()
                },
                person("b-1", "Bo"),
            ],
        ),
    ]);
    let parts = filled(
        &board,
        "@AnnLee and @Bo see [@docs](https://acme.test/docs) or mail @AnnLee@acme.test",
    )
    .unwrap();
    assert_eq!(parts[0], part("a-1", "@AnnLee"));
    assert_eq!(parts[1], text(" and "));
    assert_eq!(parts[2], part("b-1", "@Bo"), "the closed account is out");
    assert_eq!(parts[4]["text"], "@docs", "a link's label stays text");
    assert_eq!(parts[6], part("a-1", "@AnnLee"));
    assert_eq!(
        parts[7],
        text("@acme.test"),
        "no second name straight after"
    );
}

#[test]
fn match_find_on_returns_typed_person() {
    let board = knows(&[("AnnLee", vec![person("a-1", "AnnLee")])]);
    match Match::find_on(&board, "AnnLee").unwrap() {
        Match::One(found) => assert_eq!(found, person("a-1", "AnnLee")),
        Match::Nobody { .. } | Match::Several { .. } => panic!("expected one person"),
    }
}

mod random_texts {
    use proptest::prelude::*;
    use prw_core::jira::adf;
    use prw_core::ticketboard::MockTicketBoard;
    use testkit::Texts;

    use super::super::*;
    use super::person;

    proptest! {
        #[test]
        fn a_text_with_names_is_split_around_them_without_stopping(
            text in Texts::new()
                .pieces(&["@Ann", "@Zo\u{eb} Lee", "@", "@\u{65e5}\u{672c}", " @Ann Lee"])
                .samples(&["Ask @Ann today and @Zo\u{eb} Lee too", "mail a@b.test @\u{e9}"])
                .strategy()
        ) {
            let mut board = MockTicketBoard::new();
            board.expect_find_people().returning(|_| {
                Ok(vec![person("a-1", "Ann"), person("a-2", "Zo\u{eb} Lee"), person("a-3", "\u{65e5}\u{672c}")])
            });
            let mut doc = adf::to_adf(&text);
            let _ = Mentions::of(&board).fill(&mut doc);
            prop_assert!(doc.is_object());
        }
    }
}
