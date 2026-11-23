// Every control of the window that the controls list names, as a scene to walk. One type for each pane's scenes sits in its own
// file; this holds them all and finds a line's control among them.
use crate::list::Control;
use crate::scene::Scene;
use crate::scenes_bars::BarScenes;
use crate::scenes_chat::ChatScenes;
use crate::scenes_mine::MineScenes;
use crate::scenes_panel::PanelScenes;
use crate::scenes_panes::PaneScenes;
use crate::scenes_prs::PrScenes;
use crate::scenes_reviews::ReviewScenes;
use crate::scenes_settings::SettingsScenes;
use crate::scenes_tickets::TicketScenes;
use crate::scenes_tools::ToolScenes;

pub struct Scenes {
    all: Vec<Scene>,
}

impl Scenes {
    pub fn all() -> Scenes {
        let mut all = Vec::new();
        all.extend(BarScenes::all());
        all.extend(ChatScenes::all());
        all.extend(ToolScenes::all());
        all.extend(PanelScenes::all());
        all.extend(PaneScenes::all());
        all.extend(PrScenes::all());
        all.extend(MineScenes::all());
        all.extend(ReviewScenes::all());
        all.extend(SettingsScenes::all());
        all.extend(TicketScenes::all());
        Scenes { all }
    }

    pub fn of(&self, control: &Control) -> Option<&Scene> {
        let key = control.key();
        self.all.iter().find(|scene| scene.key == key)
    }

    pub fn has(&self, key: &str) -> bool {
        self.all.iter().any(|scene| scene.key == key)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|scene| scene.key)
    }
}
