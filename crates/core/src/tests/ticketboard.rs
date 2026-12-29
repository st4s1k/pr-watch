use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Barrier, Mutex};

use serde_json::json;

use crate::jira::metadata::{BoardLogin, JiraCredential, StatusSpec, Transition};
use crate::jira::ticket::{Comment, LinkSide, Person, Ticket, TicketList};
use crate::jira::{Fail, WorklogEntry};
use crate::ticketboard::batch::Batch;
use crate::ticketboard::capability::Capability;
use crate::ticketboard::richtext::RichText;
use crate::ticketboard::ticketfields::TicketFields;
use crate::ticketboard::{TicketBoard, TicketScope};
use crate::tokens::TokenPlace;
use prw_types::ticketkey::TicketKey;

struct FakeSingle {
    fail_on: &'static str,
    broken_on: &'static str,
    calls: Mutex<Vec<String>>,
    active: AtomicUsize,
    peak: AtomicUsize,
    barrier: Option<Barrier>,
}

impl FakeSingle {
    fn new(fail_on: &'static str, concurrent_with: Option<usize>) -> Self {
        Self {
            fail_on,
            broken_on: "NONE",
            calls: Mutex::new(Vec::new()),
            active: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
            barrier: concurrent_with.map(Barrier::new),
        }
    }
}

impl TicketBoard for FakeSingle {
    fn site(&self) -> String {
        String::new()
    }

    fn check_login(&self) -> Result<(), Fail> {
        Ok(())
    }

    fn login_info(&self) -> BoardLogin {
        BoardLogin::default()
    }

    fn test_login(&self, _: &str, _: &str, _: &str) -> Result<Person, Fail> {
        Ok(Person::default())
    }

    fn save_login(&self, _: &str, _: &str) -> Result<TokenPlace, Fail> {
        Ok(TokenPlace::Store)
    }

    fn credential(&self) -> Result<JiraCredential, Fail> {
        Ok(JiraCredential {
            site: String::new(),
            email: String::new(),
            token: String::new(),
        })
    }

    fn me(&self) -> Result<Person, Fail> {
        Ok(Person::default())
    }

    fn read_ticket(&self, key: &TicketKey, scope: TicketScope) -> Result<Ticket, Fail> {
        assert_eq!(scope, TicketScope::Facts);
        self.calls.lock().unwrap().push(key.to_string());
        let now = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
        if let Some(barrier) = &self.barrier {
            barrier.wait();
        }
        self.active.fetch_sub(1, Ordering::SeqCst);
        if key.as_str() == self.fail_on {
            Err(Fail::Failed {
                status: Some(404),
                line: format!("{key} gone"),
            })
        } else if key.as_str() == self.broken_on {
            Err(Fail::Failed {
                status: Some(500),
                line: format!("{key} broke"),
            })
        } else {
            Ok(Ticket {
                summary: format!("Title {key}"),
                ..Ticket::stub(key.clone())
            })
        }
    }

    fn my_tickets(&self, _: &[String]) -> Result<TicketList, Fail> {
        Ok(TicketList::default())
    }

    fn subtasks_of(&self, _: &[TicketKey]) -> Result<Vec<Ticket>, Fail> {
        Ok(Vec::new())
    }

    fn search_text(&self, _: &str, _: usize) -> Result<Vec<Ticket>, Fail> {
        Ok(Vec::new())
    }

    fn board_tickets(
        &self,
        _: Option<String>,
        _: Option<String>,
        _: usize,
    ) -> Result<Vec<Ticket>, Fail> {
        Ok(Vec::new())
    }

    fn recent_created(&self, _: &str, _: Option<TicketKey>, _: u64) -> Result<Vec<Ticket>, Fail> {
        Ok(Vec::new())
    }

    fn status_samples(&self, _: &str, _: &str, _: &[String]) -> Result<Vec<Ticket>, Fail> {
        Ok(Vec::new())
    }

    fn export_xml(&self, _: &TicketKey) -> Result<String, Fail> {
        Ok(String::new())
    }

    fn comments(&self, _: &TicketKey) -> Result<Vec<Comment>, Fail> {
        Ok(Vec::new())
    }

    fn recent_comments(&self, _: &TicketKey, _: usize) -> Result<Vec<Comment>, Fail> {
        Ok(Vec::new())
    }

