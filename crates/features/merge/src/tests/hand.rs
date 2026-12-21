use prw_pr::engine::HAND_TICKED;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_store::keep;
use serde_json::{json, Value};

use crate::world::World;

use super::*;

const KEY: &str = "orders#167";
const NOW: i64 = 20_000 * 86_400;

fn tick(world: &mut World, key: &str, step: &str, ticked: bool) -> (u16, Value) {
    let request = json!({"repo": "orders", "pr": key.rsplit('#').next().unwrap().parse::<u64>().unwrap(), "step": step, "ticked": ticked});
    Hand::tick(&mut world.ctx(NOW), &request)
}

fn kept(world: &World, key: &str) -> Vec<String> {
    keep::Keep::on(&world.conn)
        .note_get(HAND_TICKED, key)
        .unwrap()
        .map(|text| serde_json::from_str(&text).unwrap())
        .unwrap_or_default()
}

fn merged(name: &str, state: Pr) -> World {
    let mut world = World::new(name);
    world.pr(KEY, state, Picture::default());
    world
}

#[test]
fn a_tick_is_kept_and_read_back() {
    let mut world = merged("hand-kept", Pr::Merged);
    let (status, said) = tick(&mut world, KEY, "Press Reload", true);
    assert_eq!(status, 200, "{said}");
    tick(&mut world, KEY, "Open the page", true);
    assert_eq!(kept(&world, KEY), ["Press Reload", "Open the page"]);
    tick(&mut world, KEY, "Press Reload", false);
    assert_eq!(kept(&world, KEY), ["Open the page"]);
}

#[test]
fn the_same_tick_twice_keeps_one() {
    let mut world = merged("hand-twice", Pr::Merged);
    tick(&mut world, KEY, "Press Reload", true);
    tick(&mut world, KEY, "Press Reload", true);
    assert_eq!(kept(&world, KEY), ["Press Reload"]);
}

#[test]
fn a_tick_on_kept_ticks_that_cannot_be_read_changes_nothing() {
    let mut world = merged("hand-damaged", Pr::Merged);
    keep::Keep::on(&world.conn)
        .note_put(HAND_TICKED, KEY, "not json")
        .unwrap();
    let (status, said) = tick(&mut world, KEY, "Press Reload", true);
    assert_eq!(status, 500, "{said}");
    assert_eq!(
        keep::Keep::on(&world.conn)
            .note_get(HAND_TICKED, KEY)
            .unwrap()
            .as_deref(),
        Some("not json")
    );
}

#[test]
fn an_open_pr_takes_no_tick() {
    let mut world = merged("hand-open", Pr::InReview);
    let (status, said) = tick(&mut world, KEY, "Press Reload", true);
    assert_eq!(status, 404, "{said}");
    assert_eq!(kept(&world, KEY), Vec::<String>::new());
}
