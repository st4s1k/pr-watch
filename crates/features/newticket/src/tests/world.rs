use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use prw_action::action::{DraftWord, TicketDraft};
use prw_core::cli::provider::MockProvider;
use prw_core::jira::metadata::{FieldSpec, IssueTypeSpec, LinkTypeSpec};
use prw_core::jira::ticket::{Person, Ticket};
use prw_core::jira::Fail;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_store::chat::Chat;
use prw_store::store::{self, Db};
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::{json, Value};

use crate::api::NewTicketApi;
use crate::draft::Draft;
use crate::words::DraftWords;
use prw_types::fresh_dir;

pub(crate) const NOW: i64 = 1_000_000;
pub(crate) const SITE: &str = "https://jira.example";
pub(crate) const BODY: &str = "# Add the retry flag\n\nOne paragraph.\n\nSecond paragraph.\n\n## Acceptance criteria\n\n1. Given a retry, when it fails, then it stops.\n";

pub(crate) const GONE_PID: u32 = 2_147_483_647;
pub(crate) const MINUTE: i64 = 60;

pub(crate) type Sent = Arc<Mutex<Vec<Value>>>;
pub(crate) type Heard = Arc<Mutex<Vec<String>>>;

pub(crate) struct World {
    pub folder: PathBuf,
    pub state_dir: StateDir,
    pub conn: Db,
    pub chat: Chat,
    pub now: i64,
    pub sessions: MockSessions,
    pub programs: MockPrograms,
    pub claude: MockProvider,
    pub notifier: MockNotifier,
}

impl World {
    pub fn new(name: &str) -> World {
        let folder = fresh_dir(&format!("prw-newticket-{name}"));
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
            now: NOW,
            sessions: MockSessions::new(),
            programs: MockPrograms::new(),
            claude: MockProvider::new(),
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
            now: self.now,
            board,
        }
        .run(Ok(said), "")
    }

    pub fn say(&mut self, board: &dyn TicketBoard, word: DraftWord) -> Result<String, Failure> {
        let chat = self.chat.id.clone();
        self.say_in(&chat, board, word)
    }

    pub fn set(&mut self, board: &dyn TicketBoard, pairs: &[&str]) -> Result<String, Failure> {
        self.say(board, DraftWord::Set(pairs))
    }

    pub fn show(&mut self, board: &dyn TicketBoard) -> String {
        self.say(board, DraftWord::Show(Ok(()))).unwrap()
    }

    pub fn titled(&mut self, board: &dyn TicketBoard) {
        self.set(
            board,
            &[
                "type=Sub-task",
                "project=PRJ",
                "parent=PRJ-2121",
                "like=PRJ-2121",
                "summary=A task",
            ],
        )
        .unwrap();
        self.show(board);
    }

    pub fn api(&mut self) -> NewTicketApi<'_> {
        NewTicketApi::new(
            &self.state_dir,
            &self.sessions,
            &self.programs,
            &self.claude,
            &self.notifier,
            &mut self.conn,
            self.now,
        )
    }

    pub fn press(&mut self, board: &dyn TicketBoard) -> Value {
        let request = json!({"chat": self.chat.id});
        self.api().make(&request, board).1
    }

    pub fn read(&mut self) -> Value {
        let request = json!({"chat": self.chat.id});
        self.api().read(&request).1
    }

    pub fn damage_draft(&mut self, chat: &str) {
        self.conn
            .write(|tx| {
                tx.exec(
                    "INSERT INTO drafts (chat, data) VALUES (?1, '{broken') \
                     ON CONFLICT(chat) DO UPDATE SET data = excluded.data",
                    [chat],
                )
            })
            .unwrap();
    }

    pub fn chats_with_a_draft(&self) -> Vec<String> {
        self.conn
            .rx()
            .query_map("SELECT chat FROM drafts ORDER BY chat", [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    pub fn draft(&mut self) -> Option<Value> {
        Draft::new(&mut self.conn, &self.chat.id).load()
    }

    pub fn changing(
        &self,
        change: impl Fn(&mut Value) + Send + 'static,
    ) -> impl Fn() + Send + 'static {
        let (db, chat) = (self.state_dir.db(), self.chat.id.clone());
        move || {
            let mut conn = store::open(&db).unwrap();
            Draft::new(&mut conn, &chat).update(&change).unwrap();
        }
    }

    pub fn setting(&self, pairs: &'static [&'static str]) -> impl Fn() + Send + 'static {
        self.changing(move |one| {
            let pairs: Result<Vec<_>, _> = pairs.iter().map(|pair| Draft::parse(pair)).collect();
            Draft::set_fields(one, &pairs.unwrap()).unwrap();
        })
    }

    pub fn pressing(&mut self, pid: u32, at: i64) {
        Draft::new(&mut self.conn, &self.chat.id)
            .update(|one| one["pressing"] = json!({"pid": pid, "at": at}))
            .unwrap();
    }

    pub fn hearing(&mut self) -> Heard {
        self.conn
            .write(|tx| tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, now)
                 VALUES ('chat-1', 'chat', '', '', 'chat', 'chat-1', '', ?1, 'idle', '', ?1, '')",
                [NOW],
            ))
            .unwrap();
        Chat::set(&mut self.conn, &self.chat.id, Some("chat-1"), "started", "").unwrap();
        self.chat = Chat::get(&self.conn, &self.chat.id).unwrap();
        let heard = Heard::default();
        let kept = Arc::clone(&heard);
        self.sessions.expect_send().returning(move |_, line| {
            kept.lock().unwrap().push(line.to_string());
            Ok(())
        });
        heard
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

