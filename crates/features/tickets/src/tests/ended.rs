use std::path::PathBuf;

use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_core::table::Registry;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_pr::pictures::MERGED_NOTE;
use prw_store::door::Call;
use prw_store::store;
use serde_json::{json, Value};

use super::*;
use crate::flow::TABLE;
use crate::read::Read;
use crate::words::Words;
use crate::work::Work;

const KEY: &str = "PRJ-1849";
const SESSION: &str = "PRJ-1849-orders-plan";
const CLAUDE: &str = "claude-ended-1849";
const T0: i64 = 1_762_074_000;

struct Env {
    path: PathBuf,
    dir: StateDir,
    conn: Connection,
    reg: Registry,
    folder: PathBuf,
}

impl Env {
    fn new(name: &str, auto_plan: bool, rows: &Value) -> Self {
        let path = std::env::temp_dir().join(format!("prw-ended-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let folder = path.join("checkout");
        std::fs::create_dir_all(&folder).unwrap();
        std::env::set_var("HOME", &path);
        std::env::set_var("CLAUDE_CONFIG_DIR", path.join("claude"));
        let dir = StateDir::new(&path);
        let skill = dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
        std::fs::write(
            dir.config(),
            json!({
                "me": "me",
                "repos": [{"repo": "acme/orders", "name": "orders"}],
                "tickets": {"auto_plan": auto_plan}
            })
            .to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        crate::register(&mut reg);
        reg.add(table_of::<Step>());
        Read::keep(&mut conn, rows);
        Self {
            path,
            dir,
            conn,
            reg,
            folder,
        }
    }

    fn plan_step(
        &mut self,
        key: &str,
        session_id: &str,
        claude: &str,
        state: &str,
        first_prompt: &str,
    ) {
        for event in ["read", "plan"] {
            Call {
                tbl: TABLE,
                key,
                event,
                by: if event == "read" { "you" } else { "session:p" },
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut self.conn, &self.reg, T0)
            .unwrap();
        }
        Work {
            repo: "orders".into(),
            folder: self.folder.display().to_string(),
            branch: String::new(),
        }
        .keep(&mut self.conn, key)
        .unwrap();
        let sid: prw_types::SessionId = session_id.parse().unwrap();
        let record = Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse(key),
            host: Some(sid.clone()),
            folder: self.folder.display().to_string(),
            conversation: claude.parse().ok(),
            first: first_prompt.into(),
            state: state.into(),
            began: T0,
            since: T0,
            ..Record::new(sid.clone())
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        if !first_prompt.is_empty() {
            Record::set_first(&mut self.conn, &sid, first_prompt).unwrap();
        }
        if state == "ended" {
            Record::set_state(&mut self.conn, &sid, prw_sessions::Session::Ended).unwrap();
        }
    }

    fn plant_conversation(&self, claude: &str) {
        let name: String = self
            .folder
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let project = self.path.join("claude/projects").join(name);
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(format!("{claude}.jsonl")), "{}\n").unwrap();
    }

    fn errors(&self) -> Vec<prw_errors::Record> {
        prw_errors::Record::list(&self.conn, false)
            .unwrap()
            .into_iter()
            .filter(|one| one.message.contains(KEY))
            .collect()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn default_rows() -> Value {
    json!({"rows": [{"key": KEY, "title": "Add the void flag to orders", "mine": true, "category": "indeterminate", "status": "In Progress", "components": []}]})
}

fn programs_with_claude() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    programs
}

#[test]
fn a_session_that_ended_with_no_stop_is_started_again_once_and_the_second_end_is_yours() {
    let data = default_rows();
    let mut env = Env::new("once-then-yours", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    env.plant_conversation(CLAUDE);

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == SESSION
                && command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == CLAUDE)
        })
        .returning(|_, _, _, _| Ok(()));
    let programs = programs_with_claude();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    let lines = ended.follow(&mut env.conn, &run, &data, T0 + 60);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("started again"), "{lines:?}");
    assert!(ended.line(&env.conn, KEY).is_none());

