use super::*;
use prw_pr::engine::QUESTIONS;
use prw_store::testhelp::TestDb;
use prw_types::fresh_dir;
use std::sync::Arc;

#[test]
fn every_step_word_is_an_event_the_step_table_has() {
    let table = crate::step::table();
    for (word, event, target) in STEPS {
        assert!(
            table
                .rows
                .iter()
                .any(|row| row.event == event.as_str() && row.to == target),
            "{word}"
        );
    }
}

fn asked(given: &[(&str, Option<&str>)], note: bool) -> (Result<String, Error>, Vec<Value>) {
    let dir = fresh_dir(&format!(
        "prw-words-note-{}",
        given.len() + usize::from(note)
    ));
    let file = dir.join("q.json");
    std::fs::write(&file, r#"{"title": "Two columns are there already"}"#).unwrap();
    let file = file.to_string_lossy().into_owned();
    let mut conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
    let mut all: Vec<(&str, Option<&str>)> =
        vec![("--for", Some("architect")), ("--file", Some(&file))];
    all.extend_from_slice(given);
    let said = Words {
        session: "PRJ-2-orders-build",
        key: "PRJ-2",
    }
    .question(&mut conn, &all, note, 0);
    let listed = crate::Others::questions(&conn, &["PRJ-2"]);
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
    (said, listed)
}

#[test]
fn a_note_blocks_nothing_and_is_listed_as_a_note() {
    let (said, listed) = asked(&[("--note", None)], true);
    assert_eq!(
        said.unwrap(),
        "PRJ-2: note q1 for architect kept; it blocks nothing: go on with your pick"
    );
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["kind"], "note");
    assert_eq!(listed[0]["blocks"], "");
}

#[test]
fn a_note_flag_that_took_a_value_is_refused() {
    let (said, listed) = asked(&[("--note", Some("x"))], true);
    assert!(matches!(said, Err(Error::Usage(line)) if line.contains("--note goes last")));
    assert_eq!(listed, [] as [Value; 0]);
    let (said, listed) = asked(&[("--note", None), ("--blocks", Some("the build"))], true);
    assert!(matches!(said, Err(Error::Usage(_))));
    assert_eq!(listed, [] as [Value; 0]);
}

#[test]
fn blocks_none_stays_as_it_was() {
    let (said, listed) = asked(&[("--blocks", Some("none"))], false);
    assert_eq!(
        said.unwrap(),
        "PRJ-2: question q1 for architect kept; it blocks nothing: go on with the rest"
    );
    assert_eq!(listed[0]["kind"], "built");
}

fn stepped(
    state_dir: &prw_types::statedir::StateDir,
    reg: &Registry,
    conn: &mut Db,
    words: &Words<'_>,
    word: &str,
    now: i64,
) -> Result<String, Error> {
    let parts = crate::runparts::RunParts::new();
    let run = parts.run(state_dir, None);
    let said = StepSaid { word, words: None };
    words.step(reg, conn, &run, said, Err(SignedOut::NothingSaved), now)
}

