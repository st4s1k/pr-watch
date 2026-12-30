use super::*;
use crate::options::Pass;
use crate::Instructions;
use prw_answers::instructions::InstructionAdd;
use prw_core::cli::provider::MockProvider;
use prw_core::cli::Cli;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_types::fresh_dir;

fn with_launcher<R>(state: &StateDir, run: impl FnOnce(&Launcher<'_>) -> R) -> R {
    with_launcher_on(state, &MockSessions::new(), run)
}

fn with_launcher_on<R>(
    state: &StateDir,
    sessions: &MockSessions,
    run: impl FnOnce(&Launcher<'_>) -> R,
) -> R {
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let launcher = Launcher::of(state, sessions, &programs, &claude, &notifier);
    run(&launcher)
}

fn claude_pick() -> Pick {
    Pick::plain(Cli::Claude)
}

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
fn a_review_finds_the_tickets_folder_under_home_when_only_userprofile_is_set() {
    let home = std::env::temp_dir().join(format!("prw-userprofile-{}", std::process::id()));
    let tickets = home.join("tickets");
    std::fs::create_dir_all(&tickets).unwrap();
    std::env::remove_var("HOME");
    std::env::set_var("USERPROFILE", &home);
    let found = Launcher::tickets_folder("~/tickets", Kind::Review);
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(found, Some(tickets));
}

#[test]
fn every_kind_reads_the_folder_of_each_skill_it_lists_and_a_fix_session_a_few_more() {
    let state = StateDir::new("/s");
    with_launcher(&state, |launcher| {
        for kind in Kind::ALL {
            let folders = launcher.read_folders(kind, false);
            for skill in prw_guard::spec(kind).skills {
                assert!(
                    folders.contains(&format!("~/.claude/skills/{skill}")),
                    "{kind:?} cannot read the link of {skill}"
                );
                assert!(
                    folders
                        .iter()
                        .any(|one| one.replace('\\', "/") == format!("/s/skills/{skill}")),
                    "{kind:?} cannot read the copy of {skill}"
                );
            }
        }
        let fix = launcher.read_folders(Kind::Fix, false);
        for extra in [
            "/s/skills/prw-pr-implement/references",
            "/s/session-skills/skills/prw-pr-implement/references",
            "~/.claude/skills/code-style-rules",
            "~/.claude/skills/verify-changes",
        ] {
            assert!(
                fix.iter().any(|one| one.replace('\\', "/") == extra),
                "{extra}"
            );
        }
        let on_ticket: Vec<String> = launcher
            .read_folders(Kind::Build, true)
            .into_iter()
            .map(|one| one.replace('\\', "/"))
            .collect();
        assert_eq!(
            on_ticket,
            ["~/.claude/skills", "/s/skills", "/s/session-skills"]
        );
        assert!(!launcher
            .read_folders(Kind::Review, false)
            .iter()
            .any(|folder| folder == "~/.claude" || folder.ends_with("skills")));
    });
}

#[test]
fn read_folders_follow_claude_config_dir_and_keep_tilde_without_it() {
    struct Restore(Option<std::ffi::OsString>, Option<std::ffi::OsString>);
    impl Drop for Restore {
        fn drop(&mut self) {
            match &self.0 {
                Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
                None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
            }
            match &self.1 {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
        }
    }
    let _restore = Restore(
        std::env::var_os("CLAUDE_CONFIG_DIR"),
        std::env::var_os("HOME"),
    );
    let root = fresh_dir("prw-allowed-config-dir");
    let home = root.join("home");
    let custom = root.join("custom-claude");
    std::env::set_var("HOME", &home);
    let state = StateDir::new("/s");

    std::env::remove_var("CLAUDE_CONFIG_DIR");
    with_launcher(&state, |launcher| {
        assert_eq!(
            launcher.read_folders(Kind::Build, true)[0],
            "~/.claude/skills"
        );
        assert!(launcher
            .read_folders(Kind::Review, false)
            .contains(&"~/.claude/skills/prw-pr-review".to_string()));
        assert!(launcher
            .read_folders(Kind::Fix, false)
            .contains(&"~/.claude/skills/verify-changes".to_string()));
    });

    std::env::set_var("CLAUDE_CONFIG_DIR", &custom);
    let skills = custom.join("skills");
    with_launcher(&state, |launcher| {
        assert_eq!(
            launcher.read_folders(Kind::Build, true)[0],
            skills.display().to_string()
        );
        assert!(launcher
            .read_folders(Kind::Review, false)
            .contains(&skills.join("prw-pr-review").display().to_string()));
        assert!(launcher
            .read_folders(Kind::Fix, false)
            .contains(&skills.join("verify-changes").display().to_string()));
    });
}

#[test]
fn a_session_reads_the_plugin_folder_of_every_skill_it_lists() {
    let state = StateDir::new("/s");
    let plugin = state.session_skills();
    let review = with_launcher(&state, |launcher| {
        launcher.read_folders(Kind::Review, false)
    });
    for skill in prw_guard::spec(Kind::Review).skills {
        assert!(
            review.contains(&plugin.join("skills").join(skill).display().to_string()),
            "{skill}"
        );
    }
    assert!(!review.contains(&plugin.display().to_string()));
    assert!(!review.contains(
        &plugin
            .join("skills")
            .join("prw-pr-conflict")
            .display()
            .to_string()
    ));
}

#[test]
fn a_chat_session_gets_the_plugin_folder_and_starts_without_the_widget_skill() {
    let dir = std::env::temp_dir().join(format!("prw-launch-chat-{}", std::process::id()));
    let state = StateDir::new(&dir);
    std::fs::create_dir_all(state.session_skills()).unwrap();

    let plugin = with_launcher(&state, |launcher| launcher.session_skills(Kind::Chat));

    assert_eq!(plugin, Some(state.session_skills()));
    assert_eq!(skillcheck::first_of(Kind::Chat), None);
    assert_eq!(prw_guard::spec(Kind::Mine).skills, [""; 0]);
    let _ = std::fs::remove_dir_all(&dir);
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
        model: None,
    };
    let mut options = Options::of(
        &job,
        &StateDir::new("/no/such/state"),
        "orders-201-review",
        &claude_pick(),
    );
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
        model: None,
    };
    let env = with_launcher(&state, |launcher| {
        launcher.environment(
            Path::new("/bin/prw"),
            &job,
            Kind::Review,
            Cli::Claude,
            &"id".parse().unwrap(),
        )
    });
    assert!(env.contains(&("PRW_SESSION_KIND".to_string(), "review".to_string())));
}

#[test]
fn only_a_session_on_an_enterprise_repo_gets_that_repos_host_for_gh() {
    let dir = fresh_dir("prw-gh-host");
    let state = StateDir::new(dir.join("state"));
    std::fs::create_dir_all(state.config().parent().unwrap()).unwrap();
    let config = serde_json::json!({"repos": [
        {"name": "orders", "repo": "acme/orders", "host": "git.example.test"},
        {"name": "accounts", "repo": "acme/accounts", "host": "github.com"},
    ]});
    std::fs::write(state.config(), config.to_string()).unwrap();
    let gh_host = |repo| {
        let job = Job {
            repo,
            ..job_of(Kind::Fix, "", "")
        };
        let env = with_launcher(&state, |launcher| {
            launcher.environment(
                Path::new("/bin/prw"),
                &job,
                Kind::Fix,
                Cli::Claude,
                &"fix-1".parse().unwrap(),
            )
        });
        env.into_iter()
            .find(|(name, _)| name == "GH_HOST")
            .map(|(_, host)| host)
    };
    assert_eq!(gh_host("orders").as_deref(), Some("git.example.test"));
    assert_eq!(gh_host("accounts"), None);
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn session_environment_sets_git_credential_helper_via_git_config_env() {
    let state = StateDir::new("/no/such/state");
    let job = job_of(Kind::Fix, "", "");
    with_launcher(&state, |launcher| {
        for (prw, expected_value) in [
            ("/bin/prw", "!'/bin/prw' git-credential"),
            (
                "/Applications/PR Watch.app/Contents/MacOS/prw",
                "!'/Applications/PR Watch.app/Contents/MacOS/prw' git-credential",
            ),
        ] {
            let env = launcher.environment(
                Path::new(prw),
                &job,
                Kind::Fix,
                Cli::Claude,
                &"orders-1-fix".parse().unwrap(),
            );
            for pair in [
                ("GIT_CONFIG_COUNT", "2"),
                ("GIT_CONFIG_KEY_0", "credential.helper"),
                ("GIT_CONFIG_VALUE_0", ""),
                ("GIT_CONFIG_KEY_1", "credential.helper"),
                ("GIT_CONFIG_VALUE_1", expected_value),
            ] {
                assert!(
                    env.contains(&(pair.0.to_string(), pair.1.to_string())),
                    "missing {pair:?} in {env:?}"
                );
            }
        }
    });
}

#[test]
fn a_launch_whose_plugin_folder_lacks_its_first_skill_fails_and_starts_no_session() {
    let world = SessionWorld::new("no-first-skill");
    let session = Record::new("fix-1".parse().unwrap());
    with_launcher(&world.state, |launcher| {
        let missing = launcher.first_skill_loads(Kind::Fix, &session);
        assert!(matches!(missing, Err(Error::SkillMissing(name)) if name == "prw:prw-pr-fix"));
        let skill = world.state.session_skills().join("skills/prw-pr-fix");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-fix\n---\nbody\n").unwrap();
        assert!(launcher.first_skill_loads(Kind::Fix, &session).is_ok());
        assert!(launcher.first_skill_loads(Kind::Review, &session).is_ok());
    });
}

fn bundle_review_skill(world: &SessionWorld) {
    let skill = world.dir.join("release/skills/prw-pr-review");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: prw-pr-review\n---\nbody\n",
    )
    .unwrap();
}

#[test]
fn a_review_launch_links_its_bundled_skills_and_leaves_claude_skills_alone() {
    let world = SessionWorld::new("review-bundled");
    bundle_review_skill(&world);
    let session = Record::new("review-1".parse().unwrap());
    with_launcher(&world.state, |launcher| {
        assert_eq!(launcher.session_skills(Kind::Review), None);
        launcher.first_skill_loads(Kind::Review, &session).unwrap();
        let plugin = world.state.session_skills();
        assert!(plugin.join("skills/prw-pr-review/SKILL.md").is_file());
        assert_eq!(launcher.session_skills(Kind::Review), Some(plugin));
    });
    assert!(!world.dir.join("home/.claude/skills").exists());
    assert!(!world.state.join("skills/prw-pr-review").exists());

    let yours = world.dir.join("home/.claude/skills/prw-pr-review");
    std::fs::create_dir_all(&yours).unwrap();
    std::fs::write(yours.join("SKILL.md"), "mine\n").unwrap();
    assert_eq!(
        prw_core::skillfolder::SkillFolder::of(&world.state, "prw-pr-review"),
        Some(yours)
    );
    with_launcher(&world.state, |launcher| {
        launcher.first_skill_loads(Kind::Review, &session).unwrap();
        assert_eq!(launcher.session_skills(Kind::Review), None);
    });
    assert!(!world
        .state
        .session_skills()
        .join("skills/prw-pr-review")
        .exists());
}

#[test]
fn an_antigravity_launch_does_not_link_claude_plugin_skills() {
    let world = SessionWorld::new("review-agy-no-plugin");
    bundle_review_skill(&world);
    let mut session = Record::new("review-agy".parse().unwrap());
    session.cli = Cli::Agy;
    with_launcher(&world.state, |launcher| {
        launcher.first_skill_loads(Kind::Review, &session).unwrap();
    });
    assert!(!world
        .state
        .session_skills()
        .join("skills/prw-pr-review")
        .exists());
}

#[test]
fn a_review_launch_links_no_skill_claude_already_holds() {
    let world = SessionWorld::new("review-claude-holds");
    bundle_review_skill(&world);
    let yours = world.dir.join("home/.claude/skills/prw-pr-review");
    std::fs::create_dir_all(&yours).unwrap();
    std::fs::write(yours.join("SKILL.md"), "mine\n").unwrap();
    let session = Record::new("review-2".parse().unwrap());
    with_launcher(&world.state, |launcher| {
        launcher.first_skill_loads(Kind::Review, &session).unwrap();
        assert_eq!(launcher.session_skills(Kind::Review), None);
    });
    assert!(!world
        .state
        .session_skills()
        .join("skills/prw-pr-review")
        .exists());
    assert_eq!(
        std::fs::read_to_string(yours.join("SKILL.md")).unwrap(),
        "mine\n"
    );
}

#[test]
fn a_session_that_cannot_start_writes_its_start_span_with_the_result() {
    let dir = fresh_dir("prw-start-span");
    let blocked = dir.join("not-a-dir");
    std::fs::write(&blocked, "").unwrap();
    let state = StateDir::new(blocked.join("state"));
    let job = job_of(Kind::Chat, "", "");
    let (started, lines) = with_launcher(&state, |launcher| {
        prw_core::spans::Spans::caught(&StateDir::new(&dir), || launcher.start_chat(&job, None, ""))
    });
    assert!(started.is_err());
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "session.start");
    assert_eq!(lines[0]["kind"], "chat");
    assert_eq!(lines[0]["ok"], false);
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
        model: None,
    }
}

