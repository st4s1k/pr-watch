use super::scene::{Scene, Target};
use super::worlds::Worlds;
use crate::common::fixed::{REVIEWS_CARDS_WORLD, REVIEWS_GO_WORLD, REVIEWS_STOPPED_WORLD};
use eframe::egui::Role;
use prw_window::pane::Pane;

const AUTHOR_DETAIL: Target = Target::label("Open Detail for api#209");
const RUNNING_DETAIL: Target = Target::label("Open Detail for web#81");
const READY_DETAIL: Target = Target::label("Open Detail for api#220");
const FIRST_DETAIL: Target = Target::label("Open Detail for api#212");

pub struct ReviewScenes;

impl ReviewScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of(
                "PR reviews › Open Detail for api#209",
                Pane::Reviews,
                || Worlds::reviews(REVIEWS_CARDS_WORLD),
            )
            .shows("Approve again"),
            Scene::of("Detail › Approve", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[READY_DETAIL])
            .sends("POST /api/approve"),
            Scene::of("Detail › Approve again", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[AUTHOR_DETAIL])
            .sends("POST /api/approve"),
            Scene::of("Detail › Review now", Pane::Reviews, || {
                Worlds::switched_reviews(false)
            })
            .after(&[FIRST_DETAIL])
            .sends("POST /api/action review-now")
            .asks(Target::label("Review once")),
            Scene::of("Detail › Auto review", Pane::Reviews, || {
                Worlds::switched_reviews(false)
            })
            .after(&[FIRST_DETAIL, Target::role(Role::Button, "Auto review")])
            .pressing(Target::role(Role::CheckBox, "Auto review"))
            .sends("POST /api/action pr-auto-review"),
            Scene::of(
                "Detail › Review and turn Auto review on",
                Pane::Reviews,
                || Worlds::switched_reviews(false),
            )
            .after(&[FIRST_DETAIL, Target::label("Review now")])
            .sends("POST /api/action review-now"),
            Scene::of("Detail › Go first", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_GO_WORLD)
            })
            .after(&[Target::label("Open Detail for api#217")])
            .sends("POST /api/action review-now"),
            Scene::of("Detail › Move to Not reviewed", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_GO_WORLD)
            })
            .after(&[FIRST_DETAIL])
            .sends("POST /api/action quiet-move"),
            Scene::of(
                "PR reviews › Wait at the front",
                Pane::Reviews,
                Worlds::busy_reviews,
            )
            .after(&[FIRST_DETAIL, Target::label("Review now")])
            .sends("POST /api/action review-busy"),
            Scene::of("Detail › Stop", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[RUNNING_DETAIL])
            .sends("POST /api/action review-stop")
            .asks(Target::last("Stop")),
            Scene::of("Detail › Resume", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_STOPPED_WORLD)
            })
            .after(&[FIRST_DETAIL])
            .sends("POST /api/action review-resume"),
            Scene::of("Detail › Stages", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[AUTHOR_DETAIL])
            .sends("GET /api/stages"),
            Scene::of("Detail › What it did", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[AUTHOR_DETAIL])
            .sends("GET /api/did?repo=api&pr=209"),
            Scene::of("Detail › Open terminal", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[RUNNING_DETAIL])
            .sends("GET /api/sessions/screen"),
            Scene::of("Review queue › Pause", Pane::Queue, Worlds::prs)
                .sends("POST /api/action review-pause"),
            Scene::of("Review queue › Resume", Pane::Queue, Worlds::prs)
                .sends("POST /api/action review-resume"),
            Scene::of("Review queue › Stop", Pane::Queue, Worlds::prs)
                .sends("POST /api/action review-stop")
                .asks(Target::last("Stop")),
            Scene::of(
                "Review queue › Open in my session",
                Pane::Queue,
                Worlds::prs,
            )
            .sends("POST /api/usage/mine"),
            Scene::of("Review queue › Move up", Pane::Queue, Worlds::prs)
                .pressing(Target::at("Move up", 1))
                .sends("POST /api/action queue-order"),
            Scene::of("Review queue › Move down", Pane::Queue, Worlds::prs)
                .pressing(Target::at("Move down", 0))
                .sends("POST /api/action queue-order"),
            Scene::of(
                "Review queue › Reset to automatic order",
                Pane::Queue,
                Worlds::prs,
            )
            .sends("POST /api/action queue-order"),
            Scene::of(
                "Review queue › PR reviews: one worker less",
                Pane::Queue,
                Worlds::prs,
            )
            .sends("POST /api/action at-once"),
            Scene::of(
                "Review queue › PR reviews: one more worker",
                Pane::Queue,
                Worlds::prs,
            )
            .sends("POST /api/action at-once"),
            Scene::of("Review queue › Add a worker", Pane::Queue, Worlds::prs)
                .after(&[Target::label("PR reviews: one more worker")])
                .sends("POST /api/action at-once"),
            Scene::of("Sessions › Stop", Pane::Sessions, Worlds::prs)
                .sends("POST /api/action review-stop")
                .asks(Target::last("Stop")),
            Scene::of("Sessions › Stop", Pane::Sessions, Worlds::sessions_stops)
                .sends("POST /api/action pr-stop")
                .asks(Target::last("Stop")),
            Scene::of("Sessions › Stop", Pane::Sessions, Worlds::sessions_stops)
                .pressing(Target::at("Stop", 1))
                .sends("POST /api/tickets/stop")
                .asks(Target::last("Stop")),
            Scene::of("Sessions › End session", Pane::Sessions, Worlds::prs)
                .sends("POST /api/action review-close"),
            Scene::of(
                "Sessions › End session",
                Pane::Sessions,
                Worlds::sessions_stops,
            )
            .sends("POST /api/action session-end"),
            Scene::of("Sessions › Export", Pane::Sessions, Worlds::prs)
                .sends("POST /api/terminal/export"),
            Scene::of(
                "Sessions › api #212 · review, running · started 14:41, Reading the diff · Bash",
                Pane::Sessions,
                Worlds::prs,
            )
            .sends("GET /api/sessions/screen"),
            Scene::of("Sessions › Close the screen", Pane::Sessions, Worlds::prs)
                .after(&[Target::label(
                    "api #212 · review, running · started 14:41, Reading the diff · Bash",
                )])
                .hides("Close the screen"),
            Scene::of("Sessions › Allow input", Pane::Sessions, Worlds::prs)
                .after(&[Target::label(
                    "api #212 · review, running · started 14:41, Reading the diff · Bash",
                )])
                .pressing(Target::role(Role::CheckBox, "Allow input"))
                .shows("Keys are sent. Updates every 2 s while open.")
                .asks(Target::role(Role::Button, "Allow input")),
            Scene::of("Sessions › End it", Pane::Sessions, Worlds::prs)
                .sends("POST /api/action end-rogue")
                .asks(Target::last("End it")),
        ]
    }
}
