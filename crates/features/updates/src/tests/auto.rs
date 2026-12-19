use prw_core::log;

use super::Auto;
use crate::system::System;
use crate::world::World;
use crate::{apply::Apply, How};

#[test]
fn an_installed_update_is_told_once_and_not_tried_again() {
    let mut world = World::new("told");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .times(1)
        .returning(|_, _| Ok(()));
    world
        .notifier
        .expect_send()
        .withf(|_, notice| notice.message.starts_with("PR Watch updated to v1.1.0"))
        .times(1)
        .return_const(());
    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: Some(&world.git),
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
        },
    };

    let (first, lines) = log::captured(|| auto.run());
    let second = auto.run();

    assert_eq!(first["action"], "updated", "{first}");
    assert_eq!(second["action"], "none", "{second}");
    let installed = lines
        .iter()
        .filter(|line| line.contains("auto-update v1.0.0 -> v1.1.0"));
    assert_eq!(installed.count(), 1, "{lines:?}");
}

#[test]
fn the_automatic_update_installs_while_a_session_works_and_says_so() {
    let mut world = World::new("auto-with-session");
    world.config(r#"{"auto_update": true}"#);
    let here = world.checkout();
    world.one_release_behind(&[]);
    world
        .git
        .expect_merge_ff()
        .times(1)
        .returning(|_, _| Ok(()));
    world
        .notifier
        .expect_send()
        .withf(|_, notice| notice.message.contains("v1.1.0"))
        .times(1)
        .return_const(());
    let looked =
        crate::look::Look::of(&world.state_dir, &here, Some(&world.git), Some(&world.feed))
            .look_now();
    assert_eq!(looked["update"]["behind"], 1, "{looked}");
    assert_eq!(looked["install"], true, "{looked}");
    assert!(looked["notNow"].is_null(), "{looked}");

    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: Some(&world.git),
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
        },
    };
    let (installed, lines) = log::captured(|| auto.run());

    assert_eq!(installed["action"], "updated", "{installed}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("auto-update v1.0.0 -> v1.1.0")),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("not now")),
        "{lines:?}"
    );
    assert_eq!(auto.run()["action"], "none");
}

#[cfg(all(feature = "plus", not(feature = "dev")))]
#[test]
fn bridge_auto_update_defers_to_update_dialog_instead_of_silent_install() {
    let mut world = World::new("bridge-auto");
    world.config(r#"{"auto_update": true, "jira_site": "https://acme.atlassian.net"}"#);
    let here = world.app("github.com/acme/pr-watch");
    world.feed.expect_list().returning(|_, _| {
        Ok(serde_json::json!([{
            "tag_name": "v1.1.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {"name": "PR-Watch-v1.1.0.zip"},
                {"name": "PR-Watch-v1.1.0.zip.sha256"},
                {"name": "PR-Watch-Plus-v1.1.0.zip"},
                {"name": "PR-Watch-Plus-v1.1.0.zip.sha256"}
            ]
        }])
        .to_string())
    });

    let mut look = crate::look::Look::of(&world.state_dir, &here, None, Some(&world.feed));
    look.system = System::Mac;
    look.check(false);
    let auto = Auto {
        apply: Apply {
            state_dir: &world.state_dir,
            how: How::Auto,
            here: &here,
            git: None,
            feed: Some(&world.feed),
            programs: &world.programs,
            notifier: &world.notifier,
            system: System::Mac,
        },
    };
    let result = auto.run();

    assert_eq!(result["action"], "deferred", "{result}");
    assert!(!world.folder.join("Apps/PR Watch Plus.app").exists());
    assert!(crate::saved::Saved(&world.state_dir).read()["autoTried"].is_null());
    let line = crate::line::Line(&look.status()).answer();
    assert_eq!(line["show"], "button", "{line}");
    assert_eq!(line["migrateToPlus"], true, "{line}");
}