fn settings_of(kind: Kind, ticket: &'static str, pr: &'static str) -> Value {
    let state = StateDir::new("/no/such/state");
    let job = job_of(kind, ticket, pr);
    let options = Options::of(&job, &state, "orders-chat", &claude_pick());
    with_launcher(&state, |launcher| {
        launcher.settings_json(
            Path::new("/bin/prw"),
            &options,
            &job,
            &"orders-chat".parse().unwrap(),
            Cli::Claude,
        )
    })
}

#[test]
fn chat_launch_has_no_guard_only_prw_allow_and_bypass_mode() {
    let chat = settings_of(Kind::Chat, "API-8120", "");
    assert!(
        chat["hooks"]["PreToolUse"].is_null(),
        "a chat has no guard hook"
    );
    assert_eq!(
        chat["permissions"]["allow"],
        json!(["Bash(pr-watch:*)", "Bash(ticket-workflow:*)"])
    );
    let chat_deny: Vec<&str> = chat["permissions"]["deny"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for expected in [
        "Bash(pr-watch git-credential:*)",
        "Bash(ticket-workflow git-credential:*)",
        "Bash(*git-credential*)",
        "Bash(*jira*credential*)",
    ] {
        assert!(chat_deny.contains(&expected), "{chat_deny:?}");
    }
    assert!(chat["attribution"].is_null() && chat["promptSuggestionEnabled"].is_null());
    let chat_cmd = Cli::Claude.command(&Launch {
        program: "/bin/claude".into(),
        conversation: "id".parse().ok(),
        name: "orders-chat".into(),
        free: true,
        settings: chat.clone(),
        ..Launch::default()
    });
    assert!(chat_cmd
        .windows(2)
        .any(|w| w == ["--permission-mode", "bypassPermissions"]));
    assert_eq!(
        chat["skipDangerousModePermissionPrompt"],
        json!(true),
        "no accept dialog waits in the hidden terminal"
    );

    let plan = settings_of(Kind::Plan, "API-8120", "");
    assert!(plan["skipDangerousModePermissionPrompt"].is_null());
    let guard = plan["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(
        guard.contains("guard") && guard.contains("\"kind\":\"plan\""),
        "{guard}"
    );
    let plan_cmd = Cli::Claude.command(&Launch {
        program: "/bin/claude".into(),
        conversation: "id".parse().ok(),
        name: "orders-plan".into(),
        free: false,
        settings: plan.clone(),
        ..Launch::default()
    });
    assert!(plan_cmd
        .windows(2)
        .any(|w| w == ["--permission-mode", "dontAsk"]));
    assert!(plan["permissions"]["allow"].as_array().unwrap().len() > 1);
}

#[test]
fn session_deny_rules_cover_wildcard_git_credential_and_jira_credential() {
    let state = StateDir::new("/no/such/state");
    let commandline = CommandLine::of(&state);
    for kind in [Kind::Chat, Kind::Review] {
        let claude = settings_of(kind, "API-8120", "");
        let claude_deny: Vec<&str> = claude["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for expected in [
            "Bash(*git-credential*)",
            "Bash(*git*credential*)",
            "Bash(*jira*credential*)",
            "Read(**/tokens*)",
            "Read(**/tokens/**)",
            "Read(//**/tokens*)",
            "Read(//**/tokens/**)",
            "Read(/no/such/state/tokens*)",
            "Read(/no/such/state/tokens/**)",
            "Read(//no/such/state/tokens*)",
            "Read(//no/such/state/tokens/**)",
            "Read(//**/.config/jira/credentials)",
            "Read(**/jira/credentials)",
            "Grep(**/tokens*)",
            "Grep(**/tokens/**)",
            "Grep(//**/tokens*)",
            "Grep(//**/tokens/**)",
            "Grep(/no/such/state/tokens/**)",
            "Grep(//**/.config/jira/credentials)",
            "Grep(**/jira/credentials)",
            "Glob(**/tokens*)",
            "Glob(**/tokens/**)",
            "Glob(//**/tokens*)",
            "Glob(//**/tokens/**)",
            "Glob(/no/such/state/tokens/**)",
            "Glob(//**/.config/jira/credentials)",
            "Glob(**/jira/credentials)",
            "LS(**/tokens*)",
            "LS(**/tokens/**)",
            "LS(//**/tokens*)",
            "LS(//**/tokens/**)",
            "LS(/no/such/state/tokens/**)",
            "LS(//**/.config/jira/credentials)",
            "LS(**/jira/credentials)",
        ] {
            assert!(
                claude_deny.contains(&expected),
                "{kind:?} claude: {claude_deny:?}"
            );
        }

        let job = job_of(kind, "API-8120", "201");
        let pick = Pick::plain(Cli::Agy);
        let session = Record {
            kind,
            cli: Cli::Agy,
            ..Record::new("orders-201-cred".parse().unwrap())
        };
        let options = Options::of(&job, &state, session.id.as_str(), &pick);
        let args = RunArgs {
            job: &job,
            session: &session,
            program: Path::new("/bin/agy"),
            resume: false,
            pick: &pick,
        };
        let cmd = commandline.build(&args, &options, Path::new("/bin/prw"));
        let at = cmd.iter().position(|arg| arg == "--settings").unwrap();
        let agy: Value = serde_json::from_str(&cmd[at + 1]).unwrap();
        let agy_deny: Vec<&str> = agy["permissions"]["deny"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for expected in [
            "command(*git-credential*)",
            "command(*git*credential*)",
            "command(*jira*credential*)",
            "read_file(**/tokens*)",
            "read_file(**/tokens/**)",
            "read_file(//**/tokens*)",
            "read_file(//**/tokens/**)",
            "read_file(/no/such/state/tokens*)",
            "read_file(/no/such/state/tokens/**)",
            "read_file(//**/.config/jira/credentials)",
            "read_file(**/jira/credentials)",
            "view_file(**/tokens*)",
            "view_file(**/tokens/**)",
            "view_file(//**/tokens*)",
            "view_file(//**/tokens/**)",
            "view_file(/no/such/state/tokens/**)",
            "view_file(//**/.config/jira/credentials)",
            "view_file(**/jira/credentials)",
            "grep_search(**/tokens*)",
            "grep_search(**/tokens/**)",
            "grep_search(//**/tokens*)",
            "grep_search(//**/tokens/**)",
            "grep_search(/no/such/state/tokens/**)",
            "grep_search(//**/.config/jira/credentials)",
            "grep_search(**/jira/credentials)",
            "find_by_name(**/tokens*)",
            "find_by_name(**/tokens/**)",
            "find_by_name(//**/tokens*)",
            "find_by_name(//**/tokens/**)",
            "find_by_name(/no/such/state/tokens/**)",
            "find_by_name(//**/.config/jira/credentials)",
            "find_by_name(**/jira/credentials)",
            "list_dir(**/tokens*)",
            "list_dir(**/tokens/**)",
            "list_dir(//**/tokens*)",
            "list_dir(//**/tokens/**)",
            "list_dir(/no/such/state/tokens/**)",
            "list_dir(//**/.config/jira/credentials)",
            "list_dir(**/jira/credentials)",
        ] {
            assert!(agy_deny.contains(&expected), "{kind:?} agy: {agy_deny:?}");
        }
    }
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
        &MockProvider::new(),
        &MockNotifier::new(),
    )
    .environment(
        Path::new("/bin/prw"),
        &job,
        Kind::Chat,
        Cli::Claude,
        &"orders-chat".parse().unwrap(),
    );
    assert!(env.contains(&("PR_WATCH_BACKGROUND".to_string(), "orders-chat".to_string())));
}

#[test]
fn a_resumed_recheck_keeps_the_recheck_row() {
    let mut conn = prw_store::store::open(Path::new(":memory:")).unwrap();
    let wanted = Record {
        kind: Kind::Review,
        pr: "orders#201".into(),
        pass: Pass::Recheck,
        ..Record::new("orders-201-review".parse().unwrap())
    };
    Record::claim(&mut conn, &wanted, false).unwrap();
    let kept = Record::get(&conn, &wanted.id).unwrap().unwrap();
    let job = Launcher::job_again(&kept, "201", "", "the news");
    let settings = Settings::from(json!({"auto_review": {"models": {
        "full": {"model": "opus"}, "recheck": {"model": "sonnet"},
    }}}));
    assert_eq!(
        Options::model(
            &job,
            &settings,
            Cli::Claude,
            &StateDir::new("/no/such/state")
        )
        .name,
        "sonnet"
    );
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
    prev_claude: Option<std::ffi::OsString>,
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
        let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
        std::env::set_var("HOME", dir.join("home"));
        std::env::set_var("PRW_RELEASE_DIR", dir.join("release"));
        std::env::remove_var("CLAUDE_CONFIG_DIR");
        Self {
            dir,
            state,
            prev_home,
            prev_release,
            prev_claude,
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
        match &self.prev_claude {
            Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
            None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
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
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);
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
        model: None,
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
        model: None,
    };

    let err = with_launcher(&world.state, |launcher| launcher.start(&job)).unwrap_err();
    assert!(matches!(err, Error::SkillMissing(name) if name == "prw:prw-local-work"));
}

#[test]
fn an_agy_session_links_a_missing_session_only_skill_from_release_and_starts() {
    let world = SessionWorld::new("agy-links-and-starts");
    std::fs::write(world.dir.join("home/.local/bin/agy"), "").unwrap();
    std::fs::write(world.state.config(), r#"{"sessions":{"cli":"agy"}}"#).unwrap();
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
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);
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
        model: None,
    };

    let started = launcher.start(&job).unwrap();
    let Started::Started(id) = started else {
        panic!("expected started");
    };
    assert!(world
        .state
        .session_skills()
        .join("skills/prw-local-work")
        .is_symlink());
    assert!(world
        .state
        .session_agents(&id)
        .join(".agents/skills/prw-local-work/SKILL.md")
        .is_file());
}

