use super::*;
use prw_core::git::{Failed, MockGit};

const OLD: &str = "name: ticket-workflow\nline one\nline two\nline three\nline four\nline five\n";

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

fn renamed(name: &str) -> (StateDir, PathBuf, PathBuf) {
    let (state, release, home) = world(name);
    write(
        state.join("skills/prw-ticket-workflow/SKILL.md"),
        &OLD.replace("line five", "line five of mine"),
    );
    write(state.join("skills-base/ticket-workflow/SKILL.md"), OLD);
    write(
        release.join("skills-prw/prw-ticket-workflow/SKILL.md"),
        &OLD.replace("line one", "line one of the release"),
    );
    (state, release, home)
}

#[test]
fn a_skill_the_release_renamed_merges_into_the_copy_using_the_old_base() {
    let (state, release, home) = renamed("merge-renamed");
    let copy = state.join("skills/prw-ticket-workflow/SKILL.md");
    let wanted = (
        copy.clone(),
        state.join("skills-base/prw-ticket-workflow/SKILL.md"),
        release.join("skills-prw/prw-ticket-workflow/SKILL.md"),
    );
    let mut git = MockGit::new();
    git.expect_merge_file()
        .withf(move |mine, base, new| (mine, base, new) == (&wanted.0, &wanted.1, &wanted.2))
        .times(1)
        .returning(|_, _, _| Ok("both\n".to_string()));

    let done = Merge::new(&state, Some(&git)).update(&release).unwrap();

    assert_eq!(fs::read_to_string(copy).unwrap(), "both\n");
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
fn a_merge_git_cannot_make_leaves_yours_and_puts_the_releases_beside_it() {
    let mut git = MockGit::new();
    git.expect_merge_file()
        .returning(|_, _, _| Err(Failed::Said("conflicts".into())));
    for (name, git) in [
        ("merge-clash", Some(&git as &dyn Git)),
        ("merge-no-git", None),
    ] {
        let (state, release, home) = renamed(name);

        let done = Merge::new(&state, git).update(&release).unwrap();

        let copy = state.join("skills/prw-ticket-workflow/SKILL.md");
        assert!(fs::read_to_string(&copy)
            .unwrap()
            .contains("line five of mine"));
        let waiting = state.join("skills/prw-ticket-workflow/SKILL.md.new");
        assert!(fs::read_to_string(waiting)
            .unwrap()
            .contains("line one of the release"));
        assert_eq!((done.merged, done.clashes.len()), (0, 1));
        let _ = fs::remove_dir_all(home);
    }
}

#[test]
fn a_skill_with_a_copy_and_no_base_is_kept_as_yours_and_named() {
    let (state, release, home) = world("merge-no-base");
    write(state.join("skills/pr-fix/SKILL.md"), "mine\n");
    write(release.join("skills/pr-fix/SKILL.md"), "the release\n");
    let done = Merge::new(&state, None).update(&release).unwrap();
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
    let done = Merge::new(&state, None).update(&release).unwrap();
    assert_eq!(done.kept, Vec::<String>::new());
    let _ = fs::remove_dir_all(home);
}
