use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View, Window};
use super::world::World;
use crate::common::fixed::{
    ACTIONS_WORLD, ASKS_WORLD, CLAIMED_WORLD, REVIEWS_CARDS_WORLD, STAGES_PR, STAGES_REVIEW,
    STAGES_STORY, STAGES_TICKET, STAGES_TICKETS_WORLD, STARTED_WORLD, TICKETS_WORLD,
};
use crate::look;
use egui_kittest::kittest::Queryable;
use prw_types::StateVersion;
use prw_window::app::App;
use prw_window::pane::Pane;
use prw_window::rowactions::Show;
use prw_window::startask::StartAsk;

const TICKETS: World =
    World::of(TICKETS_WORLD, &["/groups"]).growing(&["/groups/0/sprints/0/rows"]);
const FULL_AND_LONG: &[Fill] = &[Fill::Full, Fill::Long];

fn ticket_picked(app: &mut App, key: &str) {
    look::open_tickets(app, &[key]);
    app.state.tickets.picked = Some(key.into());
    app.focus_pane(Pane::Detail);
}

fn start_asked(app: &mut App) {
    let title = "Audit log for price changes";
    let version = Some(StateVersion::new(10));
    app.state.starting = Some(StartAsk::new("API-201", title, version, false));
}

fn stages(name: &'static str, show: fn() -> Show, world: World) -> View {
    View::of(name, Pane::Tickets)
        .tickets(World::fixed(STAGES_TICKETS_WORLD))
        .answering("/api/stages", world)
        .fills(FULL_AND_LONG)
        .set_up(move |app| app.state.show = Some(show()))
}

fn review_stages_opened(window: &mut Window) {
    let shown = window.query_all_by_label("Stages").next();
    shown.expect("the opened review has Stages").click();
}

const KNOWN: &[Known] = &[];

pub fn group() -> Group {
    Group {
        name: "tickets",
        views: vec![
            View::of("tickets", Pane::Tickets)
                .tickets(TICKETS)
                .set_up(look::middle_closed),
            View::of("ticket-detail", Pane::Tickets)
                .tickets(TICKETS)
                .set_up(|app| ticket_picked(app, "API-31")),
            View::of("tickets-asks", Pane::Tickets)
                .tickets(World::fixed(ASKS_WORLD))
                .fills(FULL_AND_LONG)
                .set_up(look::asks_open),
            View::of("ticket-question", Pane::Tickets)
                .tickets(World::fixed(ASKS_WORLD))
                .fills(FULL_AND_LONG)
                .set_up(|app| ticket_picked(app, "API-301")),
            View::of("tickets-started", Pane::Tickets)
                .tickets(World::fixed(STARTED_WORLD))
                .fills(FULL_AND_LONG)
                .set_up(|app| look::open_tickets(app, &["API-191", "API-180", "API-182"])),
            View::of("tickets-claimed", Pane::Tickets)
                .tickets(World::fixed(CLAIMED_WORLD))
                .fills(FULL_AND_LONG)
                .set_up(|app| ticket_picked(app, "API-221")),
            View::of("ticket-start", Pane::Tickets)
                .tickets(World::fixed(ACTIONS_WORLD))
                .fills(FULL_AND_LONG)
                .set_up(start_asked),
            stages(
                "stages-story",
                || Show::Stages("API-212".into()),
                World::of(STAGES_STORY, &["/subtasks"]),
            ),
            stages(
                "stages-ticket",
                || Show::Stages("API-214".into()),
                World::fixed(STAGES_TICKET),
            )
            .fills(&[Fill::Full]),
            stages(
                "stages-pr",
                || Show::Pr("api#195".into()),
                World::fixed(STAGES_PR),
            )
            .fills(&[Fill::Full]),
            View::of("stages-review", Pane::Reviews)
                .reviews(World::fixed(REVIEWS_CARDS_WORLD))
                .answering("/api/stages", World::fixed(STAGES_REVIEW))
                .fills(&[Fill::Full])
                .set_up(|app| look::picked_in_detail(app, "api#209"))
                .then(review_stages_opened),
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