    Record::set_state(
        &mut env.conn,
        &SESSION.parse().unwrap(),
        prw_sessions::Session::Ended,
    )
    .unwrap();
    let mut no_start = MockSessions::new();
    no_start.expect_list().returning(Vec::new);
    no_start.expect_start().times(0);
    let run_second = TicketRun {
        state_dir: &env.dir,
        sessions: &no_start,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let lines = ended.follow(&mut env.conn, &run_second, &data, T0 + 360);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("ended a second time"), "{lines:?}");
    assert_eq!(
        ended.follow(&mut env.conn, &run_second, &data, T0 + 660),
        Vec::<String>::new()
    );
    assert_eq!(env.errors().len(), 1);
    let line = ended.line(&env.conn, KEY).unwrap();
    assert_eq!(line["text"], "Its session ended");
    assert_eq!(line["tone"], "you");

    let mut resume_sessions = MockSessions::new();
    resume_sessions.expect_list().returning(Vec::new);
    resume_sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    resume_sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == SESSION
                && command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == CLAUDE)
        })
        .returning(|_, _, _, _| Ok(()));
    let run_resume = TicketRun {
        state_dir: &env.dir,
        sessions: &resume_sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let resumed = ended.resume(&mut env.conn, &run_resume, KEY).unwrap();
    assert!(resumed.contains("resumed"), "{resumed}");
    ended.follow(&mut env.conn, &run_resume, &data, T0 + 960);
    assert!(ended.line(&env.conn, KEY).is_none());
    assert!(env.errors().is_empty(), "recovered");
}

#[test]
fn a_session_closed_in_starting_starts_again_once_with_its_first_prompt() {
    let data = default_rows();
    let mut env = Env::new("starting", true, &data);
    env.plan_step(
        KEY,
        SESSION,
        CLAUDE,
        "starting",
        "The ticket's folder ($WORK): /tmp/work",
    );
    env.plant_conversation(CLAUDE);
    Record::set_state(
        &mut env.conn,
        &SESSION.parse().unwrap(),
        prw_sessions::Session::Ended,
    )
    .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == SESSION
                && command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == CLAUDE)
                && command.iter().any(|arg| {
                    arg.contains("The ticket's folder (")
                        && !arg.contains("Go on where you stopped.")
                })
        })
        .returning(|_, _, _, _| Ok(()));
    let programs = programs_with_claude();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    let first = ended.follow(&mut env.conn, &run, &data, T0 + 660);
    assert_eq!(first.len(), 1, "{first:?}");

    Record::set_state(
        &mut env.conn,
        &SESSION.parse().unwrap(),
        prw_sessions::Session::Ended,
    )
    .unwrap();
    let mut no_start = MockSessions::new();
    no_start.expect_list().returning(Vec::new);
    no_start.expect_start().times(0);
    let run_second = TicketRun {
        state_dir: &env.dir,
        sessions: &no_start,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let second = ended.follow(&mut env.conn, &run_second, &data, T0 + 1320);
    assert!(second[0].contains("ended a second time"), "{second:?}");
    assert_eq!(
        ended.line(&env.conn, KEY).unwrap()["text"],
        "Its session ended"
    );
}

