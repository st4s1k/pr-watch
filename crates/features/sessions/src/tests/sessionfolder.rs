use std::fs;
use std::path::{Path, PathBuf};

use prw_core::cli::pick::Pick;
use prw_core::cli::Cli;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::end::End;
use crate::options::{Job, Options, Pass};
use crate::record::Record;
use crate::sessionfolder::SessionFolder;
use crate::Session;

fn temp_state(tag: &str) -> (PathBuf, StateDir) {
    let dir = std::env::temp_dir().join(format!("prw-sf-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state = StateDir::new(dir.to_str().unwrap());
    (dir, state)
}

fn plant_skills(state: &StateDir, names: &[&str]) {
    for skill in names {
        let folder = state.join("skills").join(skill);
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("SKILL.md"),
            format!("---\nname: {skill}\n---\nbody\n"),
        )
        .unwrap();
    }
}

fn review_job() -> Job<'static> {
    Job {
        kind: Kind::Review,
        repo: "orders",
        pr: "12",
        ticket: "",
        folder: None,
        input: "review this",
        short: false,
        pass: Pass::Full,
        model: None,
    }
}

fn agy_pick() -> Pick {
    Pick {
        cli: Cli::Agy,
        model: String::new(),
        effort: String::new(),
        why: String::new(),
    }
}

