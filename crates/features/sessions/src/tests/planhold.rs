use std::ffi::OsString;
use std::path::{Path, PathBuf};

use prw_core::cli::provider::MockProvider;
use prw_core::cli::providers::Providers;
use prw_core::cli::reset::Reset;
use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_pr::planwait::PlanWait;
use prw_store::check::{AutoBranch, AutoWork, Round};
use prw_store::fable::Fable;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::record::{Claim, Record};
use crate::Session;

use super::PlanHold;

const SIX_PM: &str = "2025-11-02T18:00:00Z";
const NINE_PM: &str = "2025-11-02T21:00:00Z";
const SAID: &str = "You've hit your session limit · resets 9pm (UTC)";
const PR_KEY: &str = "orders#171";
const PLACES: [&str; 3] = ["PATH", "PRW_PLACES", "HOME"];

fn at(text: &str) -> i64 {
    clock::parse(text).unwrap()
}

struct PrLimited {
    dir: PathBuf,
    state_dir: StateDir,
    conn: Db,
    session: Record,
    places: Vec<(&'static str, Option<OsString>)>,
}

impl PrLimited {
    fn new(name: &str, kind: Kind, said: &str, other_program: bool) -> Self {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let dir = prw_types::fresh_dir(&format!("prw-planhold-{name}"));
        let state_dir = StateDir::new(dir.join("state"));
        std::fs::create_dir_all(&state_dir).unwrap();
        let skill = state_dir.session_skills().join("skills/prw-pr-check");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-check\n---\n").unwrap();
        Settings::put(&state_dir, &["sessions", "usage_fallback"], json!(true)).unwrap();
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        if other_program {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let agy = bin.join("agy");
                std::fs::write(&agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
                std::fs::set_permissions(&agy, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            #[cfg(windows)]
            {
                let agy = bin.join("agy.cmd");
                std::fs::write(&agy, "@echo Gemini 4 Neon\r\n").unwrap();
            }
        }
        let places = PLACES
            .iter()
            .map(|place| (*place, std::env::var_os(place)))
            .collect();
        std::env::set_var("PATH", &bin);
        std::env::set_var("PRW_PLACES", &bin);
        std::env::set_var("HOME", &dir);
        Providers::clear_cache();
        let mut conn = store::open(&state_dir.db()).unwrap();
        let session = Self::pr_session(&dir, &mut conn, kind);
        Self::log_ends_on(&dir, &session, said, SIX_PM);
        Self {
            dir,
            state_dir,
            conn,
            session,
            places,
        }
    }

    fn pr_session(dir: &Path, conn: &mut Db, kind: Kind) -> Record {
        let work = dir.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let id = format!("orders-171-{}", kind.word());
        let session = Record {
            kind,
            pr: PR_KEY.into(),
            job: kind.word().into(),
            conversation: Some("conv-pr-limit".parse().unwrap()),
            state: "starting".into(),
            cli: Cli::Claude,
            folder: work.display().to_string(),
            ..Record::new(id.parse().unwrap())
        };
        assert_eq!(
            Record::claim(conn, &session, false).unwrap(),
            Claim::Placed(session.id.clone())
        );
        Record::set_state(conn, &session.id, Session::Working).unwrap();
        session
    }

    fn log_ends_on(dir: &Path, session: &Record, said: &str, when: &str) {
        let slug: String = session
            .folder
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let logs = dir.join(".claude/projects").join(slug);
        std::fs::create_dir_all(&logs).unwrap();
        let answer = json!({
            "type": "assistant",
            "timestamp": when,
            "isApiErrorMessage": true,
            "message": {"role": "assistant", "content": [{"type": "text", "text": said}]},
        });
        std::fs::write(logs.join("conv-pr-limit.jsonl"), format!("{answer}\n")).unwrap();
    }

    fn step(&mut self, now: i64, setup: impl FnOnce(&mut MockSessions)) -> Vec<String> {
        let mut sessions = MockSessions::new();
        setup(&mut sessions);
        let mut programs = MockPrograms::new();
        programs
            .expect_docker_prune()
            .returning(|_| Ok(String::new()));
        let claude = MockProvider::new();
        let notifier = MockNotifier::new();
        let reg = Registry::default();
        let mut found: Vec<()> = Vec::new();
        let pictures: Vec<()> = Vec::new();
        let mut round = Round {
            state_dir: &self.state_dir,
            conn: &mut self.conn,
            registry: &reg,
            now,
            settings: Settings::of(&self.state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            repos: &[],
            failed: &[],
            cut_prs: &[],
            left_behind: Vec::new(),
            main_shas: Round::no_shas(),
            jira_me: None,
            jira_updated: None,
            pictures: &pictures,
            found: &mut found,
        };
        PlanHold::handover_pr_sessions(&mut round, &sessions, &programs, &claude, &notifier)
    }
}

impl Drop for PrLimited {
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
}

#[test]
fn a_check_session_at_a_named_limit_with_one_program_keeps_the_hold_and_the_pr_note_once() {
    let mut w = PrLimited::new("check-one", Kind::Check, SAID, false);
    let first = w.step(at(SIX_PM) + 60, starts_nothing);
    assert_eq!(
        first,
        ["orders #171: Claude Code hit its limit, goes on after 21:00 UTC"]
    );
    assert_eq!(
        PlanHold::until(&w.conn, Cli::Claude, at(SIX_PM)).unwrap(),
        Some(at(NINE_PM))
    );
    assert_eq!(
        PlanWait::read(&w.conn, PR_KEY).unwrap(),
        Some(PlanWait {
            noted: at(SIX_PM) + 60,
            until: at(NINE_PM),
            guessed: false,
        })
    );

    let second = w.step(at(SIX_PM) + 120, starts_nothing);
    assert!(second.is_empty(), "{second:?}");
}

#[test]
fn a_check_session_handed_to_the_other_program_closes_the_old_one_and_clears_the_pr_note() {
    let mut w = PrLimited::new("check-other", Kind::Check, SAID, true);
    PlanWait::keep(&w.conn, PR_KEY, at(SIX_PM), Reset::Named(at(NINE_PM))).unwrap();
    let lines = w.step(at(SIX_PM) + 60, |sessions| {
        sessions
            .expect_start()
            .times(1)
            .returning(|_, _, _, _| Ok(()));
        sessions.expect_end().times(1).returning(|_| Ok(()));
        sessions
            .expect_info()
            .returning(|_| Err(prw_core::session::ClientError::NotRunning(String::new())));
    });
    assert_eq!(
        lines,
        [format!(
            "orders #171: Claude Code hit its limit ({SAID}), continued as orders-171-check-agy"
        )]
    );
    assert_eq!(PlanWait::read(&w.conn, PR_KEY).unwrap(), None);
}

#[test]
fn a_guessed_limit_moves_the_pr_count_by_an_hour_once() {
    let mut w = PrLimited::new(
        "check-guessed",
        Kind::Check,
        "You've hit your session limit",
        false,
    );
    w.step(at(SIX_PM) + 60, starts_nothing);
    let first = PlanWait::read(&w.conn, PR_KEY).unwrap().unwrap();
    assert_eq!(first.until, at("2025-11-02T19:00:00Z"));
    assert!(first.guessed);

    PrLimited::log_ends_on(
        &w.dir,
        &w.session,
        "You've hit your session limit",
        "2025-11-02T19:05:00Z",
    );
    w.step(at("2025-11-02T19:06:00Z"), starts_nothing);
    let second = PlanWait::read(&w.conn, PR_KEY).unwrap().unwrap();
    assert_eq!(second, first);
}

#[test]
fn a_fable_limit_on_a_pr_session_sets_no_wait_and_no_pr_note() {
    let mut w = PrLimited::new(
        "check-fable",
        Kind::Check,
        "You've reached your Fable limit.",
        false,
    );
    let lines = w.step(at(SIX_PM) + 60, starts_nothing);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        PlanHold::until(&w.conn, Cli::Claude, at(SIX_PM)).unwrap(),
        None
    );
    assert_eq!(PlanWait::read(&w.conn, PR_KEY).unwrap(), None);
    assert_eq!(
        Fable::limited_until(&w.conn, at(SIX_PM)),
        Some(at("2025-11-02T19:00:00Z"))
    );
}

#[test]
fn a_review_session_is_left_alone_by_the_pr_plan_wait_step() {
    let mut w = PrLimited::new("review-alone", Kind::Review, SAID, false);
    let lines = w.step(at(SIX_PM) + 60, starts_nothing);
    assert!(lines.is_empty(), "{lines:?}");
    assert_eq!(
        PlanHold::until(&w.conn, Cli::Claude, at(SIX_PM)).unwrap(),
        None
    );
    assert_eq!(PlanWait::read(&w.conn, PR_KEY).unwrap(), None);
}
