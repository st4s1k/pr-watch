use super::*;

const OLD: &str = "name: ticket-workflow\nline one\nline two\nline three\nline four\nline five\n";

/// A throwaway state folder and release folder under target/.
fn world(name: &str) -> (StateDir, PathBuf, PathBuf) {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../target/{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    (
        StateDir::new(home.join("state")),
        home.join("release"),
        home,
    )
}

fn write(file: PathBuf, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

#[test]
fn a_skill_the_release_renamed_merges_into_the_copy_using_the_old_base() {
    let (state, release, home) = world("merge-renamed");
    // The copy is yours under the new name; the base is still under the old one.
    write(
        state.join("skills/prw-ticket-workflow/SKILL.md"),
        &OLD.replace("line five", "line five of mine"),
    );
    write(state.join("skills-base/ticket-workflow/SKILL.md"), OLD);
    write(
        release.join("skills-prw/prw-ticket-workflow/SKILL.md"),
        &OLD.replace("line one", "line one of the release"),
    );
    let done = Merge::new(&state).update(&release).unwrap();
    let merged = fs::read_to_string(state.join("skills/prw-ticket-workflow/SKILL.md")).unwrap();
    assert!(
        merged.contains("line one of the release") && merged.contains("line five of mine"),
        "{merged}"
    );
    assert_eq!(
        (done.merged, done.clashes.len(), done.kept.len()),
        (1, 0, 0)
    );
    assert!(
        !state.join("skills-base/ticket-workflow").exists(),
        "the base moved"
    );
    assert!(state
        .join("skills-base/prw-ticket-workflow/SKILL.md")
        .is_file());
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_skill_with_a_copy_and_no_base_is_kept_as_yours_and_named() {
    let (state, release, home) = world("merge-no-base");
    write(state.join("skills/pr-fix/SKILL.md"), "mine\n");
    write(release.join("skills/pr-fix/SKILL.md"), "the release\n");
    let done = Merge::new(&state).update(&release).unwrap();
    assert_eq!(done.kept, ["pr-fix"]);
    assert_eq!(
        fs::read_to_string(state.join("skills/pr-fix/SKILL.md")).unwrap(),
        "mine\n"
    );
    let _ = fs::remove_dir_all(home);
}

#[test]
fn a_skill_with_no_copy_is_not_reported() {
    let (state, release, home) = world("merge-no-copy");
    write(release.join("skills/pr-fix/SKILL.md"), "the release\n");
    let done = Merge::new(&state).update(&release).unwrap();
    assert!(done.kept.is_empty());
    let _ = fs::remove_dir_all(home);
}
