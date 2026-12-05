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