#[test]
fn a_session_that_wrote_no_conversation_starts_fresh_with_its_brief_and_restarts_only_once() {
    let data = default_rows();
    let mut env = Env::new("no-conv", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == SESSION
                && !command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == "--session-id")
                && command.iter().any(|arg| arg == CLAUDE)
                && command
                    .iter()
                    .any(|arg| arg.contains("The ticket's folder ("))
        })
        .returning(|_, _, _, _| Ok(()));
    let programs = programs_with_claude();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    let first = ended.follow(&mut env.conn, &run, &data, T0 + 60);
    assert!(first[0].contains("started again"), "{first:?}");
    assert_eq!(
        Record::get(&env.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .conversation,
        CLAUDE.parse().ok()
    );

    Record::set_state(
        &mut env.conn,
        &SESSION.parse().unwrap(),
        prw_sessions::Session::Ended,
    )
    .unwrap();
    let mut no_start = MockSessions::new();
    no_start.expect_list().returning(Vec::new);
    no_start.expect_start().times(0);
    let run_second = TicketRun {
        state_dir: &env.dir,
        sessions: &no_start,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let second = ended.follow(&mut env.conn, &run_second, &data, T0 + 360);
    assert!(second[0].contains("ended a second time"), "{second:?}");
    assert_eq!(
        ended.line(&env.conn, KEY).unwrap()["text"],
        "Its session ended"
    );

    let mut third_sessions = MockSessions::new();
    third_sessions.expect_list().returning(Vec::new);
    third_sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    third_sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() == SESSION
                && !command.iter().any(|arg| arg == "--resume")
                && command.iter().any(|arg| arg == CLAUDE)
        })
        .returning(|_, _, _, _| Ok(()));
    let run_third = TicketRun {
        state_dir: &env.dir,
        sessions: &third_sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    ended.resume(&mut env.conn, &run_third, KEY).unwrap();
    ended.follow(&mut env.conn, &run_third, &data, T0 + 960);
    assert!(ended.line(&env.conn, KEY).is_none());
}

