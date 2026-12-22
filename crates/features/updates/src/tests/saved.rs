use prw_store::testhelp::TestDb;
use serde_json::json;

use super::*;
use crate::world::World;

fn hidden_during(world: &World, change: impl FnOnce(&Saved<'_>)) -> Value {
    let saved = Saved(&world.state_dir);
    let conn = store::open(&world.state_dir.db()).expect("a store");
    TestDb::hide_serve(&conn, KEY).expect("the kept state");
    change(&saved);
    TestDb::show_serve(&conn, KEY).expect("the kept state");
    saved.read()
}

#[test]
fn a_state_that_cannot_be_read_for_a_moment_is_not_written_over() {
    let world = World::new("saved-unreadable");
    let before = json!({"etag": "v1", "newVersion": "v1.0.0", "installing": {"version": "v1.0.0"}});
    Saved(&world.state_dir).write(&before);

    let remembered = hidden_during(&world, |saved| saved.remember(json!({"etag": "v2"})));
    assert_eq!(remembered, before);
    let forgotten = hidden_during(&world, |saved| saved.forget("installing"));
    assert_eq!(forgotten, before);
}

#[test]
fn the_first_fields_are_kept_when_nothing_was() {
    let world = World::new("saved-first");
    let saved = Saved(&world.state_dir);
    saved.remember(json!({"etag": "v1", "newVersion": "v1.0.0"}));
    assert_eq!(saved.read(), json!({"etag": "v1", "newVersion": "v1.0.0"}));
}
