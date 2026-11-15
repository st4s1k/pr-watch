use super::*;
use crate::skill::Skill;
use std::path::PathBuf;

/// One test only touches HOME: a throwaway home under target/, with the state folder in it.
fn home(name: &str) -> (PathBuf, StateDir, std::sync::MutexGuard<'static, ()>) {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|held| held.into_inner());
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
