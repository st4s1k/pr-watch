use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View};
use super::world::World;
use crate::common::fixed::USAGE_WORLD;
use crate::look;
use prw_window::pane::Pane;

const USAGE: World = World::of(USAGE_WORLD, &["/lines", "/kinds"]);

const KNOWN: &[Known] = &[];

pub fn group() -> Group {
    Group {
        name: "usage",
        views: vec![View::of("usage", Pane::Usage)
            .answering("/api/usage", USAGE)
            .set_up(look::only_its_pane)],
        known: KNOWN,
    }
}

#[test]
fn full_views_keep_their_texts_apart() {
    group().check(Fill::Full);
}

#[test]
fn empty_views_keep_their_texts_apart() {
    group().check(Fill::Empty);
}

#[test]
fn long_views_keep_their_texts_apart() {
    group().check(Fill::Long);
}