#[test]
fn a_session_whose_end_word_came_twice_is_yours_to_resume_at_once() {
    let data = default_rows();
    let mut env = Env::new("end-twice", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    env.plant_conversation(CLAUDE);

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let programs = programs_with_claude();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    ended.follow(&mut env.conn, &run, &data, T0 + 60);

    Record::set_state(
        &mut env.conn,
        &SESSION.parse().unwrap(),
        prw_sessions::Session::Ended,
    )
    .unwrap();
    let mut no_start = MockSessions::new();
    no_start.expect_list().returning(Vec::new);
    no_start.expect_start().times(0);
    let run_second = TicketRun {
        state_dir: &env.dir,
        sessions: &no_start,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    ended.follow(&mut env.conn, &run_second, &data, T0 + 120);
    assert_eq!(
        Record::get(&env.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
    assert_eq!(
        ended.line(&env.conn, KEY).unwrap()["text"],
        "Its session ended"
    );
}

#[test]
fn a_session_closed_idle_with_its_question_open_goes_on_asking_you_with_no_start_and_no_record() {
    let data = default_rows();
    let mut env = Env::new("question-open", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    Words {
        session: SESSION,
        key: KEY,
    }
    .ask(&env.reg, &mut env.conn, "Which flag?", &[], T0)
    .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions.expect_start().times(0);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    let lines = ended.follow(&mut env.conn, &run, &data, T0 + 2160);
    assert!(lines.is_empty(), "{lines:?}");
    assert!(ended.line(&env.conn, KEY).is_none());
    assert!(env.errors().is_empty());
    assert_eq!(
        Question::asked(&env.conn, KEY).as_deref(),
        Some("Which flag?")
    );
}

#[test]
fn an_ended_session_on_a_ticket_in_testing_or_with_a_merged_pr_stays_quiet() {
    let data = json!({"rows": [
        {"key": "PRJ-1850", "title": "Add the void flag", "mine": true, "category": "indeterminate", "status": "In Testing", "components": []},
        {"key": "PRJ-1934", "title": "Add the audit line", "mine": true, "category": "indeterminate", "status": "Verified on Dev", "components": []}
    ]});
    let mut env = Env::new("testing-merged", true, &data);
    env.plan_step("PRJ-1850", "PRJ-1850-orders-plan", "c1", "ended", "");
    env.plan_step("PRJ-1934", "PRJ-1934-orders-plan", "c2", "ended", "");
    let picture = Picture {
        mine: true,
        ticket: "PRJ-1934".parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&env.conn)
        .put_picture(
            PR,
            "orders#167",
            T0,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions.expect_start().times(0);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    assert_eq!(
        ended.follow(&mut env.conn, &run, &data, T0 + 360),
        Vec::<String>::new()
    );
    for key in ["PRJ-1850", "PRJ-1934"] {
        assert!(ended.of(&env.conn, key).is_none(), "{key}");
        assert!(ended.line(&env.conn, key).is_none(), "{key}");
    }
    assert!(prw_errors::Record::list(&env.conn, false)
        .unwrap()
        .is_empty());
}

#[test]
fn an_ended_session_on_a_delivered_ticket_stays_quiet_with_no_merged_pr_kept() {
    let data = json!({"rows": [
        {"key": "PRJ-1849", "title": "Add the void flag", "mine": true, "category": "indeterminate", "status": "Pending", "components": []},
        {"key": "PRJ-1934", "title": "Add the audit line", "mine": true, "category": "indeterminate", "status": "Verified on Dev", "components": []}
    ]});
    let mut env = Env::new("delivered", false, &data);
    env.plan_step("PRJ-1849", "PRJ-1849-orders-plan", "c1", "ended", "");
    env.plan_step("PRJ-1934", "PRJ-1934-orders-plan", "c2", "ended", "");

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions.expect_start().times(0);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    ended.follow(&mut env.conn, &run, &data, T0 + 360);

    assert!(ended.line(&env.conn, "PRJ-1934").is_none());
    assert_eq!(
        ended.line(&env.conn, "PRJ-1849").unwrap()["text"],
        "Its session ended"
    );
    assert!(prw_errors::Record::list(&env.conn, false)
        .unwrap()
        .is_empty());
}

#[test]
fn an_ended_session_on_a_ticket_whose_merged_pr_is_no_longer_kept_stays_quiet() {
    let data = default_rows();
    let mut env = Env::new("merged-note", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    keep::Keep::on(&env.conn)
        .note_put(MERGED_NOTE, KEY, "orders#167")
        .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions.expect_start().times(0);
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    assert_eq!(
        ended.follow(&mut env.conn, &run, &data, T0 + 360),
        Vec::<String>::new()
    );
    assert!(ended.line(&env.conn, KEY).is_none());
    assert!(env.errors().is_empty());
}

#[test]
fn a_session_the_watch_closed_is_not_started_again_by_the_check() {
    let data = default_rows();
    let mut env = Env::new("watch-closed", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    prw_store::door::ParkedLine {
        tbl: TABLE,
        key: KEY,
        line: "it loops",
    }
    .park(&mut env.conn)
    .unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions.expect_start().times(0);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    let lines = ended.follow(&mut env.conn, &run, &data, T0 + 60);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        Record::get(&env.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .state,
        "ended"
    );
}

#[test]
fn a_ticket_past_plan_ready_with_no_build_session_starts_a_build_never_its_plan_session() {
    let data = default_rows();
    let mut env = Env::new("build-missing", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    env.plant_conversation(CLAUDE);
    for (event, by) in [("written", "session:p"), ("build_it", "you")] {
        Call {
            tbl: TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut env.conn, &env.reg, T0)
        .unwrap();
    }

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(|id, _job, _setup, command| {
            id.as_str() != SESSION
                && !command
                    .iter()
                    .any(|arg| arg.contains("Go on where you stopped."))
        })
        .returning(|_, _, _, _| Ok(()));
    let programs = programs_with_claude();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let run = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ended = Ended {
        state_dir: &env.dir,
    };
    let lines = ended.follow(&mut env.conn, &run, &data, T0 + 60);

    assert_eq!(lines.len(), 1, "{lines:?}");
    let live = Ticket::of(&env.conn, KEY).sessions(&env.conn);
    assert_eq!(
        live.iter().map(|one| one.kind).collect::<Vec<_>>(),
        [Kind::Build]
    );
}
