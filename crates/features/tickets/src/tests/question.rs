use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use prw_sessions::lane::Direct;
use prw_store::claimed::Claims;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::*;
use crate::check::{Check, RoundContext, RoundFetch};
use crate::event::StepEvent;
use crate::plan::Plan;
use crate::read::TicketsRead;
use crate::runparts::RunParts;
use crate::say::OwnerLine;
use crate::words::Words;
use prw_types::fresh_dir;

#[test]
fn every_state_has_links_with_a_sender_and_every_event_has_a_link() {
    assert!(matches!(prw_core::state::sound::<Question>(), Ok(())));
}

const KEY: &str = "PRJ-3001";
const SESSION: &str = "PRJ-3001-orders-build";
const ENDED_AT: i64 = 200;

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
        let parts = RunParts::new();
        let run = parts.run(&dir, None);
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

    fn ask_round(&mut self) {
        let one = crate::round::One {
            question: "Which flag?".into(),
            recommended: String::new(),
            why: String::new(),
        };
        let (text, questions) = crate::round::lines(&[one]).unwrap();
        Words {
            session: SESSION,
            key: KEY,
        }
        .ask(&self.reg, &mut self.conn, &text, &questions, 100)
        .unwrap();
    }

    fn advance(&mut self, event: StepEvent, who: Who) {
        Ticket::of(&self.conn, KEY)
            .advance(&mut self.conn, &self.reg, event, "moved", who, 200)
            .unwrap();
    }

    fn check(&mut self, mine: bool, category: &str) {
        let state_dir = StateDir::new(&self.path);
        let parts = crate::runparts::RunParts::new();
        let run = parts.run(&state_dir, None);
        crate::flow::Flow {
            run: &run,
            reg: &self.reg,
            now: ENDED_AT,
        }
        .follow(
            &mut self.conn,
            &json!({"rows": [{"key": KEY, "title": "t", "mine": mine, "components": [],
                "status": category, "category": category}]}),
        );
    }

    fn whole_check(&mut self, mine: bool) {
        let state_dir = StateDir::new(&self.path);
        let mut parts = RunParts::with_sessions(|sessions| {
            sessions.expect_list().returning(Vec::new);
        });
        parts
            .programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        let mut board = crate::check::tests::mock_board();
        board.expect_comments().returning(|_| Ok(Vec::new()));
        board.expect_subtasks_of().returning(|_| Ok(Vec::new()));
        board
            .expect_descriptions()
            .returning(|_| Ok(HashMap::new()));
        let read = json!({"rows": [{"key": KEY, "title": "t", "mine": mine, "components": [],
            "status": "In Progress", "category": crate::read::PROGRESS}]});
        let step = Check {
            run: &parts.run(&state_dir, None),
            now: ENDED_AT,
        }
        .run_with(
            &self.reg,
            &mut self.conn,
            &board,
            RoundContext {
                prefetched: RoundFetch::Done {
                    statuses: None,
                    result: Ok(TicketsRead::New(read)),
                    seconds: 0.0,
                },
                branches: None,
                pictures: None,
                main_shas: None,
            },
        );
        assert_eq!(step.state, "done", "{}", step.summary);
    }

    fn prune_a_week_later(&mut self) {
        let past_a_week = ENDED_AT + 8 * clock::DAY;
        door::Kept::prune(&mut self.conn, &self.reg, past_a_week, 7).unwrap();
    }

    fn question_moves(&self) -> Vec<(String, String)> {
        door::MoveRow::of_key(&self.conn, Question::TABLE, KEY)
            .unwrap()
            .into_iter()
            .map(|one| (one.event, one.by))
            .collect()
    }

    fn close_its_pr(&mut self) {
        let picture = prw_pr::picture::Picture {
            mine: true,
            ticket: KEY.parse().ok(),
            closed: true,
            ..prw_pr::picture::Picture::default()
        };
        keep::Keep::on(&self.conn)
            .put_picture(
                prw_pr::engine::PR,
                "orders#12",
                150,
                &serde_json::to_string(&picture).unwrap(),
            )
            .unwrap();
    }

    fn end(&mut self, end: &str) {
        match end {
            "done" => self.check(true, crate::read::DONE),
            "over" => {
                self.close_its_pr();
                self.check(true, crate::read::PROGRESS);
            }
            "not_yours" => {
                let asked = Question::asked(&self.conn, KEY);
                self.check(false, crate::read::PROGRESS);
                assert_eq!(
                    Question::asked(&self.conn, KEY),
                    asked,
                    "one read moves nothing, so its question stays as it was"
                );
                self.check(false, crate::read::PROGRESS);
            }
            other => panic!("no way to end at {other}"),
        }
        assert_eq!(Ticket::of(&self.conn, KEY).kept_state(), Some(end));
    }

    fn chat(&self) -> String {
        Chat::find_open(&self.conn, &json!({"key": KEY}))
            .unwrap()
            .unwrap()
            .id
    }

    fn ask_shown_open(&self) -> Value {
        Chat::newest(&self.conn, &self.chat(), "ask").unwrap()["fields"]["round"]["open"].clone()
    }

    fn say_line(&self) -> Value {
        let state_dir = StateDir::new(&self.path);
        OwnerLine {
            state_dir: &state_dir,
            key: KEY,
            plan: &Plan::of(&state_dir, KEY),
            prs: &TicketPrs::read(&self.conn),
        }
        .of(&self.conn, None, None)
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

fn ends_at_and_clears(end: &str) {
    let mut world = World::at_build(end);
    world.stepped("test", "session:S");
    world.stepped("pr_opened", "session:S");
    if end == "done" {
        world.close_its_pr();
    }
    world.ask_round();
    keep::Keep::on(&world.conn)
        .note_put(Question::REPLY, KEY, "a reply")
        .unwrap();
    assert_eq!(world.ask_shown_open(), true);

    world.end(end);

    assert_eq!(world.state(), Some(Question::Answered));
    let answer = door::MoveRow::last(&world.conn, Question::TABLE, KEY)
        .unwrap()
        .unwrap();
    assert_eq!(answer.by, "app");
    assert_eq!(world.reply_kept(), None);
    assert_eq!(world.ask_shown_open(), false);
}

#[test]
fn a_ticket_that_ends_clears_its_question() {
    ends_at_and_clears("done");
}

#[test]
fn a_ticket_whose_pr_closed_unmerged_clears_its_question() {
    ends_at_and_clears("over");
}

#[test]
fn a_reassigned_ticket_clears_its_question() {
    ends_at_and_clears("not_yours");
}

#[test]
fn a_question_does_not_come_back_once_the_ended_step_is_cleaned_up() {
    let mut world = World::at_build("cleaned-up");
    world.ask();
    world.end("done");

    world.prune_a_week_later();

    assert_eq!(Ticket::of(&world.conn, KEY).kept_state(), None);
    assert_eq!(Question::asked(&world.conn, KEY), None);
}

fn shows_and_takes_an_answer_after(end: &str) {
    let mut world = World::at_build(&format!("asked-after-{end}"));
    world.stepped("test", "session:S");
    world.stepped("pr_opened", "session:S");
    if end == "done" {
        world.close_its_pr();
    }
    world.end(end);

    world.ask_round();

    let asked = Question::asked(&world.conn, KEY).expect("the question shows");
    assert!(asked.contains("Which flag?"), "{asked}");
    assert_eq!(world.ask_shown_open(), true);
    assert_eq!(
        world.say_line(),
        json!({"say": "answer its question after its end.", "owner": "You:", "tone": "you"})
    );

    let chat = world.chat();
    world.reply(&chat);
    assert_eq!(world.state(), Some(Question::Answered));
}

#[test]
fn a_question_asked_after_the_ticket_is_done_shows_and_takes_an_answer() {
    shows_and_takes_an_answer_after("done");
}

#[test]
fn a_question_asked_after_the_ticket_is_over_shows_and_takes_an_answer() {
    shows_and_takes_an_answer_after("over");
}

#[test]
fn a_question_asked_after_the_ticket_is_not_yours_shows_and_takes_an_answer() {
    shows_and_takes_an_answer_after("not_yours");
}

fn left_open_by_an_older_version(end: &str) -> World {
    let mut world = World::at_build(&format!("left-asked-{end}"));
    world.ask_round();
    keep::Keep::on(&world.conn)
        .note_put(Question::REPLY, KEY, "a reply")
        .unwrap();
    let to_the_end: &[&str] = match end {
        "done" => &["pr_opened", "merged", "delivered", "in_jira"],
        "over" => &["pr_opened", "pr_closed"],
        "not_yours" => &["reassigned"],
        other => panic!("no way to end at {other}"),
    };
    for event in to_the_end {
        world.stepped(event, "check");
    }
    assert_eq!(Ticket::of(&world.conn, KEY).kept_state(), Some(end));
    assert_eq!(world.state(), Some(Question::Asked));
    assert_eq!(Question::asked(&world.conn, KEY), None);
    world
}

fn is_closed_by_the_next_check(end: &str) {
    let mut world = left_open_by_an_older_version(end);
    let mine = end != "not_yours";

    world.whole_check(mine);
    assert_eq!(world.state(), Some(Question::Answered));
    assert_eq!(world.reply_kept(), None);
    assert_eq!(world.ask_shown_open(), false);
    let closed = world.question_moves();
    assert_eq!(closed.last(), Some(&("answer".into(), "app".into())));

    world.whole_check(mine);
    assert_eq!(world.question_moves(), closed);
}

#[test]
fn a_question_an_older_version_left_open_at_the_end_stays_hidden() {
    let mut world = left_open_by_an_older_version("done");

    world.whole_check(true);
    world.prune_a_week_later();

    assert_eq!(Ticket::of(&world.conn, KEY).kept_state(), None);
    assert_eq!(Question::asked(&world.conn, KEY), None);
}

#[test]
fn a_check_closes_the_question_an_older_version_left_on_a_done_ticket() {
    is_closed_by_the_next_check("done");
}

#[test]
fn a_check_closes_the_question_an_older_version_left_on_a_ticket_that_is_over() {
    is_closed_by_the_next_check("over");
}

#[test]
fn a_check_closes_the_question_an_older_version_left_on_a_ticket_not_yours() {
    is_closed_by_the_next_check("not_yours");
}

#[test]
fn a_question_left_open_at_the_end_stays_hidden_when_its_ticket_is_yours_again() {
    let mut world = left_open_by_an_older_version("not_yours");

    world.whole_check(true);

    assert_eq!(Ticket::of(&world.conn, KEY).kept_state(), Some("plan"));
    assert_eq!(Question::asked(&world.conn, KEY), None);
}

#[test]
fn a_check_leaves_a_question_its_session_went_past_on_a_ticket_that_runs() {
    let mut world = World::at_build("went-past");
    world.ask();
    world.stepped("test", "session:S");
    let before = world.question_moves();
    assert_eq!(Question::asked(&world.conn, KEY), None);

    world.whole_check(true);

    assert_eq!(world.state(), Some(Question::Asked));
    assert_eq!(world.question_moves(), before);
}

#[test]
fn a_question_asked_after_the_end_stays_open_through_the_next_check_and_the_cleanup() {
    let mut world = World::at_build("stays-open");
    world.end("done");
    world.ask();

    world.whole_check(true);
    assert!(Question::asked(&world.conn, KEY).is_some());

    world.prune_a_week_later();
    assert_eq!(Ticket::of(&world.conn, KEY).kept_state(), None);
    assert!(Question::asked(&world.conn, KEY).is_some());
}

#[test]
fn a_ticket_that_ends_with_no_open_question_writes_no_question_change() {
    let mut never_asked = World::at_build("never-asked");
    never_asked.end("done");
    assert_eq!(never_asked.state(), None);

    let mut answered = World::at_build("answered-before");
    answered.ask();
    Question::answered(&answered.reg, &mut answered.conn, KEY, 150).unwrap();
    let last = |world: &World| {
        door::MoveRow::last(&world.conn, Question::TABLE, KEY)
            .unwrap()
            .map(|one| one.id)
    };
    let before = last(&answered);
    answered.end("done");
    assert_eq!(last(&answered), before);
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
