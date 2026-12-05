use super::*;
use crate::options::Pass;
use prw_core::claudelink::MockClaudeLink;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;

#[test]
fn a_review_adds_the_tickets_folder_when_it_exists() {
    let dir = std::env::temp_dir();
    let set = dir.to_string_lossy().into_owned();
    assert_eq!(Launcher::tickets_folder(&set, Kind::Review), Some(dir));
    assert_eq!(Launcher::tickets_folder(&set, Kind::Build), None);
    assert_eq!(Launcher::tickets_folder("", Kind::Review), None);
    assert_eq!(
        Launcher::tickets_folder("/no/such/folder-prw", Kind::Review),
        None
    );
}

#[test]
fn every_kind_reads_the_folder_of_each_skill_it_lists_and_a_fix_session_a_few_more() {
    let state = StateDir::new("/s");
    for kind in Kind::ALL {
        let folders = Launcher::of(
            &state,
            &MockSessions::new(),
            &MockPrograms::new(),
            &MockClaudeLink::new(),
            &MockNotifier::new(),
            None,
        )
        .read_folders(kind, false);
        for skill in prw_guard::spec(kind).skills {
            assert!(
                folders.contains(&format!("~/.claude/skills/{skill}")),
                "{kind:?} cannot read the link of {skill}"
            );
            assert!(
                folders.contains(&format!("/s/skills/{skill}")),
                "{kind:?} cannot read the copy of {skill}"
            );
        }
    }
    let fix = Launcher::of(
        &state,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        None,
    )
    .read_folders(Kind::Fix, false);
    for extra in [
        "/s/skills/prw-pr-implement/references",
        "~/.claude/skills/code-style-rules",
        "~/.claude/skills/verify-changes",
    ] {
        assert!(fix.contains(&extra.to_string()), "{extra}");
    }
    assert_eq!(
        Launcher::of(
            &state,
            &MockSessions::new(),
            &MockPrograms::new(),
            &MockClaudeLink::new(),
            &MockNotifier::new(),
            None,
        )
        .read_folders(Kind::Build, true),
        ["~/.claude/skills", "/s/skills", "/s/session-skills"]
    );
    assert!(!Launcher::of(
        &state,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        None,
    )
    .read_folders(Kind::Review, false)
    .iter()
    .any(|folder| folder == "~/.claude" || folder.ends_with("skills")));
}

#[test]
fn a_session_reads_the_plugin_folder_of_the_session_only_skills_it_lists() {
    let state = StateDir::new("/s");
    let plugin = state.session_skills().display().to_string();
    let review = Launcher::of(
        &state,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        None,
    )
    .read_folders(Kind::Review, false);
    for skill in prw_guard::spec(Kind::Review).skills {
        let own = format!("{plugin}/skills/{skill}");
        assert_eq!(
            review.contains(&own),
            paths::SESSION_ONLY.contains(skill),
            "{skill}"
        );
    }
    assert!(!review.contains(&plugin));
    assert!(!review.contains(&format!("{plugin}/skills/prw-pr-conflict")));
}

#[test]
fn a_resumed_window_hears_only_the_job_s_words() {
    let job = Job {
        kind: Kind::Review,
        repo: "orders",
        pr: "201",
        ticket: "",
        folder: None,
        input: "the news",
        short: false,
        pass: Pass::Full,
    };
    let mut options = Options::of(&job, &StateDir::new("/no/such/state"), "orders-201-review");
    options.prompt = "first prompt".into();
    assert_eq!(Launcher::first_words(true, &job, &options), "the news");
    assert_eq!(Launcher::first_words(false, &job, &options), "first prompt");
}

#[test]
fn a_session_s_environment_names_its_kind() {
    std::env::set_var("DOCKER_CONFIG", "/s/no-docker");
    let state = StateDir::new("/s");
    let job = Job {
        kind: Kind::Review,
        repo: "r",
        pr: "",
        ticket: "",
        folder: None,
        input: "",
        short: false,
        pass: Pass::Full,
    };
    let env = Launcher::of(
        &state,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        None,
    )
    .environment(Path::new("/bin/prw"), &job, Kind::Review, "id");
    assert!(env.contains(&("PRW_SESSION_KIND".to_string(), "review".to_string())));
}

