use serde_json::json;

use super::Updates;
use crate::saved::Saved;
use crate::world::World;

#[test]
fn a_look_refused_here_leaves_the_saved_status_as_it_was() {
    let world = World::new("look-refused");
    let before = json!({"checkedAt": "2026-11-01T12:00:00Z", "newVersion": "v1.0.0"});
    Saved(&world.state_dir).write(&before);
    std::env::set_var("PRW_RELEASE_DIR", "/prw-no-such-release-folder");

    let (programs, notifier) = (
        prw_core::programs::MockPrograms::new(),
        prw_core::notifier::MockNotifier::new(),
    );
    let said = Updates::of(&world.state_dir, None, None, &programs, &notifier).look_now();

    assert_eq!(said["ok"], false);
    assert!(said["message"]
        .as_str()
        .expect("a message")
        .contains("neither the app"));
    assert_eq!(Saved(&world.state_dir).read(), before);
}

#[test]
fn releases_lists_full_shipped_tags_newest_first_and_reports_errors() {
    let mut world = World::new("releases-list");
    std::env::set_var("PRW_RELEASE_DIR", "/prw-no-such-release-folder");
    let failed = Updates::of(
        &world.state_dir,
        None,
        None,
        &world.programs,
        &world.notifier,
    )
    .releases();
    assert_eq!(failed["ok"], false);
    assert!(failed["message"].as_str().is_some());

    let no_upstream = world.app("");
    std::env::set_var("PRW_RELEASE_DIR", &no_upstream.dir);
    let refused = Updates::of(
        &world.state_dir,
        None,
        Some(&world.branches),
        &world.programs,
        &world.notifier,
    )
    .releases();
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["message"], crate::look::NO_UPSTREAM);

    let app = world.app("github.com/acme/pr-watch");
    std::env::set_var("PRW_RELEASE_DIR", &app.dir);
    world
        .branches
        .expect_release_list()
        .times(1)
        .returning(|_, _| {
            Ok(json!([
                {"tag_name": "v1.9.0", "draft": false, "prerelease": false},
                {"tag_name": "v1.99.0-rc.1", "draft": false, "prerelease": true},
                {"tag_name": "v1.88.0", "draft": true, "prerelease": false},
                {"tag_name": "main", "draft": false, "prerelease": false},
                {"tag_name": "v1.12.0", "draft": false, "prerelease": false},
                {"tag_name": "v1.10.0", "draft": false, "prerelease": false}
            ])
            .to_string())
        });
    let listed = Updates::of(
        &world.state_dir,
        None,
        Some(&world.branches),
        &world.programs,
        &world.notifier,
    )
    .releases();
    assert_eq!(listed["ok"], true);
    assert_eq!(listed["releases"], json!(["v1.12.0", "v1.10.0", "v1.9.0"]));

    world
        .branches
        .expect_release_list()
        .times(1)
        .returning(|_, _| Err(prw_core::HostError::NoProgram));
    let gh_err = Updates::of(
        &world.state_dir,
        None,
        Some(&world.branches),
        &world.programs,
        &world.notifier,
    )
    .releases();
    assert_eq!(gh_err["ok"], false);
    assert!(gh_err["message"].as_str().is_some_and(|m| !m.is_empty()));
}