    fn comment_by_id(&self, _: &TicketKey, _: &str) -> Result<Comment, Fail> {
        Ok(Comment::default())
    }

    fn find_people(&self, _: &str) -> Result<Vec<Person>, Fail> {
        Ok(Vec::new())
    }

    fn transitions(&self, _: &TicketKey) -> Result<Vec<Transition>, Fail> {
        Ok(Vec::new())
    }

    fn all_statuses(&self) -> Result<Vec<StatusSpec>, Fail> {
        Ok(Vec::new())
    }

    fn project_statuses(&self, _: &str) -> Result<Vec<StatusSpec>, Fail> {
        Ok(Vec::new())
    }

    fn project_sprints(&self, _: &str) -> Result<Vec<crate::jira::ticket::Sprint>, Fail> {
        Ok(Vec::new())
    }

    fn sprint_columns(&self, _: i64) -> Result<Vec<Vec<String>>, Fail> {
        Ok(Vec::new())
    }

    fn add_comment(&self, _: &TicketKey, _: &RichText, _: Option<i64>) -> Result<Comment, Fail> {
        Ok(Comment::default())
    }

    fn edit_comment(&self, _: &TicketKey, _: &str, _: &RichText) -> Result<Comment, Fail> {
        Ok(Comment::default())
    }

    fn edit_comment_quietly(&self, _: &TicketKey, _: &str, _: &RichText) -> Result<Comment, Fail> {
        Ok(Comment::default())
    }

    fn move_ticket(&self, _: &TicketKey, _: &str) -> Result<(), Fail> {
        Ok(())
    }

    fn create_ticket(&self, _: &TicketFields) -> Result<TicketKey, Fail> {
        Ok("PRJ-1".parse().unwrap())
    }

    fn edit_ticket(&self, _: &TicketKey, _: &TicketFields) -> Result<(), Fail> {
        Ok(())
    }

    fn assign_ticket(&self, _: &TicketKey, _: &prw_types::AccountId) -> Result<(), Fail> {
        Ok(())
    }

    fn set_sprint(&self, _: &TicketKey, _: i64) -> Result<(), Fail> {
        Ok(())
    }

    fn link_tickets(&self, _: &str, _: &TicketKey, _: &TicketKey) -> Result<(), Fail> {
        Ok(())
    }
}

#[test]
fn default_batch_reads_all_items_in_order_and_keeps_going_past_one_failure() {
    let fake = FakeSingle::new("PRJ-3", None);
    let keys: Vec<TicketKey> = (1..=5)
        .map(|n| format!("PRJ-{n}").parse().unwrap())
        .collect();
    let results = fake.read_tickets(&keys, TicketScope::Facts);

    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls.len(), 5);
    assert_eq!(results.len(), 5);
    for (idx, item) in results.iter().enumerate() {
        let want: TicketKey = format!("PRJ-{}", idx + 1).parse().unwrap();
        assert_eq!(item.key, want);
        if want.as_str() == "PRJ-3" {
            assert!(item.result.as_ref().unwrap().is_none());
        } else {
            let ticket = item.result.as_ref().unwrap().as_ref().unwrap();
            assert_eq!(ticket.key, want);
            assert_eq!(ticket.summary, format!("Title {want}"));
        }
    }

    let parallel = FakeSingle::new("NONE", Some(4));
    let four: Vec<TicketKey> = (1..=4)
        .map(|n| format!("PRJ-{n}").parse().unwrap())
        .collect();
    let batch = parallel.read_tickets(&four, TicketScope::Facts);
    assert_eq!(batch.len(), 4);
    assert_eq!(parallel.peak.load(Ordering::SeqCst), 4);
}

fn nine_keys() -> Vec<TicketKey> {
    (1..=9)
        .map(|n| format!("PRJ-{n}").parse().unwrap())
        .collect()
}

#[test]
fn nine_keys_are_read_at_most_four_at_once() {
    let fake = FakeSingle::new("NONE", None);
    let keys = nine_keys();
    let batch = fake.read_tickets(&keys, TicketScope::Facts);

    assert_eq!(fake.calls.lock().unwrap().len(), 9);
    let read: Vec<&TicketKey> = batch.iter().map(|item| &item.key).collect();
    assert_eq!(read, keys.iter().collect::<Vec<_>>());
    assert!((1..=Batch::WORKERS).contains(&fake.peak.load(Ordering::SeqCst)));
    assert_eq!(Batch::WORKERS, 4);
}

