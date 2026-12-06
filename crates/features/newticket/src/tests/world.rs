use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use prw_core::action::{DraftWord, TicketDraft};
use prw_core::chat::Chat;
use prw_core::claudelink::MockClaudeLink;
use prw_core::jira::metadata::{FieldSpec, IssueTypeSpec, LinkTypeSpec};
use prw_core::jira::ticket::{Person, Ticket};
use prw_core::jira::Fail;
use prw_core::jirarest::{JiraRest, MockJiraRest};
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::statedir::StateDir;
use prw_core::store::{self, Connection};
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_core::wire::Failure;
use serde_json::{json, Value};

use crate::api::NewTicketApi;
use crate::draft::Draft;
use crate::words::DraftWords;

pub(crate) const NOW: i64 = 1_000_000;
pub(crate) const SITE: &str = "https://jira.example";
pub(crate) const ISSUE: &str = "/rest/api/3/issue";
pub(crate) const BODY: &str = "# Add the retry flag\n\nOne paragraph.\n\nSecond paragraph.\n\n## Acceptance criteria\n\n1. Given a retry, when it fails, then it stops.\n";

pub(crate) type Sent = Arc<Mutex<Vec<Value>>>;

pub(crate) struct World {
    pub folder: PathBuf,
    pub state_dir: StateDir,
    pub conn: Connection,
    pub chat: Chat,
    pub sessions: MockSessions,
    pub programs: MockPrograms,
    pub claude: MockClaudeLink,
    pub notifier: MockNotifier,
}

impl World {
    pub fn new(name: &str) -> World {
        let folder =
            std::env::temp_dir().join(format!("prw-newticket-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let state_dir = StateDir::new(&folder);
        std::fs::write(
            state_dir.config(),
            json!({"notifications": false}).to_string(),
        )
        .unwrap();
        let mut conn = store::open(&state_dir.db()).unwrap();
        let chat = Chat::open_record(&mut conn, &json!({"about": name}), NOW).unwrap();
        World {
            folder,
            state_dir,
            conn,
            chat,
            sessions: MockSessions::new(),
            programs: MockPrograms::new(),
            claude: MockClaudeLink::new(),
            notifier: MockNotifier::new(),
        }
    }

    pub fn another_chat(&mut self, about: &str) -> Chat {
        Chat::open_record(&mut self.conn, &json!({"about": about}), NOW).unwrap()
    }

    pub fn say_in(
        &mut self,
        chat: &str,
        board: &dyn TicketBoard,
        jira: Result<&dyn JiraRest, &Fail>,
        word: DraftWord,
    ) -> Result<String, Failure> {
        let said = TicketDraft {
            chat,
            asks: Ok(word),
        };
        DraftWords {
            state_dir: &self.state_dir,
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.claude,
            notifier: &self.notifier,
            conn: &mut self.conn,
            now: NOW,
            board,
            jira,
        }
        .run(Ok(said), "")
    }

    pub fn say(
        &mut self,
        board: &dyn TicketBoard,
        jira: &dyn JiraRest,
        word: DraftWord,
    ) -> Result<String, Failure> {
        let chat = self.chat.id.clone();
        self.say_in(&chat, board, Ok(jira), word)
    }

    pub fn set(
        &mut self,
        board: &dyn TicketBoard,
        jira: &dyn JiraRest,
        pairs: &[&str],
    ) -> Result<String, Failure> {
        self.say(board, jira, DraftWord::Set(pairs))
    }

    pub fn show(&mut self, board: &dyn TicketBoard, jira: &dyn JiraRest) -> String {
        self.say(board, jira, DraftWord::Show(Ok(()))).unwrap()
    }

    pub fn titled(&mut self, board: &dyn TicketBoard, jira: &dyn JiraRest) {
        self.set(
            board,
            jira,
            &[
                "type=Sub-task",
                "project=PRJ",
                "parent=PRJ-2121",
                "like=PRJ-2121",
                "summary=A task",
            ],
        )
        .unwrap();
        self.show(board, jira);
    }

    pub fn api(&mut self) -> NewTicketApi<'_> {
        NewTicketApi::new(
            &self.state_dir,
            &self.sessions,
            &self.programs,
            &self.claude,
            &self.notifier,
            &mut self.conn,
            NOW,
        )
    }

    pub fn press(&mut self, board: &dyn TicketBoard, jira: &dyn JiraRest) -> Value {
        let request = json!({"chat": self.chat.id});
        self.api().make(&request, board, Ok(jira)).1
    }

    pub fn read(&mut self) -> Value {
        let request = json!({"chat": self.chat.id});
        self.api().read(&request).1
    }

    pub fn draft(&mut self) -> Option<Value> {
        Draft::new(&mut self.conn, &self.chat.id).load()
    }

    pub fn rows(&self, kind: &str) -> Vec<Value> {
        Chat::messages(&self.conn, &self.chat.id, 0)
            .into_iter()
            .filter(|one| one["kind"] == kind)
            .collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn people(query: &str) -> Value {
    match query {
        "Dora" => json!([{"accountId": "d-1", "displayName": "Dora Kay", "active": true}]),
        "Ann" => json!([{"accountId": "a-1", "displayName": "Ann Lee", "active": true},
            {"accountId": "a-2", "displayName": "Ann Lee", "active": true}]),
        "Zed" => json!([{"accountId": "z-1", "displayName": "Zed Bo", "active": true}]),
        _ => json!([]),
    }
}

pub(crate) fn read(path: &str) -> Result<Value, Fail> {
    let labels = json!({"fieldId": "labels", "name": "Labels", "required": false,
        "schema": {"type": "array", "items": "string"}});
    let assignee = json!({"fieldId": "assignee", "name": "Assignee", "required": false,
        "schema": {"type": "user"}});
    let team = json!({"fieldId": "customfield_10300", "name": "Team", "required": true,
        "hasDefaultValue": false, "schema": {"type": "option"},
        "allowedValues": [{"id": "1", "value": "Orders"}, {"id": "2", "value": "Ops"}]});
    if let Some(query) = path.strip_prefix("/rest/api/3/user/search?query=") {
        return Ok(people(query));
    }
    let found = match path.split('?').next().unwrap_or("") {
        "/rest/api/3/myself" => json!({"accountId": "me-id", "displayName": "Me"}),
        "/rest/api/3/issue/PRJ-2121" => json!({"key": "PRJ-2121", "fields": {
            "summary": "Add the void flag to orders", "labels": ["team-alpha"],
            "updated": "2026-11-01T10:00:00.000+0000", "assignee": {"accountId": "me-id"},
            "description": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
                "content": [{"type": "text", "text": "The old words."}]}]}}}),
        "/rest/api/3/issue/PRJ-2122" => json!({"key": "PRJ-2122", "fields": {
            "summary": "Another story", "labels": [],
            "updated": "2026-11-01T10:00:00.000+0000", "assignee": {"accountId": "someone-else"}}}),
        "/rest/api/3/issue/createmeta/PRJ/issuetypes" => json!({"issueTypes": [
            {"id": "10001", "name": "Task", "subtask": false},
            {"id": "10002", "name": "Sub-task", "subtask": true}]}),
        "/rest/api/3/issue/createmeta/PRJ/issuetypes/10001" => {
            json!({"fields": [labels, assignee, team]})
        }
        "/rest/api/3/issue/createmeta/PRJ/issuetypes/10002" => {
            json!({"fields": [labels, assignee]})
        }
        "/rest/api/3/issueLinkType" => json!({"issueLinkTypes": [
            {"name": "Blocks", "inward": "is blocked by", "outward": "blocks"}]}),
        _ => {
            return Err(Fail::Failed {
                status: Some(404),
                line: format!("HTTP 404: {path}"),
            })
        }
    };
    Ok(found)
}

