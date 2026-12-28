use std::path::PathBuf;
use std::sync::Arc;

use prw_core::session::{Kind, StartError};
use prw_core::state::table_of;
use prw_sessions::lane::Direct;
use prw_sessions::record::Record;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use serde_json::{json, Value};

use super::*;
use crate::flow::TABLE;
use crate::read::Read;
use crate::runparts::{
    branches_named, damage_session, keep_unread_session, programs_with_claude, sessions_starting,
    RunParts,
};
use crate::step::Step;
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
        std::fs::create_dir_all(folder.join(".git")).unwrap();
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
        Read::keep(&mut conn, Arc::new(rows.clone()));
        Self {
            path,
            dir,
            conn,
            reg,
            folder,
        }
    }

    fn plan_step(&mut self, key: &str, session_id: &str, claude: &str) {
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
            state: "ended".into(),
            began: T0,
            since: T0,
            ..Record::new(sid.clone())
        };
        Record::claim(&mut self.conn, &record, false).unwrap();
        Record::set_state(&mut self.conn, &sid, prw_sessions::Session::Ended).unwrap();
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

fn parts_starting(times: usize, answer: fn() -> Result<(), StartError>) -> RunParts {
    RunParts {
        sessions: sessions_starting(times, answer),
        programs: programs_with_claude(),
        ..RunParts::new()
    }
}

fn with_run<R>(
    dir: &StateDir,
    starts: usize,
    run: impl FnOnce(&TicketRun<'_>, &Ended<'_>) -> R,
) -> R {
    let parts = parts_starting(starts, || Ok(()));
    let ticket_run = parts.run(dir, None);
    let ended = Ended { state_dir: dir };
    run(&ticket_run, &ended)
}

#[test]
fn follow_restarts_once_reports_second_end_and_resumes_and_recovers() {
    let data = default_rows();
    let mut env = Env::new("once-then-yours", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);

    let (dir, reg, conn) = (&env.dir, &env.reg, &mut env.conn);
    with_run(dir, 2, |run, ended| {
        let lines = ended.follow(reg, conn, run, &data, T0 + 60);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("started again"), "{lines:?}");

        Record::set_state(
            conn,
            &SESSION.parse().unwrap(),
            prw_sessions::Session::Ended,
        )
        .unwrap();
        let lines = ended.follow(reg, conn, run, &data, T0 + 360);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("ended a second time"), "{lines:?}");
        assert_eq!(
            ended.line(conn, &TicketPrs::read(conn), KEY).unwrap()["text"],
            "Its session ended"
        );

        let resumed = ended.resume_in(&Direct::on(conn), run, KEY).unwrap();
        assert!(resumed.contains("resumed"), "{resumed}");
        ended.follow(reg, conn, run, &data, T0 + 960);
        assert!(ended.line(conn, &TicketPrs::read(conn), KEY).is_none());
    });
    assert!(env.errors().is_empty(), "recovered");
}

#[test]
fn an_ended_session_is_found_beside_another_tickets_session_that_cannot_be_read() {
    let mut env = Env::new("beside-unread", true, &default_rows());
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plan_step("PRJ-1850", "PRJ-1850-orders-plan", "claude-ended-1850");
    env.conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET cli = 'unread' WHERE key = 'PRJ-1850'",
                [],
            )
        })
        .unwrap();
    let ended = Ended {
        state_dir: &env.dir,
    };
    let found = env
        .conn
        .read_step(|| ended.of(&env.conn, &TicketPrs::read(&env.conn), KEY));
    assert_eq!(found.unwrap().record().unwrap().id.as_str(), SESSION);
}

#[test]
fn a_ticket_whose_running_session_cannot_be_read_has_no_ended_session() {
    let mut env = Env::new("running-unread", true, &default_rows());
    env.plan_step(KEY, SESSION, CLAUDE);
    keep_unread_session(&env.conn, "PRJ-1849-orders-unread", KEY);
    let ended = Ended {
        state_dir: &env.dir,
    };

    let found = ended.of(&env.conn, &TicketPrs::read(&env.conn), KEY);

    assert_eq!(found, None);
}

fn damage_running(conn: &Db, id: &str, column: &str) {
    let changed = conn
        .write(|tx| {
            tx.exec(
                &format!(
                    "UPDATE sessions SET {column} = 'unread', state = 'working' WHERE id = ?1"
                ),
                [id],
            )
        })
        .unwrap();
    assert_eq!(changed, 1, "{id} is kept");
}

