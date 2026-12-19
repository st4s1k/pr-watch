use std::path::PathBuf;

use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, Kind};
use prw_core::sessions::MockSessions;
use prw_core::state::table_of;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_pr::pictures::MERGED_NOTE;
use prw_sessions::lane::Direct;
use prw_store::door::Call;
use prw_store::registry::Registry;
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
    conn: Db,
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
    json!({"rows": [{"key": KEY, "title": "Add the gift flag to orders", "mine": true, "category": "indeterminate", "status": "In Progress", "components": []}]})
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
    let lines = ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 60);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("started again"), "{lines:?}");
    assert!(ended
        .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_none());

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
    let lines = ended.follow(&env.reg, &mut env.conn, &run_second, &data, T0 + 360);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("ended a second time"), "{lines:?}");
    assert_eq!(
        ended.follow(&env.reg, &mut env.conn, &run_second, &data, T0 + 660),
        Vec::<String>::new()
    );
    assert_eq!(env.errors().len(), 1);
    let line = ended
        .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .unwrap();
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
    let resumed = ended
        .resume_in(&Direct::on(&mut env.conn), &run_resume, KEY)
        .unwrap();
    assert!(resumed.contains("resumed"), "{resumed}");
    ended.follow(&env.reg, &mut env.conn, &run_resume, &data, T0 + 960);
    assert!(ended
        .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_none());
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
    let first = ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 660);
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
    let second = ended.follow(&env.reg, &mut env.conn, &run_second, &data, T0 + 1320);
    assert!(second[0].contains("ended a second time"), "{second:?}");
    assert_eq!(
        ended
            .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
            .unwrap()["text"],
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
    let first = ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 60);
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
    let second = ended.follow(&env.reg, &mut env.conn, &run_second, &data, T0 + 360);
    assert!(second[0].contains("ended a second time"), "{second:?}");
    assert_eq!(
        ended
            .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
            .unwrap()["text"],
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
    ended
        .resume_in(&Direct::on(&mut env.conn), &run_third, KEY)
        .unwrap();
    ended.follow(&env.reg, &mut env.conn, &run_third, &data, T0 + 960);
    assert!(ended
        .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_none());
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
    let lines = ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 2160);
    assert!(lines.is_empty(), "{lines:?}");
    assert!(ended
        .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_none());
    assert!(env.errors().is_empty());
    assert_eq!(
        Question::asked(&env.conn, KEY).as_deref(),
        Some("Which flag?")
    );
}

