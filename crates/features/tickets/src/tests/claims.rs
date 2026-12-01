use super::*;
use crate::mysession;
use prw_core::session::Kind;
use serde_json::json;

#[test]
fn a_jira_key_is_letters_a_dash_and_digits() {
    assert!(is_key("ABC-5121"));
    assert!(is_key("A1-2"));
    assert!(!is_key("abc-1"));
    assert!(!is_key("ABC-"));
    assert!(!is_key("ABC1"));
    assert!(!is_key("nonsense"));
}

mod list {
    use super::*;
    use prw_sessions::options::{Job, Pass};

    fn name(kind: Kind, ticket: &str) -> String {
        Job {
            kind,
            repo: "orders",
            pr: "",
            ticket,
            folder: None,
            input: "",
            short: false,
            pass: Pass::Full,
        }
        .name()
    }

    fn record(id: &str, state: &str) -> Record {
        Record {
            id: id.into(),
            state: state.into(),
            ..Record::default()
        }
    }

    fn claim(by: Option<&str>, own: Option<&str>) -> Vec<(String, Claim)> {
        let mut note = json!({"at": "2026-11-19T14:02:00Z"});
        if let Some(by) = by {
            note["by"] = json!(by);
        }
        if let Some(why) = own {
            note["own"] = json!(why);
        }
        vec![("ABC-101".to_string(), Claim::read(&note))]
    }

    fn listed(claims: &[(String, Claim)], records: &[Record], running: &[String]) -> String {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let said = Claims::list(claims, records, running);
        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
        said
    }

    #[test]
    fn a_claim_by_a_running_session_says_its_name_time_and_live() {
        let id = name(Kind::Plan, "ABC-101");
        let said = listed(&claim(Some(&id), None), &[record(&id, "running")], &[]);
        assert_eq!(
            said,
            format!("ABC-101  {id}  since Thu 19 Nov 14:02  live\n")
        );
    }

    #[test]
    fn a_claim_by_a_session_of_yours_that_runs_is_live() {
        let said = listed(
            &claim(Some("ABC-101-orders"), None),
            &[],
            &["ABC-101-orders".to_string()],
        );
        assert!(said.ends_with("  live\n"), "{said}");
    }

    #[test]
    fn a_claim_whose_session_ended_says_ended() {
        let id = name(Kind::Plan, "ABC-101");
        let said = listed(&claim(Some(&id), None), &[record(&id, "ended")], &[]);
        assert!(said.ends_with("  ended\n"), "{said}");
    }

    #[test]
    fn a_start_claim_names_the_newest_mine_session_of_its_ticket() {
        let (old, new) = (
            name(Kind::Mine, "ABC-101"),
            name(Kind::Mine, "ABC-101") + "-2",
        );
        let mine = |id: &str, began| Record {
            kind: Kind::Mine,
            key: "ABC-101".into(),
            began,
            ..record(id, "running")
        };
        let by = Some(mysession::BY);
        let said = listed(&claim(by, None), &[mine(&old, 10), mine(&new, 20)], &[]);
        assert!(said.contains(&format!("  {new}  ")), "{said}");
        let said = listed(&claim(by, None), &[], &[]);
        assert!(said.contains("  Start in my session  "), "{said}");
        assert!(said.ends_with("  no session\n"), "{said}");
    }

    #[test]
    fn a_claim_by_a_tool_with_no_session_says_no_session_not_ended() {
        let said = listed(&claim(Some("the board"), None), &[], &[]);
        assert!(said.ends_with("  no session\n"), "{said}");
    }

    #[test]
    fn a_claim_by_a_terminal_says_no_session() {
        let said = listed(&claim(None, None), &[], &[]);
        assert_eq!(
            said,
            "ABC-101  a terminal  since Thu 19 Nov 14:02  no session\n"
        );
    }

    #[test]
    fn a_yielded_claim_says_its_reason() {
        let said = listed(
            &claim(Some("a terminal"), Some("the migration needs a DBA")),
            &[],
            &[],
        );
        assert!(
            said.ends_with("  yielded: the migration needs a DBA\n"),
            "{said}"
        );
        assert!(!said.replace("yielded", "").contains("own"), "{said}");
    }

    #[test]
    fn nothing_claimed_says_every_ticket_is_free() {
        assert_eq!(
            listed(&[], &[], &[]),
            "Nothing is claimed. PR Watch may work on every ticket of yours.\n"
        );
    }
}

mod own_task {
    use super::*;
    use prw_core::store;

    fn kept_as(holder: Holder) -> Connection {
        let conn = store::open(std::path::Path::new(":memory:")).expect("an in-memory db");
        let claim = Claim {
            holder,
            at: "2026-11-19T14:02:00Z".into(),
        };
        keep::Keep::on(&conn)
            .note_put(claimed::NOTE, "ABC-101", &claim.note().to_string())
            .expect("the claim");
        conn
    }

    #[test]
    fn an_own_task_has_no_button_and_a_plain_claim_gives_back() {
        let own = kept_as(Holder::Own {
            by: "ORD-034-orders".into(),
            why: "needs a DBA".into(),
        });
        let row = json!({"key": "ABC-101", "mine": true, "category": "indeterminate"});
        let button = |conn: &Connection| {
            crate::button::Button {
                conn,
                key: "ABC-101",
            }
            .of(
                &StateDir::new("/nowhere"),
                &row,
                Some("not_yours"),
                &[],
                false,
                false,
                false,
            )
        };
        assert_eq!(button(&own), serde_json::Value::Null);
        let plain = kept_as(Holder::Terminal);
        assert_ne!(button(&plain), serde_json::Value::Null);
    }
}
