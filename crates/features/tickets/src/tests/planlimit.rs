use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::session::StartError;
use prw_sessions::record::{Claim, Record};
use prw_sessions::{Session, SessionKey};

use super::*;

const SIX_PM: &str = "2025-11-02T18:00:00Z";
const NINE_PM: &str = "2025-11-02T21:00:00Z";
const SAID: &str = "You've hit your session limit · resets 9pm (UTC)";
const PLACES: [&str; 3] = ["PATH", "PRW_PLACES", "HOME"];

fn at(text: &str) -> i64 {
    clock::parse(text).unwrap()
}

struct Limited {
    dir: PathBuf,
    state_dir: StateDir,
    conn: Db,
    session: Record,
    places: Vec<(&'static str, Option<OsString>)>,
}

impl Limited {
    fn new(name: &str, said: &str, other_program: bool) -> Self {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let dir = fresh_dir(&format!("prw-check-limit-{name}"));
        let state_dir = StateDir::new(dir.join("state"));
        std::fs::create_dir_all(&state_dir).unwrap();
        Settings::put(&state_dir, &["sessions", "usage_fallback"], json!(true)).unwrap();
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        if other_program {
            let agy = bin.join("agy");
            std::fs::write(&agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
            std::fs::set_permissions(&agy, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let places = PLACES
            .iter()
            .map(|place| (*place, std::env::var_os(place)))
            .collect();
        std::env::set_var("PATH", &bin);
        std::env::set_var("PRW_PLACES", &bin);
        std::env::set_var("HOME", &dir);
        Providers::clear_cache();
        let skill = state_dir.session_skills().join("skills/prw-pr-implement");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(
            skill.join("SKILL.md"),
            "---\nname: prw-pr-implement\n---\nbody\n",
        )
        .unwrap();
        let mut conn = prw_store::store::open(&state_dir.db()).unwrap();
        let session = Self::build_session(&dir, &mut conn);
        Self::log_ends_on(&dir, &session, said);
        Self {
            dir,
            state_dir,
            conn,
            session,
            places,
        }
    }

    fn build_session(dir: &Path, conn: &mut Db) -> Record {
        let work = dir.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let session = Record {
            kind: Kind::Build,
            key: SessionKey::parse("PRJ-55"),
            job: "build".into(),
            conversation: Some("conv-limit".parse().unwrap()),
            state: "starting".into(),
            cli: Cli::Claude,
            folder: work.display().to_string(),
            ..Record::new("PRJ-55-build".parse().unwrap())
        };
        assert_eq!(
            Record::claim(conn, &session, false).unwrap(),
            Claim::Placed(session.id.clone())
        );
        Record::set_state(conn, &session.id, Session::Working).unwrap();
        session
    }

    fn log_ends_on(dir: &Path, session: &Record, said: &str) {
        let slug: String = session
            .folder
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let logs = dir.join(".claude/projects").join(slug);
        std::fs::create_dir_all(&logs).unwrap();
        let answer = json!({
            "type": "assistant",
            "timestamp": SIX_PM,
            "isApiErrorMessage": true,
            "message": {"role": "assistant", "content": [{"type": "text", "text": said}]},
        });
        std::fs::write(logs.join("conv-limit.jsonl"), format!("{answer}\n")).unwrap();
    }

    fn check(&mut self, now: i64, setup: impl FnOnce(&mut MockSessions)) -> Vec<String> {
        let conn = &mut self.conn;
        let quiet_docker = |sessions: &mut MockSessions, programs: &mut MockPrograms| {
            setup(sessions);
            programs
                .expect_docker_prune()
                .returning(|_| Ok(String::new()));
        };
        with_check_mocks(&self.state_dir, now, quiet_docker, |check| {
            let live = Record::live(conn).unwrap();
            Check::handover_limited(conn, &check.run.launcher(), &live, now)
        })
    }

    fn held_until(&self) -> Option<i64> {
        PlanHold::until(&self.conn, Cli::Claude, at(SIX_PM)).unwrap()
    }

    fn state(&self) -> String {
        Record::get(&self.conn, &self.session.id)
            .unwrap()
            .unwrap()
            .state
    }
}

impl Drop for Limited {
    fn drop(&mut self) {
        for (place, was) in &self.places {
            match was {
                Some(value) => std::env::set_var(place, value),
                None => std::env::remove_var(place),
            }
        }
        Providers::clear_cache();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn starts_nothing(sessions: &mut MockSessions) {
    sessions.expect_start().times(0);
    sessions.expect_end().times(0);
    sessions.expect_screen().returning(|_| Ok(json!({})));
}

#[test]
fn with_no_other_program_every_start_waits_for_the_named_reset_and_one_line_says_so() {
    let mut w = Limited::new("alone", SAID, false);
    let first = w.check(at(SIX_PM) + 60, starts_nothing);
    assert_eq!(
        first,
        ["PRJ-55: Claude Code hit its limit, goes on after 21:00 UTC"]
    );
    assert_eq!(w.held_until(), Some(at(NINE_PM)));
    assert_eq!(w.state(), "working");

    let second = w.check(at(SIX_PM) + 120, starts_nothing);
    assert!(second.is_empty(), "{second:?}");
    assert_eq!(w.held_until(), Some(at(NINE_PM)));
}

#[test]
fn a_session_handed_to_the_other_program_holds_the_first_one_until_the_named_reset() {
    let mut w = Limited::new("handed", SAID, true);
    let lines = w.check(at(SIX_PM) + 60, |sessions| {
        sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        sessions.expect_end().returning(|_| Ok(()));
        sessions
            .expect_info()
            .returning(|_| Err(prw_core::session::ClientError::NotRunning(String::new())));
    });
    assert_eq!(
        lines,
        [format!(
            "PRJ-55: Claude Code hit its limit ({SAID}), continued as PRJ-55-build-agy"
        )]
    );
    assert_eq!(w.held_until(), Some(at(NINE_PM)));
}

#[test]
fn a_failed_hand_over_is_said_once_leaves_the_session_live_and_holds_until_the_reset() {
    let mut w = Limited::new("failed", SAID, true);
    let agy_down = |sessions: &mut MockSessions| {
        sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Err(StartError::EndedAtOnce("agy down".into())));
        sessions.expect_end().times(0);
    };
    let first = w.check(at(SIX_PM) + 60, agy_down);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].contains("PRJ-55:"), "{}", first[0]);
    assert!(first[0].contains("could not go on with"), "{}", first[0]);
    assert!(first[0].contains("agy down"), "{}", first[0]);
    assert_eq!(w.state(), "working");
    assert_eq!(w.held_until(), Some(at(NINE_PM)));

    let second = w.check(at(SIX_PM) + 120, agy_down);
    assert!(second.is_empty(), "{second:?}");
}

#[test]
fn a_limit_whose_reset_has_passed_hands_nothing_over_and_holds_nothing() {
    let mut w = Limited::new("passed", SAID, true);
    let lines = w.check(at(NINE_PM), starts_nothing);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(w.held_until(), None);
}

#[test]
fn a_limit_that_names_no_time_holds_for_an_hour_from_its_own_time() {
    let mut w = Limited::new("no-time", "You've hit your session limit", false);
    w.check(at(SIX_PM) + 40 * 60, starts_nothing);
    assert_eq!(w.held_until(), Some(at("2025-11-02T19:00:00Z")));
}

#[test]
fn a_later_hold_that_stands_is_never_shortened() {
    let mut w = Limited::new("later", SAID, false);
    let monday = at("2025-11-03T08:00:00Z");
    PlanHold::set(&w.conn, Cli::Claude, monday).unwrap();
    w.check(at(SIX_PM) + 60, starts_nothing);
    assert_eq!(w.held_until(), Some(monday));
}

#[test]
fn a_fable_limit_leaves_the_plan_alone() {
    let mut w = Limited::new("fable", "You've reached your Fable limit.", false);
    w.check(at(SIX_PM) + 60, starts_nothing);
    assert_eq!(w.held_until(), None);
    assert_eq!(
        prw_store::fable::Fable::limited_until(&w.conn, at(SIX_PM)),
        Some(at("2025-11-02T19:00:00Z"))
    );
}

#[test]
fn the_errors_line_promises_to_go_on_only_when_the_limit_names_its_reset() {
    for (name, said, hint) in [
        (
            "hint-named",
            SAID,
            "Reviews and tickets go on by themselves after 21:00 UTC.",
        ),
        (
            "hint-guessed",
            "You've hit your monthly spend limit · /usage-credits to raise it",
            "PR Watch tries again after 19:00 UTC.",
        ),
    ] {
        let mut w = Limited::new(name, said, false);
        w.check(at(SIX_PM) + 60, starts_nothing);
        let hints: Vec<String> = prw_errors::Record::list(&w.conn, true)
            .unwrap()
            .into_iter()
            .filter_map(|one| one.fix_hint)
            .collect();
        assert_eq!(hints, [hint]);
    }
}