#[test]
fn a_review_sessions_folder_holds_exactly_its_kinds_skills() {
    let (dir, state) = temp_state("review-skills");
    let mut all = prw_guard::spec(Kind::Review).skills.to_vec();
    all.push("prw-pr-fix");
    all.push("prw-pr-conflict");
    plant_skills(&state, &all);

    let job = review_job();
    let session = Record {
        kind: Kind::Review,
        cli: Cli::Agy,
        ..Record::new("orders-12-review".parse().unwrap())
    };
    let options = Options::of(&job, &state, session.id.as_str(), &agy_pick());
    let built = SessionFolder::build(
        &state,
        &session,
        &options,
        Path::new("/bin/prw"),
        Some("/bin/prw guard --cli agy '{}'"),
    )
    .unwrap();

    let mut present: Vec<String> = fs::read_dir(built.root().join(".agents/skills"))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    present.sort();
    let mut expected: Vec<String> = prw_guard::spec(Kind::Review)
        .skills
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    expected.sort();
    assert_eq!(present, expected);
    for skill in &expected {
        let entry = built.root().join(".agents/skills").join(skill);
        assert!(entry.is_dir(), "{skill}");
        assert!(!entry.is_symlink(), "copied for agy discovery: {skill}");
        assert!(built.has(skill), "{skill}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_chat_sessions_agy_folder_holds_the_widget_skill_and_a_plan_sessions_does_not() {
    let (dir, state) = temp_state("chat-skills");
    let mut all = prw_guard::spec(Kind::Plan).skills.to_vec();
    all.extend(["prw-chat-widgets", "prw-writing-std"]);
    plant_skills(&state, &all);
    let has_it = |kind: Kind, id: &str| {
        let job = Job {
            kind,
            ..review_job()
        };
        let session = Record {
            kind,
            cli: Cli::Agy,
            ..Record::new(id.parse().unwrap())
        };
        let options = Options::of(&job, &state, session.id.as_str(), &agy_pick());
        SessionFolder::build(&state, &session, &options, Path::new("/bin/prw"), None)
            .unwrap()
            .has("prw-chat-widgets")
    };

    assert!(has_it(Kind::Chat, "orders-chat"));
    assert!(!has_it(Kind::Plan, "orders-plan"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn hooks_json_holds_the_five_events_with_the_sessions_id() {
    let (dir, state) = temp_state("hooks");
    let job = review_job();
    let session = Record {
        kind: Kind::Review,
        cli: Cli::Agy,
        ..Record::new("orders-12-review".parse().unwrap())
    };
    let options = Options::of(&job, &state, session.id.as_str(), &agy_pick());
    let built = SessionFolder::build(
        &state,
        &session,
        &options,
        Path::new("/bin/prw"),
        Some("\"/bin/prw\" guard --cli agy '{}'"),
    )
    .unwrap();

    let text = fs::read_to_string(built.root().join(".agents/hooks.json")).unwrap();
    let parsed: Value = serde_json::from_str(&text).unwrap();
    let prw = &parsed["prw"];
    assert_eq!(
        prw["SessionStart"][0]["command"],
        "\"/bin/prw\" event orders-12-review start"
    );
    assert_eq!(
        prw["PreInvocation"][0]["command"],
        "\"/bin/prw\" event orders-12-review prompt"
    );
    assert_eq!(
        prw["PostToolUse"][0]["hooks"][0]["command"],
        "\"/bin/prw\" event orders-12-review tool"
    );
    assert_eq!(
        prw["Stop"][0]["command"],
        "\"/bin/prw\" event orders-12-review stop"
    );
    assert_eq!(
        prw["PreToolUse"][0]["hooks"][0]["command"],
        "\"/bin/prw\" guard --cli agy '{}'"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_rules_file_tells_the_session_to_read_the_repos_claude_md() {
    let (dir, state) = temp_state("rules");
    let job = review_job();
    let session = Record {
        kind: Kind::Review,
        cli: Cli::Agy,
        ..Record::new("orders-12-review".parse().unwrap())
    };
    let options = Options::of(&job, &state, session.id.as_str(), &agy_pick());
    let built =
        SessionFolder::build(&state, &session, &options, Path::new("/bin/prw"), None).unwrap();
    let rules = fs::read_to_string(built.root().join(".agents/AGENTS.md")).unwrap();
    assert!(rules.contains("CLAUDE.md"), "{rules}");
    assert!(rules.contains("AGENTS.md"), "{rules}");
    assert!(rules.contains("Co-Authored-By"), "{rules}");
    assert!(rules.contains("run_command"), "{rules}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn claude_needs_no_folder_and_end_removes_agy_folder() {
    let (dir, state) = temp_state("remove");
    assert!(!Cli::Claude.provider().info().needs_session_folder());
    assert!(!state.session_agents_root().exists());

    let mut conn = prw_store::store::open(Path::new(":memory:")).unwrap();
    let wanted = Record {
        kind: Kind::Review,
        pr: "orders#12".into(),
        cli: Cli::Agy,
        ..Record::new("orders-12-review".parse().unwrap())
    };
    Record::claim(&mut conn, &wanted, false).unwrap();
    let folder = state.session_agents(&wanted.id);
    fs::create_dir_all(&folder).unwrap();
    assert!(folder.is_dir());

    let mut sessions = MockSessions::new();
    sessions.expect_end().returning(|_| Ok(()));
    sessions
        .expect_info()
        .returning(|_| Err(prw_core::session::ClientError::NotRunning("gone".into())));
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    End::of(&state, &sessions, &programs, None)
        .close(&mut conn, &wanted)
        .unwrap();
    assert!(!folder.exists());
    SessionFolder::remove(&state, &"missing-id".parse().unwrap());

    for id in ["live-1", "ended-1"] {
        let sid: prw_types::SessionId = id.parse().unwrap();
        let rec = Record {
            kind: Kind::Review,
            pr: format!("orders#{id}"),
            cli: Cli::Agy,
            ..Record::new(sid.clone())
        };
        Record::claim(&mut conn, &rec, false).unwrap();
        fs::create_dir_all(state.session_agents(&sid)).unwrap();
    }
    Record::set_state(&mut conn, &"ended-1".parse().unwrap(), Session::Ended).unwrap();
    SessionFolder::sweep(&state, &conn);
    assert!(state.session_agents(&"live-1".parse().unwrap()).is_dir());
    assert!(!state.session_agents(&"ended-1".parse().unwrap()).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_session_read_sweeps_no_folder() {
    let (dir, state) = temp_state("read-failed");
    let conn = prw_store::store::open(&state.db()).unwrap();
    let sid: prw_types::SessionId = "live-2".parse().unwrap();
    fs::create_dir_all(state.session_agents(&sid)).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began) VALUES ('live-2', 'broken', '', '', '', '', '', 0, 'working', 0)",
            [],
        )
    })
    .unwrap();

    SessionFolder::sweep(&state, &conn);

    assert!(state.session_agents(&sid).is_dir());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_fix_sessions_agy_folder_copies_the_shared_rules_without_the_implement_skill() {
    let (dir, state) = temp_state("fix-shared-rules");
    plant_skills(&state, &["prw-pr-fix", "prw-pr-implement"]);
    let refs = state.join("skills/prw-pr-implement/references");
    fs::create_dir_all(&refs).unwrap();
    fs::write(refs.join("rules.md"), "shared rules\n").unwrap();

    let job = Job {
        kind: Kind::Fix,
        ..review_job()
    };
    let session = Record {
        kind: Kind::Fix,
        cli: Cli::Agy,
        ..Record::new("orders-12-fix".parse().unwrap())
    };
    let options = Options::of(&job, &state, session.id.as_str(), &agy_pick());
    let built =
        SessionFolder::build(&state, &session, &options, Path::new("/bin/prw"), None).unwrap();

    assert!(built
        .root()
        .join(".agents/skills/prw-pr-implement/references/rules.md")
        .is_file());
    assert!(!built.has("prw-pr-implement"));
    let _ = fs::remove_dir_all(&dir);
}
