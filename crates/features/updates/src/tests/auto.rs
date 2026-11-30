use prw_core::log;

use super::Auto;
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
            branches: Some(&world.branches),
            programs: &world.programs,
            notifier: &world.notifier,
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