#[test]
fn an_unknown_key_is_none_and_one_failed_key_keeps_the_other_eight() {
    let fake = FakeSingle {
        broken_on: "PRJ-5",
        ..FakeSingle::new("PRJ-3", None)
    };
    let batch = fake.read_tickets(&nine_keys(), TicketScope::Facts);

    assert_eq!(batch.len(), 9);
    assert_eq!(batch[4].result.as_ref().unwrap_err().status(), Some(500));
    assert!(batch[2].result.as_ref().unwrap().is_none());
    let found: Vec<&str> = batch
        .iter()
        .filter_map(|item| item.result.as_ref().ok()?.as_ref())
        .map(|ticket| ticket.key.as_str())
        .collect();
    assert_eq!(
        found,
        ["PRJ-1", "PRJ-2", "PRJ-4", "PRJ-6", "PRJ-7", "PRJ-8", "PRJ-9"]
    );
}

#[test]
fn a_board_without_a_capability_answers_unsupported() {
    let board = FakeSingle::new("NONE", None);
    let key: TicketKey = "PRJ-1".parse().unwrap();

    assert_eq!(
        board
            .log_work(&key, &WorklogEntry::with_text(60, 0, ""))
            .unwrap_err(),
        Fail::Unsupported(Capability::LogWork)
    );
    assert_eq!(
        board.attachment_bytes("a-1").unwrap_err(),
        Fail::Unsupported(Capability::Attachment)
    );
    assert_eq!(
        board.attachment_thumb("a-1", 480, 240).unwrap_err(),
        Fail::Unsupported(Capability::Attachment)
    );
    assert_eq!(
        board.changelog(&key).unwrap_err(),
        Fail::Unsupported(Capability::Changelog)
    );
    assert_eq!(
        board.issue_types("PRJ").unwrap_err(),
        Fail::Unsupported(Capability::Schema)
    );
    assert_eq!(
        board.create_fields("PRJ", "1").unwrap_err(),
        Fail::Unsupported(Capability::Schema)
    );
    assert_eq!(
        board.link_types().unwrap_err(),
        Fail::Unsupported(Capability::Schema)
    );
}

#[test]
fn a_document_mentions_the_person_whose_account_it_names_at_any_depth() {
    let body = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
        {"type": "text", "text": "Can you look "},
        {"type": "mention", "attrs": {"id": "me-id", "text": "@Me"}}]}]});
    let comment = Comment {
        body,
        ..Comment::default()
    };
    assert!(comment.mentions(&"me-id".parse().unwrap()));
    assert!(!comment.mentions(&"ana-id".parse().unwrap()));
    assert!(!Comment {
        body: json!("plain text"),
        ..Comment::default()
    }
    .mentions(&"me-id".parse().unwrap()));
}