#[test]
fn an_ended_session_on_a_ticket_in_testing_or_with_a_merged_pr_stays_quiet() {
    let data = json!({"rows": [
        {"key": "PRJ-1850", "title": "Add the gift flag", "mine": true, "category": "indeterminate", "status": "In Testing", "components": []},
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
        ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 360),
        Vec::<String>::new()
    );
    for key in ["PRJ-1850", "PRJ-1934"] {
        assert!(
            ended
                .of(&env.conn, &TicketPrs::read(&env.conn), key)
                .is_none(),
            "{key}"
        );
        assert!(
            ended
                .line(&env.conn, &TicketPrs::read(&env.conn), key)
                .is_none(),
            "{key}"
        );
    }
    assert!(prw_errors::Record::list(&env.conn, false)
        .unwrap()
        .is_empty());
}

#[test]
fn an_ended_session_on_a_delivered_ticket_stays_quiet_with_no_merged_pr_kept() {
    let data = json!({"rows": [
        {"key": "PRJ-1849", "title": "Add the gift flag", "mine": true, "category": "indeterminate", "status": "Pending", "components": []},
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
    ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 360);

    assert!(ended
        .line(&env.conn, &TicketPrs::read(&env.conn), "PRJ-1934")
        .is_none());
    assert_eq!(
        ended
            .line(&env.conn, &TicketPrs::read(&env.conn), "PRJ-1849")
            .unwrap()["text"],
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
        ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 360),
        Vec::<String>::new()
    );
    assert!(ended
        .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_none());
    assert!(env.errors().is_empty());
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
    let lines = ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 60);

    assert_eq!(lines.len(), 1, "{lines:?}");
    let live = Ticket::of(&env.conn, KEY).sessions(&env.conn);
    assert_eq!(
        live.iter().map(|one| one.kind).collect::<Vec<_>>(),
        [Kind::Build]
    );
}

#[test]
fn a_ticket_waiting_on_an_open_question_for_others_is_not_treated_as_ended() {
    let data = default_rows();
    let mut env = Env::new("open-question-others", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    Question::add(
        &mut env.conn,
        KEY,
        &crate::question::NewQuestion {
            role: "backend",
            blocks: "build",
            parts: &json!({"title": "Which endpoint?"}),
            pr: None,
            decision: None,
            note: false,
        },
        T0,
    )
    .unwrap();

    let ended = Ended {
        state_dir: &env.dir,
    };
    assert!(ended
        .of(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_none());
    assert!(ended
        .line(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_none());

    let mut all = Question::all(&env.conn, KEY);
    all[0]["decided"] = json!("Use v2");
    Question::keep_all(&mut env.conn, KEY, &all).unwrap();
    assert!(ended
        .of(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_some());
}

#[test]
fn a_ticket_with_only_a_note_for_others_is_still_treated_as_ended() {
    let data = default_rows();
    let mut env = Env::new("note-for-others", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    Question::add(
        &mut env.conn,
        KEY,
        &crate::question::NewQuestion {
            role: "backend",
            blocks: "",
            parts: &json!({"title": "Heads up"}),
            pr: None,
            decision: None,
            note: true,
        },
        T0,
    )
    .unwrap();

    let ended = Ended {
        state_dir: &env.dir,
    };
    assert!(ended
        .of(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_some());
}

#[test]
fn failed_automatic_restart_with_conversation_keeps_its_retry_and_waits_ten_minutes() {
    use prw_core::session::StartError;

    let data = default_rows();
    let mut env = Env::new("retry-conv", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    env.plant_conversation(CLAUDE);

    let programs = programs_with_claude();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let ended = Ended {
        state_dir: &env.dir,
    };

    let mut sessions_fail = MockSessions::new();
    sessions_fail.expect_list().returning(Vec::new);
    sessions_fail
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_fail
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("exit 1".into())));
    let run_fail = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions_fail,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    let first = ended.follow(&env.reg, &mut env.conn, &run_fail, &data, T0 + 60);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(
        !Record::get(&env.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .restarted
    );
    assert!(env.errors().is_empty(), "{:?}", env.errors());

    let soon = ended.follow(&env.reg, &mut env.conn, &run_fail, &data, T0 + 180);
    assert!(soon.is_empty(), "{soon:?}");
    assert!(env.errors().is_empty(), "{:?}", env.errors());

    let mut sessions_ok = MockSessions::new();
    sessions_ok.expect_list().returning(Vec::new);
    sessions_ok
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_ok
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let run_ok = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions_ok,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    let later = ended.follow(&env.reg, &mut env.conn, &run_ok, &data, T0 + 660);
    assert_eq!(later.len(), 1, "{later:?}");
    assert!(
        Record::get(&env.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .restarted
    );

    Record::set_state(
        &mut env.conn,
        &SESSION.parse().unwrap(),
        prw_sessions::Session::Ended,
    )
    .unwrap();
    let second_end = ended.follow(&env.reg, &mut env.conn, &run_ok, &data, T0 + 720);
    assert!(
        second_end
            .iter()
            .any(|line| line.contains("ended a second time")),
        "{second_end:?}"
    );
    assert_eq!(env.errors().len(), 1);
}

#[test]
fn failed_automatic_restart_without_conversation_and_for_plan_at_build_keeps_retry() {
    use prw_core::session::StartError;

    let data = default_rows();
    let mut env = Env::new("retry-fresh", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");

    let programs = programs_with_claude();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let ended = Ended {
        state_dir: &env.dir,
    };

    let mut sessions_fail = MockSessions::new();
    sessions_fail.expect_list().returning(Vec::new);
    sessions_fail
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_fail
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("exit 1".into())));
    let run_fail = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions_fail,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    let first = ended.follow(&env.reg, &mut env.conn, &run_fail, &data, T0 + 60);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(
        !Record::get(&env.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .restarted
    );
    assert!(env.errors().is_empty());

    let soon = ended.follow(&env.reg, &mut env.conn, &run_fail, &data, T0 + 180);
    assert!(soon.is_empty(), "{soon:?}");

    let mut sessions_ok = MockSessions::new();
    sessions_ok.expect_list().returning(Vec::new);
    sessions_ok
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_ok
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let run_ok = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions_ok,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };

    let later = ended.follow(&env.reg, &mut env.conn, &run_ok, &data, T0 + 660);
    assert_eq!(later.len(), 1, "{later:?}");
    assert!(
        Record::get(&env.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .restarted
    );

    let mut env_build = Env::new("retry-plan-at-build", true, &data);
    env_build.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    env_build.plant_conversation(CLAUDE);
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
        .send(&mut env_build.conn, &env_build.reg, T0)
        .unwrap();
    }
    let ended_build = Ended {
        state_dir: &env_build.dir,
    };
    let mut sessions_bf = MockSessions::new();
    sessions_bf.expect_list().returning(Vec::new);
    sessions_bf
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_bf
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("exit 1".into())));
    let run_bf = TicketRun {
        state_dir: &env_build.dir,
        sessions: &sessions_bf,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let fail_b = ended_build.follow(&env_build.reg, &mut env_build.conn, &run_bf, &data, T0 + 60);
    assert_eq!(fail_b.len(), 1, "{fail_b:?}");
    assert!(
        !Record::get(&env_build.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .restarted
    );
    assert!(env_build.errors().is_empty());
    let soon_b = ended_build.follow(
        &env_build.reg,
        &mut env_build.conn,
        &run_bf,
        &data,
        T0 + 180,
    );
    assert!(soon_b.is_empty(), "{soon_b:?}");

    let mut sessions_bok = MockSessions::new();
    sessions_bok.expect_list().returning(Vec::new);
    sessions_bok
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_bok
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let run_bok = TicketRun {
        state_dir: &env_build.dir,
        sessions: &sessions_bok,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let ok_b = ended_build.follow(
        &env_build.reg,
        &mut env_build.conn,
        &run_bok,
        &data,
        T0 + 660,
    );
    assert_eq!(ok_b.len(), 1, "{ok_b:?}");
    let live = Ticket::of(&env_build.conn, KEY).sessions(&env_build.conn);
    assert_eq!(live.len(), 1, "{live:?}");
    assert_eq!(live[0].kind, Kind::Build);
}

#[test]
fn resume_press_starts_at_once_even_right_after_failed_automatic_restart() {
    use prw_core::session::StartError;

    let data = default_rows();
    let mut env = Env::new("resume-ignores-wait", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE, "ended", "");
    env.plant_conversation(CLAUDE);

    let programs = programs_with_claude();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let ended = Ended {
        state_dir: &env.dir,
    };

    let mut sessions_fail = MockSessions::new();
    sessions_fail.expect_list().returning(Vec::new);
    sessions_fail
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_fail
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("exit 1".into())));
    let run_fail = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions_fail,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    ended.follow(&env.reg, &mut env.conn, &run_fail, &data, T0 + 60);

    let mut sessions_ok = MockSessions::new();
    sessions_ok.expect_list().returning(Vec::new);
    sessions_ok
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions_ok
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let run_ok = TicketRun {
        state_dir: &env.dir,
        sessions: &sessions_ok,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
        git: None,
        branches: None,
        reads: None,
    };
    let resumed = ended.resume_in(&Direct::on(&mut env.conn), &run_ok, KEY);
    assert!(resumed.is_ok(), "{resumed:?}");
}
