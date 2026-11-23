// The scenes of the menu-bar panel, which has its own surface: Power, the check interval and its switches.
use crate::common::fixed::Fixed;
use crate::scene::{Scene, Target};
use prw_window::panel::PanelAnswer;

const WORLD: &str = include_str!("../worlds/panel.json");
const OFF: &str = include_str!("../worlds/panel-off.json");

pub struct PanelScenes;

impl PanelScenes {
    fn world(body: &str) -> Fixed {
        let mut fixed = crate::worlds::Worlds::prs();
        fixed.panel = Some(PanelAnswer::parse(body).expect("valid panel world fixture"));
        fixed
    }

    /// The answer on a working day (`worlds/panel.json`): the watcher runs, a check ended 2 min ago, every minute.
    pub fn working_day() -> Fixed {
        Self::world(WORLD)
    }

    /// The answer while PR Watch is shut down (`worlds/panel-off.json`).
    pub fn shut_down() -> Fixed {
        Self::world(OFF)
    }

    pub fn all() -> Vec<Scene> {
        vec![
            Scene::panel("Menu-bar panel › Shut down", || Self::world(WORLD))
                .sends("POST /api/action shutdown")
                .asks(Target::last("Shut down")),
            Scene::panel("Menu-bar panel › Power on", || Self::world(OFF))
                .sends("POST /api/action power-on"),
            Scene::panel("Menu-bar panel › Check every", || Self::world(WORLD))
                .after(&[Target::label("Check every")])
                .pressing(Target::label("5 min"))
                .sends("POST /api/action interval"),
            Scene::panel("Menu-bar panel › Notifications", || Self::world(WORLD))
                .pressing(Target::last("Notifications"))
                .sends("POST /api/action notify-off"),
            Scene::panel("Menu-bar panel › Auto-rebase", || Self::world(WORLD))
                .pressing(Target::last("Auto-rebase"))
                .sends("POST /api/action auto-rebase-on"),
            Scene::panel("Menu-bar panel › Open PR Watch", || Self::world(WORLD))
                .sends("the window shows My PRs"),
            Scene::panel("Menu-bar panel › Logs", || Self::world(WORLD))
                .sends("the window shows Logs"),
            Scene::panel("Menu-bar panel › Errors", || Self::world(WORLD))
                .pressing(Target::label("Errors, 2 open"))
                .sends("the window shows Errors"),
            Scene::panel("Menu-bar panel › Sessions", || Self::world(WORLD))
                .sends("the window shows Sessions"),
            Scene::panel("Menu-bar panel › Settings…", || Self::world(WORLD))
                .sends("the window shows Settings"),
            Scene::panel("Menu-bar panel › Quit PR Watch", || Self::world(WORLD))
                .sends("PR Watch quits"),
        ]
    }
}
