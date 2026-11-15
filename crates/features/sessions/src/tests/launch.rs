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
        ["~/.claude/skills", "/s/skills"]
    );
    assert!(!Launcher::of(&state)
        .read_folders(Kind::Review, false)
        .iter()
        .any(|folder| folder == "~/.claude" || folder.ends_with("skills")));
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
