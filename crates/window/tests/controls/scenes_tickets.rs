// The scenes of My tickets: a row's buttons by weight, an opened card's Stop and its Fully automatic switch, the Stages map
// and Expand.
use crate::common::fixed::{ACTIONS_WORLD, STAGES_TICKETS_WORLD, STARTED_WORLD};
use crate::scene::{Scene, Target};
use crate::worlds::Worlds;
use prw_window::pane::Pane;

const STARTED_ROW: Target = Target::row("Cancel the order state");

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
        ]
    }
}