fn mock_pair() -> (MockSessions, MockPrograms) {
    (MockSessions::new(), MockPrograms::new())
}

#[test]
fn with_claude_code_picked_a_launch_is_todays_command() {
    let state = StateDir::new("/no/such/state");
    let (sessions, programs) = mock_pair();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier);
    let job = job_of(Kind::Review, "", "201");
    let pick = claude_pick();
    let session = Record {
        kind: Kind::Review,
        pr: "orders#201".into(),
        conversation: "uuid-claude-1".parse().ok(),
        cli: Cli::Claude,
        ..Record::new("orders-201-review".parse().unwrap())
    };
    let mut options = Options::of(&job, &state, session.id.as_str(), &pick);
    options.model.name = "opus".into();
    options.model.effort = "high".into();
    let args = RunArgs {
        job: &job,
        session: &session,
        program: Path::new("/bin/claude"),
        resume: false,
        pick: &pick,
    };
    let cmd = launcher.build_command(&args, &options, Path::new("/bin/prw"));
    assert_eq!(
        &cmd[..11],
        &[
            "/bin/claude",
            "--session-id",
            "uuid-claude-1",
            "--name",
            "orders-201-review",
            "--permission-mode",
            "dontAsk",
            "--model",
            "opus",
            "--effort",
            "high",
        ]
    );
    assert!(cmd.contains(&"--settings".into()));
    assert_eq!(cmd.last().unwrap(), &options.prompt);
}

#[test]
fn agy_launch_uses_trusted_workspaces() {
    let dir = std::env::temp_dir().join(format!("prw-agy-trust-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let state = StateDir::new(dir.to_str().unwrap());
    let (sessions, programs) = mock_pair();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier);
    let mut job = job_of(Kind::Review, "", "201");
    job.folder = Some(dir.clone());
    let pick = Pick {
        model: "gemini-4-neon".into(),
        effort: "high".into(),
        ..Pick::plain(Cli::Agy)
    };
    let session = Record {
        kind: Kind::Review,
        pr: "orders#201".into(),
        cli: Cli::Agy,
        ..Record::new("orders-201-review".parse().unwrap())
    };
    let options = Options::of(&job, &state, session.id.as_str(), &pick);
    let args = RunArgs {
        job: &job,
        session: &session,
        program: Path::new("/bin/agy"),
        resume: false,
        pick: &pick,
    };
    let cmd = launcher.build_command(&args, &options, Path::new("/bin/prw"));
    assert_eq!(cmd[0], "/bin/agy");
    assert!(cmd.contains(&"--dangerously-skip-permissions".into()));
    assert!(cmd.windows(2).any(|w| w == ["--mode", "auto"]));
    let at = cmd.iter().position(|arg| arg == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&cmd[at + 1]).unwrap();
    let trusted = settings["trustedWorkspaces"].as_array().unwrap();
    assert!(trusted
        .iter()
        .any(|v| v.as_str() == Some(dir.to_str().unwrap())));
    assert!(settings.get("telemetryEnabled").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn agy_review_launches_with_sandbox_and_other_kinds_and_claude_do_not() {
    let state = StateDir::new("/no/such/state");
    let commandline = CommandLine::of(&state);

    let build_for = |kind: Kind, cli: Cli| {
        let job = job_of(kind, "", "201");
        let pick = Pick {
            model: match cli {
                Cli::Agy => "gemini-4-neon".into(),
                Cli::Claude => "opus".into(),
            },
            effort: "high".into(),
            ..Pick::plain(cli)
        };
        let session = Record {
            kind,
            pr: "orders#201".into(),
            cli,
            ..Record::new(job.name().parse().unwrap())
        };
        let options = Options::of(&job, &state, session.id.as_str(), &pick);
        let program = match cli {
            Cli::Agy => Path::new("/bin/agy"),
            Cli::Claude => Path::new("/bin/claude"),
        };
        let args = RunArgs {
            job: &job,
            session: &session,
            program,
            resume: false,
            pick: &pick,
        };
        commandline.build(&args, &options, Path::new("/bin/prw"))
    };

    assert!(build_for(Kind::Review, Cli::Agy).contains(&"--sandbox".into()));
    for kind in [Kind::Build, Kind::Fix, Kind::Chat] {
        assert!(
            !build_for(kind, Cli::Agy).contains(&"--sandbox".into()),
            "{kind:?} on agy must not emit --sandbox"
        );
    }
    assert!(!build_for(Kind::Review, Cli::Claude).contains(&"--sandbox".into()));
}

#[test]
fn orchestrator_row_passes_orchestrator_settings_without_effort() {
    let state = StateDir::new("/no/such/state");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier);
    let job = job_of(Kind::Build, "SHOP-1", "");
    let pick = Pick {
        model: "gemini-pro-orchestrator-neon".into(),
        effort: "xhigh".into(),
        ..Pick::plain(Cli::Agy)
    };
    let session = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("SHOP-1"),
        cli: Cli::Agy,
        ..Record::new("SHOP-1-orders-build".parse().unwrap())
    };
    let options = Options::of(&job, &state, session.id.as_str(), &pick);
    let args = RunArgs {
        job: &job,
        session: &session,
        program: Path::new("/bin/agy"),
        resume: false,
        pick: &pick,
    };
    let cmd = launcher.build_command(&args, &options, Path::new("/bin/prw"));
    assert!(cmd
        .windows(2)
        .any(|w| w == ["--model", "gemini-pro-orchestrator-neon"]));
    assert!(!cmd.contains(&"--effort".into()));
    let at = cmd.iter().position(|arg| arg == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&cmd[at + 1]).unwrap();
    assert_eq!(
        settings["orchestrator"],
        json!({
            "planner": "Gemini Neon (XHigh)",
            "executor": "Gemini Hydrogen (XHigh)",
        })
    );
}

#[test]
fn session_starts_fresh_on_new_cli_after_pick_changes_and_resumes_same_cli() {
    let mut conn = prw_store::store::open(Path::new(":memory:")).unwrap();
    let state = StateDir::new("/no/such/state");
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier);

    let claude_settings = Settings::from(json!({"sessions": {"cli": "claude"}}));
    let job = job_of(Kind::Review, "", "201");
    let pick = Pick::of(&claude_settings, job.kind);
    let wanted = Launcher::wanted_record(&job, None, None, &pick).unwrap();
    let Claim::Placed(id) = Record::claim(&mut conn, &wanted, true).unwrap() else {
        panic!("expected placed");
    };
    Record::set_state(&mut conn, &id, Session::Ended).unwrap();

    assert_eq!(
        Record::claim(&mut conn, &wanted, true).unwrap(),
        Claim::Resumed(id.clone())
    );
    let kept = Record::get(&conn, &id).unwrap().unwrap();
    assert_eq!(kept.cli, Cli::Claude);
    let resume_pick = Pick {
        cli: kept.cli,
        ..claude_pick()
    };
    let options = Options::of(&job, &state, kept.id.as_str(), &resume_pick);
    let args = RunArgs {
        job: &job,
        session: &kept,
        program: Path::new("/bin/claude"),
        resume: true,
        pick: &resume_pick,
    };
    let cmd = launcher.build_command(&args, &options, Path::new("/bin/prw"));
    assert_eq!(cmd[0], "/bin/claude");
    assert_eq!(cmd[1], "--resume");
    Record::set_state(&mut conn, &id, Session::Ended).unwrap();

    let agy_settings = Settings::from(json!({"sessions": {"cli": "agy"}}));
    let agy_pick = Pick::of(&agy_settings, job.kind);
    let wanted_again = Launcher::wanted_record(&job, None, None, &agy_pick).unwrap();
    let Claim::Placed(agy_id) = Record::claim(&mut conn, &wanted_again, true).unwrap() else {
        panic!("foreign cli must place a fresh row");
    };
    assert_ne!(agy_id, id);
    assert_eq!(Record::get(&conn, &agy_id).unwrap().unwrap().cli, Cli::Agy);

    let job2 = job_of(Kind::Review, "", "202");
    let agy_pick2 = Pick::of(&agy_settings, job2.kind);
    let mut wanted2 = Launcher::wanted_record(&job2, None, None, &agy_pick2).unwrap();
    assert_eq!(wanted2.cli, Cli::Agy);
    assert_eq!(wanted2.conversation, None);
    wanted2.conversation = "conv-agy-1".parse().ok();
    let Claim::Placed(id2) = Record::claim(&mut conn, &wanted2, true).unwrap() else {
        panic!("expected placed");
    };
    Record::set_state(&mut conn, &id2, Session::Ended).unwrap();

    assert_eq!(
        Record::claim(&mut conn, &wanted2, true).unwrap(),
        Claim::Resumed(id2.clone())
    );
    let kept2 = Record::get(&conn, &id2).unwrap().unwrap();
    assert_eq!(kept2.cli, Cli::Agy);
    let resume_pick2 = Pick {
        cli: kept2.cli,
        ..claude_pick()
    };
    let options2 = Options::of(&job2, &state, kept2.id.as_str(), &resume_pick2);
    let args2 = RunArgs {
        job: &job2,
        session: &kept2,
        program: Path::new("/bin/agy"),
        resume: true,
        pick: &resume_pick2,
    };
    let cmd2 = launcher.build_command(&args2, &options2, Path::new("/bin/prw"));
    assert_eq!(cmd2[0], "/bin/agy");
    assert!(cmd2
        .windows(2)
        .any(|w| w == ["--conversation", "conv-agy-1"]));
    Record::set_state(&mut conn, &id2, Session::Ended).unwrap();

    let claude_pick2 = Pick::of(&claude_settings, job2.kind);
    let wanted2_again = Launcher::wanted_record(&job2, None, None, &claude_pick2).unwrap();
    let Claim::Placed(claude_id2) = Record::claim(&mut conn, &wanted2_again, true).unwrap() else {
        panic!("foreign cli must place a fresh row");
    };
    assert_ne!(claude_id2, id2);
    assert_eq!(
        Record::get(&conn, &claude_id2).unwrap().unwrap().cli,
        Cli::Claude
    );
}

