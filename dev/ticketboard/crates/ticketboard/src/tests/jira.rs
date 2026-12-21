use std::path::Path;

use super::*;
use crate::fake::{fixture_board, fixture_json, Fake, CWD, TICKETS};

fn seen(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn card_of(fake: &Fake, seen: &BTreeMap<String, String>) -> Card {
    match Story::locate(fake, Path::new(CWD), "", Path::new(TICKETS)) {
        Ok(story) => Card::read(fake, &story, seen),
        Err(not) => panic!("no story: {}", not.why),
    }
}

fn read(seen_at: &[(&str, &str)]) -> Card {
    card_of(&Fake::new(), &seen(seen_at))
}

fn lines(card: &Card) -> Vec<(&str, &str, &str, &str)> {
    let events = card.events.iter();
    events
        .map(|e| {
            (
                e.key.as_str(),
                e.who.as_str(),
                e.what.as_str(),
                e.at.as_str(),
            )
        })
        .collect()
}

#[test]
fn jira_the_tickets_where_each_hangs_and_what_others_changed_since_seen() {
    let card = read(&[]);
    assert!(card.ok);
    let got: Vec<String> = card
        .tickets
        .iter()
        .map(|t| {
            let row = [
                &t.key,
                &t.rel,
                &t.status,
                &t.assignee,
                &t.closed.to_string(),
                &t.via,
                &t.how,
            ];
            row.map(String::as_str).join("|")
        })
        .collect();
    assert_eq!(
        got,
        [
            "ABC-100|story|In Progress|dev.one|false||",
            "ABC-101|subtask|Done|dev.one|true|ABC-100|",
            "ABC-102|subtask|In Review|dev.one|false|ABC-100|",
            "ABC-103|subtask|Open|you|false|ABC-100|",
            "ABC-200|linked|In QA|qa.one|false|ABC-100|relates to",
        ]
    );
    assert_eq!(
        lines(&card),
        [
            (
                "ABC-102",
                "rev.one",
                "status: In Progress → In Review",
                "Oct 6"
            ),
            ("ABC-102", "qa.one", "comment: QA passed on dev", "Oct 6"),
            ("ABC-200", "pm.one", "assigned to qa.one", "Oct 6"),
            ("ABC-103", "pm.one", "status: Closed → Open", "Oct 6"),
            ("ABC-103", "pm.one", "assigned to you", "Oct 6"),
        ]
    );
    assert_eq!(card.new, 5);
}

#[test]
fn jira_a_linked_ticket_shows_its_status_assignee_and_comments_not_its_field_moves() {
    let fake = Fake::new();
    let mut jira = fake.fact("jira");
    let moved = json!({"at": "2026-10-06T11:00:00+0000", "who": "pm.two", "kind": "change", "field": "Rank",
        "from": "", "to": "Ranked higher", "url": "https://jira.example/browse/ABC-200"});
    jira["events"]["ABC-200"]
        .as_array_mut()
        .expect("events")
        .push(moved.clone());
    let mut other = moved;
    other["field"] = json!("Roadmap");
    other["to"] = json!("Now");
    jira["events"]["ABC-102"]
        .as_array_mut()
        .expect("events")
        .push(other);
    let card = card_of(&fake.with(json!({ "jira": jira }), Value::Null), &seen(&[]));
    let said: Vec<String> = card
        .events
        .iter()
        .map(|e| format!("{} {}", e.key, e.what))
        .collect();
    assert!(!said.contains(&"ABC-200 Rank: - → Ranked higher".to_string()));
    assert!(said.contains(&"ABC-102 Roadmap: - → Now".to_string()));
    assert!(said.contains(&"ABC-200 assigned to qa.one".to_string()));
}

fn change(at: &str, from: &str, to: &str, who: &str) -> JiraEvent {
    JiraEvent {
        at: format!("2026-10-06T{at}:00+0000"),
        who: who.into(),
        kind: "change".into(),
        field: "status".into(),
        from: from.into(),
        to: to.into(),
        ..JiraEvent::default()
    }
}

#[test]
fn jira_a_status_there_and_back_shows_every_stop_a_late_change_stands_alone_plain_words() {
    let out = chains(&[
        change("10:00", "Closed", "Reopened", "pm.one"),
        change("10:01", "Reopened", "Closed", "pm.one"),
        change("10:30", "Closed", "Open", "pm.one"),
        change("10:31", "Open", "Blocked", "qa.one"),
    ]);
    let said: Vec<String> = out.iter().map(wording).collect();
    assert_eq!(
        said,
        [
            "status: Closed → Reopened → Closed",
            "status: Closed → Open",
            "status: Open → Blocked"
        ]
    );
    let field = |field: &str, from: &str, to: &str| JiraEvent {
        kind: "change".into(),
        field: field.into(),
        from: from.into(),
        to: to.into(),
        ..JiraEvent::default()
    };
    assert_eq!(wording(&field("assignee", "dev.one", "")), "unassigned");
    assert_eq!(
        wording(&field("description", "a", "b")),
        "description changed"
    );
    let adf = json!({"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": "QA passed"}, {"type": "text", "text": " on dev"}]},
        {"type": "paragraph", "content": [{"type": "text", "text": "second line"}]}]});
    assert_eq!(adf_first_line(&adf), "QA passed on dev");
    let broken = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "one"}, {"type": "hardBreak"}, {"type": "text", "text": "two"}]}]});
    assert_eq!(adf_first_line(&broken), "one");
    assert_eq!(adf_first_line(&json!("plain text")), "plain text");
}