#[test]
fn a_launch_whose_plugin_folder_lacks_its_first_skill_fails_and_starts_no_session() {
    std::env::set_var("PRW_RELEASE_DIR", "/prw-no-such-release-folder");
    let dir = std::env::temp_dir().join(format!("prw-skill-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let state = StateDir::new(dir.to_str().unwrap());
    let session = Record::default();
    let (sessions, programs, claude, notifier) = (
        MockSessions::new(),
        MockPrograms::new(),
        MockClaudeLink::new(),
        MockNotifier::new(),
    );
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier, None);
    let missing = launcher.first_skill_loads(Kind::Fix, &session);
    assert!(matches!(missing, Err(Error::SkillMissing(name)) if name == "prw:prw-pr-fix"));
    let skill = state.session_skills().join("skills/prw-pr-fix");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-fix\n---\nbody\n").unwrap();
    assert!(launcher.first_skill_loads(Kind::Fix, &session).is_ok());
    assert!(launcher.first_skill_loads(Kind::Review, &session).is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}

fn job_of(kind: Kind, ticket: &'static str, pr: &'static str) -> Job<'static> {
    Job {
        kind,
        repo: "orders",
        pr,
        ticket,
        folder: None,
        input: "the context",
        short: false,
        pass: Pass::Full,
    }
}

fn settings_of(kind: Kind, ticket: &'static str, pr: &'static str) -> Value {
    let state = StateDir::new("/no/such/state");
    let job = job_of(kind, ticket, pr);
    let options = Options::of(&job, &state, "orders-chat");
    Launcher::of(
        &state,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        None,
    )
    .settings_json(Path::new("/bin/prw"), &options, &job, "orders-chat")
}

#[test]
fn chat_launch_has_no_guard_only_prw_allow_and_bypass_mode() {
    let chat = settings_of(Kind::Chat, "API-5110", "");
    assert!(
        chat["hooks"]["PreToolUse"].is_null(),
        "a chat has no guard hook"
    );
    assert_eq!(chat["permissions"]["allow"], json!(["Bash(prw:*)"]));
    assert!(chat["attribution"].is_null() && chat["promptSuggestionEnabled"].is_null());
    assert_eq!(Launcher::permission_mode(Kind::Chat), "bypassPermissions");
    assert_eq!(
        chat["skipDangerousModePermissionPrompt"],
        json!(true),
        "no accept dialog waits in the hidden terminal"
    );

    let plan = settings_of(Kind::Plan, "API-5110", "");
    assert!(plan["skipDangerousModePermissionPrompt"].is_null());
    let guard = plan["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(
        guard.contains("guard") && guard.contains("\"kind\":\"plan\""),
        "{guard}"
    );
    assert_eq!(Launcher::permission_mode(Kind::Plan), "dontAsk");
    assert!(plan["permissions"]["allow"].as_array().unwrap().len() > 1);
}

#[test]
fn chat_launch_keeps_the_event_hooks_and_the_mark() {
    let chat = settings_of(Kind::Chat, "", "");
    for (hook, word) in [
        ("UserPromptSubmit", "prompt"),
        ("Stop", "stop"),
        ("SessionEnd", "end"),
        ("PostToolUse", "tool"),
    ] {
        let command = chat["hooks"][hook].to_string();
        assert!(
            command.contains(&format!("event orders-chat {word}")),
            "{hook}: {command}"
        );
    }
    assert!(chat["hooks"]["Notification"]
        .to_string()
        .contains("event orders-chat approval"));
    let state = StateDir::new("/no/such/state");
    let job = job_of(Kind::Chat, "", "");
    let env = Launcher::of(
        &state,
        &MockSessions::new(),
        &MockPrograms::new(),
        &MockClaudeLink::new(),
        &MockNotifier::new(),
        None,
    )
    .environment(Path::new("/bin/prw"), &job, Kind::Chat, "orders-chat");
    assert!(env.contains(&("PR_WATCH_BACKGROUND".to_string(), "orders-chat".to_string())));
}

#[test]
fn a_resumed_recheck_keeps_the_recheck_row() {
    let mut conn = prw_core::store::open(Path::new(":memory:")).unwrap();
    let wanted = Record {
        id: "orders-201-review".into(),
        kind: Kind::Review,
        pr: "orders#201".into(),
        pass: Pass::Recheck,
        ..Record::default()
    };
    Record::claim(&mut conn, &wanted, false).unwrap();
    let kept = Record::get(&conn, &wanted.id).unwrap().unwrap();
    let job = Launcher::job_again(&kept, "201", "the news");
    let settings = Settings::from(json!({"auto_review": {"models": {
        "full": {"model": "m-full"}, "recheck": {"model": "m-recheck"},
    }}}));
    assert_eq!(Options::model(&job, &settings).name, "m-recheck");
}

#[test]
fn only_a_review_s_guard_reads_the_places_its_session_is_handed() {
    let guard = |kind| settings_of(kind, "", "201")["hooks"]["PreToolUse"].to_string();
    assert!(guard(Kind::Review).contains("orders-chat.reads"));
    assert!(!guard(Kind::Fix).contains("orders-chat.reads"));
}

struct SessionWorld {
    dir: PathBuf,
    state: StateDir,
    prev_home: Option<std::ffi::OsString>,
    prev_release: Option<std::ffi::OsString>,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl SessionWorld {
    fn new(name: &str) -> Self {
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let lock = ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("prw-launch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let state = StateDir::new(dir.join("state"));
        std::fs::create_dir_all(dir.join("home/.local/bin")).unwrap();
        std::fs::write(dir.join("home/.local/bin/claude"), "").unwrap();
        std::fs::create_dir_all(dir.join("release/skills")).unwrap();
        std::fs::create_dir_all(&state).unwrap();
        let prev_home = std::env::var_os("HOME");
        let prev_release = std::env::var_os("PRW_RELEASE_DIR");
        std::env::set_var("HOME", dir.join("home"));
        std::env::set_var("PRW_RELEASE_DIR", dir.join("release"));
        Self {
            dir,
            state,
            prev_home,
            prev_release,
            _lock: lock,
        }
    }
}

impl Drop for SessionWorld {
    fn drop(&mut self) {
        match &self.prev_home {
            Some(v) => std::env::set_var("HOME", v),
            None => std::env::remove_var("HOME"),
        }
        match &self.prev_release {
            Some(v) => std::env::set_var("PRW_RELEASE_DIR", v),
            None => std::env::remove_var("PRW_RELEASE_DIR"),
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_session_links_a_missing_session_only_skill_from_release_and_starts() {
    let world = SessionWorld::new("links-and-starts");
    let release_skill = world.dir.join("release/skills/prw-local-work");
    std::fs::create_dir_all(&release_skill).unwrap();
    std::fs::write(
        release_skill.join("SKILL.md"),
        "---\nname: prw-local-work\n---\nbody\n",
    )
    .unwrap();

    let mut sessions = MockSessions::new();
    sessions
        .expect_start()
        .once()
        .returning(|_, _, _, _| Ok(()));
    let programs = MockPrograms::new();
    let claude = MockClaudeLink::new();
    let notifier = MockNotifier::new();
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier, None);
    let work_dir = world.dir.join("work");
    let job = Job {
        kind: Kind::Local,
        repo: "orders",
        pr: "",
        ticket: "PRJ-1",
        folder: Some(work_dir),
        input: "run",
        short: false,
        pass: Pass::Full,
    };

    let started = launcher.start(&job).unwrap();
    assert!(matches!(started, Started::Started(_)));
    assert!(world
        .state
        .session_skills()
        .join("skills/prw-local-work")
        .is_symlink());
}

#[test]
fn a_session_whose_release_lacks_its_session_only_skill_still_returns_skill_missing() {
    let world = SessionWorld::new("still-missing");
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockClaudeLink::new();
    let notifier = MockNotifier::new();
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier, None);
    let work_dir = world.dir.join("work");
    let job = Job {
        kind: Kind::Local,
        repo: "orders",
        pr: "",
        ticket: "PRJ-1",
        folder: Some(work_dir),
        input: "run",
        short: false,
        pass: Pass::Full,
    };

    let err = launcher.start(&job).unwrap_err();
    assert!(matches!(err, Error::SkillMissing(name) if name == "prw:prw-local-work"));
}
