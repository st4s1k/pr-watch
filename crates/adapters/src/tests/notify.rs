use super::*;

#[test]
fn a_notification_is_one_json_text_with_only_what_it_carries() {
    let extra = Extra {
        subtitle: "api",
        url: "",
        group: "api/209",
    };
    assert_eq!(
        line("PR Watch", "Your turn", "api/209", &extra),
        json!({"title": "PR Watch", "message": "Your turn", "card": "api/209",
               "subtitle": "api", "group": "api/209"})
    );
}

#[test]
fn only_the_app_this_copy_is_in_posts_a_notification_never_one_found_by_a_fixed_path() {
    let root = std::env::temp_dir().join(format!("prw-notify-program-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let app = root.join("PR Watch.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    let here = |app: Option<std::path::PathBuf>| Here {
        dir: root.clone(),
        app,
    };
    assert_eq!(program(&here(None)), None);
    assert_eq!(program(&here(Some(app.clone()))), None);
    std::fs::write(app.join("Contents/MacOS/PR Watch"), "").unwrap();
    assert_eq!(
        program(&here(Some(app.clone()))),
        Some(app.join("Contents/MacOS/PR Watch"))
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn run_system_times_out_on_hanging_notifier() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    let dir = std::env::temp_dir().join(format!("prw-notify-timeout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("hang");
    std::fs::write(&script, "#!/bin/sh\nsleep 3600\n").unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    run_system(&script, &json!({"title": "t"}), Duration::from_millis(100));
    let _ = std::fs::remove_dir_all(&dir);
}
