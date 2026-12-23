use prw_answers::myprs::{Card, CardColour};
use serde_json::{json, Value};

use super::MineGroups;

fn card(number: u32, ticket: &str, needs: bool, word: &str) -> Card {
    Card {
        key: format!("api#{number}"),
        ticket: (!ticket.is_empty()).then(|| ticket.to_string()),
        needs: Some(needs),
        word: word.to_string(),
        colour: CardColour::Grey,
        ..Card::default()
    }
}

fn amber(mut card: Card) -> Card {
    card.colour = CardColour::Amber;
    card
}

fn groups_json(cards: &[Card], tickets: &Value) -> Value {
    serde_json::to_value(MineGroups::of(cards, tickets)).unwrap()
}

fn running(key: &str, owner: &str, say: &str, tone: &str, merged: u32) -> (String, Value) {
    let (key, mut one) = info(key, key, "Cancel an order");
    one["running"] = json!(true);
    one["card"] = json!({"owner": owner, "say": say, "tone": tone, "merged": merged});
    (key, one)
}

fn info(key: &str, story: &str, title: &str) -> (String, Value) {
    let url = format!("https://acme.example/browse/{key}");
    (
        key.to_string(),
        json!({"key": key, "story": story, "title": title, "url": url}),
    )
}

fn signed_in(tickets: &[(String, Value)]) -> Value {
    let map: serde_json::Map<String, Value> = tickets.iter().cloned().collect();
    json!({"login": true, "tickets": map})
}

fn keys(group: &Value) -> Vec<&str> {
    group["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap())
        .collect()
}

#[test]
fn a_ticket_with_two_prs_is_one_fold_in_its_first_cards_place() {
    let cards = [
        card(11, "API-7", true, "2 findings"),
        card(12, "API-9", false, "Clean"),
        card(13, "API-7", false, "Clean"),
    ];
    let tickets = signed_in(&[
        info("API-7", "API-7", "Cancel an order"),
        info("API-9", "API-9", "Tell its users"),
    ]);
    let groups = groups_json(&cards, &tickets);
    let groups = groups.as_array().unwrap();
    let order: Vec<&str> = groups.iter().map(|g| g["key"].as_str().unwrap()).collect();
    assert_eq!(order, ["API-7", "API-9"], "the first card's place");

    let void = &groups[0];
    assert_eq!(void["fold"], true);
    assert_eq!(void["title"], "Cancel an order");
    assert_eq!(void["url"], "https://acme.example/browse/API-7");
    assert_eq!(void["count"], "2 PRs");
    assert_eq!(keys(void), ["api#11", "api#13"]);
    assert_eq!(void["subs"], json!([]));
}

#[test]
fn a_ticket_with_one_pr_stays_a_plain_card() {
    let cards = [card(21, "API-9", false, "Clean")];
    let tickets = signed_in(&[info("API-9", "API-9", "Tell its users")]);
    let groups = groups_json(&cards, &tickets);
    assert_eq!(groups[0]["fold"], true, "a one-PR ticket has a story head");
    assert_eq!(keys(&groups[0]), ["api#21"]);
}

#[test]
fn a_story_puts_its_own_cards_first_then_each_subtask_with_its_cards() {
    let cards = [
        card(21, "API-8", false, "Clean"),
        card(22, "API-9", false, "Clean"),
        card(23, "API-5", false, "Clean"),
        card(24, "API-8", false, "Clean"),
    ];
    let tickets = signed_in(&[
        info("API-8", "API-5", "Pay its refunds"),
        info("API-9", "API-5", "Tell its users"),
        info("API-5", "API-5", "Cancel an order"),
    ]);
    let groups = groups_json(&cards, &tickets);
    assert_eq!(groups.as_array().unwrap().len(), 1, "one story: {groups}");
    let story = &groups[0];
    assert_eq!(story["key"], "API-5");
    assert_eq!(story["fold"], true);
    assert_eq!(story["count"], "4 PRs");
    assert_eq!(keys(story), ["api#23"], "its own card first");
    assert_eq!(
        story["subs"],
        json!([
            {"key": "API-8", "title": "Pay its refunds", "url": "https://acme.example/browse/API-8",
             "cards": ["api#21", "api#24"]},
            {"key": "API-9", "title": "Tell its users", "url": "https://acme.example/browse/API-9",
             "cards": ["api#22"]},
        ])
    );
}

#[test]
fn prs_with_no_ticket_are_the_last_fold() {
    let cards = [
        card(41, "", false, "Clean"),
        card(42, "API-7", false, "Clean"),
        card(43, "API-7", false, "Clean"),
    ];
    let tickets = signed_in(&[info("API-7", "API-7", "Cancel an order")]);
    let groups = groups_json(&cards, &tickets);
    let groups = groups.as_array().unwrap();
    let order: Vec<&str> = groups.iter().map(|g| g["key"].as_str().unwrap()).collect();
    assert_eq!(order, ["API-7", "none"], "No ticket comes last");

    let none = &groups[1];
    assert_eq!(none["title"], "No ticket");
    assert_eq!(
        none["fold"], false,
        "No ticket keeps flat rows with no head"
    );
    assert_eq!(none["count"], "1 PR");
    assert_eq!(none["owner"], "", "no note");
    assert_eq!(none["say"], "", "no note");
    assert_eq!(none["needs"], false, "no note to paint warm");
    assert_eq!(none["url"], "", "no link");
    assert_eq!(keys(none), ["api#41"]);
}

#[test]
fn a_started_ticket_with_no_pr_gives_no_card() {
    let cards = [card(31, "API-7", false, "Clean")];
    let mut tickets = signed_in(&[
        info("API-7", "API-7", "Cancel an order"),
        info("API-6", "API-6", "Close the payment check"),
    ]);
    tickets["tickets"]["API-6"]["running"] = json!(true);
    let groups = groups_json(&cards, &tickets);
    let named: Vec<&str> = groups
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["key"].as_str().unwrap())
        .collect();
    assert_eq!(named, ["API-7"], "no group for API-6");
}