fn planned(name: &str, plan: &str) -> (String, Option<String>, Option<String>) {
    let dir = std::env::temp_dir().join(format!("prw-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    let work = state_dir.ticket_work(&"ABC-12".parse().unwrap());
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("plan.md"), plan).unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    let words = Words {
        session: "ABC-12-plan",
        key: "ABC-12",
    };
    stepped(&state_dir, &reg, &mut conn, &words, "plan", 1_000_000).unwrap();
    let said = stepped(&state_dir, &reg, &mut conn, &words, "planned", 1_000_060).unwrap();
    let step = Ticket::of(&conn, "ABC-12").kept_state().map(String::from);
    let task = Claims::own_task(&conn, "ABC-12");
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
    (said, step, task)
}

#[test]
fn planned_on_a_no_code_plan_goes_to_local_and_claims_nothing() {
    let yours = "## Steps\n\n- You: Sign the form\n";
    let (said, step, own) = planned("no-code", yours);
    assert_eq!(
        said,
        "ABC-12: step planned; its plan has no step for an agent, so a Local work session does it next"
    );
    assert_eq!(step.as_deref(), Some("local"));
    assert_eq!(own, None);
    let code = "## Steps\n\n- Agent: Build it\n- You: Sign the form\n";
    let (said, step, _) = planned("code", code);
    assert_eq!(said, "ABC-12: step planned");
    assert_eq!(step.as_deref(), Some("plan_ready"));
}

#[test]
fn step_pr_at_pr_after_the_checks_move_is_no_error() {
    let dir = fresh_dir("prw-words-pr");
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());
    for event in ["plan", "written", "build_it", "test", "pr_opened"] {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "API-8170",
            event,
            by: if event == "build_it" {
                "you"
            } else {
                "session:S-build"
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let words = Words {
        session: "",
        key: "API-8170",
    };
    assert_eq!(
        stepped(&state_dir, &reg, &mut conn, &words, "pr", 1_000_000).unwrap(),
        "API-8170: step pr"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pr_staged_at_pr_after_the_checks_move_says_the_pr_is_open() {
    let dir = fresh_dir("prw-words-staged");
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());
    for event in ["plan", "written", "build_it", "test", "pr_opened"] {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "API-8170",
            event,
            by: if event == "build_it" {
                "you"
            } else {
                "session:S-build"
            },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_000)
        .unwrap();
    }
    let picture = prw_pr::picture::Picture {
        mine: true,
        ticket: "API-8170".parse().ok(),
        ..prw_pr::picture::Picture::default()
    };
    prw_store::keep::Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "ops#287",
            1_000_000,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    let said = crate::firstpr::FirstPr {
        title: "",
        message_file: "",
        body_file: "",
        git: None,
        branches: None,
    }
    .open(&state_dir, &reg, &mut conn, "API-8170", "", 1_000_000)
    .unwrap();
    assert_eq!(said, "API-8170: ops#287 is open, no second PR");
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

const OVER_FROM: i64 = 1_000_000;
const REOPENED_AT: i64 = OVER_FROM + 900;

fn put_pr(conn: &mut Db, number: u32, merged_at: i64) {
    let key = format!("orders#{number}");
    let picture = prw_pr::picture::Picture {
        mine: true,
        ticket: "PRJ-1".parse().ok(),
        merged: true,
        closed: true,
        ..prw_pr::picture::Picture::default()
    };
    prw_store::keep::Keep::on(conn)
        .put_picture(
            prw_pr::engine::PR,
            &key,
            merged_at,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
            prw_store::store::params![prw_pr::engine::PR, key, merged_at],
        )
    })
    .unwrap();
}

fn done_asked_in_over(
    name: &str,
    reopened: bool,
    merged_after_reopen: bool,
) -> Result<String, Error> {
    let dir = fresh_dir(&format!("prw-words-over-{name}"));
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());
    let first = ["read", "plan", "written", "build_it", "test", "pr_opened"];
    let merged_round: &[&str] = if reopened {
        &["merged", "delivered", "in_jira"]
    } else {
        &["merged", "late"]
    };
    let second: &[&str] = if reopened {
        &["written", "build_it", "test", "pr_opened", "pr_closed"]
    } else {
        &[]
    };
    let mut at = OVER_FROM;
    for event in first
        .iter()
        .chain(merged_round)
        .copied()
        .chain(std::iter::once("reopened").filter(|_| reopened))
        .chain(second.iter().copied())
    {
        if event == "reopened" {
            at = REOPENED_AT;
        }
        let by = match event {
            "read" | "build_it" => "you",
            "merged" | "in_jira" | "reopened" | "pr_closed" | "late" => "check",
            _ => "session:PRJ-1-orders-build",
        };
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "PRJ-1",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, at)
        .unwrap();
        at += 10;
    }
    put_pr(&mut conn, 167, OVER_FROM + 200);
    if merged_after_reopen {
        put_pr(&mut conn, 168, REOPENED_AT + 500);
    }
    let said = stepped(
        &state_dir,
        &reg,
        &mut conn,
        &Words {
            session: "PRJ-1-orders-build",
            key: "PRJ-1",
        },
        "done",
        REOPENED_AT + 2_000,
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
    said
}

#[test]
fn done_on_a_reopened_ticket_in_over_is_refused_when_only_the_first_round_merged() {
    let said = done_asked_in_over("old-only", true, false);
    assert!(
        matches!(&said, Err(Error::Refused(line)) if line == "PRJ-1 is in over: no PR of it merged, so done does not apply"),
        "{said:?}"
    );
}

#[test]
fn done_on_a_reopened_ticket_in_over_moves_it_when_a_pr_merged_this_round() {
    assert_eq!(
        done_asked_in_over("new-merged", true, true).unwrap(),
        "PRJ-1: step done"
    );
}

#[test]
fn done_on_a_ticket_never_reopened_in_over_moves_it_with_its_merged_pr() {
    assert_eq!(
        done_asked_in_over("never", false, false).unwrap(),
        "PRJ-1: step done"
    );
}

struct Ending {
    state_dir: prw_types::statedir::StateDir,
    reg: Registry,
    conn: Db,
}

impl Ending {
    fn at(name: &str) -> Ending {
        let dir = fresh_dir(&format!("prw-words-end-{name}"));
        let state_dir = prw_types::statedir::StateDir::new(dir);
        let conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(prw_core::state::table_of::<crate::step::Step>());
        let mut world = Ending {
            state_dir,
            reg,
            conn,
        };
        for (event, by) in [
            ("plan", "session:S-build"),
            ("written", "session:S-build"),
            ("build_it", "you"),
            ("test", "session:S-build"),
            ("pr_opened", "session:S-build"),
            ("merged", "check"),
        ] {
            world.send(event, by);
        }
        assert_eq!(world.state(), "finishing");
        world.read(&[]);
        world
    }