#[cfg(unix)]
#[test]
fn start_resolves_provider_from_signed_in_state_and_records_signed_out_rule_reason() {
    use std::os::unix::fs::PermissionsExt;

    let world = SessionWorld::new("signed-in-resolve");
    let bin = world.dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fake_agy = bin.join("agy");
    std::fs::write(&fake_agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
    std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    let mut sessions = MockSessions::new();
    sessions
        .expect_start()
        .times(2)
        .returning(|_, _, _, _| Ok(()));
    let programs = MockPrograms::new();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);

    let work_dir = world.dir.join("work");
    let job = Job {
        kind: Kind::Review,
        repo: "orders",
        pr: "301",
        ticket: "",
        folder: Some(work_dir.clone()),
        input: "review",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    let Started::Started(id) = launcher.start(&job).unwrap() else {
        panic!("expected started");
    };
    let mut conn = store::open(&world.state.db()).unwrap();
    let rec = Record::get(&conn, &id).unwrap().unwrap();
    assert_eq!(rec.cli, Cli::Agy);
    Record::set_state(&mut conn, &id, Session::Ended).unwrap();

    let fake_claude = bin.join("claude");
    std::fs::write(&fake_claude, "#!/bin/sh\necho '{\"loggedIn\":true}'\n").unwrap();
    std::fs::set_permissions(&fake_claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(&fake_agy, "#!/bin/sh\necho 'unauthenticated' >&2\nexit 1\n").unwrap();
    std::fs::write(
        world.state.config(),
        r#"{"sessions":{"cli":"claude","provider_rules":[{"session":"review","cli":"agy","model":"","effort":""}]}}"#,
    )
    .unwrap();
    prw_core::cli::providers::Providers::clear_cache();

    let job2 = Job {
        kind: Kind::Review,
        repo: "orders",
        pr: "302",
        ticket: "",
        folder: Some(work_dir),
        input: "review",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    let Started::Started(id2) = launcher.start(&job2).unwrap() else {
        panic!("expected started");
    };
    let rec2 = Record::get(&conn, &id2).unwrap().unwrap();
    assert_eq!(rec2.cli, Cli::Claude);
    assert!(
        rec2.cli_why.contains("Antigravity is signed out"),
        "{}",
        rec2.cli_why
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
}

#[test]
fn continue_from_returns_existing_live_session_without_relaunching_or_removing() {
    let world = SessionWorld::new("continue-idempotent");
    let mut conn = store::open(&world.state.db()).unwrap();
    let prior = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-9"),
        job: "build".into(),
        state: "ended".into(),
        cli: Cli::Claude,
        folder: world.dir.join("work").display().to_string(),
        ..Record::new("PRJ-9-build".parse().unwrap())
    };
    let existing = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-9"),
        job: "build".into(),
        state: "working".into(),
        cli: Cli::Agy,
        continued_from: Some(prior.id.clone()),
        folder: prior.folder.clone(),
        ..Record::new("PRJ-9-build-agy".parse().unwrap())
    };
    assert_eq!(
        Record::claim(&mut conn, &existing, false).unwrap(),
        Claim::Placed(existing.id.clone())
    );
    Record::set_state(&mut conn, &existing.id, Session::Working).unwrap();

    let empty_bin = world.dir.join("empty-bin");
    std::fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);

    let mut sessions = MockSessions::new();
    sessions.expect_start().times(0);
    let programs = MockPrograms::new();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);

    let returned = launcher
        .continue_from(&mut conn, &prior, &Pick::plain(Cli::Agy), "go on")
        .expect("idempotent return of live continuation");
    assert_eq!(returned, existing.id);
    let still_there = Record::get(&conn, &existing.id)
        .unwrap()
        .expect("live session record preserved");
    assert_eq!(still_there.state, "working");

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
}

