// The scenes of PR reviews, the Review queue and Sessions: the presses of a card of someone else's PR, of a queue row and of a
// session's row.
use crate::common::fixed::{REVIEWS_CARDS_WORLD, REVIEWS_GO_WORLD};
use crate::scene::{Scene, Target};
use crate::worlds::Worlds;
use prw_window::pane::Pane;

const AUTHOR_ROW: Target =
    Target::row("Cap the daily orders per customer, #209, Checks failed · Inês fixes them");
const RUNNING_ROW: Target = Target::row("Rework the lock around the review, #81, Reviewing");

pub struct ReviewScenes;

impl ReviewScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("PR reviews › Approve", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .sends("POST /api/approve"),
            Scene::of("PR reviews › Approve again", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[AUTHOR_ROW])
            .sends("POST /api/approve"),
            Scene::of("PR reviews › Review now", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_GO_WORLD)
            })
            .sends("POST /api/action review-now"),
            Scene::of("PR reviews › Go first", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_GO_WORLD)
            })
            .after(&[Target::row(
                "Retry the settle job, #217, Review queued · next in the background",
            )])
            .sends("POST /api/action review-now"),
            Scene::of(
                "PR reviews › Wait at the front",
                Pane::Reviews,
                Worlds::busy_reviews,
            )
            .after(&[Target::label("Review now")])
            .sends("POST /api/action review-busy"),
            Scene::of("PR reviews › Stop", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[RUNNING_ROW])
            .sends("POST /api/action review-stop")
            .asks(Target::last("Stop")),
            Scene::of("PR reviews › Open terminal", Pane::Reviews, || {
                Worlds::reviews(REVIEWS_CARDS_WORLD)
            })
            .after(&[RUNNING_ROW])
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
            Scene::of("Sessions › Stop", Pane::Sessions, Worlds::prs)
                .sends("POST /api/action review-stop")
                .asks(Target::last("Stop")),
            Scene::of("Sessions › End session", Pane::Sessions, Worlds::prs)
                .sends("POST /api/action review-close"),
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
            Scene::of("Sessions › End it", Pane::Sessions, Worlds::prs)
                .sends("POST /api/action end-rogue")
                .asks(Target::last("End it")),
        ]
    }
}