#[test]
fn ticket_from_rest_reads_parent_labels_sprint_points_comments_and_adf() {
    let raw = json!({
        "key": "PRJ-42",
        "fields": {
            "summary": "Keep the flag",
            "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
            "issuetype": {"name": "Sub-task", "subtask": true},
            "project": {"key": "PRJ"},
            "priority": {"name": "High"},
            "assignee": {"accountId": "me-1", "displayName": "Ada"},
            "parent": {"key": "PRJ-10", "fields": {"summary": "Parent story"}},
            "labels": ["backend", "urgent"],
            "components": [{"name": "api"}],
            "customfield_10020": [{
                "id": 42,
                "name": "Sprint 42",
                "state": "active",
                "startDate": "2026-10-26T09:00:00.000Z",
                "endDate": "2026-11-09T09:00:00.000Z"
            }],
            "customfield_10016": 3.0,
            "description": {
                "type": "doc",
                "version": 1,
                "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Hello world"}]}]
            },
            "updated": "2026-11-02T10:00:00.000+0000",
            "comment": {
                "total": 2,
                "comments": [
                    {
                        "id": "10",
                        "author": {"accountId": "me-1", "displayName": "Ada"},
                        "created": "2026-11-02T09:00:00Z",
                        "updated": null,
                        "body": {"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [
                            {"type": "mention", "attrs": {"id": "bob-2", "text": "@Bob"}}
                        ]}]}
                    },
                    {
                        "id": "11",
                        "parentId": 10,
                        "author": {"accountId": "bob-2", "displayName": "Bob", "active": false},
                        "created": "2026-11-02T09:05:00Z",
                        "body": {"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Ack"}]}]}
                    }
                ]
            },
            "issuelinks": [
                {
                    "type": {"inward": "is blocked by", "outward": "blocks"},
                    "inwardIssue": {"key": "PRJ-9", "fields": {"status": {"statusCategory": {"key": "indeterminate"}}}}
                },
                {
                    "type": {"inward": "is blocked by", "outward": "blocks"},
                    "outwardIssue": {"key": "PRJ-99", "fields": {"status": {"statusCategory": {"key": "done"}}}}
                }
            ],
            "subtasks": [{"key": "PRJ-43", "fields": {"summary": "Sub"}}],
            "attachment": [{"id": "a-1", "filename": "log.txt", "size": 12, "author": {"displayName": "Ada"}, "created": "2026-11-01"}],
            "customfield_999": {"id": "team-1"}
        }
    });

    let full = Ticket::from_rest(
        raw.clone(),
        Some("customfield_10020"),
        &["customfield_10016".to_string()],
        true,
    )
    .unwrap();
    assert_eq!(full.key.as_str(), "PRJ-42");
    assert_eq!(full.summary, "Keep the flag");
    assert_eq!(full.status.name, "In Progress");
    assert_eq!(full.status.category, "indeterminate");
    assert_eq!(full.issue_type.name, "Sub-task");
    assert!(full.issue_type.subtask);
    assert_eq!(full.project, "PRJ");
    assert_eq!(full.priority, "High");
    assert_eq!(
        full.assignee
            .as_ref()
            .and_then(|who| who.account_id.as_ref())
            .map(prw_types::AccountId::as_str),
        Some("me-1")
    );
    assert!(full.assignee.as_ref().unwrap().active);
    let parent = full.parent.as_ref().unwrap();
    assert_eq!(
        (parent.key.as_str(), parent.summary.as_str()),
        ("PRJ-10", "Parent story")
    );
    assert_eq!(full.labels, vec!["backend", "urgent"]);
    assert_eq!(full.components, Some(vec!["api".to_string()]));
    let sprints = full.sprints.as_ref().unwrap();
    assert_eq!(sprints.len(), 1);
    assert_eq!(
        (
            sprints[0].id,
            sprints[0].name.as_str(),
            sprints[0].state.as_str()
        ),
        (Some(42), "Sprint 42", "active")
    );
    assert_eq!(full.points, Some(3.0));
    assert_eq!(full.description_text().trim(), "Hello world");
    assert_eq!(full.comment_total, Some(2));
    assert_eq!(full.comments.len(), 2);
    assert_eq!(full.comments[0].updated, None);
    assert!(full.comments[0].mentions(&"bob-2".parse().unwrap()));
    assert_eq!(full.comments[1].parent_id.as_deref(), Some("10"));
    assert!(!full.comments[1].author.active);
    assert_eq!(full.links.len(), 2);
    assert_eq!(full.links[0].side, LinkSide::Inward);
    assert_eq!(full.links[1].side, LinkSide::Outward);
    assert_eq!(full.subtasks[0].key.as_str(), "PRJ-43");
    assert_eq!(full.attachments[0].filename, "log.txt");
    assert_eq!(full.raw_fields["customfield_999"]["id"], "team-1");

    let no_sprint_field = Ticket::from_rest(raw, None, &[], false).unwrap();
    assert_eq!(no_sprint_field.sprints, None);
    assert!(no_sprint_field.raw_fields.is_null());

    let empty_sprint = Ticket::from_rest(
        json!({"key": "PRJ-44", "fields": {}}),
        Some("customfield_10020"),
        &[],
        false,
    )
    .unwrap();
    assert_eq!(empty_sprint.sprints, Some(Vec::new()));
}