#[cfg(unix)]
#[test]
fn resuming_an_orchestrator_rule_session_keeps_model_settings_and_guard_flag() {
    use std::os::unix::fs::PermissionsExt;

    let world = SessionWorld::new("resume-orchestrator");
    let bin = world.dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fake_agy = bin.join("agy");
    std::fs::write(
        &fake_agy,
        "#!/bin/sh\nif [ \"$1\" = \"usage\" ]; then\n  echo '{\"command\":{\"data\":{\"groups\":[]}}}'\nelse\n  echo 'gemini-pro-orchestrator-neon  Orchestrator (Neon)'\nfi\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let skill_dir = world.state.join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill_dir).unwrap();
    std::fs::write(
        skill_dir.join("SKILL.md"),
        "---\nname: prw-pr-implement\n---\nbody\n",
    )
    .unwrap();
    let plugin_skill = world.state.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&plugin_skill).unwrap();
    std::fs::write(
        plugin_skill.join("SKILL.md"),
        "---\nname: prw-pr-implement\n---\nbody\n",
    )
    .unwrap();
    std::fs::write(
        world.state.config(),
        r#"{"sessions":{"cli":"claude","provider_rules":[{"session":"build","cli":"agy","model":"gemini-pro-orchestrator-neon","effort":"xhigh"}]}}"#,
    )
    .unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    let work_dir = world.dir.join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let job = Job {
        kind: Kind::Build,
        repo: "orders",
        pr: "",
        ticket: "SHOP-7",
        folder: Some(work_dir),
        input: "build it",
        short: false,
        pass: Pass::Full,
        model: None,
    };

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    let captured: std::sync::Arc<std::sync::Mutex<Vec<Vec<String>>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let cap_clone = std::sync::Arc::clone(&captured);
    sessions
        .expect_start()
        .times(2)
        .returning(move |_, _, _, cmd| {
            cap_clone.lock().unwrap().push(cmd.to_vec());
            Ok(())
        });
    let programs = MockPrograms::new();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);

    let Started::Started(id) = launcher.start(&job).unwrap() else {
        panic!("expected started");
    };
    let mut conn = store::open(&world.state.db()).unwrap();
    Record::set_state(&mut conn, &id, Session::Ended).unwrap();
    launcher.resume_with(&id, "continue").unwrap();

    let cmds = captured.lock().unwrap();
    let resumed_cmd = &cmds[1];
    assert!(
        resumed_cmd
            .windows(2)
            .any(|w| w == ["--model", "gemini-pro-orchestrator-neon"]),
        "resumed cmd lost --model: {resumed_cmd:?}"
    );
    let at = resumed_cmd.iter().position(|a| a == "--settings").unwrap();
    let settings: Value = serde_json::from_str(&resumed_cmd[at + 1]).unwrap();
    assert_eq!(
        settings["orchestrator"]["planner"],
        json!("Gemini Neon (XHigh)")
    );
    let hooks = std::fs::read_to_string(world.state.session_agents(&id).join(".agents/hooks.json"))
        .unwrap();
    assert!(
        hooks.contains(r#"\"orchestrator\":true"#) || hooks.contains("\"orchestrator\":true"),
        "guard lost orchestrator flag on resume: {hooks}"
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
}

#[cfg(unix)]
#[test]
fn start_from_applies_build_provider_rule_model_effort_and_fallback() {
    use std::os::unix::fs::PermissionsExt;

    let world = SessionWorld::new("start-from-rules");
    let bin = world.dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fake_agy = bin.join("agy");
    std::fs::write(
        &fake_agy,
        "#!/bin/sh\nif [ \"$1\" = \"usage\" ]; then\n  echo '{\"command\":{\"data\":{\"groups\":[{\"name\":\"Gemini Models\",\"description\":\"\",\"buckets\":[{\"id\":\"g-5h\",\"name\":\"5h\",\"window\":\"5h\",\"remaining_fraction\":0.9,\"reset_time\":\"\"}]}]}}}'\nelse\n  echo 'gemini-pro-orchestrator-neon  Orchestrator (Neon)'\nfi\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let fake_claude = bin.join("claude");
    std::fs::write(&fake_claude, "#!/bin/sh\necho '{\"loggedIn\":true}'\n").unwrap();
    std::fs::set_permissions(&fake_claude, std::fs::Permissions::from_mode(0o755)).unwrap();

    for path in [
        world.state.join("skills/prw-pr-implement"),
        world.state.session_skills().join("skills/prw-pr-implement"),
    ] {
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(
            path.join("SKILL.md"),
            "---\nname: prw-pr-implement\n---\nbody\n",
        )
        .unwrap();
    }

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    let mut conn = store::open(&world.state.db()).unwrap();
    let plan = Record {
        kind: Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("SHOP-10"),
        job: "plan".into(),
        conversation: "plan-conv-1".parse().ok(),
        state: "ended".into(),
        cli: Cli::Claude,
        folder: world.dir.join("work").display().to_string(),
        ..Record::new("SHOP-10-orders-plan".parse().unwrap())
    };
    Record::claim(&mut conn, &plan, false).unwrap();
    Record::set_state(&mut conn, &plan.id, Session::Ended).unwrap();

    std::fs::write(
        world.state.config(),
        r#"{"sessions":{"cli":"claude","provider_rules":[{"session":"build","cli":"agy","model":"gemini-pro-orchestrator-neon","effort":"xhigh"}]}}"#,
    )
    .unwrap();

    let captured: std::sync::Arc<std::sync::Mutex<Vec<Vec<String>>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let cap_clone = std::sync::Arc::clone(&captured);
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(2)
        .returning(move |_, _, _, cmd| {
            cap_clone.lock().unwrap().push(cmd.to_vec());
            Ok(())
        });
    let programs = MockPrograms::new();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);

    let work_dir = world.dir.join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let job = Job {
        kind: Kind::Build,
        repo: "orders",
        pr: "",
        ticket: "SHOP-10",
        folder: Some(work_dir.clone()),
        input: "build it",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    let Started::Started(build_id) = launcher
        .start_from(&job, plan.conversation.as_ref())
        .unwrap()
    else {
        panic!("expected started");
    };
    let build_rec = Record::get(&conn, &build_id).unwrap().unwrap();
    assert_eq!(build_rec.cli, Cli::Agy);
    assert_ne!(build_rec.conversation, plan.conversation);
    Record::set_state(&mut conn, &build_id, Session::Ended).unwrap();

    std::fs::write(
        world.state.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    )
    .unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-until", "claude", &(clock::now() + 3600).to_string())
        .unwrap();
    let job2 = Job {
        kind: Kind::Build,
        repo: "orders",
        pr: "",
        ticket: "SHOP-11",
        folder: Some(work_dir),
        input: "build it",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    let Started::Started(fallback_id) = launcher
        .start_from(&job2, plan.conversation.as_ref())
        .unwrap()
    else {
        panic!("expected fallback started");
    };
    let fallback_rec = Record::get(&conn, &fallback_id).unwrap().unwrap();
    assert_eq!(fallback_rec.cli, Cli::Agy);
    assert!(
        fallback_rec
            .cli_why
            .contains("Claude Code reached its usage limit"),
        "{}",
        fallback_rec.cli_why
    );

    let cmds = captured.lock().unwrap();
    assert!(
        cmds[0]
            .windows(2)
            .any(|w| w == ["--model", "gemini-pro-orchestrator-neon"]),
        "{:?}",
        cmds[0]
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
}

fn ended_session_in_worktree(name: &str) -> (SessionWorld, SessionId) {
    let world = SessionWorld::new(name);
    let skill_dir = world.state.session_skills().join("skills/prw-pr-fix");
    std::fs::create_dir_all(&skill_dir).unwrap();
    std::fs::write(
        skill_dir.join("SKILL.md"),
        "---\nname: prw-pr-fix\n---\nbody\n",
    )
    .unwrap();
    let work_dir = world.dir.join("worktree");
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join(".git"), "gitdir: /fake").unwrap();
    let job = Job {
        kind: Kind::Fix,
        repo: "api",
        pr: "1",
        ticket: "",
        folder: Some(work_dir),
        input: "fix it",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let programs = MockPrograms::new();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);
    let Started::Started(id) = launcher.start(&job).unwrap() else {
        panic!("expected started");
    };
    end_session(&world, &id);
    (world, id)
}

fn session_in_the_worktree(world: &SessionWorld, id: &str, kind: Kind) -> SessionId {
    let other = Record {
        kind,
        pr: "other#9".into(),
        folder: format!("{}/", world.dir.join("worktree").display()),
        ..Record::new(id.parse().unwrap())
    };
    let mut conn = store::open(&world.state.db()).unwrap();
    Record::claim(&mut conn, &other, false).unwrap();
    other.id
}

fn end_session(world: &SessionWorld, id: &SessionId) {
    let mut conn = store::open(&world.state.db()).unwrap();
    Record::set_state(&mut conn, id, Session::Ended).unwrap();
}

fn state_of(world: &SessionWorld, id: &SessionId) -> String {
    let conn = store::open(&world.state.db()).unwrap();
    Record::get(&conn, id).unwrap().unwrap().state
}

fn resume_starting(world: &SessionWorld, id: &SessionId, starts: usize) -> Result<(), Error> {
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(starts)
        .returning(|_, _, _, _| Ok(()));
    Launcher::resume_only(&world.state, &sessions, &MockPrograms::new(), id, "go on").map(drop)
}

#[test]
fn a_session_is_not_resumed_in_a_checkout_where_another_works() {
    let (world, id) = ended_session_in_worktree("resume-folder-taken");
    session_in_the_worktree(&world, "conflict-9", Kind::Conflict);
    let err = resume_starting(&world, &id, 0).unwrap_err();
    assert_eq!(
        err.to_string(),
        format!(
            "conflict-9 works in {}: {id} is not resumed there",
            world.dir.join("worktree").display()
        )
    );
    assert_eq!(state_of(&world, &id), "ended");
}

#[test]
fn a_chat_or_a_session_of_yours_in_the_checkout_stops_no_resume() {
    let (world, id) = ended_session_in_worktree("resume-beside-chat");
    session_in_the_worktree(&world, "chat-9", Kind::Chat);
    session_in_the_worktree(&world, "mine-9", Kind::Mine);
    resume_starting(&world, &id, 1).unwrap();
}

#[test]
fn a_chat_is_resumed_in_a_checkout_where_a_session_works() {
    let (world, id) = ended_session_in_worktree("resume-chat-beside-fix");
    let chat = session_in_the_worktree(&world, "chat-9", Kind::Chat);
    end_session(&world, &chat);
    let mut conn = store::open(&world.state.db()).unwrap();
    Record::set_state(&mut conn, &id, Session::Working).unwrap();
    resume_starting(&world, &chat, 1).unwrap();
}

#[test]
fn a_session_is_resumed_once_the_other_in_its_checkout_ended() {
    let (world, id) = ended_session_in_worktree("resume-other-ended");
    let other = session_in_the_worktree(&world, "conflict-9", Kind::Conflict);
    end_session(&world, &other);
    resume_starting(&world, &id, 1).unwrap();
}

#[test]
fn a_session_is_not_resumed_while_a_live_one_cannot_be_read() {
    let (world, id) = ended_session_in_worktree("resume-live-unread");
    let mut conn = store::open(&world.state.db()).unwrap();
    crate::testhelp::TestSessions::damaged_running(&mut conn, &"fix-9".parse().unwrap()).unwrap();
    let err = resume_starting(&world, &id, 0).unwrap_err();
    assert!(matches!(err, Error::Unread(_)), "{err}");
    assert_eq!(state_of(&world, &id), "ended");
}

#[test]
fn a_fix_session_reads_the_clone_of_each_watched_repo_that_exists_and_no_checkout() {
    let dir = std::env::temp_dir().join(format!("prw-launch-clones-{}", std::process::id()));
    let state = StateDir::new(dir.join("state"));
    let clone = dir.join("orders");
    std::fs::create_dir_all(&clone).unwrap();
    std::fs::create_dir_all(state.config().parent().unwrap()).unwrap();
    let config = serde_json::json!({"repos": [
        {"name": "orders", "repo": "acme/orders", "folder": clone.display().to_string()},
        {"name": "gone", "repo": "acme/gone", "folder": dir.join("gone").display().to_string()},
    ]});
    std::fs::write(state.config(), config.to_string()).unwrap();
    let folders = |kind| {
        Launcher::of(
            &state,
            &MockSessions::new(),
            &MockPrograms::new(),
            &MockProvider::new(),
            &MockNotifier::new(),
        )
        .read_folders(kind, false)
    };
    let fix = folders(Kind::Fix);
    assert!(fix.contains(&clone.display().to_string()));
    assert!(!fix
        .iter()
        .any(|f| f.contains("gone") || f.contains(".pr-watch/checkouts")));
    assert!(!folders(Kind::Review).contains(&clone.display().to_string()));
    drop(std::fs::remove_dir_all(&dir));
}

#[test]
fn a_fix_session_reads_its_story_work_folder_only_and_never_tickets_dir() {
    let dir = std::env::temp_dir().join(format!("prw-launch-fix-work-{}", std::process::id()));
    let state = StateDir::new(dir.join("state"));
    let tickets_dir = dir.join("tickets-notes");
    let checkout = dir.join("checkout");
    let work = state.ticket_work(&TicketKey::parse_unit("API-8139").unwrap().0);
    std::fs::create_dir_all(&tickets_dir).unwrap();
    std::fs::create_dir_all(&checkout).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.config().parent().unwrap()).unwrap();
    std::fs::write(
        state.config(),
        serde_json::json!({"tickets_dir": tickets_dir.display().to_string()}).to_string(),
    )
    .unwrap();
    let (sessions, programs, claude, notifier) = (
        MockSessions::new(),
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let launcher = Launcher::of(&state, &sessions, &programs, &claude, &notifier);
    let mut job = job_of(Kind::Fix, "API-8139", "310");
    job.folder = Some(checkout.clone());
    let options = Options::of(&job, &state, "fix-ops-310", &claude_pick());
    let id: SessionId = "fix-ops-310".parse().unwrap();
    let cmd = launcher.guard_command(Path::new("/bin/prw"), &options, &job, &id, Cli::Claude);
    let start = cmd.find('{').unwrap();
    let end = cmd.rfind('}').unwrap();
    let limits: Value = serde_json::from_str(&cmd[start..=end]).unwrap();
    let work_str = work.display().to_string();
    let tickets_str = tickets_dir.display().to_string();
    let folders: Vec<&str> = limits["folders"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let read: Vec<&str> = limits["read"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(read.contains(&work_str.as_str()), "read: {read:?}");
    assert!(
        !folders.contains(&work_str.as_str()),
        "folders: {folders:?}"
    );
    assert!(!read.contains(&tickets_str.as_str()), "read: {read:?}");
    assert!(
        !folders.contains(&tickets_str.as_str()),
        "folders: {folders:?}"
    );
    drop(std::fs::remove_dir_all(&dir));
}

fn plan_job(world: &SessionWorld) -> Job<'static> {
    let skill = world.dir.join("release/skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: prw-pr-implement\n---\nbody\n",
    )
    .unwrap();
    let work_dir = world.dir.join("work");
    Job {
        kind: Kind::Plan,
        repo: "orders",
        pr: "",
        ticket: "PRJ-1",
        folder: Some(work_dir),
        input: "run",
        short: false,
        pass: Pass::Full,
        model: None,
    }
}

#[test]
fn a_plan_job_gets_its_steps_page() {
    let world = SessionWorld::new("plan-page");
    let mut sessions = MockSessions::new();
    let flag = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&flag);
    sessions
        .expect_start()
        .once()
        .returning(move |_, _, _, command| {
            seen.lock().unwrap().extend(command.iter().cloned());
            Ok(())
        });
    let (programs, claude, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);
    launcher.start(&plan_job(&world)).unwrap();
    let command = flag.lock().unwrap().clone();
    let at = command
        .iter()
        .position(|one| one == "--append-system-prompt-file")
        .expect("the page flag");
    let page = std::fs::read_to_string(&command[at + 1]).unwrap();
    assert!(page.starts_with("# Your step's page"), "{page}");
    assert!(command[at + 1]
        .replace('\\', "/")
        .contains("/instructions/pages/build-plan-orders.md"));
}

#[test]
fn a_gone_piece_starts_no_session() {
    let world = SessionWorld::new("gone-piece");
    Instructions {
        state_dir: &world.state,
    }
    .add_typed(&InstructionAdd {
        kind: "text".into(),
        value: "Be brief".into(),
        ..InstructionAdd::default()
    })
    .unwrap();
    std::fs::remove_file(world.state.join("instructions/be-brief.md")).unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_start().times(0);
    let (programs, claude, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);
    let err = launcher.start(&plan_job(&world)).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Could not start: your layer is gone: text be-brief"
    );
    let conn = prw_store::store::open(&world.state.db()).unwrap();
    assert_eq!(
        Record::live(&conn)
            .unwrap()
            .iter()
            .map(|one| one.id.to_string())
            .collect::<Vec<_>>(),
        Vec::<String>::new()
    );
}

#[test]
fn a_missing_review_piece_starts_no_review_session() {
    let world = SessionWorld::new("gone-review-piece");
    Instructions {
        state_dir: &world.state,
    }
    .add_typed(&InstructionAdd {
        kind: "text".into(),
        value: "Be fair".into(),
        step: Some("others".into()),
        ..InstructionAdd::default()
    })
    .unwrap();
    std::fs::remove_file(world.state.join("instructions/be-fair.md")).unwrap();
    let skill = world.dir.join("release/skills/prw-pr-review");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: prw-pr-review\n---\nbody\n",
    )
    .unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_start().times(0);
    let (programs, claude, notifier) = (
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);
    let err = launcher
        .start(&job_of(Kind::Review, "", "201"))
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Could not start: your layer is gone: text be-fair"
    );
}