#[test]
fn jira_mark_read_hides_what_was_read_a_later_change_shows_again_no_credentials_says_so() {
    let all = [
        ("ABC-102", "2026-10-06T09:05:00+0000"),
        ("ABC-200", "2026-10-06T09:30:00+0000"),
        ("ABC-103", "2026-10-06T10:20:00+0000"),
    ];
    assert_eq!(read(&all).new, 0);
    let card = read(&[
        ("ABC-102", "2026-10-06T09:01:00+0000"),
        ("ABC-103", "2026-10-06T10:20:00+0000"),
    ]);
    let said: Vec<(&str, &str)> = card
        .events
        .iter()
        .map(|e| (e.key.as_str(), e.what.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("ABC-102", "comment: QA passed on dev"),
            ("ABC-200", "assigned to qa.one")
        ]
    );
    let none = Fake::new().with(json!({"jira": null}), Value::Null);
    assert_eq!(card_of(&none, &seen(&[])).why, "No Jira credentials.");
    let alone = read(&[]);
    assert_eq!(
        (alone.ok, alone.story.as_str(), alone.new),
        (true, "ABC-100", 5)
    );
}

#[test]
fn a_ticket_whose_news_cannot_be_read_fails_the_card_with_its_why() {
    let mut jira = fixture_json("facts.json")["jira"].clone();
    jira["events"]["ABC-102"] = json!("fail");
    let failing = Fake::new().with(json!({"jira": jira}), Value::Null);
    let card = card_of(&failing, &seen(&[]));
    assert_eq!(
        (card.ok, card.why.as_str()),
        (
            false,
            "Jira did not answer (ABC-102 gave 500). The board asks again in 2 minutes."
        )
    );
}

#[test]
fn the_card_equals_the_fixtures_board_js() {
    let board = fixture_board();
    let mut card = read(&[]).to_json();
    assert_eq!(card["story"], "ABC-100");
    card.as_object_mut().expect("an object").remove("story");
    assert_eq!(card, board["jira"]);
}

#[test]
fn a_linked_tickets_prs_hang_under_it_and_a_pr_that_only_mentions_the_key_is_not_its() {
    let card = read(&[]);
    let linked = card
        .tickets
        .iter()
        .find(|t| t.key == "ABC-200")
        .expect("ABC-200");
    let prs = linked.prs.as_ref().expect("its PRs");
    let said: Vec<(u64, &str)> = prs.iter().map(|p| (p.number, p.state.as_str())).collect();
    assert_eq!(said, [(44, "open"), (41, "deployed")]);
    let none = card_of(
        &Fake::new().with(json!({"key_prs": null}), Value::Null),
        &seen(&[]),
    );
    let linked = none
        .tickets
        .iter()
        .find(|t| t.key == "ABC-200")
        .expect("ABC-200");
    assert!(linked.prs.is_none());
}

#[test]
fn a_time_shows_as_the_hour_today_else_as_the_date_and_twelve_linked_tickets_show_in_key_order() {
    let at = clock::parse("2026-10-06T09:05:00Z").expect("a time") * 1000;
    let minutes = clock::local_minutes(at / 1000);
    let hour = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    assert_eq!(shown_at(at, at + 60_000), hour);
    assert_eq!(shown_at(at, at + 5 * 86_400_000), "Oct 6");
    let fake = Fake::new();
    let mut jira = fake.fact("jira");
    for n in (1..=14).rev() {
        let key = format!("XY-{n:02}");
        jira["issues"]["ABC-100"]["links"]
            .as_array_mut()
            .expect("links")
            .push(json!(key));
        jira["issues"][&key] =
            json!({"key": key, "status": "Open", "updated": "2026-10-06T08:00:00+0000"});
    }
    let card = card_of(&fake.with(json!({ "jira": jira }), Value::Null), &seen(&[]));
    let linked: Vec<&str> = card
        .tickets
        .iter()
        .filter(|t| t.rel == "linked")
        .map(|t| t.key.as_str())
        .collect();
    let want: Vec<String> = std::iter::once("ABC-200".to_string())
        .chain((1..=11).map(|n| format!("XY-{n:02}")))
        .collect();
    assert_eq!(linked, want);
}

#[test]
fn the_jira_word_gives_the_comments_by_someone_else_on_the_story_and_its_subtasks() {
    let ask = |key: &str| json!({"key": key, "seen": {}});
    let got = card(&Fake::new(), CWD, Path::new(TICKETS), &ask(""));
    let line = "ABC-102 (Display language): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)";
    assert_eq!(
        got["comments"],
        json!([{"key": "jira:ABC-102:1", "line": line}])
    );
    let none = card(&Fake::new(), CWD, Path::new(TICKETS), &ask("ABC-999"));
    assert_eq!(none["ok"], false);
    assert_eq!(none.get("comments"), None);
}

#[test]
fn a_tickets_status_has_the_boards_colour() {
    let tone = |status: &str, closed: bool| {
        let mut t = card_of(&Fake::new(), &seen(&[])).tickets[0].clone();
        t.status = status.into();
        t.closed = closed;
        t.tone().map(Tone::word)
    };
    let got = [
        tone("Done", true),
        tone("Blocked", false),
        tone("In Progress", false),
        tone("In Review", false),
        tone("Testing", false),
        tone("In QA", false),
        tone("Pending", false),
        tone("On Hold", false),
        tone("Open", false),
        tone("To Do", false),
    ];
    let want = [
        Some("dim"),
        Some("red"),
        Some("blue"),
        Some("blue"),
        Some("blue"),
        Some("blue"),
        Some("amber"),
        Some("amber"),
        None,
        None,
    ];
    assert_eq!(got, want);
}