#[test]
fn ticket_from_rest_for_uses_known_key_when_omitted_and_rejects_bad_key() {
    let known: TicketKey = "PRJ-1".parse().unwrap();

    let omitted = Ticket::from_rest_for(
        &known,
        json!({"fields": {"status": {"name": "Open"}}}),
        None,
        &[],
        false,
    )
    .unwrap();
    assert_eq!(omitted.key, known);
    assert_eq!(omitted.status.name, "Open");

    let moved = Ticket::from_rest_for(
        &known,
        json!({"key": "NEW-9", "fields": {}}),
        None,
        &[],
        false,
    )
    .unwrap();
    assert_eq!(moved.key.as_str(), "NEW-9");

    let bad = Ticket::from_rest_for(
        &known,
        json!({"key": "not-a-key", "fields": {}}),
        None,
        &[],
        false,
    )
    .unwrap_err();
    assert!(
        bad.to_string()
            .contains("Jira answered with invalid ticket key: not-a-key"),
        "{bad}"
    );

    let missing = Ticket::from_rest(json!({"fields": {}}), None, &[], false).unwrap_err();
    assert!(
        missing
            .to_string()
            .contains("Jira answered with no ticket key"),
        "{missing}"
    );
}

#[test]
fn ticket_from_rest_takes_owned_value_and_moves_description() {
    let adf = json!({
        "type": "doc",
        "version": 1,
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Owned doc"}]}]
    });
    let raw = json!({
        "key": "PRJ-77",
        "fields": {
            "summary": "Move it",
            "description": adf,
            "updated": "2026-12-01T10:00:00.000+0000"
        }
    });
    let ticket = Ticket::from_rest(raw, None, &[], false).unwrap();
    assert_eq!(ticket.key.as_str(), "PRJ-77");
    assert_eq!(ticket.description, adf);
}

#[test]
fn ticket_from_rest_with_flagged_parses_non_empty_flagged_field_values() {
    let field = vec!["customfield_10021".to_string()];
    let parse = |value: serde_json::Value| {
        Ticket::from_rest_with_flagged(
            json!({"key": "PRJ-88", "fields": {"customfield_10021": value}}),
            None,
            &[],
            &field,
            false,
        )
        .unwrap()
        .flagged
    };

    assert!(parse(json!([{"id": "10019", "value": "Impediment"}])));
    assert!(parse(json!(["Impediment"])));
    assert!(parse(json!("Impediment")));
    assert!(parse(json!(true)));
    assert!(parse(json!({"value": "Impediment"})));

    assert!(!parse(serde_json::Value::Null));
    assert!(!parse(json!([])));
    assert!(!parse(json!("")));
    assert!(!parse(json!("   ")));
    assert!(!parse(json!(false)));
    assert!(!parse(json!({})));

    let without_field = Ticket::from_rest(
        json!({"key": "PRJ-88", "fields": {"customfield_10021": [{"value": "Impediment"}]}}),
        None,
        &[],
        false,
    )
    .unwrap();
    assert!(!without_field.flagged);
}

