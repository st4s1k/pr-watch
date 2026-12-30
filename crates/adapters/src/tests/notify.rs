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

fn here(app: Option<PathBuf>) -> Here {
    Here {
        dir: PathBuf::from("/nowhere"),
        app,
    }
}

#[test]
fn every_edition_posts_through_its_own_program_whatever_its_name() {
    let root = prw_types::fresh_dir("prw-notify-editions");
    for (folder, name) in [
        ("PR Watch.app", "PR Watch"),
        ("PR Watch Plus.app", "PR Watch Plus"),
        ("PR Watch (Dev).app", "PR Watch (Dev)"),
        ("My checkout.app", "PR Watch"),
    ] {
        let app = root.join(folder);
        let own = app.join("Contents/MacOS").join(name);
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(&own, "").unwrap();
        let (found, said) = prw_core::log::captured(|| program(&here(Some(app.clone()))));
        assert_eq!(found, Some(own), "{folder}");
        assert_eq!(said, Vec::<String>::new(), "{folder}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_copy_in_no_app_posts_nothing_and_says_nothing() {
    let (found, said) = prw_core::log::captured(|| program(&here(None)));
    assert_eq!(found, None);
    assert_eq!(said, Vec::<String>::new());
}

#[test]
fn an_app_without_its_program_posts_nothing_and_logs_the_folder_it_looked_in() {
    let app = prw_types::fresh_dir("prw-notify-broken").join("PR Watch.app");
    let folder = app.join("Contents/MacOS");
    std::fs::create_dir_all(&folder).unwrap();
    let (found, said) = prw_core::log::captured(|| program(&here(Some(app.clone()))));
    assert_eq!(found, None);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains(&folder.display().to_string()), "{said:?}");
    let _ = std::fs::remove_dir_all(app.parent().unwrap());
}

#[cfg(unix)]
#[test]
fn run_system_times_out_on_hanging_notifier() {
    use std::time::{Duration, Instant};

    let dir = prw_types::fresh_dir("prw-notify-timeout");
    let script = dir.join("hang");
    let marker = dir.join("args.txt");
    prw_types::program_file(
        &script,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nsleep 3600\n",
            marker.display()
        ),
    );

    let start = Instant::now();
    run_system(&script, &json!({"title": "t"}), Duration::from_millis(200));
    let elapsed = start.elapsed();

    let args = std::fs::read_to_string(&marker).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        elapsed < Duration::from_secs(5),
        "notifier did not time out promptly: {elapsed:?}"
    );
    assert_eq!(args, "window\nnotify\n{\"title\":\"t\"}\n");
}
