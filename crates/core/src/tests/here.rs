use super::*;

#[cfg(unix)]
#[test]
fn a_link_to_the_apps_prw_is_found_as_the_app() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("here-link-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let inside = root.join("PR Watch.app/Contents/Resources/pr-watch");
    fs::create_dir_all(inside.join("bin")).unwrap();
    fs::write(inside.join("VERSION"), "v1.0.0\n").unwrap();
    fs::write(inside.join("bin/prw"), "").unwrap();
    fs::create_dir_all(root.join("local")).unwrap();
    let link = root.join("local/prw");
    std::os::unix::fs::symlink(inside.join("bin/prw"), &link).unwrap();
    let here = Here::find_from(&link).unwrap();
    let app = here.app.unwrap();
    let _ = fs::remove_dir_all(&root);
    assert!(app.ends_with("PR Watch.app"), "{app:?}");
}

#[test]
fn the_apps_own_program_in_contents_macos_finds_the_apps_release_folder() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("here-macos-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let app = root.join("PR Watch.app/Contents");
    fs::create_dir_all(app.join("MacOS")).unwrap();
    fs::create_dir_all(app.join("Resources/pr-watch/bin")).unwrap();
    fs::write(app.join("Resources/pr-watch/VERSION"), "v1.0.0\n").unwrap();
    fs::write(app.join("MacOS/PR Watch"), "").unwrap();
    let here = Here::find_from(&app.join("MacOS/PR Watch")).unwrap();
    let canonical =
        prw_types::hostpath::HostPath::canonical(&app.join("Resources/pr-watch")).unwrap();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(here.dir, canonical);
    assert!(here.app.unwrap().ends_with("PR Watch.app"));
}

#[test]
fn a_release_folder_without_app_bundle_finds_itself() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("here-release-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let release = root.join("PR-Watch-v1.0.0-windows-x86_64");
    fs::create_dir_all(release.join("bin")).unwrap();
    fs::write(release.join("VERSION"), "v1.0.0\n").unwrap();
    fs::write(release.join("pr-watch-app.exe"), "").unwrap();
    fs::write(release.join("bin/pr-watch.exe"), "").unwrap();
    let canonical = prw_types::hostpath::HostPath::canonical(&release).unwrap();
    for entry in [
        release.join("pr-watch-app.exe"),
        release.join("bin/pr-watch.exe"),
    ] {
        let here = Here::find_from(&entry).unwrap();
        assert_eq!(here.dir, canonical);
        assert_eq!(here.app, Some(canonical.clone()));
        assert_eq!(here.version(None), "v1.0.0");
    }
    let _ = fs::remove_dir_all(&root);
}

fn in_app(app: &Path) -> Here {
    Here {
        dir: app.join("Contents/Resources/pr-watch"),
        app: Some(app.into()),
    }
}

#[test]
fn the_apps_program_is_the_one_file_in_its_program_folder() {
    let app = prw_types::fresh_dir("here-program").join("PR Watch Plus.app");
    let folder = app.join("Contents/MacOS");
    let here = in_app(&app);

    assert!(matches!(
        here.program(),
        Err(HereError::ProgramUnread { folder: at, .. }) if at == folder
    ));

    fs::create_dir_all(folder.join("a folder")).unwrap();
    assert!(matches!(
        here.program(),
        Err(HereError::NotOneProgram { folder: at, files: 0 }) if at == folder
    ));

    fs::write(folder.join("PR Watch Plus"), "").unwrap();
    assert_eq!(here.program().unwrap(), Some(folder.join("PR Watch Plus")));

    fs::write(folder.join("PR Watch"), "").unwrap();
    assert!(matches!(
        here.program(),
        Err(HereError::NotOneProgram { folder: at, files: 2 }) if at == folder
    ));
    let _ = fs::remove_dir_all(app.parent().unwrap());
}

#[test]
fn a_checkout_has_no_app_program() {
    let here = Here {
        dir: "/nowhere".into(),
        app: None,
    };
    assert_eq!(here.program().unwrap(), None);
}