#[test]
fn round_me_serializes_concurrent_me_calls() {
    use std::sync::Arc;
    use std::time::Duration;

    use crate::ticketboard::RoundMe;

    struct SlowBoard {
        calls: AtomicUsize,
        gate: Mutex<bool>,
    }

    impl TicketBoard for SlowBoard {
        fn site(&self) -> String {
            String::new()
        }
        fn check_login(&self) -> Result<(), Fail> {
            Ok(())
        }
        fn login_info(&self) -> BoardLogin {
            BoardLogin::default()
        }
        fn test_login(&self, _: &str, _: &str, _: &str) -> Result<Person, Fail> {
            Ok(Person::default())
        }
        fn save_login(&self, _: &str, _: &str) -> Result<TokenPlace, Fail> {
            Ok(TokenPlace::Store)
        }
        fn credential(&self) -> Result<JiraCredential, Fail> {
            Ok(JiraCredential {
                site: String::new(),
                email: String::new(),
                token: String::new(),
            })
        }
        fn me(&self) -> Result<Person, Fail> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(40));
            *self.gate.lock().unwrap() = true;
            Ok(Person {
                display_name: "Me".into(),
                ..Person::default()
            })
        }
        fn read_ticket(&self, _: &TicketKey, _: TicketScope) -> Result<Ticket, Fail> {
            unreachable!()
        }
        fn my_tickets(&self, _: &[String]) -> Result<TicketList, Fail> {
            unreachable!()
        }
        fn subtasks_of(&self, _: &[TicketKey]) -> Result<Vec<Ticket>, Fail> {
            unreachable!()
        }
        fn search_text(&self, _: &str, _: usize) -> Result<Vec<Ticket>, Fail> {
            unreachable!()
        }
        fn board_tickets(
            &self,
            _: Option<String>,
            _: Option<String>,
            _: usize,
        ) -> Result<Vec<Ticket>, Fail> {
            unreachable!()
        }
        fn recent_created(
            &self,
            _: &str,
            _: Option<TicketKey>,
            _: u64,
        ) -> Result<Vec<Ticket>, Fail> {
            unreachable!()
        }
        fn status_samples(&self, _: &str, _: &str, _: &[String]) -> Result<Vec<Ticket>, Fail> {
            unreachable!()
        }
        fn export_xml(&self, _: &TicketKey) -> Result<String, Fail> {
            unreachable!()
        }
        fn comments(&self, _: &TicketKey) -> Result<Vec<Comment>, Fail> {
            unreachable!()
        }
        fn recent_comments(&self, _: &TicketKey, _: usize) -> Result<Vec<Comment>, Fail> {
            unreachable!()
        }
        fn comment_by_id(&self, _: &TicketKey, _: &str) -> Result<Comment, Fail> {
            unreachable!()
        }
        fn find_people(&self, _: &str) -> Result<Vec<Person>, Fail> {
            unreachable!()
        }
        fn transitions(&self, _: &TicketKey) -> Result<Vec<Transition>, Fail> {
            unreachable!()
        }
        fn all_statuses(&self) -> Result<Vec<StatusSpec>, Fail> {
            unreachable!()
        }
        fn project_statuses(&self, _: &str) -> Result<Vec<StatusSpec>, Fail> {
            unreachable!()
        }
        fn project_sprints(&self, _: &str) -> Result<Vec<crate::jira::ticket::Sprint>, Fail> {
            unreachable!()
        }
        fn sprint_columns(&self, _: i64) -> Result<Vec<Vec<String>>, Fail> {
            unreachable!()
        }
        fn add_comment(
            &self,
            _: &TicketKey,
            _: &RichText,
            _: Option<i64>,
        ) -> Result<Comment, Fail> {
            unreachable!()
        }
        fn edit_comment(&self, _: &TicketKey, _: &str, _: &RichText) -> Result<Comment, Fail> {
            unreachable!()
        }
        fn edit_comment_quietly(
            &self,
            _: &TicketKey,
            _: &str,
            _: &RichText,
        ) -> Result<Comment, Fail> {
            unreachable!()
        }
        fn move_ticket(&self, _: &TicketKey, _: &str) -> Result<(), Fail> {
            unreachable!()
        }
        fn create_ticket(&self, _: &TicketFields) -> Result<TicketKey, Fail> {
            unreachable!()
        }
        fn edit_ticket(&self, _: &TicketKey, _: &TicketFields) -> Result<(), Fail> {
            unreachable!()
        }
        fn assign_ticket(&self, _: &TicketKey, _: &prw_types::AccountId) -> Result<(), Fail> {
            unreachable!()
        }
        fn set_sprint(&self, _: &TicketKey, _: i64) -> Result<(), Fail> {
            unreachable!()
        }
        fn link_tickets(&self, _: &str, _: &TicketKey, _: &TicketKey) -> Result<(), Fail> {
            unreachable!()
        }
    }

    let board = Arc::new(SlowBoard {
        calls: AtomicUsize::new(0),
        gate: Mutex::new(false),
    });
    let round_me = Arc::new(RoundMe::new());
    let start = Arc::new(Barrier::new(2));
    std::thread::scope(|scope| {
        let mut tasks = Vec::new();
        for _ in 0..2 {
            let b = Arc::clone(&board);
            let r = Arc::clone(&round_me);
            let s = Arc::clone(&start);
            tasks.push(scope.spawn(move || {
                s.wait();
                r.get(&*b).unwrap()
            }));
        }
        for t in tasks {
            assert_eq!(t.join().unwrap().display_name, "Me");
        }
    });
    assert_eq!(board.calls.load(Ordering::SeqCst), 1);
}
