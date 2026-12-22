use super::fault::Known;
use super::group::Group;
use super::view::{Fill, View, Window};
use super::world::World;
use crate::common::fixed::{ADD_REPO_WORLD, REVIEWS_CARDS_WORLD};
use crate::common::scrolled_click;
use crate::common::watching::DID_RUN_WORLD;
use crate::look;
use egui_kittest::kittest::Queryable;
use prw_window::addrepo::AddRepo;
use prw_window::app::App;
use prw_window::ask::Ask;
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, TicketPress};

const NOTHING_SET_UP: World = World::of(
    include_str!("../worlds/welcome-all-missing.json"),
    &["/rows"],
);
const JIRA_TOKEN: World = World::fixed(include_str!("../worlds/welcome-jira-token.json"));
const SEEN: World = World::of(ADD_REPO_WORLD, &["/repos"]).named_apart("/repos", "repo");
const DID: World = World::of(DID_RUN_WORLD, &["/panel/steps/0/rows"]);

fn dialog(name: &'static str) -> View {
    View::of(name, Pane::List).fills(&[Fill::Full])
}

fn welcome(name: &'static str, world: World) -> View {
    View::of(name, Pane::Welcome)
        .fills(&[Fill::Full])
        .feeding(move |feed, fill| feed.welcome = Some(world.read(fill)))
}

fn stop_asked(app: &mut App) {
    app.state.asking = Some(Ask::new(
        "Stop the review of api #212?",
        "Its session closes, its claim and its lock come off. It is not tried again by itself: its next event, or Review now on its card, starts a new pass.",
        "Stop",
        CardAction::Ticket {
            key: "API-221".into(),
            version: Some(prw_types::StateVersion::new(10)),
            press: TicketPress::Stop,
        },
    ));
}

fn did_run_opened(window: &mut Window) {
    scrolled_click(window, "What it did");
}

const KNOWN: &[Known] = &[
    Known::runs_out(
        "did-run",
        Fill::Long,
        480,
        "1 skipped so that every order, refund and remind",
    ),
    Known::runs_out(
        "did-run",
        Fill::Long,
        480,
        "3 steps done so that every order, refund and rem",
    ),
    Known::runs_out(
        "did-run",
        Fill::Long,
        480,
        "What the review did so that every order, refund ",
    ),
    Known::runs_out(
        "did-run",
        Fill::Long,
        480,
        "api-with-a-very-long-name-that-goes-on #209",
    ),
    Known::runs_out(
        "did-run",
        Fill::Long,
        480,
        "before the next nightly run starts",
    ),
    Known::runs_out(
        "did-run",
        Fill::Long,
        480,
        "every order, refund and reminder of the day reac",
    ),
    Known::runs_out("did-run", Fill::Long, 480, "nightly run starts"),
    Known::runs_out(
        "did-run",
        Fill::Long,
        480,
        "the day reaches the right team before the next n",
    ),
];

pub fn group() -> Group {
    Group {
        name: "dialogs",
        views: vec![
            welcome("welcome-nothing-set-up", NOTHING_SET_UP),
            welcome("welcome-jira-token", JIRA_TOKEN),
            dialog("update").set_up(look::update_open),
            dialog("whats-new").set_up(|app| app.open_whats_new("v1.261.16")),
            dialog("add-repo")
                .answering("/api/repos/seen", SEEN)
                .fills(&[Fill::Full, Fill::Empty, Fill::Long])
                .set_up(|app| app.state.add_repo = Some(AddRepo::new())),
            View::of("uninstall", Pane::Settings)
                .fills(&[Fill::Full])
                .then(|window| scrolled_click(window, "Uninstall PR Watch")),
            dialog("quit").then(|window| window.get_by_label("Shut down").click()),
            dialog("red-question").set_up(stop_asked),
            View::of("did-run", Pane::Reviews)
                .reviews(World::fixed(REVIEWS_CARDS_WORLD))
                .answering("/api/did?at", DID)
                .set_up(|app| look::picked_in_detail(app, "api#209"))
                .then(did_run_opened),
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