#[test]
fn a_ticket_whose_only_session_cannot_be_read_says_it_ended_and_resume_starts_a_new_one() {
    for column in ["kind", "cli"] {
        let data = default_rows();
        let mut env = Env::new(&format!("lost-{column}"), true, &data);
        env.plan_step(KEY, SESSION, CLAUDE);
        damage_running(&env.conn, SESSION, column);

        let (dir, reg, conn) = (&env.dir, &env.reg, &mut env.conn);
        with_run(dir, 1, |run, ended| {
            let lines = ended.follow(reg, conn, run, &data, T0 + 60);
            assert_eq!(lines, Vec::<String>::new(), "{column}: no start by itself");
            let line = ended.line(conn, &TicketPrs::read(conn), KEY);
            let line = line.unwrap();
            assert_eq!(line["text"], "Its session ended", "{column}");
            let hover = line["title"].as_str().unwrap();
            assert!(hover.contains("Resume starts a new one"), "{hover}");

            let asked = usize::from(column == "kind");
            let branches = branches_named(asked, &[]);
            let run = TicketRun {
                branches: Some(&branches),
                ..*run
            };
            ended.resume_in(&Direct::on(conn), &run, KEY).unwrap();

            assert_eq!(ended.of(conn, &TicketPrs::read(conn), KEY), None);
        });
        let ticket = Ticket::of(&env.conn, KEY);
        let live = ticket.sessions(&env.conn).unwrap();
        assert_eq!(live.len(), 1, "{column}: {live:?}");
        assert_ne!(live[0].id.as_str(), SESSION, "{column}");
        assert_eq!(
            ticket.last_session(&env.conn).unwrap().unwrap().id,
            live[0].id,
            "{column}: words reach the new session"
        );
    }
}

