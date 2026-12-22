use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View, Window};
use super::world::World;
use crate::common::fixed::{Fixed, ASKS_WORLD, NEEDED_WORLD, WORLD};
use crate::common::scrolled_click;
use crate::common::windowed::first_card;
use crate::controls::worlds::{Worlds, GROUPED};
use crate::look;
use egui_kittest::kittest::Queryable;
use prw_window::app::App;
use prw_window::pane::Pane;

const PRS: World = World::of(WORLD, &["/band/cards"]);
const CLAIMED: World = World::fixed(include_str!("../worlds/my-prs-claimed.json"));

const NEEDED: World = World::fixed(NEEDED_WORLD);
const FULL_AND_LONG: &[Fill] = &[Fill::Full, Fill::Long];

const KNOWN: &[Known] = &[];

fn first_picked(app: &mut App) {
    app.state.selected = first_card();
    app.focus_pane(Pane::Detail);
}

fn detail_widest(app: &mut App) {
    first_picked(app);
    app.frame.sizes.right = f32::MAX;
}

fn finding_opened(window: &mut Window) {
    let finding = "Retry cap is never enforced";
    window.get_by_label_contains(finding).scroll_to_me();
    window.run_steps(3);
    window.get_by_label_contains(finding).click();
}

fn history_fed(feed: &mut Fixed, fill: Fill) {
    let json = serde_json::to_string(&Worlds::history().history).expect("a history as JSON");
    feed.history = World::of(json.leak(), &["/sprints"]).read(fill);
}

pub fn group() -> Group {
    Group {
        name: "mine",
        views: vec![
            View::of("my-prs", Pane::List)
                .prs(PRS)
                .set_up(|app| app.close_pane(Pane::Detail)),
            View::of("my-prs-stories", Pane::List)
                .prs(World::fixed(GROUPED))
                .fills(FULL_AND_LONG)
                .set_up(|app| app.close_pane(Pane::Detail)),
            View::of("my-prs-detail", Pane::List)
                .prs(PRS)
                .set_up(first_picked),
            View::of("detail-card-open", Pane::Detail)
                .fills(FULL_AND_LONG)
                .set_up(detail_widest)
                .then(finding_opened),
            View::of("detail-hold", Pane::Detail)
                .fills(&[Fill::Full])
                .feeding(|feed, _| feed.prs = Worlds::conditioned().prs)
                .set_up(detail_widest)
                .then(|window| scrolled_click(window, "Your go \u{b7} 1 of 2 met")),
            View::of("history", Pane::List)
                .feeding(history_fed)
                .set_up(|app| app.close_pane(Pane::Detail))
                .then(|window| scrolled_click(window, "History")),
            View::of("claimed-card", Pane::List)
                .prs(CLAIMED)
                .fills(FULL_AND_LONG)
                .set_up(first_picked),
            View::of("needed-card", Pane::Tickets)
                .tickets(World::fixed(ASKS_WORLD))
                .fills(FULL_AND_LONG)
                .feeding(|feed, fill| feed.needed = Some(NEEDED.filled(fill)))
                .set_up(look::asks_open),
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