#[test]
fn groups_carry_no_open_field() {
    let cards = [
        card(11, "API-7", false, "Clean"),
        card(12, "API-7", false, "Clean"),
        card(13, "", false, "Clean"),
    ];
    let tickets = signed_in(&[info("API-7", "API-7", "Cancel an order")]);
    let groups = groups_json(&cards, &tickets);
    assert!(groups[0].get("open").is_none());
    assert!(groups[1].get("open").is_none());
}

#[test]
fn with_jira_signed_out_every_card_is_plain() {
    let cards = [
        card(11, "API-7", false, "Clean"),
        card(12, "API-7", false, "Clean"),
        card(13, "", false, "Clean"),
    ];
    let signed_out = json!({"login": false, "tickets": {}});
    assert_eq!(groups_json(&cards, &signed_out), json!([]));
}

#[test]
fn a_group_whose_card_needs_you_says_you() {
    let cards = [
        card(11, "API-7", false, "Clean"),
        card(12, "API-7", true, "2 findings"),
        card(13, "API-9", false, "Waits for Lena"),
        card(14, "API-9", false, "Clean"),
    ];
    let tickets = signed_in(&[
        info("API-7", "API-7", "Cancel an order"),
        info("API-9", "API-9", "Tell its users"),
    ]);
    let groups = groups_json(&cards, &tickets);
    assert_eq!(groups[0]["owner"], "You:");
    assert_eq!(groups[0]["say"], "Clean", "the first card's word");
    assert_eq!(groups[0]["needs"], true, "the window paints \"You:\" warm");
    assert_eq!(groups[1]["owner"], "Nothing for you now:");
    assert_eq!(groups[1]["say"], "Waits for Lena");
    assert_eq!(groups[1]["needs"], false);
}

#[test]
fn a_running_tickets_group_says_its_cards_line_while_a_question_waits_for_you() {
    let cards = [
        card(11, "API-7", false, "Clean"),
        card(12, "API-7", false, "Clean"),
    ];
    let asks = "answer its question before the build.";
    let tickets = signed_in(&[running("API-7", "You:", asks, "you", 0)]);
    let groups = groups_json(&cards, &tickets);
    assert_eq!(groups[0]["owner"], "You:");
    assert_eq!(
        groups[0]["say"], asks,
        "the ticket card's words, not the first PR's"
    );
    assert_eq!(
        groups[0]["needs"], true,
        "painted warm: a question waits for you"
    );
}

#[test]
fn a_running_ticket_with_nothing_for_you_says_its_card_line() {
    let cards = [
        card(11, "API-7", false, "Clean"),
        card(12, "API-7", false, "Clean"),
    ];
    let said = "its PRs are open, on My PRs.";
    let tickets = signed_in(&[running("API-7", "Nothing for you now:", said, "run", 0)]);
    let groups = groups_json(&cards, &tickets);
    assert_eq!(groups[0]["owner"], "Nothing for you now:");
    assert_eq!(groups[0]["say"], said);
    assert_eq!(groups[0]["needs"], false);
}

