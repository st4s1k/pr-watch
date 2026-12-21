use std::path::PathBuf;
use std::sync::Arc;

use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_sessions::lane::Direct;
use prw_store::claimed::Claims;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::*;
use crate::event::StepEvent;
use crate::say::OwnerLine;
use crate::ticketrun::TicketRun;
use crate::words::Words;
use prw_types::fresh_dir;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    prw_core::state::sound::<Question>().unwrap();
}

const KEY: &str = "PRJ-3001";
const SESSION: &str = "PRJ-3001-orders-build";

struct World {
    path: PathBuf,
    conn: Db,
    reg: Arc<Registry>,
}

impl World {
    fn at_build(name: &str) -> Self {
        let path = fresh_dir(&format!("prw-question-{name}"));
        let conn = store::open(&StateDir::new(&path).db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        let mut world = World {
            path,
            conn,
            reg: Arc::new(reg),
        };
        world.stepped("plan", "session:S");
        world.stepped("written", "session:S");
        world.stepped("build_it", "you");
        world
    }

    fn reply(&mut self, chat: &str) {
        let dir = StateDir::new(&self.path);
        let sessions = MockSessions::new();
        let programs = MockPrograms::new();
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let run = TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            sorting: &crate::runparts::RunParts::sorting(),
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        };
        Question::replied_in(&self.reg, &Direct::on(&mut self.conn), &run, chat, 200).unwrap();
    }

    fn stepped(&mut self, event: &str, by: &str) {
        door::Call {
            tbl: crate::flow::TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut self.conn, &self.reg, 100)
        .unwrap();
    }

    fn ask(&mut self) {
        Words {
            session: SESSION,
            key: KEY,
        }
        .ask(&self.reg, &mut self.conn, "Which flag?", &[], 100)
        .unwrap();
    }

    fn advance(&mut self, event: StepEvent, who: Who) {
        Ticket::of(&self.conn, KEY)
            .advance(&mut self.conn, &self.reg, event, "moved", who, 200)
            .unwrap();
    }

    fn state(&self) -> Option<Question> {
        Question::of(&self.conn, KEY).state()
    }

    fn reply_kept(&self) -> Option<String> {
        keep::Keep::on(&self.conn)
            .note_get(Question::REPLY, KEY)
            .unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn a_session_step_clears_its_question() {
    for (name, events) in [
        ("test", vec![StepEvent::Test]),
        ("pr", vec![StepEvent::Test, StepEvent::PrOpened]),
    ] {
        let mut world = World::at_build(name);
        world.ask();
        keep::Keep::on(&world.conn)
            .note_put(Question::REPLY, KEY, "a reply")
            .unwrap();
        for event in events {
            world.advance(event, Who::Session(SESSION));
        }
        assert_eq!(world.state(), Some(Question::Answered), "{name}");
        assert_eq!(world.reply_kept(), None, "{name}");
    }
}

#[test]
fn a_ticket_that_ends_clears_its_question() {
    let mut world = World::at_build("done");
    world.stepped("test", "session:S");
    world.stepped("pr_opened", "session:S");
    world.ask();
    world.advance(StepEvent::AllMerged, Who::Check);
    assert_eq!(world.state(), Some(Question::Answered));
}

#[test]
fn an_app_stop_keeps_the_question() {
    let mut world = World::at_build("stop");
    world.ask();
    world.advance(StepEvent::Stop, Who::You);
    assert!(Question::asked(&world.conn, KEY).is_some());
}

#[test]
fn a_stale_ask_reads_none_but_a_later_ask_reads_some() {
    let mut world = World::at_build("stale");
    world.ask();
    world.stepped("test", "session:S");
    world.stepped("pr_opened", "session:S");
    assert_eq!(world.state(), Some(Question::Asked));
    assert_eq!(Question::asked(&world.conn, KEY), None);
    world.ask();
    assert!(Question::asked(&world.conn, KEY).is_some());
    assert_eq!(OwnerLine::when(Some("pr")), "while its PR is open");
}

#[test]
fn a_reply_in_the_ticket_chat_clears_its_question() {
    let mut world = World::at_build("reply");
    world.ask();
    let chat = Chat::find_open(&world.conn, &json!({"key": KEY}))
        .unwrap()
        .unwrap();
    world.reply(&chat.id);
    assert_eq!(Question::asked(&world.conn, KEY), None);
}

#[test]
fn a_reply_in_the_story_chat_clears_its_subtask_question() {
    let mut world = World::at_build("story");
    Claims(&world.conn)
        .keep_read(Arc::new(
            json!({"rows": [{"key": KEY, "subtask": true, "parent": {"key": "PRJ-3000"}}]}),
        ))
        .unwrap();
    world.ask();
    let chat = Chat::find_open(&world.conn, &json!({"key": "PRJ-3000"}))
        .unwrap()
        .unwrap();
    world.reply(&chat.id);
    assert_eq!(Question::asked(&world.conn, KEY), None);
}

#[test]
fn a_reply_in_a_story_chat_clears_only_the_latest_open_question() {
    let mut world = World::at_build("two-subtasks");
    let parent = json!({"key": "PRJ-3000"});
    Claims(&world.conn)
        .keep_read(Arc::new(json!({"rows": [
            {"key": KEY, "subtask": true, "parent": parent},
            {"key": "PRJ-7199", "subtask": true, "parent": parent},
        ]})))
        .unwrap();
    world.ask();
    Words {
        session: SESSION,
        key: "PRJ-7199",
    }
    .ask(&world.reg, &mut world.conn, "Which table?", &[], 150)
    .unwrap();
    let chat = Chat::find_open(&world.conn, &parent).unwrap().unwrap();
    world.reply(&chat.id);
    assert_eq!(Question::asked(&world.conn, "PRJ-7199"), None);
    assert!(Question::asked(&world.conn, KEY).is_some());
}
