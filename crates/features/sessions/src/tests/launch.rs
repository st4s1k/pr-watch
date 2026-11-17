use super::*;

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
        let folders = Launcher::of(&state).read_folders(kind, false);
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
    let fix = Launcher::of(&state).read_folders(Kind::Fix, false);
    for extra in [
        "/s/skills/prw-pr-implement/references",
        "~/.claude/skills/code-style-rules",
        "~/.claude/skills/verify-changes",
    ] {
        assert!(fix.contains(&extra.to_string()), "{extra}");
    }
    assert_eq!(
        Launcher::of(&state).read_folders(Kind::Build, true),
        ["~/.claude/skills", "/s/skills", "/s/session-skills"]
    );
    assert!(!Launcher::of(&state)
        .read_folders(Kind::Review, false)
        .iter()
        .any(|folder| folder == "~/.claude" || folder.ends_with("skills")));
}

#[test]
fn a_session_reads_the_plugin_folder_of_the_session_only_skills_it_lists() {
    let state = StateDir::new("/s");
    let plugin = state.session_skills().display().to_string();
    let review = Launcher::of(&state).read_folders(Kind::Review, false);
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
    };
    let mut options = Options::of(&job, &StateDir::new("/no/such/state"), "orders-201-review");
    options.prompt = "first prompt".into();
    assert_eq!(Launcher::first_words(true, &job, &options), "the news");
    assert_eq!(Launcher::first_words(false, &job, &options), "first prompt");
}

#[test]
fn a_session_s_environment_names_its_kind() {
    let state = StateDir::new("/s");
    let job = Job {
        kind: Kind::Review,
        repo: "r",
        pr: "",
        ticket: "",
        folder: None,
        input: "",
        short: false,
    };
    let env = Launcher::of(&state).environment(Path::new("/bin/prw"), &job, Kind::Review, "id");
    assert!(env.contains(&("PRW_SESSION_KIND".to_string(), "review".to_string())));
}

#[test]
fn a_launch_whose_plugin_folder_lacks_its_first_skill_fails_and_starts_no_session() {
    let dir = std::env::temp_dir().join(format!("prw-skill-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let state = StateDir::new(dir.to_str().unwrap());
    let session = Record::default();
    let launcher = Launcher::of(&state);
    let missing = launcher.first_skill_loads(Kind::Fix, &session);
    assert!(matches!(missing, Err(Error::SkillMissing(name)) if name == "prw:prw-pr-fix"));
    let skill = state.session_skills().join("skills/prw-pr-fix");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-fix\n---\nbody\n").unwrap();
    assert!(launcher.first_skill_loads(Kind::Fix, &session).is_ok());
    // a kind whose first skill is not session-only needs nothing from the folder
    assert!(launcher.first_skill_loads(Kind::Review, &session).is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}
