use super::*;
use crate::skill::Skill;
use std::path::PathBuf;

fn home(name: &str) -> (PathBuf, StateDir, std::sync::MutexGuard<'static, ()>) {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../target/{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    let state = StateDir::new(home.join("state"));
    fs::create_dir_all(home.join(".claude/skills")).unwrap();
    fs::create_dir_all(&state).unwrap();
    std::env::set_var("HOME", &home);
    (home, state, guard)
}

fn stale(state: &StateDir, name: &str, mine: bool) {
    for top in ["skills", "skills-base"] {
        fs::create_dir_all(state.join(top).join(name)).unwrap();
        fs::write(
            state.join(top).join(name).join("SKILL.md"),
            "Moved into writing-std.\n",
        )
        .unwrap();
    }
    if mine {
        fs::write(state.join("skills").join(name).join("SKILL.md"), "mine\n").unwrap();
    }
    Skill::link(
        &state.join("skills").join(name),
        &Skill::new(state, name).link_path().unwrap(),
    )
    .unwrap();
}

#[test]
fn an_install_removes_a_retired_skill_once_and_leaves_the_others() {
    let (home, state, _one) = home("retire");
    stale(&state, "simple-message", false);
    stale(&state, "prw-pr-review", false);
    let lines = Skills::new(&state).retire(false).unwrap();
    assert_eq!(
        lines,
        ["skill simple-message: removed (moved into prw-writing-std)"]
    );
    assert!(
        fs::symlink_metadata(Skill::new(&state, "simple-message").link_path().unwrap()).is_err()
    );
    assert!(!state.join("skills/simple-message").exists());
    assert!(!state.join("skills-base/simple-message").exists());
    assert!(
        Skills::new(&state).installed("prw-pr-review"),
        "the other skills stay"
    );
    assert!(
        Skills::new(&state).retire(false).unwrap().is_empty(),
        "once, not at every install"
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn an_edited_copy_of_a_retired_skill_is_moved_aside_not_lost() {
    let (home, state, _one) = home("retire-edited");
    stale(&state, "simple-message", true);
    let lines = Skills::new(&state).retire(false).unwrap();
    assert!(lines[0].contains("your edited copy moved to"), "{lines:?}");
    let backups = home.join(".claude/skill-backups");
    let kept: Vec<_> = fs::read_dir(&backups).unwrap().flatten().collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        fs::read_to_string(kept[0].path().join("SKILL.md")).unwrap(),
        "mine\n"
    );
    assert!(
        fs::symlink_metadata(Skill::new(&state, "simple-message").link_path().unwrap()).is_err()
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_user_link_to_a_session_only_skill_is_removed_once() {
    let (home, state, _one) = home("session_only_link");
    let user = home.join(".claude/skills/prw-pr-fix");
    fs::create_dir_all(state.join("skills/prw-pr-fix")).unwrap();
    Skill::link(&state.join("skills/prw-pr-fix"), &user).unwrap();
    let own = home.join(".claude/skills/prw-pr-check");
    fs::create_dir_all(&own).unwrap();
    let lines = Skills::new(&state).retire(false).unwrap();
    assert_eq!(
        lines,
        ["skill prw-pr-fix: link removed (a session-only skill)"]
    );
    assert!(fs::symlink_metadata(&user).is_err());
    assert!(own.is_dir(), "a folder of yours stays");
    assert_eq!(
        Skills::new(&state).retire(false).unwrap(),
        Vec::<String>::new()
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn the_plugin_folder_keeps_only_session_only_links() {
    let (home, state, _one) = home("plugin_links");
    let plugin = state.session_skills().join("skills");
    fs::create_dir_all(&plugin).unwrap();
    for name in ["pr-fix", "prw-pr-fix"] {
        fs::create_dir_all(state.join("skills").join(name)).unwrap();
        Skill::link(&state.join("skills").join(name), &plugin.join(name)).unwrap();
    }
    let elsewhere = home.join("mine");
    fs::create_dir_all(&elsewhere).unwrap();
    Skill::link(&elsewhere, &plugin.join("pr-check")).unwrap();
    Skills::new(&state).retire(false).unwrap();
    assert!(fs::symlink_metadata(plugin.join("pr-fix")).is_err());
    assert!(fs::symlink_metadata(plugin.join("prw-pr-fix")).is_ok());
    assert!(
        fs::symlink_metadata(plugin.join("pr-check")).is_ok(),
        "a link of yours stays"
    );
    assert_eq!(
        Skills::new(&state).retire(false).unwrap(),
        Vec::<String>::new()
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_plugin_link_to_a_skill_claude_lacks_stays() {
    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    let (home, state, _one) = home("plugin_bundled");
    let plugin = state.session_skills().join("skills");
    fs::create_dir_all(&plugin).unwrap();
    for name in ["prw-pr-review", "prw-tests"] {
        fs::create_dir_all(state.join("skills").join(name)).unwrap();
        Skill::link(&state.join("skills").join(name), &plugin.join(name)).unwrap();
    }
    fs::create_dir_all(home.join(".claude/skills/prw-tests")).unwrap();
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    Skills::new(&state).retire(false).unwrap();
    match prev_claude {
        Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
        None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
    }
    assert!(fs::symlink_metadata(plugin.join("prw-pr-review")).is_ok());
    assert!(
        fs::symlink_metadata(plugin.join("prw-tests")).is_err(),
        "claude holds its own copy now"
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn installing_skills_unlinks_a_bundled_plugin_link() {
    let prev_claude = std::env::var_os("CLAUDE_CONFIG_DIR");
    let prev_release = std::env::var_os("PRW_RELEASE_DIR");
    let (home, state, _one) = home("install_unlinks_bundled");
    let release = home.join("release");
    let bundled = release.join("skills-prw/prw-pr-review");
    fs::create_dir_all(&bundled).unwrap();
    fs::write(bundled.join("SKILL.md"), "---\nname: prw-pr-review\n---\n").unwrap();
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::set_var("PRW_RELEASE_DIR", &release);

    SessionSkills::new(&state)
        .link(&release, &["prw-pr-review"])
        .unwrap();
    let plugin_link = state.session_skills().join("skills/prw-pr-review");
    assert!(fs::symlink_metadata(&plugin_link).is_ok());

    let result = Skills::new(&state).install(&Ask {
        force: false,
        dry: false,
        review: true,
        extras: &[],
    });

    for (name, prev) in [
        ("CLAUDE_CONFIG_DIR", prev_claude),
        ("PRW_RELEASE_DIR", prev_release),
    ] {
        match prev {
            Some(v) => std::env::set_var(name, v),
            None => std::env::remove_var(name),
        }
    }
    result.unwrap();
    assert!(fs::symlink_metadata(home.join(".claude/skills/prw-pr-review")).is_ok());
    assert!(
        fs::symlink_metadata(&plugin_link).is_err(),
        "plugin link goes once installed into ~/.claude/skills"
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn duplicate_plain_symlink_is_unlinked_while_own_folder_stays() {
    let (home, state, _one) = home("duplicate_plain");
    let current = state.join("skills/prw-diagnose");
    fs::create_dir_all(&current).unwrap();
    fs::write(current.join("SKILL.md"), "current\n").unwrap();
    let forwarding = state.join("skills/diagnose");
    Skill::link(&current, &forwarding).unwrap();
    let plain = home.join(".claude/skills/diagnose");
    Skill::link(&forwarding, &plain).unwrap();
    let prefixed = home.join(".claude/skills/prw-diagnose");
    Skill::link(&current, &prefixed).unwrap();
    for own in ["ticket-workflow", "verify-changes", "tests"] {
        let dir = home.join(".claude/skills").join(own);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), "mine\n").unwrap();
    }
    let elsewhere = home.join("mine");
    fs::create_dir_all(&elsewhere).unwrap();
    let own_link = home.join(".claude/skills/pr-review");
    Skill::link(&elsewhere, &own_link).unwrap();

    let lines = Skills::new(&state).retire(false).unwrap();
    assert_eq!(
        lines,
        [
            "skill diagnose: duplicate link removed (use prw-diagnose)",
            "skill diagnose: forwarding link removed",
        ]
    );
    assert!(fs::symlink_metadata(&plain).is_err());
    assert!(fs::symlink_metadata(&forwarding).is_err());
    assert!(fs::symlink_metadata(&prefixed).is_ok());
    for own in ["ticket-workflow", "verify-changes", "tests"] {
        let dir = home.join(".claude/skills").join(own);
        assert!(dir.is_dir(), "{own} stays");
        assert_eq!(fs::read_to_string(dir.join("SKILL.md")).unwrap(), "mine\n");
    }
    assert!(
        fs::symlink_metadata(&own_link).is_ok(),
        "a link of yours stays"
    );
    assert_eq!(
        Skills::new(&state).retire(false).unwrap(),
        Vec::<String>::new()
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn stale_unprefixed_copy_is_moved_aside_when_prw_copy_exists() {
    let (home, state, _one) = home("stale_unprefixed");
    for (name, text) in [("pr-fix", "old\n"), ("prw-pr-fix", "current\n")] {
        fs::create_dir_all(state.join("skills").join(name)).unwrap();
        fs::write(state.join("skills").join(name).join("SKILL.md"), text).unwrap();
    }

    let lines = Skills::new(&state).retire(false).unwrap();
    assert_eq!(lines, ["skill pr-fix: stale copy moved aside"]);
    assert!(!state.join("skills/pr-fix").exists());
    assert!(state.join("skills/prw-pr-fix").is_dir());
    let kept: Vec<_> = fs::read_dir(home.join(".claude/skill-backups"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(kept.len(), 1, "the old copy is kept");
    assert_eq!(
        fs::read_to_string(kept[0].path().join("SKILL.md")).unwrap(),
        "old\n"
    );
    assert_eq!(
        Skills::new(&state).retire(false).unwrap(),
        Vec::<String>::new()
    );
    let _ = fs::remove_dir_all(home);
}

fn installed(name: &str) -> (PathBuf, StateDir, std::sync::MutexGuard<'static, ()>) {
    let (home, state, one) = home(name);
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    let release = home.join("release");
    for (skill, thin) in [
        ("prw-pr-fix", false),
        ("prw-pr-review", true),
        ("prw-write-ticket", true),
    ] {
        let folder = release.join("skills").join(skill);
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("SKILL.md"),
            format!("# {skill} of the release\n"),
        )
        .unwrap();
        if thin {
            let plain = skill.trim_start_matches("prw-");
            let text = format!("---\nname: {plain}\n---\nInvoke the `{skill}` skill.\n");
            fs::write(folder.join("THIN-SKILL.example.md"), text).unwrap();
        }
    }
    std::env::set_var("PRW_RELEASE_DIR", release);
    (home, state, one)
}

fn install(state: &StateDir, force: bool) {
    let ask = Ask {
        force,
        dry: false,
        review: true,
        extras: &[],
    };
    Skills::new(state).install(&ask).unwrap();
}

#[test]
fn install_links_the_prw_names_and_writes_a_small_skill_per_plain_name() {
    let (home, state, _one) = installed("prw-names");

    install(&state, false);

    let skills = home.join(".claude/skills");
    let shipped = skills.join("prw-pr-review");
    assert!(SessionSkills::link_to(
        &shipped,
        &state.join("skills/prw-pr-review")
    ));
    assert!(fs::read_to_string(shipped.join("SKILL.md"))
        .unwrap()
        .contains("of the release"));
    let small = skills.join("pr-review");
    assert!(!SessionSkills::is_link(&small), "a real folder of yours");
    let text = fs::read_to_string(small.join("SKILL.md")).unwrap();
    assert!(
        text.contains("name: pr-review") && text.contains("`prw-pr-review`"),
        "{text}"
    );
    assert!(
        fs::symlink_metadata(skills.join("pr-fix")).is_err(),
        "a session-only skill has no small skill"
    );
    assert!(SessionSkills::link_to(
        &state.join("session-skills/skills/prw-pr-fix"),
        &state.join("skills/prw-pr-fix")
    ));
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_plain_folder_of_yours_is_never_touched() {
    let (home, state, _one) = installed("plain-folder");
    let own = home.join(".claude/skills/write-ticket");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("SKILL.md"), "mine\n").unwrap();

    install(&state, true);

    assert_eq!(fs::read_to_string(own.join("SKILL.md")).unwrap(), "mine\n");
    assert!(
        fs::symlink_metadata(&own).unwrap().is_dir(),
        "still your folder, not a link"
    );
    assert!(SessionSkills::is_link(
        &home.join(".claude/skills/prw-write-ticket")
    ));
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_small_skill_you_deleted_stays_gone() {
    let (home, state, _one) = installed("small-gone");
    install(&state, false);
    let small = home.join(".claude/skills/pr-review");
    fs::remove_dir_all(&small).unwrap();

    install(&state, false);

    assert!(fs::symlink_metadata(&small).is_err());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn session_skills_link_only_the_missing_session_only_skills_present_in_release() {
    let (home, state, _one) = installed("link-session-only");
    let linked = SessionSkills::new(&state)
        .link(&home.join("release"), &paths::SESSION_ONLY)
        .unwrap();
    assert_eq!(linked, 1);
    assert!(SessionSkills::link_to(
        &state.join("session-skills/skills/prw-pr-fix"),
        &state.join("skills/prw-pr-fix")
    ));
    assert!(
        fs::symlink_metadata(home.join(".claude/skills/prw-pr-review")).is_err(),
        "non-session-only skills are not linked"
    );
    assert!(
        fs::symlink_metadata(state.join("session-skills/skills/prw-local-work")).is_err(),
        "a session-only skill absent from release is skipped"
    );
    assert_eq!(
        SessionSkills::new(&state)
            .link(&home.join("release"), &paths::SESSION_ONLY)
            .unwrap(),
        0
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn with_claude_config_dir_set_skills_install_there_and_not_under_home() {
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
    let (home, state, _one) = installed("config-dir");
    let _restore = Restore(
        std::env::var_os("CLAUDE_CONFIG_DIR"),
        std::env::var_os("HOME"),
    );
    let _ = fs::remove_dir_all(home.join(".claude"));
    let custom = home.join("custom-claude");
    std::env::set_var("CLAUDE_CONFIG_DIR", &custom);

    install(&state, false);

    assert!(SessionSkills::link_to(
        &custom.join("skills/prw-pr-review"),
        &state.join("skills/prw-pr-review")
    ));
    assert!(!home.join(".claude").exists());
    let _ = fs::remove_dir_all(home);
}