#[test]
fn resume_with_fails_still_running_on_timeout_and_leaves_record_ended() {
    let (world, id) = ended_session_in_worktree("resume-timeout");
    let mut sessions = MockSessions::new();
    sessions.expect_info().returning(|id| {
        Err(prw_core::session::ClientError::Session {
            id: id.to_string(),
            why: std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer in 10s"),
        })
    });
    sessions.expect_start().times(0);

    let err = with_launcher_on(&world.state, &sessions, |launcher| {
        launcher.resume_with(&id, "continue")
    })
    .unwrap_err();

    assert!(matches!(err, Error::StillRunning(_)), "{err}");
    let conn = store::open(&world.state.db()).unwrap();
    assert_eq!(Record::get(&conn, &id).unwrap().unwrap().state, "ended");
}

#[test]
fn resume_with_on_a_working_record_returns_runs_already_and_touches_nothing() {
    let (world, id) = ended_session_in_worktree("resume-working");
    let mut conn = store::open(&world.state.db()).unwrap();
    Record::set_state(&mut conn, &id, Session::Working).unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_start().times(0);

    let err = with_launcher_on(&world.state, &sessions, |launcher| {
        launcher.resume_with(&id, "continue")
    })
    .unwrap_err();

    assert!(matches!(err, Error::RunsAlready(_)), "{err}");
    assert_eq!(Record::get(&conn, &id).unwrap().unwrap().state, "working");
}

#[test]
fn resume_with_sweeps_stale_session_agents_folder() {
    let (world, id) = ended_session_in_worktree("resume-sweep");
    let stale_id: SessionId = Job {
        kind: Kind::Plan,
        repo: "orders",
        pr: "",
        ticket: "PRJ-1",
        folder: None,
        input: "",
        short: false,
        pass: Pass::Full,
        model: None,
    }
    .name()
    .parse()
    .unwrap();
    let stale_dir = world.state.session_agents(&stale_id).join(".agents");
    std::fs::create_dir_all(&stale_dir).unwrap();
    std::fs::write(stale_dir.join("hooks.json"), "{}").unwrap();
    let mut sessions = MockSessions::new();
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| Ok(()));

    with_launcher_on(&world.state, &sessions, |launcher| {
        launcher.resume_with(&id, "continue")
    })
    .unwrap();

    assert!(!world.state.session_agents(&stale_id).exists());
}

#[test]
fn guarded_kinds_keep_read_write_skills_and_web_without_bash_rules() {
    for kind in [
        Kind::Review,
        Kind::Plan,
        Kind::Build,
        Kind::Fix,
        Kind::Conflict,
        Kind::Check,
        Kind::Local,
        Kind::Watch,
    ] {
        let allowed = Launcher::allowed(kind);
        assert!(
            allowed
                .iter()
                .all(|rule| rule != "Bash" && !rule.starts_with("Bash(")),
            "{kind:?}: {allowed:?}"
        );
        let expected_tools: &[&str] = if matches!(kind, Kind::Review | Kind::Watch) {
            &["Read", "Glob", "Grep"]
        } else {
            &["Read", "Write", "Edit", "Glob", "Grep"]
        };
        for tool in expected_tools {
            assert!(
                allowed.iter().any(|rule| rule == tool),
                "{kind:?} missing {tool}: {allowed:?}"
            );
        }
        if matches!(kind, Kind::Review | Kind::Watch) {
            for tool in ["Write", "Edit"] {
                assert!(
                    !allowed.iter().any(|rule| rule == tool),
                    "{kind:?} must not allow {tool}: {allowed:?}"
                );
            }
        }
        let settings = settings_of(kind, "PRJ-1", "12");
        let rules: Vec<String> = settings["permissions"]["allow"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| rule.as_str().unwrap().to_string())
            .collect();
        assert!(
            rules
                .iter()
                .all(|rule| rule != "Bash" && !rule.starts_with("Bash(")),
            "{kind:?} settings: {rules:?}"
        );
    }
    let review = Launcher::allowed(Kind::Review);
    for expected in [
        "Skill(prw-pr-review)",
        "WebFetch(domain:swagger.io)",
        "WebFetch(domain:spec.openapis.org)",
    ] {
        assert!(
            review.iter().any(|rule| rule == expected),
            "review missing {expected}: {review:?}"
        );
    }
}

#[test]
fn read_only_kinds_omit_write_and_edit_from_allowed_permissions() {
    for kind in [Kind::Review, Kind::Watch] {
        let allowed = Launcher::allowed(kind);
        for tool in ["Read", "Glob", "Grep"] {
            assert!(
                allowed.iter().any(|rule| rule == tool),
                "{kind:?} missing {tool}: {allowed:?}"
            );
        }
        for tool in ["Write", "Edit"] {
            assert!(
                !allowed.iter().any(|rule| rule == tool),
                "{kind:?} must not allow {tool}: {allowed:?}"
            );
        }
        let settings = settings_of(kind, "PRJ-1", "12");
        let rules: Vec<&str> = settings["permissions"]["allow"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        for tool in ["Write", "Edit"] {
            assert!(
                !rules.contains(&tool),
                "{kind:?} settings must not allow {tool}: {rules:?}"
            );
        }
    }
    for kind in [
        Kind::Plan,
        Kind::Build,
        Kind::Fix,
        Kind::Conflict,
        Kind::Check,
        Kind::Local,
    ] {
        let allowed = Launcher::allowed(kind);
        for tool in ["Read", "Write", "Edit", "Glob", "Grep"] {
            assert!(
                allowed.iter().any(|rule| rule == tool),
                "{kind:?} missing {tool}: {allowed:?}"
            );
        }
    }
}

#[test]
fn start_from_removes_placed_record_on_host_failure_while_plain_start_keeps_ended() {
    use prw_core::session::StartError;

    let world = SessionWorld::new("start-from-fail");
    let work_dir = world.dir.join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let skill = world.state.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    let mut conn = store::open(&world.state.db()).unwrap();
    let plan = Record {
        kind: Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("SHOP-70"),
        job: "plan".into(),
        conversation: "plan-conv-70".parse().ok(),
        state: "ended".into(),
        cli: Cli::Claude,
        folder: work_dir.display().to_string(),
        ..Record::new("SHOP-70-orders-plan".parse().unwrap())
    };
    Record::claim(&mut conn, &plan, false).unwrap();
    Record::set_state(&mut conn, &plan.id, Session::Ended).unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(2)
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("exit 1".into())));
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(|name| (name == "claude").then(|| PathBuf::from("/fake/claude")));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);

    let build_job = Job {
        kind: Kind::Build,
        repo: "orders",
        pr: "",
        ticket: "SHOP-70",
        folder: Some(work_dir.clone()),
        input: "build it",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    assert!(launcher
        .start_from(&build_job, plan.conversation.as_ref())
        .is_err());
    assert!(Record::get(&conn, &build_job.name().parse().unwrap())
        .unwrap()
        .is_none());
    let kept_plan = Record::get(&conn, &plan.id).unwrap().unwrap();
    assert_eq!(kept_plan.state, "ended");
    assert_eq!(kept_plan.conversation, plan.conversation);

    let plain_job = Job {
        kind: Kind::Plan,
        repo: "orders",
        pr: "",
        ticket: "SHOP-71",
        folder: Some(work_dir),
        input: "plan it",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    assert!(launcher.start(&plain_job).is_err());
    let plain_rec = Record::get(&conn, &plain_job.name().parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(plain_rec.state, "ended");
}

#[test]
fn every_kind_launches_with_hooks_switched_on_at_the_top_level() {
    for kind in Kind::STARTED {
        let settings = settings_of(kind, "API-8120", "");
        assert_eq!(
            settings["disableAllHooks"],
            json!(false),
            "{kind:?} must say hooks stay on"
        );
    }
}

#[cfg(unix)]
#[test]
fn fix_session_resumes_on_other_cli_when_its_cli_is_out_through_start_and_resume_with() {
    use std::os::unix::fs::PermissionsExt;

    let world = SessionWorld::new("fix-resume-handover");
    let skill_dir = world.state.session_skills().join("skills/prw-pr-fix");
    std::fs::create_dir_all(&skill_dir).unwrap();
    std::fs::write(
        skill_dir.join("SKILL.md"),
        "---\nname: prw-pr-fix\n---\nbody\n",
    )
    .unwrap();
    let work_dir = world.dir.join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let bin = world.dir.join("bin");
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

    Settings::put(
        &world.state,
        &["sessions", "usage_fallback"],
        serde_json::json!(true),
    )
    .unwrap();
    let mut conn = store::open(&world.state.db()).unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-until", "claude", "9999999999")
        .unwrap();

    let prior1 = Record {
        kind: Kind::Fix,
        pr: "orders#9501".into(),
        job: "fix".into(),
        state: "starting".into(),
        cli: Cli::Claude,
        folder: work_dir.display().to_string(),
        restarted: true,
        ..Record::new("orders-9501-fix".parse().unwrap())
    };
    assert_eq!(
        Record::claim(&mut conn, &prior1, false).unwrap(),
        Claim::Placed(prior1.id.clone())
    );
    Record::set_state(&mut conn, &prior1.id, Session::Ended).unwrap();

    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(2)
        .returning(|_, _, _, _| Ok(()));
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher = Launcher::of(&world.state, &sessions, &programs, &claude, &notifier);

    let job = Job {
        kind: Kind::Fix,
        repo: "orders",
        pr: "9501",
        ticket: "",
        folder: Some(work_dir.clone()),
        input: "new review finding on line 42",
        short: false,
        pass: Pass::Recheck,
        model: None,
    };
    let Started::Started(started_id) = launcher.start(&job).unwrap() else {
        panic!("expected Started");
    };
    let moved1 = Record::get(&conn, &started_id).unwrap().unwrap();
    assert_eq!(moved1.cli, Cli::Agy);
    assert_eq!(moved1.continued_from, Some(prior1.id.clone()));
    assert!(moved1.restarted);
    assert!(
        moved1.first.contains("new review finding on line 42"),
        "{}",
        moved1.first
    );

    let prior2 = Record {
        kind: Kind::Fix,
        pr: "orders#9502".into(),
        job: "fix".into(),
        state: "starting".into(),
        cli: Cli::Claude,
        folder: work_dir.display().to_string(),
        ..Record::new("orders-9502-fix".parse().unwrap())
    };
    assert_eq!(
        Record::claim(&mut conn, &prior2, false).unwrap(),
        Claim::Placed(prior2.id.clone())
    );
    Record::set_state(&mut conn, &prior2.id, Session::Ended).unwrap();

    let resumed_id = launcher
        .resume_with(&prior2.id, "second finding on line 88")
        .unwrap();
    let moved2 = Record::get(&conn, &resumed_id).unwrap().unwrap();
    assert_eq!(moved2.cli, Cli::Agy);
    assert_eq!(moved2.continued_from, Some(prior2.id.clone()));
    assert!(
        moved2.first.contains("second finding on line 88"),
        "{}",
        moved2.first
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
}

#[cfg(unix)]
#[test]
fn resume_with_keeps_own_cli_with_room_or_both_out_and_keeps_old_record_on_handover_failure() {
    use std::os::unix::fs::PermissionsExt;

    let world = SessionWorld::new("resume-with-edges");
    let skill_dir = world.state.session_skills().join("skills/prw-pr-fix");
    std::fs::create_dir_all(&skill_dir).unwrap();
    std::fs::write(
        skill_dir.join("SKILL.md"),
        "---\nname: prw-pr-fix\n---\nbody\n",
    )
    .unwrap();
    let work_dir = world.dir.join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let bin = world.dir.join("bin");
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

    Settings::put(
        &world.state,
        &["sessions", "usage_fallback"],
        serde_json::json!(true),
    )
    .unwrap();
    let mut conn = store::open(&world.state.db()).unwrap();

    let rec1 = Record {
        kind: Kind::Fix,
        pr: "orders#9601".into(),
        job: "fix".into(),
        state: "starting".into(),
        cli: Cli::Claude,
        folder: work_dir.display().to_string(),
        ..Record::new("orders-9601-fix".parse().unwrap())
    };
    Record::claim(&mut conn, &rec1, false).unwrap();
    Record::set_state(&mut conn, &rec1.id, Session::Ended).unwrap();

    let mut sessions_ok = MockSessions::new();
    sessions_ok
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions_ok
        .expect_start()
        .times(2)
        .returning(|_, _, _, _| Ok(()));
    let programs = MockPrograms::new();
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let launcher_ok = Launcher::of(&world.state, &sessions_ok, &programs, &claude, &notifier);

    let same_id = launcher_ok.resume_with(&rec1.id, "go on").unwrap();
    assert_eq!(same_id, rec1.id);
    assert_eq!(
        Record::get(&conn, &rec1.id).unwrap().unwrap().cli,
        Cli::Claude
    );

    Record::set_state(&mut conn, &rec1.id, Session::Ended).unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-until", "claude", "9999999999")
        .unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_put("plan-until", "agy", "9999999999")
        .unwrap();
    let both_out_id = launcher_ok.resume_with(&rec1.id, "still go on").unwrap();
    assert_eq!(both_out_id, rec1.id);
    assert_eq!(
        Record::get(&conn, &rec1.id).unwrap().unwrap().cli,
        Cli::Claude
    );

    Record::set_state(&mut conn, &rec1.id, Session::Ended).unwrap();
    prw_store::keep::Keep::on(&conn)
        .note_del("plan-until", "agy")
        .unwrap();
    let before = Record::get(&conn, &rec1.id).unwrap().unwrap();
    let mut sessions_fail = MockSessions::new();
    sessions_fail
        .expect_start()
        .times(1)
        .returning(|_, _, _, _| {
            Err(prw_core::session::StartError::EndedAtOnce(
                "agy failed".into(),
            ))
        });
    let launcher_fail = Launcher::of(&world.state, &sessions_fail, &programs, &claude, &notifier);
    assert!(launcher_fail.resume_with(&rec1.id, "try agy").is_err());
    let after = Record::get(&conn, &rec1.id).unwrap().unwrap();
    assert_eq!(after.state, "ended");
    assert_eq!(after.began, before.began);
    assert!(Record::get(&conn, &"orders-9601-fix-agy".parse().unwrap())
        .unwrap()
        .is_none());

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
}

#[test]
fn a_review_starts_beside_a_live_session_of_another_pr_that_cannot_be_read() {
    let world = SessionWorld::new("unread-beside");
    let conn = store::open(&world.state.db()).unwrap();
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state)
             VALUES ('orders-302-review', 'unread', '', 'orders#302', '', 'orders-302-review', '', 1, 'working')",
            [],
        )
    })
    .unwrap();
    let mut sessions = MockSessions::new();
    sessions
        .expect_start()
        .once()
        .returning(|_, _, _, _| Ok(()));
    sessions
        .expect_info()
        .withf(|id| id.as_str() == "orders-302-review")
        .returning(|_| Ok(serde_json::json!({})));
    let job = Job {
        kind: Kind::Review,
        repo: "orders",
        pr: "301",
        ticket: "",
        folder: Some(world.dir.join("work")),
        input: "review",
        short: false,
        pass: Pass::Full,
        model: None,
    };

    let started =
        with_launcher_on(&world.state, &sessions, |launcher| launcher.start(&job)).unwrap();

    assert!(matches!(started, Started::Started(_)));
    let live = Record::live_rows(&conn).unwrap();
    assert!(
        live.iter()
            .any(|row| row.as_ref().is_err_and(|row| row.id == "orders-302-review")),
        "{live:?}"
    );
}