    fn send(&mut self, event: &str, by: &str) {
        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "ABC-12",
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut self.conn, &self.reg, 1_000_000)
        .unwrap();
    }

    fn read(&mut self, more: &[Value]) {
        let mut rows = vec![
            json!({"key": "ABC-12", "title": "Adds the price", "status": "In Progress",
            "category": "indeterminate", "subtask": false, "mine": true, "updated": "t1"}),
        ];
        rows.extend(more.iter().cloned());
        crate::read::Read::keep(
            &mut self.conn,
            Arc::new(
                json!({"site": "https://j.test", "meId": "me-id", "family": [], "rows": rows,
                "at": "2026-11-16T09:00:00Z"}),
            ),
        );
    }

    fn state(&self) -> String {
        Ticket::of(&self.conn, "ABC-12")
            .kept_state()
            .unwrap_or_default()
            .to_string()
    }

    fn file(&self, text: &str) -> String {
        let file = self.state_dir.join("qa.md");
        std::fs::write(&file, text).unwrap();
        file.to_string_lossy().into_owned()
    }

    fn kept(&self) -> bool {
        !prw_jira::Words::read(&self.conn, &"ABC-12".parse().unwrap())
            .unwrap()
            .is_empty()
    }

    fn done(
        &mut self,
        board: &prw_core::ticketboard::MockTicketBoard,
        words: Option<&str>,
    ) -> Result<String, Error> {
        self.done_with(Ok(board), words)
    }

    fn done_with(
        &mut self,
        jira: Result<&dyn TicketBoard, SignedOut>,
        words: Option<&str>,
    ) -> Result<String, Error> {
        let parts = crate::runparts::RunParts::new();
        let run = parts.run(&self.state_dir, jira.as_ref().ok().copied());
        let said = StepSaid {
            word: "done",
            words,
        };
        Words {
            session: "",
            key: "ABC-12",
        }
        .step(&self.reg, &mut self.conn, &run, said, jira, 1_000_000)
    }
}

impl Drop for Ending {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.state_dir.join(""));
    }
}

fn noted(note: &str, writes: usize) -> prw_core::ticketboard::MockTicketBoard {
    use prw_core::jira::ticket::{Comment, Person};
    let mut board = prw_core::ticketboard::MockTicketBoard::new();
    board.expect_site().return_const("https://j.test");
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
    let body = prw_core::jira::adf::to_adf(&format!("#### Status\n\n#### For QA\n{note}"));
    board.expect_comments().returning(move |_| {
        Ok(vec![Comment {
            id: "5".into(),
            author: Person {
                account_id: "me-id".parse().ok(),
                ..Person::default()
            },
            body: body.clone(),
            ..Comment::default()
        }])
    });
    board
        .expect_edit_comment()
        .times(writes)
        .returning(|_, _, _| Ok(Comment::default()));
    board
}

#[test]
fn step_done_with_words_says_why_jira_cannot_take_them() {
    let mut world = Ending::at("no-jira");
    let file = world.file("Yes: open the cart.");
    let mut said = |out| {
        let refused = world.done_with(Err(out), Some(&file)).unwrap_err();
        refused.to_string()
    };

    let unread = said(SignedOut::Unread(prw_core::jira::Fail::Failed {
        status: None,
        line: "the keychain did not give the Jira login: it is locked".into(),
    }));
    let nothing_saved = said(SignedOut::NothingSaved);

    assert_eq!(
        unread,
        "ABC-12: the keychain did not give the Jira login: it is locked, so the words cannot go up now: say it again in a minute"
    );
    assert_eq!(
        nothing_saved,
        "ABC-12: PR Watch is not signed in to Jira, so the words cannot go up: say `--words none`"
    );
    assert_eq!(world.state(), "finishing", "the step can be said again");
}

#[test]
fn step_done_at_the_last_merge_without_words_is_refused_and_names_the_flag() {
    let mut world = Ending::at("missing");
    let refused = world.done(&noted("No: not yet", 0), None).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("step ABC-12 done --words <file>"),
        "{refused}"
    );
    assert_eq!(world.state(), "finishing");
    world
        .done(&noted("Yes: open the cart.", 0), None)
        .expect("the note is written already");
    assert_eq!(world.state(), "moving_jira");
}

#[test]
fn step_done_with_words_puts_for_qa_up_and_moves() {
    let mut world = Ending::at("given");
    let file = world.file("Yes: open the cart.");
    let said = world.done(&noted("No: not yet", 1), Some(&file)).unwrap();
    assert_eq!(
        said,
        "ABC-12: step done\nstatus comment: https://j.test/browse/ABC-12?focusedCommentId=5"
    );
    assert_eq!(world.state(), "moving_jira");
    assert!(!world.kept());
    assert!(prw_jira::Words::qa_settled(&world.conn, &"ABC-12".parse().unwrap()).unwrap());
}