pub(crate) fn found_people(query: &str) -> Vec<Person> {
    people(query)
        .as_array()
        .into_iter()
        .flatten()
        .map(Person::from_rest)
        .collect()
}

pub(crate) fn screen_ticket(key: &str) -> Result<Ticket, Fail> {
    let raw = read(&format!("/rest/api/3/issue/{key}"))?;
    Ok(Ticket::from_rest(&raw, None, &[], true))
}

pub(crate) fn screen_types(project: &str) -> Result<Vec<IssueTypeSpec>, Fail> {
    let raw = read(&format!(
        "/rest/api/3/issue/createmeta/{project}/issuetypes"
    ))?;
    Ok(raw["issueTypes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(IssueTypeSpec::from_rest)
        .collect())
}

pub(crate) fn screen_fields(project: &str, type_id: &str) -> Result<Vec<FieldSpec>, Fail> {
    let raw = read(&format!(
        "/rest/api/3/issue/createmeta/{project}/issuetypes/{type_id}"
    ))?;
    Ok(raw["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .map(FieldSpec::from_rest)
        .collect())
}

pub(crate) fn screen_board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| SITE.to_string());
    board.expect_check_login().returning(|| Ok(()));
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".into(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board
        .expect_find_people()
        .returning(|query| Ok(found_people(query)));
    board
        .expect_read_ticket()
        .returning(|key, _| screen_ticket(key));
    board.expect_issue_types().returning(screen_types);
    board.expect_create_fields().returning(screen_fields);
    board.expect_link_types().returning(|| {
        Ok(vec![LinkTypeSpec {
            name: "Blocks".into(),
            inward: "is blocked by".into(),
            outward: "blocks".into(),
        }])
    });
    board
}

pub(crate) fn screen() -> MockJiraRest {
    let mut jira = MockJiraRest::new();
    jira.expect_site().returning(|| SITE.to_string());
    jira.expect_get().returning(read);
    jira
}

pub(crate) fn creating(answer: Result<Value, Fail>) -> (MockTicketBoard, MockJiraRest, Sent) {
    let mut jira = screen();
    let sent = Sent::default();
    let kept = Arc::clone(&sent);
    jira.expect_post()
        .withf(|path, _| path == ISSUE)
        .times(1)
        .return_once(move |_, body| {
            kept.lock().unwrap().push(body.clone());
            answer
        });
    (screen_board(), jira, sent)
}

pub(crate) fn refused(line: &str) -> Result<Value, Fail> {
    Err(Fail::Failed {
        status: Some(400),
        line: line.to_string(),
    })
}

pub(crate) fn made() -> Value {
    json!({"key": "PRJ-2300"})
}

pub(crate) fn fields(sent: &Sent) -> Value {
    sent.lock().unwrap()[0]["fields"].clone()
}
