// The scenes of the bars around the panes: the top bar and the status bar.
use crate::scene::{Scene, Target};
use crate::worlds::Worlds;
use prw_window::pane::Pane;

pub struct BarScenes;

impl BarScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("Top bar › Check now", Pane::List, Worlds::prs).sends("POST /api/action run"),
            Scene::of("Top bar › Settings", Pane::List, Worlds::prs).shows("Credentials"),
            Scene::of("Top bar › Update now", Pane::List, Worlds::update_button)
                .after(&[Target::label("Update")])
                .sends("POST /api/update"),
        ]
    }
}