#[test]
fn step_done_with_none_writes_nothing() {
    let mut world = Ending::at("none");
    assert_eq!(
        world.done(&noted("No: not yet", 0), Some("none")).unwrap(),
        "ABC-12: step done"
    );
    assert_eq!(world.state(), "moving_jira");
    assert!(!world.kept());
    assert!(prw_jira::Words::qa_settled(&world.conn, &"ABC-12".parse().unwrap()).unwrap());

    let mut early = Ending::at("none-early");
    early.read(&[
        json!({"key": "ABC-13", "title": "Adds the tax", "status": "In Progress",
            "category": "indeterminate", "subtask": true, "mine": true, "updated": "t1",
            "parent": {"key": "ABC-12"}}),
    ]);
    assert_eq!(
        early.done(&noted("No: not yet", 0), Some("none")).unwrap(),
        "ABC-12: step done"
    );
    assert!(!prw_jira::Words::qa_settled(&early.conn, &"ABC-12".parse().unwrap()).unwrap());
}

#[test]
fn with_finish_in_jira_off_step_done_asks_no_words_and_writes_none() {
    let mut world = Ending::at("off");
    std::fs::write(
        world.state_dir.config(),
        json!({"tickets": {"finish_in_jira": false}}).to_string(),
    )
    .unwrap();
    let file = world.file("Yes: open the cart.");
    let board = prw_core::ticketboard::MockTicketBoard::new();
    let said = world.done(&board, Some(&file)).unwrap();
    assert!(said.contains("were not written"), "{said}");
    assert_eq!(world.state(), "moving_jira");
    assert!(!world.kept());
}

#[test]
fn words_with_another_step_or_before_the_last_merge_are_refused() {
    let mut world = Ending::at("early");
    let file = world.file("Yes: open the cart.");
    world.read(&[
        json!({"key": "ABC-13", "title": "Adds the tax", "status": "In Progress",
            "category": "indeterminate", "subtask": true, "mine": true, "updated": "t1",
            "parent": {"key": "ABC-12"}}),
    ]);
    let board = prw_core::ticketboard::MockTicketBoard::new();
    let refused = world.done(&board, Some(&file)).unwrap_err();
    assert!(refused.to_string().contains("not yours"), "{refused}");
    assert_eq!(world.state(), "finishing");
    let refused = Words {
        session: "",
        key: "ABC-12",
    }
    .step(
        &world.reg,
        &mut world.conn,
        &crate::runparts::RunParts::new().run(&world.state_dir, None),
        StepSaid {
            word: "test",
            words: Some(&file),
        },
        Err(SignedOut::NothingSaved),
        1_000_000,
    )
    .unwrap_err();
    assert!(refused.to_string().contains("goes with"), "{refused}");
}

#[test]
fn step_done_asks_for_qa_and_accepts_words_at_moving_jira_your_call_done_and_merged_over() {
    for (name, events, merged) in [
        ("moving-jira", vec![("delivered", "session:S-build")], false),
        (
            "your-call",
            vec![("delivered", "session:S-build"), ("no_way", "check")],
            false,
        ),
        (
            "done",
            vec![("delivered", "session:S-build"), ("in_jira", "check")],
            false,
        ),
        ("over", vec![("late", "check")], true),
    ] {
        let mut world = Ending::at(name);
        if merged {
            prw_store::keep::Keep::on(&world.conn)
                .note_put(prw_pr::pictures::MERGED_NOTE, "ABC-12", "shop#7")
                .unwrap();
        }
        for (event, by) in events {
            world.send(event, by);
        }
        let refused = world.done(&noted("No: not yet", 0), None).unwrap_err();
        assert!(
            refused
                .to_string()
                .contains("step ABC-12 done --words <file>"),
            "{name}: {refused}"
        );
        let file = world.file("Yes: open the cart.");
        let said = world
            .done(&noted("No: not yet", 1), Some(&file))
            .unwrap_or_else(|why| panic!("{name}: {why}"));
        assert!(
            said.contains("status comment: https://j.test/browse/ABC-12?focusedCommentId=5"),
            "{name}: {said}"
        );
        assert!(!world.kept(), "{name}");
    }

    let mut world = Ending::at("your-call-written");
    world.send("delivered", "session:S-build");
    world.send("no_way", "check");
    assert_eq!(
        world.done(&noted("Yes: open the cart.", 0), None).unwrap(),
        "ABC-12: step done"
    );
}

#[test]
fn step_done_at_unmerged_over_still_refuses_as_unmerged_not_missing_words() {
    let mut world = Ending::at("over-unmerged");
    world.send("late", "check");
    let refused = world.done(&noted("No: not yet", 0), None).unwrap_err();
    assert!(
        refused.to_string().contains("no PR of it merged"),
        "{refused}"
    );
}

struct Asking {
    dir: std::path::PathBuf,
    conn: Db,
}