pub(crate) fn edit(key: &str) -> DraftWord<'_> {
    DraftWord::Edit { key, shape: Ok(()) }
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
            "summary": "Add the gift flag to orders", "labels": ["team-alpha"],
            "updated": "2026-11-01T10:00:00.000+0000", "assignee": {"accountId": "me-id"},
            "description": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
                "content": [{"type": "text", "text": "The old words."}]}]}}}),
        "/rest/api/3/issue/PRJ-2122" => json!({"key": "PRJ-2122", "fields": {
            "summary": "Another story", "labels": [],
            "updated": "2026-11-01T10:00:00.000+0000", "assignee": {"accountId": "someone-else"}}}),
        "/rest/api/3/issue/createmeta/PRJ/issuetypes" => json!({"issueTypes": [
            {"id": "10001", "name": "Task", "subtask": false},
            {"id": "10002", "name": "Sub-task", "subtask": true}]}),
        "/rest/api/3/issue/createmeta/PRJ/issuetypes/10001"
        | "/rest/api/3/issue/createmeta/OPS/issuetypes/20002" => {
            json!({"fields": [labels, assignee, team]})
        }
        "/rest/api/3/issue/createmeta/PRJ/issuetypes/10002" => {
            json!({"fields": [labels, assignee]})
        }
        "/rest/api/3/issue/createmeta/OPS/issuetypes" => json!({"issueTypes": [
            {"id": "20002", "name": "Sub-task", "subtask": true}]}),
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

pub(crate) fn screen_ticket(key: &TicketKey) -> Result<Ticket, Fail> {
    let raw = read(&format!("/rest/api/3/issue/{key}"))?;
    Ticket::from_rest(raw, None, &[], true)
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

pub(crate) fn unasked_board() -> MockTicketBoard {
    MockTicketBoard::new()
}

pub(crate) fn screen_board() -> MockTicketBoard {
    screen_board_reading(screen_ticket)
}

pub(crate) fn screen_board_reading(
    read: impl Fn(&TicketKey) -> Result<Ticket, Fail> + Send + 'static,
) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| SITE.to_string());
    board.expect_check_login().returning(|| Ok(()));
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            display_name: "Me".into(),
            ..Person::default()
        })
    });
    board
        .expect_find_people()
        .returning(|query| Ok(found_people(query)));
    board
        .expect_read_ticket()
        .returning(move |key, _| read(key));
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

pub(crate) fn creating(answer: Result<TicketKey, Fail>) -> (MockTicketBoard, Sent) {
    let mut board = screen_board();
    let sent = Sent::default();
    let kept = Arc::clone(&sent);
    board
        .expect_create_ticket()
        .times(1)
        .return_once(move |fields| {
            kept.lock().unwrap().push(Value::clone(fields));
            answer
        });
    (board, sent)
}

pub(crate) fn refused(line: &str) -> Result<TicketKey, Fail> {
    Err(Fail::Failed {
        status: Some(400),
        line: line.to_string(),
    })
}

pub(crate) fn made() -> TicketKey {
    "PRJ-2300".parse().unwrap()
}

pub(crate) fn fields(sent: &Sent) -> Value {
    sent.lock().unwrap()[0].clone()
}

pub(crate) fn lost() -> Fail {
    Fail::Network {
        reach: prw_core::reach::Reach::Lost,
        line: format!("no answer from {SITE}: operation timed out"),
    }
}

pub(crate) fn yours_already(key: &str, summary: &str) -> Ticket {
    yours_made_at(key, summary, NOW)
}

pub(crate) fn yours_made_at(key: &str, summary: &str, at: i64) -> Ticket {
    Ticket::from_rest(
        json!({"key": key, "fields": {"summary": summary, "parent": {"key": "PRJ-2121"},
            "created": prw_types::clock::stamp(at)}}),
        None,
        &[],
        false,
    )
    .unwrap()
}

pub(crate) fn answering(answers: Vec<Result<TicketKey, Fail>>) -> MockTicketBoard {
    let mut board = screen_board();
    let answers = std::sync::Mutex::new(answers.into_iter());
    board
        .expect_create_ticket()
        .returning(move |_| answers.lock().unwrap().next().expect("one create too many"));
    board
}

pub(crate) fn parent() -> TicketKey {
    "PRJ-2121".parse().unwrap()
}
