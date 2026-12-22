use super::*;

#[test]
fn link_points_to_copy_survives_dangling_target_and_unlink_keeps_files() {
    let root = std::env::temp_dir().join(format!("prw-sessionskills-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let copies = root.join("state/skills");
    let target = copies.join("prw-pr-review");
    let elsewhere = root.join("mine");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("SKILL.md"), "keep me\n").unwrap();
    fs::create_dir_all(&elsewhere).unwrap();

    let ours = root.join("links/prw-pr-review");
    let other = root.join("links/other");
    fs::create_dir_all(ours.parent().unwrap()).unwrap();
    let messy_target = root.join("state/sub/../skills/prw-pr-review");
    SessionSkills::symlink(&messy_target, &ours).unwrap();
    SessionSkills::symlink(&elsewhere, &other).unwrap();

    assert!(SessionSkills::is_link(&ours));
    #[cfg(windows)]
    assert!(junction::exists(&ours).unwrap());

    assert!(SessionSkills::link_to(&ours, &target));
    assert!(SessionSkills::link_to(&ours, &messy_target));
    assert!(SessionSkills::link_under(&ours, &copies).is_some());
    assert!(!SessionSkills::link_to(&other, &target));
    assert!(SessionSkills::link_under(&other, &copies).is_none());

    #[cfg(unix)]
    fs::remove_file(&ours).unwrap();
    #[cfg(windows)]
    fs::remove_dir(&ours).unwrap();
    assert!(!SessionSkills::is_link(&ours));
    assert_eq!(
        fs::read_to_string(target.join("SKILL.md")).unwrap(),
        "keep me\n"
    );

    SessionSkills::symlink(&target, &ours).unwrap();
    fs::remove_dir_all(&target).unwrap();
    assert!(SessionSkills::is_link(&ours));
    assert!(SessionSkills::link_to(&ours, &target));
    assert!(SessionSkills::link_under(&ours, &copies).is_some());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn clean_path_strips_the_windows_verbatim_prefix() {
    let got = SessionSkills::clean_path(Path::new(r"\\?\C:\work\x"));
    assert_eq!(got, SessionSkills::clean_path(Path::new(r"C:\work\x")));
}

#[test]
#[cfg(windows)]
fn symlink_refuses_a_network_path_plainly() {
    let root = prw_types::fresh_dir("prw-sessionskills-unc");
    let err = SessionSkills::symlink(
        Path::new(r"\\server\share\state\skills\prw-pr-review"),
        &root.join("link"),
    )
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::Unsupported);
    assert!(err.to_string().contains("local disk"), "{err}");
    let _ = fs::remove_dir_all(&root);
}
