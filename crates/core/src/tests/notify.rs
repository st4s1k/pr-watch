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
    // a git checkout (a test, a build) has no app: nothing is posted, and no program is started
    assert_eq!(program(&here(None)), None);
    // an app whose program is not there
    assert_eq!(program(&here(Some(app.clone()))), None);
    std::fs::write(app.join("Contents/MacOS/PR Watch"), "").unwrap();
    assert_eq!(
        program(&here(Some(app.clone()))),
        Some(app.join("Contents/MacOS/PR Watch"))
    );
    let _ = std::fs::remove_dir_all(&root);
}