impl Asking {
    const KEY: &'static str = "PRJ-2";

    fn new(name: &str) -> Self {
        let dir = fresh_dir(name);
        std::fs::write(dir.join("q.json"), r#"{"title": "Which flag?"}"#).unwrap();
        let conn = prw_store::store::open(&dir.join("pr-watch.db")).unwrap();
        Self { dir, conn }
    }

    fn words() -> Words<'static> {
        Words {
            session: "PRJ-2-orders-build",
            key: Self::KEY,
        }
    }

    fn question(&mut self) -> Result<String, Error> {
        let file = self.dir.join("q.json").to_string_lossy().into_owned();
        let flags = [
            ("--for", Some("architect")),
            ("--file", Some(file.as_str())),
            ("--blocks", Some("the build")),
        ];
        Self::words().question(&mut self.conn, &flags, false, 0)
    }

    fn keep(&self, text: &str) {
        prw_store::keep::Keep::on(&self.conn)
            .note_put(QUESTIONS, Self::KEY, text)
            .unwrap();
    }

    fn kept(&self) -> Option<String> {
        prw_store::keep::Keep::on(&self.conn)
            .note_get(QUESTIONS, Self::KEY)
            .unwrap()
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_question_after_a_dismissed_one_gets_an_id_of_its_own() {
    let mut asking = Asking::new("prw-words-ids");
    let id_of = |said: &str| said.split_whitespace().nth(2).unwrap().to_string();
    let first = id_of(&asking.question().unwrap());
    crate::Others::dismiss(&mut asking.conn, Asking::KEY, &first).unwrap();
    let second = id_of(&asking.question().unwrap());
    assert_ne!(first, second);

    asking.keep(r#"[{"id":"q1","decided":null},{"id":"q7","decided":null}]"#);
    assert_eq!(id_of(&asking.question().unwrap()), "q8");
}

#[test]
fn a_question_a_read_word_and_a_dismiss_say_that_the_list_is_unreadable_and_leave_it() {
    let mut asking = Asking::new("prw-words-unread");
    let damaged = r#"[{"id":"q1","#;
    asking.keep(damaged);

    let said = [
        asking.question(),
        Asking::words().decided(&mut asking.conn, "q1", "Read it"),
        crate::Others::dismiss(&mut asking.conn, Asking::KEY, "q1"),
    ];

    for said in said {
        let why = said.expect_err("an unreadable list").to_string();
        assert!(why.contains("PRJ-2's questions"), "{why}");
    }
    assert_eq!(asking.kept().as_deref(), Some(damaged));
}

#[test]
fn a_question_asked_while_the_list_cannot_be_read_leaves_the_earlier_ones() {
    let mut asking = Asking::new("prw-words-hidden");
    asking.question().unwrap();
    asking.question().unwrap();
    let before = asking.kept();

    TestDb::hide_note(&asking.conn, QUESTIONS, Asking::KEY).unwrap();
    let said = asking.question();
    TestDb::show_note(&asking.conn, QUESTIONS, Asking::KEY).unwrap();

    assert!(said.is_err(), "{said:?}");
    assert_eq!(asking.kept(), before);
}

#[test]
fn step_waits_for_defers_from_read_plan_and_plan_ready_ends_session_and_rejects_invalid_targets() {
    use prw_sessions::record::Record;

    let story_rows = || {
        json!({
            "site": "https://j.test",
            "meId": "me-id",
            "rows": [
                {"key": "API-10", "title": "Story", "status": "In Progress", "category": "indeterminate", "subtask": false, "mine": true},
                {"key": "API-11", "title": "Sub 1", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-10"}},
                {"key": "API-12", "title": "Sub 2", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-10"}},
                {"key": "API-13", "title": "Sub 3", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-10"}},
                {"key": "API-14", "title": "Done sub", "status": "Done", "category": "done", "subtask": true, "mine": true, "parent": {"key": "API-10"}},
                {"key": "API-20", "title": "Other story", "status": "To Do", "category": "new", "subtask": false, "mine": true},
                {"key": "API-21", "title": "Other sub", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-20"}}
            ],
            "family": []
        })
    };

    for (name, events) in [
        ("read", vec![("read", "you")]),
        (
            "plan",
            vec![("read", "you"), ("plan", "session:API-11-plan")],
        ),
        (
            "plan_ready",
            vec![
                ("read", "you"),
                ("plan", "session:API-11-plan"),
                ("written", "session:API-11-plan"),
            ],
        ),
    ] {
        let dir = fresh_dir(&format!("prw-words-waits-for-{name}"));
        let state_dir = prw_types::statedir::StateDir::new(dir.clone());
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(prw_core::state::table_of::<crate::step::Step>());
        crate::read::Read::keep(&mut conn, Arc::new(story_rows()));
        for (event, by) in events {
            prw_store::door::Call {
                tbl: crate::flow::TABLE,
                key: "API-11",
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1_000_000)
            .unwrap();
        }
        let sid: prw_types::SessionId = "API-11-plan".parse().unwrap();
        let live = Record {
            kind: prw_core::session::Kind::Plan,
            key: prw_sessions::SessionKey::parse("API-11"),
            host: Some(sid.clone()),
            ..Record::new(sid.clone())
        };
        Record::claim(&mut conn, &live, false).unwrap();

        let parts = crate::runparts::RunParts::new();
        let run = parts.run(&state_dir, None);
        let words = Words {
            session: "API-11-plan",
            key: "API-11",
        };
        assert!(words
            .waits_for(&reg, &mut conn, &run, &["API-11"], 1_000_010)
            .is_err());
        assert!(words
            .waits_for(&reg, &mut conn, &run, &["API-14"], 1_000_010)
            .is_err());
        assert!(words
            .waits_for(&reg, &mut conn, &run, &["API-21"], 1_000_010)
            .is_err());
        assert!(words
            .waits_for(&reg, &mut conn, &run, &["API-99"], 1_000_010)
            .is_err());
        assert!(words
            .waits_for(&reg, &mut conn, &run, &["API-12", "API-12"], 1_000_010)
            .is_err());

        let said = words
            .waits_for(&reg, &mut conn, &run, &["API-12", "API-13"], 1_000_020)
            .unwrap_or_else(|why| panic!("{name}: {why}"));
        assert_eq!(said, "API-11: waits for API-12, API-13", "{name}");
        assert_eq!(
            Ticket::of(&conn, "API-11").step(),
            Some(crate::step::Step::Waits),
            "{name}"
        );
        assert_eq!(
            Triage::after(&conn)["API-11"],
            ["API-12", "API-13"],
            "{name}"
        );
        let kept = Record::get(&conn, &sid).unwrap().unwrap();
        assert_ne!(
            kept.state, "ended",
            "{name}: calling session stays live until stop"
        );
        assert!(
            kept.done_since(&conn).unwrap(),
            "{name}: calling session must be marked done"
        );

        prw_store::door::Call {
            tbl: crate::flow::TABLE,
            key: "API-12",
            event: "read",
            by: "you",
            version: None,
            why: Some("read"),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1_000_030)
        .unwrap();
        let cycle = Words {
            session: "API-12-plan",
            key: "API-12",
        }
        .waits_for(&reg, &mut conn, &run, &["API-11"], 1_000_040)
        .unwrap_err();
        assert!(
            cycle.to_string().contains("cycle"),
            "{name}: expected cycle error, got {cycle}"
        );
        assert_eq!(
            Ticket::of(&conn, "API-12").step(),
            Some(crate::step::Step::Read),
            "{name}"
        );

        drop(conn);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn deferring_a_subtask_closes_hosts_and_never_leaves_a_rogue() {
    use prw_core::session::ClientError;
    use prw_sessions::event::{Event, ASKING};
    use prw_sessions::record::Record;
    use prw_sessions::view::View;
    use prw_sessions::Standing;
    use std::collections::HashSet;
    use std::sync::Mutex;

    let dir = fresh_dir("prw-words-waits-for-rogue");
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());
    let rows = json!({
        "site": "https://j.test",
        "meId": "me-id",
        "rows": [
            {"key": "API-10", "title": "Story", "status": "In Progress", "category": "indeterminate", "subtask": false, "mine": true},
            {"key": "API-11", "title": "Sub 1", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-10"}},
            {"key": "API-12", "title": "Sub 2", "status": "To Do", "category": "new", "subtask": true, "mine": true, "parent": {"key": "API-10"}}
        ],
        "family": []
    });
    crate::read::Read::keep(&mut conn, Arc::new(rows));
    prw_store::door::Call {
        tbl: crate::flow::TABLE,
        key: "API-11",
        event: "read",
        by: "you",
        version: None,
        why: Some("read"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 1_000_000)
    .unwrap();
    prw_store::door::Call {
        tbl: crate::flow::TABLE,
        key: "API-11",
        event: "plan",
        by: "session:API-11-plan",
        version: None,
        why: Some("plan"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 1_000_001)
    .unwrap();

    let caller: prw_types::SessionId = "API-11-plan".parse().unwrap();
    let other: prw_types::SessionId = "API-11-local".parse().unwrap();
    let caller_rec = Record {
        kind: prw_core::session::Kind::Plan,
        key: prw_sessions::SessionKey::parse("API-11"),
        host: Some(caller.clone()),
        since: 1_000_001,
        began: 1_000_001,
        ..Record::new(caller.clone())
    };
    let other_rec = Record {
        kind: prw_core::session::Kind::Local,
        key: prw_sessions::SessionKey::parse("API-11"),
        host: Some(other.clone()),
        since: 1_000_002,
        began: 1_000_002,
        ..Record::new(other.clone())
    };
    assert!(matches!(
        Record::claim(&mut conn, &caller_rec, false).unwrap(),
        prw_sessions::record::Claim::Placed(_)
    ));
    assert!(matches!(
        Record::claim(&mut conn, &other_rec, false).unwrap(),
        prw_sessions::record::Claim::Placed(_)
    ));
    keep::Keep::on(&conn)
        .note_put(ASKING, caller.as_str(), r#"{"id":"a1"}"#)
        .unwrap();
    keep::Keep::on(&conn)
        .note_put(ASKING, other.as_str(), r#"{"id":"a2"}"#)
        .unwrap();

    let running = Arc::new(Mutex::new(HashSet::from([
        caller.to_string(),
        other.to_string(),
    ])));
    let mut parts = crate::runparts::RunParts::new();
    let r_list = Arc::clone(&running);
    parts.sessions.expect_list().returning(move || {
        r_list
            .lock()
            .unwrap()
            .iter()
            .map(|id| json!({"id": id}))
            .collect()
    });
    let r_info = Arc::clone(&running);
    parts.sessions.expect_info().returning(move |id| {
        if r_info.lock().unwrap().contains(id.as_str()) {
            Ok(json!({"id": id.as_str()}))
        } else {
            Err(ClientError::NotRunning(id.to_string()))
        }
    });
    let r_end = Arc::clone(&running);
    parts.sessions.expect_end().returning(move |id| {
        r_end.lock().unwrap().remove(id.as_str());
        Ok(())
    });
    parts.programs.expect_find().returning(|_| None);
    parts
        .programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let run = parts.run(&state_dir, None);

    Words {
        session: caller.as_str(),
        key: "API-11",
    }
    .waits_for(&reg, &mut conn, &run, &["API-12"], 1_000_020)
    .unwrap();

    assert_eq!(
        View::of(&parts.sessions, &conn)
            .standing(other.as_str())
            .unwrap(),
        Standing::NotRunning,
        "non-calling session host must be closed immediately"
    );
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(ASKING, other.as_str())
            .unwrap(),
        None,
        "non-calling session asking note must be cleared"
    );
    assert_eq!(
        View::of(&parts.sessions, &conn)
            .standing(caller.as_str())
            .unwrap(),
        Standing::Ours,
        "calling session must stay owned until its turn stops, never rogue"
    );

    Event::of(
        &state_dir,
        &parts.sessions,
        &parts.programs,
        caller.as_str(),
    )
    .apply("stop", "{}")
    .unwrap();

    assert!(
        !running.lock().unwrap().contains(caller.as_str()),
        "calling session host must close on stop"
    );
    assert_eq!(
        View::of(&parts.sessions, &conn)
            .standing(caller.as_str())
            .unwrap(),
        Standing::NotRunning,
        "calling session must never appear as rogue after stop"
    );
    assert_eq!(Record::get(&conn, &caller).unwrap().unwrap().state, "ended");
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(ASKING, caller.as_str())
            .unwrap(),
        None,
        "calling session asking note must be cleared on stop"
    );

    let resumed = Record {
        kind: prw_core::session::Kind::Plan,
        key: prw_sessions::SessionKey::parse("API-11"),
        host: Some(caller.clone()),
        since: 1_000_100,
        began: 1_000_100,
        ..Record::new(caller.clone())
    };
    Record::claim(&mut conn, &resumed, true).unwrap();
    running.lock().unwrap().insert(caller.to_string());
    prw_store::door::Call {
        tbl: crate::flow::TABLE,
        key: "API-11",
        event: "sibling_done",
        by: "check",
        version: None,
        why: Some("sibling done"),
        job_kind: None,
    }
    .send(&mut conn, &reg, 1_000_100)
    .unwrap();

    Words {
        session: caller.as_str(),
        key: "API-11",
    }
    .waits_for(&reg, &mut conn, &run, &["API-12"], 1_000_110)
    .unwrap();
    Event::of(
        &state_dir,
        &parts.sessions,
        &parts.programs,
        caller.as_str(),
    )
    .apply("stop", "{}")
    .unwrap();
    assert!(
        !running.lock().unwrap().contains(caller.as_str()),
        "re-deferred calling session host must also close on stop"
    );
    assert_eq!(
        View::of(&parts.sessions, &conn)
            .standing(caller.as_str())
            .unwrap(),
        Standing::NotRunning
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn step_worked_and_step_done_mark_caller_done_and_close_other_live_sessions() {
    use prw_core::session::ClientError;
    use prw_sessions::event::Event;
    use prw_sessions::record::Record;
    use prw_sessions::view::View;
    use prw_sessions::Standing;
    use std::collections::HashSet;
    use std::sync::Mutex;

    let dir = fresh_dir("prw-words-worked-done-close");
    let state_dir = prw_types::statedir::StateDir::new(dir.clone());
    std::fs::write(
        state_dir.config(),
        json!({"tickets": {"finish_in_jira": false}}).to_string(),
    )
    .unwrap();
    let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    reg.add(prw_core::state::table_of::<crate::step::Step>());

    let work_dir = state_dir.ticket_work_for("API-11");
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(
        work_dir.join("local.json"),
        json!({"parts": [{"part": "Smoke check", "result": "pass"}]}).to_string(),
    )
    .unwrap();

    for (key, events) in [
        (
            "API-11",
            vec![("plan", "session:API-11-local"), ("by_hand", "check")],
        ),
        (
            "API-12",
            vec![
                ("plan", "session:API-12-build"),
                ("written", "session:API-12-build"),
                ("build_it", "you"),
                ("test", "session:API-12-build"),
                ("pr_opened", "session:API-12-build"),
                ("merged", "check"),
            ],
        ),
    ] {
        for (event, by) in events {
            prw_store::door::Call {
                tbl: crate::flow::TABLE,
                key,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1_000_000)
            .unwrap();
        }
    }

    let worked_caller: prw_types::SessionId = "API-11-local".parse().unwrap();
    let worked_other: prw_types::SessionId = "API-11-build".parse().unwrap();
    let done_caller: prw_types::SessionId = "API-12-build".parse().unwrap();
    let done_other: prw_types::SessionId = "API-12-local".parse().unwrap();
    for (id, kind, key) in [
        (&worked_caller, prw_core::session::Kind::Local, "API-11"),
        (&worked_other, prw_core::session::Kind::Build, "API-11"),
        (&done_caller, prw_core::session::Kind::Build, "API-12"),
        (&done_other, prw_core::session::Kind::Local, "API-12"),
    ] {
        let rec = Record {
            kind,
            key: prw_sessions::SessionKey::parse(key),
            host: Some(id.clone()),
            since: 1_000_001,
            began: 1_000_001,
            ..Record::new(id.clone())
        };
        Record::claim(&mut conn, &rec, false).unwrap();
    }

    let running = Arc::new(Mutex::new(HashSet::from([
        worked_caller.to_string(),
        worked_other.to_string(),
        done_caller.to_string(),
        done_other.to_string(),
    ])));
    let mut parts = crate::runparts::RunParts::new();
    let r_list = Arc::clone(&running);
    parts.sessions.expect_list().returning(move || {
        r_list
            .lock()
            .unwrap()
            .iter()
            .map(|id| json!({"id": id}))
            .collect()
    });
    let r_info = Arc::clone(&running);
    parts.sessions.expect_info().returning(move |id| {
        if r_info.lock().unwrap().contains(id.as_str()) {
            Ok(json!({"id": id.as_str()}))
        } else {
            Err(ClientError::NotRunning(id.to_string()))
        }
    });
    let r_end = Arc::clone(&running);
    parts.sessions.expect_end().returning(move |id| {
        r_end.lock().unwrap().remove(id.as_str());
        Ok(())
    });
    parts.programs.expect_find().returning(|_| None);
    parts
        .programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let run = parts.run(&state_dir, None);

    Words {
        session: worked_caller.as_str(),
        key: "API-11",
    }
    .step(
        &reg,
        &mut conn,
        &run,
        StepSaid {
            word: "worked",
            words: None,
        },
        Err(SignedOut::NothingSaved),
        1_000_020,
    )
    .unwrap();
    Words {
        session: done_caller.as_str(),
        key: "API-12",
    }
    .step(
        &reg,
        &mut conn,
        &run,
        StepSaid {
            word: "done",
            words: None,
        },
        Err(SignedOut::NothingSaved),
        1_000_020,
    )
    .unwrap();

    assert_eq!(
        Ticket::of(&conn, "API-11").kept_state(),
        Some("moving_jira")
    );
    assert_eq!(
        Ticket::of(&conn, "API-12").kept_state(),
        Some("moving_jira")
    );
    for other in [&worked_other, &done_other] {
        assert_eq!(
            View::of(&parts.sessions, &conn)
                .standing(other.as_str())
                .unwrap(),
            Standing::NotRunning
        );
        assert_eq!(Record::get(&conn, other).unwrap().unwrap().state, "ended");
    }
    for caller in [&worked_caller, &done_caller] {
        assert_eq!(
            View::of(&parts.sessions, &conn)
                .standing(caller.as_str())
                .unwrap(),
            Standing::Ours
        );
        let kept = Record::get(&conn, caller).unwrap().unwrap();
        assert_ne!(kept.state, "ended");
        assert!(kept.done_since(&conn).unwrap());

        Event::of(
            &state_dir,
            &parts.sessions,
            &parts.programs,
            caller.as_str(),
        )
        .apply("stop", "{}")
        .unwrap();
        assert_eq!(
            View::of(&parts.sessions, &conn)
                .standing(caller.as_str())
                .unwrap(),
            Standing::NotRunning
        );
        assert_eq!(Record::get(&conn, caller).unwrap().unwrap().state, "ended");
    }

    drop(conn);
    let _ = std::fs::remove_dir_all(dir);
}