#[test]
fn retargeted_agy_session_without_conversation_starts_fresh_in_new_folder_via_resume_only() {
    let world = SessionWorld::new("agy-retargeted");
    let new_dir = world.dir.join("new-checkout");
    std::fs::create_dir_all(&new_dir).unwrap();
    let skill = world.state.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    let mut conn = store::open(&world.state.db()).unwrap();
    let sid: SessionId = "PRJ-1-billing-plan".parse().unwrap();
    let record = Record {
        kind: Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("PRJ-1"),
        host: Some(sid.clone()),
        folder: new_dir.display().to_string(),
        conversation: None,
        cli: Cli::Agy,
        state: "ended".into(),
        ..Record::new(sid.clone())
    };
    Record::claim(&mut conn, &record, false).unwrap();
    Record::set_state(&mut conn, &sid, Session::Ended).unwrap();
    drop(conn);

    let expected_dir = new_dir.clone();
    let (mut sessions, mut programs) = mock_pair();
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(1)
        .withf(move |id, _job, setup, command| {
            id.as_str() == "PRJ-1-billing-plan"
                && setup.dir.as_deref() == Some(expected_dir.as_path())
                && !command.iter().any(|arg| arg == "--conversation")
        })
        .returning(|_, _, _, _| Ok(()));
    programs
        .expect_find()
        .returning(|name| (name == "agy").then(|| PathBuf::from("/fake/agy")));

    let handover = "Continue in new folder. Moved to billing.";
    Launcher::resume_only(&world.state, &sessions, &programs, &sid, handover).unwrap();

    let conn = store::open(&world.state.db()).unwrap();
    let kept = Record::get(&conn, &sid).unwrap().unwrap();
    assert!(kept.first.contains(handover), "{}", kept.first);
}