#[test]
fn a_ticket_whose_newest_session_cannot_be_read_goes_on_in_the_one_before_it() {
    let data = default_rows();
    let mut env = Env::new("lost-newest", false, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    let newest = "PRJ-1849-orders-plan-2";
    Record::claim(
        &mut env.conn,
        &Record {
            kind: Kind::Plan,
            key: prw_sessions::SessionKey::parse(KEY),
            since: T0 + 10,
            ..Record::new(newest.parse().unwrap())
        },
        false,
    )
    .unwrap();
    damage_running(&env.conn, newest, "cli");

    let (dir, reg, conn) = (&env.dir, &env.reg, &mut env.conn);
    let resumed = with_run(dir, 1, |run, ended| {
        ended.follow(reg, conn, run, &data, T0 + 60);
        ended.resume_in(&Direct::on(conn), run, KEY)
    });

    assert_eq!(
        resumed.unwrap(),
        format!("{KEY}: resumed, session {SESSION} goes on")
    );
}

#[test]
fn a_session_that_said_it_was_done_and_cannot_be_read_is_no_ended_session() {
    let mut env = Env::new("lost-done", true, &default_rows());
    env.plan_step(KEY, SESSION, CLAUDE);
    env.conn
        .write(|tx| {
            tx.exec(
                "INSERT INTO dones (key, job, outcome, at) VALUES (?1, ?1, 'done', ?2)",
                prw_store::store::params![SESSION, T0 + 30],
            )
        })
        .unwrap();
    damage_session(&env.conn, SESSION);
    let ended = Ended {
        state_dir: &env.dir,
    };

    let found = ended.of(&env.conn, &TicketPrs::read(&env.conn), KEY);

    assert_eq!(found, None);
}

#[test]
fn build_step_without_build_session_starts_build_never_plan() {
    let data = default_rows();
    let mut env = Env::new("build-missing", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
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

    let (dir, reg, conn) = (&env.dir, &env.reg, &mut env.conn);
    let lines = with_run(dir, 1, |run, ended| {
        ended.follow(reg, conn, run, &data, T0 + 60)
    });
    assert_eq!(lines.len(), 1, "{lines:?}");
    let live = Ticket::of(&env.conn, KEY).sessions(&env.conn).unwrap();
    assert_eq!(
        live.iter().map(|one| one.kind).collect::<Vec<_>>(),
        [Kind::Build]
    );
}

#[test]
fn failed_automatic_restart_with_conversation_keeps_its_retry_and_waits_ten_minutes() {
    let data = default_rows();
    let mut env = Env::new("retry-conv", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);

    let ended = Ended {
        state_dir: &env.dir,
    };

    let parts_fail = parts_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
    let run_fail = parts_fail.run(&env.dir, None);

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

    let parts_ok = parts_starting(1, || Ok(()));
    let run_ok = parts_ok.run(&env.dir, None);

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
    let data = default_rows();
    let mut env = Env::new("retry-fresh", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);

    let ended = Ended {
        state_dir: &env.dir,
    };

    let parts_fail = parts_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
    let run_fail = parts_fail.run(&env.dir, None);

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

    let parts_ok = parts_starting(1, || Ok(()));
    let run_ok = parts_ok.run(&env.dir, None);

    let later = ended.follow(&env.reg, &mut env.conn, &run_ok, &data, T0 + 660);
    assert_eq!(later.len(), 1, "{later:?}");
    assert!(
        Record::get(&env.conn, &SESSION.parse().unwrap())
            .unwrap()
            .unwrap()
            .restarted
    );

    let mut env_build = Env::new("retry-plan-at-build", true, &data);
    env_build.plan_step(KEY, SESSION, CLAUDE);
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
    let parts_bf = parts_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
    let run_bf = parts_bf.run(&env_build.dir, None);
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

    let parts_bok = parts_starting(1, || Ok(()));
    let run_bok = parts_bok.run(&env_build.dir, None);
    let ok_b = ended_build.follow(
        &env_build.reg,
        &mut env_build.conn,
        &run_bok,
        &data,
        T0 + 660,
    );
    assert_eq!(ok_b.len(), 1, "{ok_b:?}");
    let live = Ticket::of(&env_build.conn, KEY)
        .sessions(&env_build.conn)
        .unwrap();
    assert_eq!(live.len(), 1, "{live:?}");
    assert_eq!(live[0].kind, Kind::Build);
}

#[test]
fn resume_press_starts_at_once_even_right_after_failed_automatic_restart() {
    let data = default_rows();
    let mut env = Env::new("resume-ignores-wait", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);

    let ended = Ended {
        state_dir: &env.dir,
    };

    let parts_fail = parts_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
    let run_fail = parts_fail.run(&env.dir, None);
    ended.follow(&env.reg, &mut env.conn, &run_fail, &data, T0 + 60);

    let parts_ok = parts_starting(1, || Ok(()));
    let run_ok = parts_ok.run(&env.dir, None);
    let resumed = ended.resume_in(&Direct::on(&mut env.conn), &run_ok, KEY);
    assert!(resumed.is_ok(), "{resumed:?}");
}

#[test]
fn reopened_ticket_with_old_merged_pr_or_merged_note_still_restarts_and_resumes_ended_session() {
    use prw_pr::engine::PR;
    use prw_pr::picture::Picture;
    use prw_pr::pictures::MERGED_NOTE;

    let data = default_rows();
    let mut env = Env::new("reopen-ended", true, &data);
    for (event, by, t) in [
        ("read", "you", T0),
        ("plan", "session:p", T0 + 10),
        ("written", "session:p", T0 + 20),
        ("build_it", "you", T0 + 30),
        ("test", "session:b", T0 + 40),
        ("pr_opened", "session:b", T0 + 50),
        ("merged", "check", T0 + 200),
        ("delivered", "session:b", T0 + 205),
        ("in_jira", "check", T0 + 210),
        ("reopened", "check", T0 + 900),
        ("written", "session:p2", T0 + 950),
        ("build_it", "you", T0 + 960),
    ] {
        Call {
            tbl: TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut env.conn, &env.reg, t)
        .unwrap();
    }
    let old_pr = Picture {
        mine: true,
        ticket: KEY.parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&env.conn)
        .put_picture(
            PR,
            "orders#167",
            T0,
            &serde_json::to_string(&old_pr).unwrap(),
        )
        .unwrap();
    env.conn
        .write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
                prw_store::store::params![PR, "orders#167", T0 + 200],
            )
        })
        .unwrap();
    keep::Keep::on(&env.conn)
        .note_put(MERGED_NOTE, KEY, "1")
        .unwrap();
    Work {
        repo: "orders".into(),
        folder: env.folder.display().to_string(),
        branch: format!("{KEY}-fix"),
    }
    .keep(&mut env.conn, KEY)
    .unwrap();
    let sid: prw_types::SessionId = format!("{KEY}-orders-build-2").parse().unwrap();
    let rec = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(KEY),
        host: Some(sid.clone()),
        folder: env.folder.display().to_string(),
        conversation: CLAUDE.parse().ok(),
        state: "ended".into(),
        began: T0 + 1000,
        since: T0 + 1000,
        ..Record::new(sid.clone())
    };
    Record::claim(&mut env.conn, &rec, false).unwrap();
    Record::set_state(&mut env.conn, &sid, prw_sessions::Session::Ended).unwrap();
    env.plant_conversation(CLAUDE);

    let ended = Ended {
        state_dir: &env.dir,
    };
    let prs = TicketPrs::read(&env.conn);
    let found = ended.of(&env.conn, &prs, KEY).unwrap();
    assert_eq!(found.record().unwrap().id, sid);
    assert!(ended.line(&env.conn, &prs, KEY).is_some());

    let parts = parts_starting(2, || Ok(()));
    let run = parts.run(&env.dir, None);
    let resumed = ended.resume_in(&Direct::on(&mut env.conn), &run, KEY);
    assert!(resumed.is_ok(), "{resumed:?}");
    Record::set_state(&mut env.conn, &sid, prw_sessions::Session::Ended).unwrap();
    let lines = ended.follow(&env.reg, &mut env.conn, &run, &data, T0 + 1060);
    assert!(!lines.is_empty(), "{lines:?}");

    let new_pr = Picture {
        mine: true,
        ticket: KEY.parse().ok(),
        merged: true,
        closed: true,
        ..Picture::default()
    };
    keep::Keep::on(&env.conn)
        .put_picture(
            PR,
            "orders#168",
            T0 + 1200,
            &serde_json::to_string(&new_pr).unwrap(),
        )
        .unwrap();
    env.conn
        .write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, by, why) VALUES (?1, ?2, 'merged', 1, ?3, 'check', 'merged')",
                prw_store::store::params![PR, "orders#168", T0 + 1200],
            )
        })
        .unwrap();
    Record::set_state(&mut env.conn, &sid, prw_sessions::Session::Ended).unwrap();
    let prs_after = TicketPrs::read(&env.conn);
    assert!(ended.of(&env.conn, &prs_after, KEY).is_none());
}

