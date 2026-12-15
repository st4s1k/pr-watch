use super::scene::{Scene, Target};
use super::worlds::{Worlds, GROUPED};
use eframe::egui::Role;
use prw_window::pane::Pane;

const ROW: Target = Target::label("Open Detail for api#221");
const RUNNING_ROW: Target = Target::label("Open Detail for api#230");
const AUTOMATION: Target = Target::role(Role::Button, "Automation");

pub struct PrScenes;

impl PrScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("My PRs › Auto-fix", Pane::List, Worlds::prs)
                .after(&[ROW, AUTOMATION])
                .sends("POST /api/action thread-autofix"),
            Scene::of("My PRs › Auto-push", Pane::List, Worlds::prs_fixing)
                .after(&[ROW, AUTOMATION])
                .sends("POST /api/action thread-autopush"),
            Scene::of("My PRs › Try the merge again", Pane::List, || {
                Worlds::prs_offering("merge-again", "Try the merge again")
            })
            .after(&[ROW])
            .sends("POST /api/action merge-again"),
            Scene::of("My PRs › Try the fix again", Pane::List, || {
                Worlds::prs_offering("check-again", "Try the fix again")
            })
            .after(&[ROW])
            .sends("POST /api/action check-again"),
            Scene::of(
                "My PRs › Start a fix session",
                Pane::List,
                Worlds::prs_unheld,
            )
            .after(&[ROW])
            .sends("POST /api/action thread-tell"),
            Scene::of("My PRs › [API-5] Cancel an order", Pane::List, || {
                Worlds::prs_of(GROUPED)
            })
            .hides("Settle the refunds ledger"),
            Scene::of("My PRs › Retry", Pane::List, Worlds::prs_offline)
                .sends("POST /api/action run"),
            Scene::of("My PRs › Stop", Pane::List, Worlds::running_prs)
                .after(&[RUNNING_ROW])
                .sends("POST /api/action review-stop")
                .asks(Target::last("Stop")),
            Scene::of("My PRs › Resume", Pane::List, || {
                Worlds::running_press("review-resume", "Resume")
            })
            .after(&[RUNNING_ROW])
            .sends("POST /api/action review-resume"),
            Scene::of("My PRs › Open terminal", Pane::List, Worlds::running_prs)
                .after(&[RUNNING_ROW])
                .sends("GET /api/sessions/screen"),
        ]
    }
}