#[cfg(unix)]
fn write_agy_conversation(home: &Path, conv: &str, bound_folder: &Path) {
    let agy_dir = home.join(".gemini/antigravity-cli");
    let logs = agy_dir
        .join("brain")
        .join(conv)
        .join(".system_generated/logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("transcript_full.jsonl"), "{}\n").unwrap();
    let db = agy_dir.join("conversation_summaries.db");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.prepare(
        "CREATE TABLE IF NOT EXISTS conversation_summaries (conversation_id TEXT PRIMARY KEY, workspace_uris TEXT NOT NULL)",
    )
    .unwrap()
    .execute([])
    .unwrap();
    let uri = prw_types::hostpath::HostPath::to_file_uri(
        prw_types::System::current(),
        &bound_folder.to_string_lossy(),
    );
    conn.prepare(
        "INSERT OR REPLACE INTO conversation_summaries (conversation_id, workspace_uris) VALUES (?1, ?2)",
    )
    .unwrap()
    .execute([conv, &json!([uri]).to_string()])
    .unwrap();
}

#[cfg(unix)]
#[test]
fn agy_conversation_resumes_in_same_folder_and_starts_fresh_on_folder_mismatch_or_missing() {
    use std::os::unix::fs::PermissionsExt;

    let world = SessionWorld::new("agy-folder-resume");
    let home = world.dir.join("home");
    let folder_a = world.dir.join("ops-PRJ-81");
    let folder_b = world.dir.join("gitops-PRJ-81");
    std::fs::create_dir_all(&folder_a).unwrap();
    std::fs::create_dir_all(&folder_b).unwrap();
    let bin = world.dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fake_agy = bin.join("agy");
    std::fs::write(&fake_agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
    std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let skill = world.state.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    write_agy_conversation(&home, "conv-agy-81", &folder_a);

    let mut conn = store::open(&world.state.db()).unwrap();
    let same_id: SessionId = "PRJ-81-ops-plan".parse().unwrap();
    let same_rec = Record {
        kind: Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("PRJ-81"),
        host: Some(same_id.clone()),
        folder: folder_a.display().to_string(),
        conversation: "conv-agy-81".parse().ok(),
        cli: Cli::Agy,
        since: 100,
        began: 100,
        ..Record::new(same_id.clone())
    };
    Record::claim(&mut conn, &same_rec, false).unwrap();
    Record::set_state(&mut conn, &same_id, Session::Ended).unwrap();

    let stale_id: SessionId = "PRJ-81-gitops-plan".parse().unwrap();
    let stale_rec = Record {
        kind: Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("PRJ-81"),
        host: Some(stale_id.clone()),
        folder: folder_b.display().to_string(),
        conversation: "conv-agy-81".parse().ok(),
        cli: Cli::Agy,
        since: 200,
        began: 200,
        ..Record::new(stale_id.clone())
    };
    Record::claim(&mut conn, &stale_rec, false).unwrap();
    Record::set_state(&mut conn, &stale_id, Session::Ended).unwrap();
    drop(conn);

    assert!(same_rec.has_conversation(&folder_a));
    assert!(!same_rec.has_conversation(&folder_b));
    assert!(!stale_rec.has_conversation(&folder_b));

    let captured: std::sync::Arc<std::sync::Mutex<Vec<Vec<String>>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let cap_clone = std::sync::Arc::clone(&captured);
    let (mut sessions, programs) = mock_pair();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(3)
        .returning(move |_, _, _, cmd| {
            cap_clone.lock().unwrap().push(cmd.to_vec());
            Ok(())
        });

    Launcher::resume_only(&world.state, &sessions, &programs, &same_id, "go on").unwrap();
    Launcher::resume_only(&world.state, &sessions, &programs, &stale_id, "go on").unwrap();

    let mut conn = store::open(&world.state.db()).unwrap();
    assert_eq!(
        Record::get(&conn, &stale_id).unwrap().unwrap().conversation,
        None
    );
    Record::set_state(&mut conn, &same_id, Session::Ended).unwrap();
    drop(conn);

    std::fs::remove_dir_all(&folder_a).unwrap();
    assert!(!same_rec.has_conversation(&folder_a));
    Launcher::resume_only(&world.state, &sessions, &programs, &same_id, "go on").unwrap();

    let conn = store::open(&world.state.db()).unwrap();
    assert_eq!(
        Record::get(&conn, &same_id).unwrap().unwrap().conversation,
        None
    );

    let cmds = captured.lock().unwrap();
    assert!(
        cmds[0]
            .windows(2)
            .any(|w| w == ["--conversation", "conv-agy-81"]),
        "same folder must resume: {:?}",
        cmds[0]
    );
    assert!(
        !cmds[1].iter().any(|arg| arg == "--conversation"),
        "mismatched folder must start fresh: {:?}",
        cmds[1]
    );
    assert!(
        !cmds[2].iter().any(|arg| arg == "--conversation"),
        "missing folder must start fresh: {:?}",
        cmds[2]
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
}

#[cfg(unix)]
#[test]
fn start_from_for_agy_drops_conversation_across_folders_and_keeps_it_in_same_folder() {
    use std::os::unix::fs::PermissionsExt;

    let world = SessionWorld::new("agy-start-from-folder");
    let home = world.dir.join("home");
    let folder_a = world.dir.join("ops-PRJ-82");
    let folder_b = world.dir.join("gitops-PRJ-82");
    std::fs::create_dir_all(&folder_a).unwrap();
    std::fs::create_dir_all(&folder_b).unwrap();
    let bin = world.dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fake_agy = bin.join("agy");
    std::fs::write(&fake_agy, "#!/bin/sh\necho 'Gemini 4 Neon'\n").unwrap();
    std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();
    let skill = world.state.session_skills().join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    std::fs::write(world.state.config(), r#"{"sessions":{"cli":"agy"}}"#).unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_core::cli::providers::Providers::clear_cache();

    write_agy_conversation(&home, "conv-plan-82", &folder_a);

    let mut conn = store::open(&world.state.db()).unwrap();
    let plan = Record {
        kind: Kind::Plan,
        key: crate::sessionkey::SessionKey::parse("PRJ-82"),
        job: "plan".into(),
        conversation: "conv-plan-82".parse().ok(),
        state: "ended".into(),
        cli: Cli::Agy,
        folder: folder_a.display().to_string(),
        ..Record::new("PRJ-82-ops-plan".parse().unwrap())
    };
    Record::claim(&mut conn, &plan, false).unwrap();
    Record::set_state(&mut conn, &plan.id, Session::Ended).unwrap();

    let captured: std::sync::Arc<std::sync::Mutex<Vec<Vec<String>>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let cap_clone = std::sync::Arc::clone(&captured);
    let (mut sessions, _) = mock_pair();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(prw_core::session::ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(2)
        .returning(move |_, _, _, cmd| {
            cap_clone.lock().unwrap().push(cmd.to_vec());
            Ok(())
        });

    let job_other = Job {
        kind: Kind::Build,
        repo: "gitops",
        pr: "",
        ticket: "PRJ-82",
        folder: Some(folder_b),
        input: "build in gitops",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    let Started::Started(other_id) = with_launcher_on(&world.state, &sessions, |launcher| {
        launcher.start_from(&job_other, plan.conversation.as_ref())
    })
    .unwrap() else {
        panic!("expected started");
    };
    let other_rec = Record::get(&conn, &other_id).unwrap().unwrap();
    assert_eq!(other_rec.conversation, None);
    Record::set_state(&mut conn, &other_id, Session::Ended).unwrap();

    let job_same = Job {
        kind: Kind::Build,
        repo: "ops",
        pr: "",
        ticket: "PRJ-82",
        folder: Some(folder_a),
        input: "build in ops",
        short: false,
        pass: Pass::Full,
        model: None,
    };
    let Started::Started(same_id) = with_launcher_on(&world.state, &sessions, |launcher| {
        launcher.start_from(&job_same, plan.conversation.as_ref())
    })
    .unwrap() else {
        panic!("expected started");
    };
    let same_rec = Record::get(&conn, &same_id).unwrap().unwrap();
    assert_eq!(same_rec.conversation, plan.conversation);

    let cmds = captured.lock().unwrap();
    assert!(
        !cmds[0].iter().any(|arg| arg == "--conversation"),
        "cross-folder start_from must not pass --conversation: {:?}",
        cmds[0]
    );
    assert!(
        cmds[1]
            .windows(2)
            .any(|w| w == ["--conversation", "conv-plan-82"]),
        "same-folder start_from must pass --conversation: {:?}",
        cmds[1]
    );

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    prw_core::cli::providers::Providers::clear_cache();
}

#[test]
fn orchestrator_commandline_emits_chosen_executor_from_model_row_and_provider_rule() {
    let dir = fresh_dir("prw-launch-orch-exec");
    let state = StateDir::new(&dir);
    let agy_models = json!([
        {"id": "gemini-4-neon", "name": "Gemini Neon", "efforts": ["low", "medium", "high", "xhigh"]},
        {"id": "gemini-helium", "name": "Gemini Helium", "efforts": ["low", "medium", "high", "xhigh"]},
        {"id": "gemini-4-hydrogen", "name": "Gemini Hydrogen", "efforts": ["low", "medium", "high", "xhigh"]},
        {"id": "gemini-pro-orchestrator-neon", "name": "Orchestrator (Neon)", "efforts": ["low", "medium", "high", "xhigh"]},
        {"id": "claude-opus-5-5", "name": "Claude Opus 5.5", "efforts": ["low", "medium", "high"]}
    ]);
    std::fs::write(
        dir.join(prw_core::cli::models::Models::CACHE_FILE),
        agy_models.to_string(),
    )
    .unwrap();

    let run = |config: Value| -> Value {
        std::fs::write(state.config(), config.to_string()).unwrap();
        let settings = Settings::from(config);
        let job = job_of(Kind::Build, "SHOP-9", "");
        let pick = Pick::of(&settings, Kind::Build);
        let session = Record {
            kind: Kind::Build,
            key: crate::sessionkey::SessionKey::parse("SHOP-9"),
            cli: pick.cli,
            ..Record::new(job.name().parse().unwrap())
        };
        let options = Options::of(&job, &state, session.id.as_str(), &pick);
        let args = RunArgs {
            job: &job,
            session: &session,
            program: Path::new("/bin/agy"),
            resume: false,
            pick: &pick,
        };
        let cmd = CommandLine::of(&state).build(&args, &options, Path::new("/bin/prw"));
        let at = cmd.iter().position(|arg| arg == "--settings").unwrap();
        let parsed: Value = serde_json::from_str(&cmd[at + 1]).unwrap();
        parsed["orchestrator"].clone()
    };

    assert_eq!(
        run(json!({
            "sessions": {"cli": "agy"},
            "auto_review": {
                "models": {
                    "agy": {
                        "building": {
                            "model": "gemini-pro-orchestrator-neon",
                            "effort": "high",
                            "executor": "gemini-helium"
                        }
                    }
                }
            }
        })),
        json!({
            "planner": "Gemini Neon (High)",
            "executor": "Gemini Helium (High)"
        })
    );

    assert_eq!(
        run(json!({
            "sessions": {
                "cli": "claude",
                "provider_rules": [
                    {
                        "session": "build",
                        "cli": "agy",
                        "model": "gemini-pro-orchestrator-neon",
                        "effort": "xhigh",
                        "executor": "claude-opus-5-5"
                    }
                ]
            }
        })),
        json!({
            "planner": "Gemini Neon (XHigh)",
            "executor": "Claude Opus 5.5 (High)"
        })
    );

    assert_eq!(
        run(json!({"sessions": {"cli": "agy"}})),
        json!({
            "planner": "Gemini Neon (High)",
            "executor": "Gemini Hydrogen (High)"
        })
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn record_claim_resuming_does_not_reclaim_ended_foreign_cli_row() {
    let world = SessionWorld::new("claim-foreign-cli");
    let mut conn = store::open(&world.state.db()).unwrap();
    let claude_id: SessionId = "PRJ-77-orders-build-claude".parse().unwrap();
    let prior = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-77"),
        job: "build".into(),
        cli: Cli::Claude,
        continued_from: Some("PRJ-77-orders-build".parse().unwrap()),
        folder: world.dir.display().to_string(),
        since: 100,
        began: 100,
        ..Record::new(claude_id.clone())
    };
    assert_eq!(
        Record::claim(&mut conn, &prior, false).unwrap(),
        Claim::Placed(claude_id.clone())
    );
    Record::set_state(&mut conn, &claude_id, Session::Ended).unwrap();

    let wanted = Record {
        kind: Kind::Build,
        key: crate::sessionkey::SessionKey::parse("PRJ-77"),
        job: "build".into(),
        cli: Cli::Agy,
        folder: world.dir.display().to_string(),
        since: 200,
        began: 200,
        ..Record::new("PRJ-77-orders-build".parse().unwrap())
    };
    let claimed = Record::claim(&mut conn, &wanted, true).unwrap();
    assert_eq!(
        claimed,
        Claim::Placed("PRJ-77-orders-build".parse().unwrap()),
        "must not re-claim an ended Claude row when wanted.cli is Agy"
    );
    let kept = Record::get(&conn, &"PRJ-77-orders-build".parse().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(kept.cli, Cli::Agy);
}

#[test]
fn commandline_emits_use_g1_credits_for_agy_from_config_and_omits_for_claude() {
    let dir = fresh_dir("prw-launch-agy-credits");
    let state = StateDir::new(dir.clone());
    let build_cmd = |config: Value, cli: Cli| {
        std::fs::write(state.config(), config.to_string()).unwrap();
        let job = job_of(Kind::Build, "SHOP-9", "");
        let pick = Pick {
            model: match cli {
                Cli::Agy => "gemini-4-neon".into(),
                Cli::Claude => "opus".into(),
            },
            effort: "high".into(),
            ..Pick::plain(cli)
        };
        let session = Record {
            kind: Kind::Build,
            key: crate::sessionkey::SessionKey::parse("SHOP-9"),
            cli,
            ..Record::new(job.name().parse().unwrap())
        };
        let options = Options::of(&job, &state, session.id.as_str(), &pick);
        let program = match cli {
            Cli::Agy => Path::new("/bin/agy"),
            Cli::Claude => Path::new("/bin/claude"),
        };
        let args = RunArgs {
            job: &job,
            session: &session,
            program,
            resume: false,
            pick: &pick,
        };
        CommandLine::of(&state).build(&args, &options, Path::new("/bin/prw"))
    };

    let settings_of = |cmd: &[String]| -> Value {
        let pos = cmd
            .iter()
            .position(|arg| arg == "--settings")
            .expect("command carries --settings");
        serde_json::from_str(&cmd[pos + 1]).unwrap()
    };

    let default_agy = settings_of(&build_cmd(json!({}), Cli::Agy));
    assert_eq!(default_agy["useG1Credits"], json!(false));

    let enabled_agy = settings_of(&build_cmd(
        json!({"sessions": {"agy_use_credits": true}}),
        Cli::Agy,
    ));
    assert_eq!(enabled_agy["useG1Credits"], json!(true));

    let claude = settings_of(&build_cmd(
        json!({"sessions": {"agy_use_credits": true}}),
        Cli::Claude,
    ));
    assert!(claude.get("useG1Credits").is_none());

    let _ = std::fs::remove_dir_all(&dir);
}