#[test]
fn answering_question_in_chat_unparks_parked_ticket_and_resumes_ended_session() {
    use std::sync::Arc;

    use prw_store::chat::Chat;
    use prw_store::door::ParkedLine;

    use crate::words::Words;

    let data = default_rows();
    let mut env = Env::new("parked-answered", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    Words {
        session: SESSION,
        key: KEY,
    }
    .ask(&env.reg, &mut env.conn, "No code needed?", &[], T0 + 10)
    .unwrap();
    ParkedLine {
        tbl: TABLE,
        key: KEY,
        line: "the watch looked at it 3 times",
    }
    .park(&mut env.conn)
    .unwrap();

    let chat = Chat::find_open(&env.conn, &json!({"key": KEY}))
        .unwrap()
        .unwrap();
    let reg = Arc::new(env.reg.clone());
    let (dir, conn) = (&env.dir, &mut env.conn);
    with_run(dir, 1, |run, ended| {
        Question::replied_in(&reg, &Direct::on(conn), run, &chat.id, T0 + 20).unwrap();
        assert_eq!(Question::asked(conn, KEY), None);
        assert!(!Ticket::of(conn, KEY).is_parked());
        let prs = TicketPrs::read(conn);
        assert!(ended.of(conn, &prs, KEY).is_none());
    });
}

#[test]
fn answering_question_in_chat_resumes_unparked_ended_plan_session() {
    use std::sync::Arc;

    use prw_store::chat::Chat;

    use crate::words::Words;

    let data = default_rows();
    let mut env = Env::new("unparked-answered", false, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    Words {
        session: SESSION,
        key: KEY,
    }
    .ask(&env.reg, &mut env.conn, "Which repo?", &[], T0 + 10)
    .unwrap();

    let chat = Chat::find_open(&env.conn, &json!({"key": KEY}))
        .unwrap()
        .unwrap();
    let reg = Arc::new(env.reg.clone());
    let (dir, conn) = (&env.dir, &mut env.conn);
    with_run(dir, 1, |run, ended| {
        Question::replied_in(&reg, &Direct::on(conn), run, &chat.id, T0 + 20).unwrap();
        assert_eq!(Question::asked(conn, KEY), None);
        let prs = TicketPrs::read(conn);
        assert!(ended.of(conn, &prs, KEY).is_none());
    });
}

#[test]
fn stopping_ended_or_parked_ticket_moves_to_stopped_unparks_and_clears_ended() {
    use std::sync::Arc;

    use prw_store::door::ParkedLine;

    let data = default_rows();
    let mut env = Env::new("stop-ended", false, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    let reg = Arc::new(env.reg.clone());
    let (dir, conn) = (&env.dir, &mut env.conn);
    with_run(dir, 0, |run, ended| {
        let prs = TicketPrs::read(conn);
        assert!(ended.of(conn, &prs, KEY).is_some());
        run.stop_in(&reg, &Direct::on(conn), KEY, None, T0 + 30)
            .unwrap();
        let ticket = Ticket::of(conn, KEY);
        assert_eq!(ticket.step(), Some(Step::Stopped));
        assert!(!ticket.is_parked());
        assert!(ended.of(conn, &prs, KEY).is_none());
        assert!(ended.line(conn, &prs, KEY).is_none());
    });

    let mut env_parked = Env::new("stop-parked", false, &data);
    env_parked.plan_step(KEY, SESSION, CLAUDE);
    ParkedLine {
        tbl: TABLE,
        key: KEY,
        line: "the watch looked at it 3 times",
    }
    .park(&mut env_parked.conn)
    .unwrap();
    let reg_parked = Arc::new(env_parked.reg.clone());
    let (dir_p, conn_p) = (&env_parked.dir, &mut env_parked.conn);
    with_run(dir_p, 0, |run, ended| {
        run.stop_in(&reg_parked, &Direct::on(conn_p), KEY, None, T0 + 30)
            .unwrap();
        let ticket = Ticket::of(conn_p, KEY);
        assert_eq!(ticket.step(), Some(Step::Stopped));
        assert!(!ticket.is_parked());
        let prs = TicketPrs::read(conn_p);
        assert!(ended.of(conn_p, &prs, KEY).is_none());
    });
}

#[test]
fn a_ticket_whose_questions_cannot_be_read_is_neither_started_again_nor_said_to_go_on() {
    let data = default_rows();
    let mut env = Env::new("questions-unread", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    let questions = |conn: &Db, text: &str| {
        keep::Keep::on(conn)
            .note_put(prw_pr::engine::QUESTIONS, KEY, text)
            .unwrap();
    };

    let (dir, reg, conn) = (&env.dir, &env.reg, &mut env.conn);
    with_run(dir, 1, |run, ended| {
        questions(conn, "[");
        let lines = ended.follow(reg, conn, run, &data, T0 + 60);
        assert_eq!(lines, Vec::<String>::new(), "not started again");

        questions(conn, "[]");
        let lines = ended.follow(reg, conn, run, &data, T0 + 120);
        assert!(lines[0].contains("started again"), "{lines:?}");
        Record::set_state(
            conn,
            &SESSION.parse().unwrap(),
            prw_sessions::Session::Ended,
        )
        .unwrap();
        let lines = ended.follow(reg, conn, run, &data, T0 + 360);
        assert!(lines[0].contains("ended a second time"), "{lines:?}");

        questions(conn, "[");
        ended.follow(reg, conn, run, &data, T0 + 420);
    });
    assert_eq!(env.errors().len(), 1, "its end is still an error");
}

#[test]
fn a_delivered_tickets_ended_session_is_not_resumed_while_the_pull_requests_cannot_be_read() {
    let data = default_rows();
    let mut env = Env::new("prs-unread", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    let merged = prw_pr::picture::Picture {
        mine: true,
        ticket: KEY.parse().ok(),
        merged: true,
        closed: true,
        ..prw_pr::picture::Picture::default()
    };
    keep::Keep::on(&env.conn)
        .put_picture(
            prw_pr::engine::PR,
            "orders#167",
            T0,
            &serde_json::to_string(&merged).unwrap(),
        )
        .unwrap();

    let (dir, reg, conn) = (&env.dir, &env.reg, &mut env.conn);
    with_run(dir, 0, |run, ended| {
        let follow = |conn: &mut Db| ended.follow(reg, conn, run, &data, T0 + 60);
        assert_eq!(follow(conn), Vec::<String>::new(), "delivered");

        prw_store::testhelp::TestDb::rename_table(&dir.db(), "pictures", "pictures_gone").unwrap();
        let (lines, logged) = log::captured(|| follow(conn));
        assert_eq!(lines, Vec::<String>::new());
        assert_eq!(
            logged,
            ["resuming ended sessions waits: the pull requests cannot be read: pr-watch.db: no such table: pictures"]
        );
    });
}

#[test]
fn resume_at_build_or_test_with_unread_session_starts_build_session() {
    let data = default_rows();
    for (name, extra_events) in [
        (
            "build",
            &[("written", "session:p"), ("build_it", "you")][..],
        ),
        (
            "test",
            &[
                ("written", "session:p"),
                ("build_it", "you"),
                ("test", "session:p"),
            ][..],
        ),
    ] {
        let mut env = Env::new(&format!("unread-{name}"), false, &data);
        env.plan_step(KEY, SESSION, CLAUDE);
        for &(event, by) in extra_events {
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
        damage_session(&env.conn, SESSION);

        let (dir, conn) = (&env.dir, &mut env.conn);
        with_run(dir, 1, |run, ended| {
            ended.resume_in(&Direct::on(conn), run, KEY).unwrap();
            assert_eq!(ended.of(conn, &TicketPrs::read(conn), KEY), None, "{name}");
        });

        let live = Ticket::of(&env.conn, KEY).sessions(&env.conn).unwrap();
        assert_eq!(live.len(), 1, "{name}: {live:?}");
        assert_eq!(live[0].kind, Kind::Build, "{name}");
    }
}

#[test]
fn pressing_resume_on_parked_plan_or_build_unparks_and_resumes_while_follow_does_not() {
    use prw_core::table::Who;
    use prw_store::door::ParkedLine;

    let data = default_rows();
    for (name, extra_events) in [
        ("plan", &[][..]),
        (
            "build",
            &[("written", "session:p"), ("build_it", "you")][..],
        ),
    ] {
        let mut env = Env::new(&format!("parked-resume-{name}"), true, &data);
        env.plan_step(KEY, SESSION, CLAUDE);
        env.plant_conversation(CLAUDE);
        for &(event, by) in extra_events {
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
        ParkedLine {
            tbl: TABLE,
            key: KEY,
            line: "the watch closed a stuck session",
        }
        .park(&mut env.conn)
        .unwrap();

        let reg = Arc::new(env.reg.clone());
        let (dir, conn) = (&env.dir, &mut env.conn);
        with_run(dir, 1, |run, ended| {
            let auto = ended.follow(&reg, conn, run, &data, T0 + 60);
            assert!(auto.is_empty(), "{name}: follow never auto-resumes parked");
            assert!(Ticket::of(conn, KEY).is_parked(), "{name}: stays parked");

            let resumed = run
                .start_by_in(&reg, &Direct::on(conn), KEY, None, Who::You, T0 + 70)
                .unwrap();
            assert!(resumed.contains("resumed"), "{name}: {resumed}");
            assert!(!Ticket::of(conn, KEY).is_parked(), "{name}: unparked");
        });
    }
}

#[test]
fn failed_resume_on_parked_fresh_plan_keeps_park_state() {
    use prw_store::door::ParkedLine;

    let data = default_rows();
    let mut env = Env::new("parked-resume-fail-fresh", true, &data);
    for event in ["read", "plan"] {
        Call {
            tbl: TABLE,
            key: KEY,
            event,
            by: if event == "read" { "you" } else { "session:p" },
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut env.conn, &env.reg, T0)
        .unwrap();
    }
    Work {
        repo: "orders".into(),
        folder: env.folder.display().to_string(),
        branch: String::new(),
    }
    .keep(&mut env.conn, KEY)
    .unwrap();
    let park_why = "the watch closed a stuck session";
    ParkedLine {
        tbl: TABLE,
        key: KEY,
        line: park_why,
    }
    .park(&mut env.conn)
    .unwrap();

    let parts = parts_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
    let branches = branches_named(1, &[]);
    let ticket_run = TicketRun {
        branches: Some(&branches),
        ..parts.run(&env.dir, None)
    };
    let ended = Ended {
        state_dir: &env.dir,
    };

    let err = ended
        .resume_in(&Direct::on(&mut env.conn), &ticket_run, KEY)
        .unwrap_err();
    assert!(err.to_string().contains("exit 1"), "{err}");

    let ticket = Ticket::of(&env.conn, KEY);
    assert!(ticket.is_parked());
    assert_eq!(ticket.why(), Some(park_why));
    assert!(ended
        .parked_resumable(&env.conn, &TicketPrs::read(&env.conn), KEY)
        .is_some());
}

#[test]
fn failed_resume_on_parked_goes_on_keeps_park_state_and_restarted() {
    use prw_store::door::ParkedLine;

    let data = default_rows();
    let mut env = Env::new("parked-resume-fail-goes-on", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    Record::set_restarted(&mut env.conn, &sid, true).unwrap();
    let park_why = "the watch closed a stuck session";
    ParkedLine {
        tbl: TABLE,
        key: KEY,
        line: park_why,
    }
    .park(&mut env.conn)
    .unwrap();

    let parts = parts_starting(1, || Err(StartError::EndedAtOnce("exit 1".into())));
    let ticket_run = parts.run(&env.dir, None);
    let ended = Ended {
        state_dir: &env.dir,
    };

    let err = ended
        .resume_in(&Direct::on(&mut env.conn), &ticket_run, KEY)
        .unwrap_err();
    assert!(err.to_string().contains("exit 1"), "{err}");

    let ticket = Ticket::of(&env.conn, KEY);
    assert!(ticket.is_parked());
    assert_eq!(ticket.why(), Some(park_why));
    let kept = ticket.last_session(&env.conn).unwrap().unwrap();
    assert!(kept.restarted);
}

#[cfg(unix)]
#[test]
fn handover_resume_clears_restarted_on_both_sessions_and_reports_new_id() {
    use std::os::unix::fs::PermissionsExt;

    let data = default_rows();
    let mut env = Env::new("handover-resume-clears-restarted", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    let prior_sid: prw_types::SessionId = SESSION.parse().unwrap();
    Record::set_restarted(&mut env.conn, &prior_sid, true).unwrap();

    let bin = env.path.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    for (name, body) in [
        ("claude", "#!/bin/sh\necho ok\n"),
        ("agy", "#!/bin/sh\necho 'Gemini 4 Neon'\n"),
    ] {
        let path = bin.join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    prw_core::config::Settings::put(&env.dir, &["sessions", "usage_fallback"], json!(true))
        .unwrap();
    prw_store::keep::Keep::on(&env.conn)
        .note_put("plan-until", "claude", "9999999999")
        .unwrap();

    let parts = parts_starting(1, || Ok(()));
    let ticket_run = parts.run(&env.dir, None);
    let ended = Ended {
        state_dir: &env.dir,
    };

    let reply = ended.resume_in(&Direct::on(&mut env.conn), &ticket_run, KEY);

    match prev_path {
        Some(value) => std::env::set_var("PATH", value),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(value) => std::env::set_var("PRW_PLACES", value),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();

    let reply = reply.unwrap();
    let live = Ticket::of(&env.conn, KEY)
        .last_session(&env.conn)
        .unwrap()
        .unwrap();
    assert_ne!(live.id, prior_sid);
    assert_eq!(live.continued_from.as_ref(), Some(&prior_sid));
    assert!(!live.restarted);
    assert!(
        !Record::get(&env.conn, &prior_sid)
            .unwrap()
            .unwrap()
            .restarted
    );
    assert_eq!(
        reply,
        format!("{KEY}: resumed, session {} goes on", live.id)
    );
}

#[test]
fn follow_marks_restarted_on_active_session_when_pick_up_starts_a_new_session() {
    let data = default_rows();
    for (name, kind, has_conversation) in [
        ("build-from-plan", Kind::Plan, true),
        ("build-from-plan-without-conversation", Kind::Plan, false),
    ] {
        let mut env = Env::new(&format!("again-active-{name}"), true, &data);
        let prior_id = if kind == Kind::Plan {
            SESSION
        } else {
            "PRJ-1849-orders-build-old"
        };
        env.plan_step(KEY, prior_id, CLAUDE);
        if kind == Kind::Build {
            env.conn
                .write(|tx| {
                    tx.exec(
                        "UPDATE sessions SET kind = 'build', job = 'build' WHERE id = ?1",
                        [prior_id],
                    )
                })
                .unwrap();
        }
        if has_conversation {
            env.plant_conversation(CLAUDE);
        }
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

        let prior_sid: prw_types::SessionId = prior_id.parse().unwrap();
        let (dir, reg, conn) = (&env.dir, &env.reg, &mut env.conn);
        with_run(dir, 1, |run, ended| {
            let lines = ended.follow(reg, conn, run, &data, T0 + 60);
            assert_eq!(lines.len(), 1, "{name}: {lines:?}");
            assert!(lines[0].contains("started again"), "{name}: {lines:?}");

            let active = Ticket::of(conn, KEY).last_session(conn).unwrap().unwrap();
            assert_ne!(active.id, prior_sid, "{name}");
            assert!(active.restarted, "{name}: active must be marked restarted");
            assert!(
                Record::get(conn, &prior_sid).unwrap().unwrap().restarted,
                "{name}: prior must be marked restarted"
            );

            Record::set_state(conn, &active.id, prw_sessions::Session::Ended).unwrap();
            let second = ended.follow(reg, conn, run, &data, T0 + 360);
            assert_eq!(second.len(), 1, "{name}: {second:?}");
            assert!(
                second[0].contains("ended a second time"),
                "{name}: {second:?}"
            );
        });
    }
}

#[cfg(unix)]
#[test]
fn unread_handover_resume_clears_restarted_on_started_session() {
    use prw_store::door::ParkedLine;
    use std::os::unix::fs::PermissionsExt;

    let data = default_rows();
    let mut env = Env::new("unread-handover-clears-restarted", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    let prior_sid: prw_types::SessionId = SESSION.parse().unwrap();
    Record::set_restarted(&mut env.conn, &prior_sid, true).unwrap();
    for (event, by, at) in [
        ("all_merged", "check", T0 + 5),
        ("reopened", "you", T0 + 10),
    ] {
        Call {
            tbl: TABLE,
            key: KEY,
            event,
            by,
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut env.conn, &env.reg, at)
        .unwrap();
    }
    ParkedLine {
        tbl: TABLE,
        key: KEY,
        line: "the watch closed a stuck session",
    }
    .park(&mut env.conn)
    .unwrap();
    let ended = Ended {
        state_dir: &env.dir,
    };
    assert_eq!(
        ended.parked_resumable(&env.conn, &TicketPrs::read(&env.conn), KEY),
        Some(EndedSession::Unread)
    );

    let bin = env.path.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    for (name, body) in [
        ("claude", "#!/bin/sh\necho ok\n"),
        ("agy", "#!/bin/sh\necho 'Gemini 4 Neon'\n"),
    ] {
        let path = bin.join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    prw_core::config::Settings::put(&env.dir, &["sessions", "usage_fallback"], json!(true))
        .unwrap();
    prw_store::keep::Keep::on(&env.conn)
        .note_put("plan-until", "claude", "9999999999")
        .unwrap();

    let parts = parts_starting(1, || Ok(()));
    let ticket_run = parts.run(&env.dir, None);

    let reply = ended.resume_in(&Direct::on(&mut env.conn), &ticket_run, KEY);

    match prev_path {
        Some(value) => std::env::set_var("PATH", value),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(value) => std::env::set_var("PRW_PLACES", value),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();

    reply.unwrap();
    let live = Ticket::of(&env.conn, KEY)
        .last_session(&env.conn)
        .unwrap()
        .unwrap();
    assert_ne!(live.id, prior_sid);
    assert_eq!(live.continued_from.as_ref(), Some(&prior_sid));
    assert!(!live.restarted);
    assert!(!Ticket::of(&env.conn, KEY).is_parked());
}

#[test]
fn begin_plan_go_on_last_clears_restarted_on_session() {
    let data = default_rows();
    let mut env = Env::new("begin-plan-clears-restarted", true, &data);
    env.plan_step(KEY, SESSION, CLAUDE);
    env.plant_conversation(CLAUDE);
    let sid: prw_types::SessionId = SESSION.parse().unwrap();
    Record::set_restarted(&mut env.conn, &sid, true).unwrap();

    let parts = parts_starting(1, || Ok(()));
    let ticket_run = parts.run(&env.dir, None);
    let said = ticket_run
        .begin_plan_in(&Direct::on(&mut env.conn), KEY, &data["rows"][0])
        .unwrap();
    assert!(said.contains("goes on"), "{said}");
    assert!(!Record::get(&env.conn, &sid).unwrap().unwrap().restarted);
}

#[cfg(unix)]
#[test]
fn ended_resume_starts_fresh_agy_build_instead_of_resuming_dead_claude_fallback() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{Arc, Mutex};

    let data = default_rows();
    let mut env = Env::new("resume-dead-claude-fallback", false, &data);
    for (event, by) in [
        ("read", "you"),
        ("plan", "session:p"),
        ("written", "session:p"),
        ("build_it", "you"),
    ] {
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
    Work {
        repo: "orders".into(),
        folder: env.folder.display().to_string(),
        branch: "feature/PRJ-1849".into(),
    }
    .keep(&mut env.conn, KEY)
    .unwrap();
    let fallback_id: prw_types::SessionId = "PRJ-1849-orders-build-claude".parse().unwrap();
    let record = Record {
        kind: Kind::Build,
        key: prw_sessions::SessionKey::parse(KEY),
        job: "build".into(),
        host: Some(fallback_id.clone()),
        folder: env.folder.display().to_string(),
        conversation: CLAUDE.parse().ok(),
        cli: prw_core::cli::Cli::Claude,
        continued_from: Some("PRJ-1849-orders-build".parse().unwrap()),
        state: "ended".into(),
        began: T0,
        since: T0,
        ..Record::new(fallback_id.clone())
    };
    Record::claim(&mut env.conn, &record, false).unwrap();
    Record::set_state(&mut env.conn, &fallback_id, prw_sessions::Session::Ended).unwrap();
    env.plant_conversation(CLAUDE);

    let bin = env.path.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    for (name, body) in [
        ("claude", "#!/bin/sh\necho '{\"loggedIn\":true}'\n"),
        ("agy", "#!/bin/sh\necho 'gemini-4-neon  Gemini Neon'\n"),
    ] {
        let path = bin.join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    prw_core::config::Settings::put(&env.dir, &["sessions", "cli"], json!("agy")).unwrap();
    prw_core::config::Settings::put(&env.dir, &["sessions", "usage_fallback"], json!(false))
        .unwrap();

    let cmds: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
    let cmds_in = Arc::clone(&cmds);
    let expected_dir = env.folder.clone();
    let mut parts = RunParts::new();
    parts.sessions.expect_list().returning(Vec::new);
    parts
        .sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    parts
        .sessions
        .expect_start()
        .times(1)
        .withf(move |_id, _job, setup, cmd| {
            cmds_in.lock().unwrap().push(cmd.to_vec());
            setup.dir.as_deref() == Some(expected_dir.as_path())
        })
        .returning(|_, _, _, _| Ok(()));
    parts.programs = crate::runparts::programs_with("agy");
    let ticket_run = parts.run(&env.dir, None);
    let ended = Ended {
        state_dir: &env.dir,
    };

    let reply = ended.resume_in(&Direct::on(&mut env.conn), &ticket_run, KEY);

    match prev_path {
        Some(value) => std::env::set_var("PATH", value),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(value) => std::env::set_var("PRW_PLACES", value),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();

    reply.unwrap();
    let started_cmds = cmds.lock().unwrap();
    assert_eq!(started_cmds.len(), 1);
    assert!(
        !started_cmds[0].iter().any(|arg| arg == "--resume"),
        "must not invoke claude --resume: {:?}",
        started_cmds[0]
    );
    let live = Ticket::of(&env.conn, KEY)
        .last_session(&env.conn)
        .unwrap()
        .unwrap();
    assert_eq!(live.cli, prw_core::cli::Cli::Agy);
    assert_ne!(live.id, fallback_id);
}
