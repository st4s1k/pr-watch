use mockall::predicate::eq;
use prw_core::jira::adf;

use super::*;
use crate::MockTracker;

#[test]
fn a_document_mentions_the_person_whose_account_it_names_at_any_depth() {
    let body = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "Can you look "},
        {"type": "mention", "attrs": {"id": "me-id", "text": "@Me"}}]}]});
    assert!(mentions(&body, "me-id"));
    assert!(!mentions(&body, "ana-id"));
    assert!(!mentions(&json!("plain text"), "me-id"));
}

fn knows(found: &[(&'static str, Value)]) -> MockTracker {
    let mut tracker = MockTracker::new();
    for (query, people) in found {
        let people = people.clone();
        tracker
            .expect_people()
            .with(eq(*query))
            .returning(move |_| Ok(people.clone()));
    }
    tracker
}

fn person(id: &str, name: &str) -> Value {
    json!({"accountId": id, "displayName": name, "active": true})
}

fn filled(tracker: &MockTracker, markdown: &str) -> Result<Vec<Value>, Failure> {
    let mut doc = adf::to_adf(markdown);
    Mentions::of(tracker).fill(&mut doc)?;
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
    let tracker = knows(&[("AnnLee", json!([person("a-1", "AnnLee")]))]);
    assert_eq!(
        filled(&tracker, "Ask @AnnLee today").unwrap(),
        vec![text("Ask "), part("a-1", "@AnnLee"), text(" today")]
    );
}

#[test]
fn a_name_close_but_not_exact_is_refused_and_names_the_nearest() {
    let tracker = knows(&[("Ann", json!([person("a-1", "AnnLee")]))]);
    let refused = filled(&tracker, "@Ann Lee").unwrap_err();
    assert!(refused.line.contains("'@Ann'"), "{}", refused.line);
    assert!(refused.line.contains("Nearest: AnnLee"), "{}", refused.line);
}

#[test]
fn a_name_with_a_space_is_matched_whole_and_the_longer_name_wins() {
    let tracker = knows(&[(
        "Dora",
        json!([person("d-1", "Dora"), person("d-2", "Dora Stone")]),
    )]);
    assert_eq!(
        filled(&tracker, "@Dora Stone said yes").unwrap(),
        vec![part("d-2", "@Dora Stone"), text(" said yes")]
    );
}

#[test]
fn a_name_nobody_has_is_refused_and_says_the_name() {
    let tracker = knows(&[("Zed", json!([]))]);
    let refused = filled(&tracker, "Ask @Zed").unwrap_err();
    assert!(refused.line.contains("'@Zed'"), "{}", refused.line);
    assert!(!refused.line.contains("Nearest"), "{}", refused.line);
}

#[test]
fn two_people_with_one_name_are_refused_and_both_ids_are_named() {
    let tracker = knows(&[(
        "Ann",
        json!([person("a-1", "Ann Lee"), person("a-2", "Ann Lee")]),
    )]);
    let refused = filled(&tracker, "@Ann Lee").unwrap_err();
    for word in ["Ann Lee", "a-1", "a-2"] {
        assert!(refused.line.contains(word), "{word}: {}", refused.line);
    }
}

#[test]
fn an_at_in_code_or_in_an_email_is_left_alone_with_no_lookup() {
    let mut doc = adf::to_adf("Mail ann@acme.test and run `@Test`\n\n```java\n@Override\n```\n");
    let before = doc.clone();
    Mentions::of(&MockTracker::new()).fill(&mut doc).unwrap();
    assert_eq!(doc, before);
}

#[test]
fn two_names_in_one_line_both_go_out_and_a_closed_account_or_a_link_is_no_name() {
    let tracker = knows(&[
        ("AnnLee", json!([person("a-1", "AnnLee")])),
        (
            "Bo",
            json!([{"accountId": "b-0", "displayName": "Bo", "active": false}, person("b-1", "Bo")]),
        ),
    ]);
    let parts = filled(
        &tracker,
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
