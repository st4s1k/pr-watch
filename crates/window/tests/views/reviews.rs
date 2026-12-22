use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View};
use super::world::World;
use crate::common::fixed::{
    MERGED_WORLD, QUEUE_WORLD, RECENT_WORLD, REVIEWS_CARDS_WORLD, REVIEWS_STOPPED_WORLD,
};
use crate::look;
use prw_window::pane::Pane;

const CARDS: World =
    World::of(REVIEWS_CARDS_WORLD, &["/band/bands"]).growing(&["/band/bands/1/rows"]);
const MERGED: World = World::of(MERGED_WORLD, &["/prs/rows", "/prs/older"]).growing(&["/prs/rows"]);
const QUEUE: World =
    World::of(QUEUE_WORLD, &["/queues/0/rows", "/queues/1/rows"]).growing(&["/queues/0/rows"]);

const KNOWN: &[Known] = &[];

pub fn group() -> Group {
    Group {
        name: "reviews",
        views: vec![
            View::of("reviews", Pane::Reviews)
                .reviews(CARDS)
                .set_up(look::middle_closed),
            View::of("review-card-open", Pane::Reviews)
                .reviews(CARDS)
                .fills(&[Fill::Full, Fill::Long])
                .set_up(|app| look::picked_in_detail(app, "api#209")),
            View::of("review-stopped", Pane::Reviews)
                .reviews(World::fixed(REVIEWS_STOPPED_WORLD))
                .fills(&[Fill::Full, Fill::Long])
                .set_up(|app| look::picked_in_detail(app, "api#212")),
            View::of("merged-today", Pane::Reviews)
                .answering("/api/merged", MERGED)
                .set_up(look::merged_open),
            View::of("review-queue", Pane::Queue)
                .answering("/api/queue", QUEUE)
                .set_up(look::middle_closed),
            View::of("recent", Pane::Recent)
                .answering("/api/recent", World::of(RECENT_WORLD, &["/items"]))
                .set_up(look::recent_alone),
        ],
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