#[test]
fn a_running_ticket_says_an_amber_prs_words_unless_its_card_asks_you() {
    let tickets = signed_in(&[running(
        "API-7",
        "Nothing for you now:",
        "its session works.",
        "run",
        0,
    )]);
    let waits = [
        card(11, "API-7", false, "Clean"),
        amber(card(12, "API-7", false, "Waits for Lena")),
    ];
    let groups = groups_json(&waits, &tickets);
    assert_eq!(groups[0]["owner"], "Nothing for you now:");
    assert_eq!(
        groups[0]["say"], "Waits for Lena.",
        "the amber row's word, with its stop"
    );
    assert_eq!(groups[0]["needs"], false);

    let yours = [
        card(11, "API-7", false, "Clean"),
        amber(card(12, "API-7", true, "2 findings")),
    ];
    let groups = groups_json(&yours, &tickets);
    assert_eq!(groups[0]["owner"], "You:");
    assert_eq!(groups[0]["say"], "2 findings");
    assert_eq!(groups[0]["needs"], true);

    let asks = signed_in(&[running("API-7", "You:", "answer its question.", "you", 0)]);
    let groups = groups_json(&waits, &asks);
    assert_eq!(
        groups[0]["say"], "answer its question.",
        "a question to you keeps its line"
    );
}

#[test]
fn a_group_counts_its_merged_prs() {
    let cards = [
        card(11, "API-7", false, "Clean"),
        card(12, "API-7", false, "Clean"),
        card(13, "API-9", false, "Clean"),
        card(14, "API-9", false, "Clean"),
    ];
    let tickets = signed_in(&[
        running(
            "API-7",
            "Nothing for you now:",
            "its session works.",
            "run",
            2,
        ),
        info("API-9", "API-9", "Tell its users"),
    ]);
    let groups = groups_json(&cards, &tickets);
    assert_eq!(groups[0]["count"], "2 open · 2 merged");
    assert_eq!(groups[1]["count"], "2 PRs", "none merged");
}

#[test]
fn a_card_shows_stop_when_its_ticket_or_its_story_has_a_session_to_stop() {
    let mut cards = vec![
        card(11, "API-7", false, "Clean"),
        card(12, "API-9", false, "Clean"),
        card(13, "API-3", false, "Clean"),
    ];
    let (seven, mut own) = running("API-7", "You:", "", "you", 0);
    own["card"]["stop"] = json!(true);
    own["version"] = json!("14");
    let (nine, mut subtask) = info("API-9", "API-8", "Pay refunds");
    subtask["version"] = json!("20");
    let (eight, mut story) = running("API-8", "You:", "", "you", 0);
    story["card"]["stop"] = json!(true);
    story["version"] = json!("31");
    let (three, idle) = info("API-3", "API-3", "Cap retries");
    let tickets = signed_in(&[(seven, own), (nine, subtask), (eight, story), (three, idle)]);
    MineGroups::stops(&mut cards, &tickets);
    assert_eq!(
        serde_json::to_value(&cards[0].ticket_stop).unwrap(),
        json!({"key": "API-7", "version": "14"})
    );
    assert_eq!(
        serde_json::to_value(&cards[1].ticket_stop).unwrap(),
        json!({"key": "API-8", "version": "31"})
    );
    assert!(cards[2].ticket_stop.is_none());
}

#[test]
fn a_group_title_keeps_its_key_only_when_the_head_has_no_link_or_no_other_words() {
    let without_url = |key: &str| {
        let (key, mut one) = info(key, key, "Tell its users");
        one["url"] = json!("");
        (key, one)
    };
    let cards = [
        card(11, "API-7", false, "Clean"),
        card(12, "API-9", false, "Clean"),
        card(13, "API-3", false, "Clean"),
    ];
    let tickets = signed_in(&[
        info("API-7", "API-7", "Cancel an order"),
        without_url("API-9"),
        info("API-3", "API-3", ""),
    ]);
    let groups = groups_json(&cards, &tickets);
    let titles: Vec<&str> = groups
        .as_array()
        .unwrap()
        .iter()
        .map(|group| group["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        ["Cancel an order", "[API-9] Tell its users", "API-3"]
    );
}
