// The scenes of My tickets: a row's buttons by weight, an opened card's Stop and its Fully automatic switch, the Stages map
// and Expand.
use crate::common::fixed::{ACTIONS_WORLD, STAGES_TICKETS_WORLD, STARTED_WORLD};
use crate::scene::{Scene, Target};
use crate::worlds::Worlds;
use prw_window::pane::Pane;

const STARTED_ROW: Target = Target::row("Cancel the order state");
const ASKING_ROW: Target = Target::row("Refund after check-in");
const OTHERS_QUESTION: &str =
    "A booking cancelled after check-in: refund the price, or keep the fee?";

pub struct TicketScenes;

impl TicketScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("My tickets › Refresh My tickets", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/read"),
            Scene::of("My tickets › Start", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .after(&[Target::label("Start")])
            .pressing(Target::last("Start"))
            .sends("POST /api/tickets/start"),
            Scene::of("My tickets › Resume", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/start"),
            Scene::of("My tickets › Stop", Pane::Tickets, || {
                Worlds::tickets(STARTED_WORLD)
            })
            .after(&[STARTED_ROW])
            .sends("POST /api/tickets/stop")
            .asks(Target::last("Stop")),
            Scene::of("My tickets › Fully automatic", Pane::Tickets, || {
                Worlds::tickets(STARTED_WORLD)
            })
            .after(&[STARTED_ROW])
            .sends("POST /api/tickets/auto"),
            Scene::of("My tickets › Move", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/jiramove"),
            Scene::of("My tickets › Not now", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("POST /api/tickets/jiramove"),
            Scene::of("My tickets › Open terminal", Pane::Tickets, || {
                Worlds::tickets(ACTIONS_WORLD)
            })
            .sends("GET /api/sessions/screen"),
            Scene::of("My tickets › Stages", Pane::Tickets, || {
                Worlds::tickets(STAGES_TICKETS_WORLD)
            })
            .sends("GET /api/stages"),
            Scene::of("My tickets › Expand ticket", Pane::Tickets, || {
                Worlds::tickets(STAGES_TICKETS_WORLD)
            })
            .sends("GET /api/tickets/comments"),
            Scene::of("My tickets › Build it", Pane::Tickets, Worlds::asks)
                .sends("POST /api/tickets/build"),
            Scene::of("My tickets › Send your answer", Pane::Tickets, Worlds::asks)
                .after(&[ASKING_ROW])
                .typing("Your answer", "Both, Voided and Cancelled")
                .sends("POST /api/tickets/answer"),
            Scene::of("My tickets › Pick a choice", Pane::Tickets, Worlds::asks)
                .after(&[Target::row("Pick the target branch")])
                .pressing(Target::label("release/2.4"))
                .sends("POST /api/tickets/choose"),
            Scene::of(
                "My tickets › Send to the session",
                Pane::Tickets,
                Worlds::asks,
            )
            .after(&[Target::row(OTHERS_QUESTION)])
            .typing("Their answer", "Both, per ADR-012")
            .typing(
                "Link to where it was decided",
                "https://example.org/thread/1",
            )
            .sends("POST /api/tickets/question"),
            Scene::of("My tickets › Decide", Pane::Tickets, Worlds::asks)
                .after(&[
                    Target::label("Expand ticket"),
                    Target::label("Add a decision"),
                ])
                .typing("Decision", "A refund never exceeds the amount captured.")
                .typing(
                    "Link to where it was decided",
                    "https://example.org/thread/2",
                )
                .sends("POST /api/tickets/decision"),
            Scene::of("My tickets › Open a ticket", Pane::Tickets, Worlds::asks)
                .sends("POST /api/newticket/needed/open"),
            Scene::of("My tickets › Chat about it", Pane::Tickets, Worlds::asks)
                .sends("POST /api/newticket/needed/open"),
            Scene::of("My tickets › Not needed", Pane::Tickets, Worlds::asks)
                .sends("POST /api/newticket/needed/dismiss"),
            Scene::of(
                "My tickets › A ticket is needed",
                Pane::Tickets,
                Worlds::asks,
            )
            .pressing(Target::label("Refresh My tickets"))
            .sends("GET /api/newticket/needed"),
            Scene::of("My tickets › Draft", Pane::Tickets, Worlds::asks)
                .after(&[ASKING_ROW])
                .pressing(Target::label("Draft · jira-comment-API-301.md"))
                .sends("GET /api/tickets/draft?key=API-301&name=jira-comment-API-301.md"),
        ]
    }
}
