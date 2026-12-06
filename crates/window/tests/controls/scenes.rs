use super::list::{Control, Listed};
use super::scene::{Expect, Scene};
use super::scenes_bars::BarScenes;
use super::scenes_chat::ChatScenes;
use super::scenes_mine::MineScenes;
use super::scenes_panel::PanelScenes;
use super::scenes_panes::PaneScenes;
use super::scenes_prs::PrScenes;
use super::scenes_reviews::ReviewScenes;
use super::scenes_settings::SettingsScenes;
use super::scenes_tickets::TicketScenes;
use super::scenes_tools::ToolScenes;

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

    pub fn of(&self, listed: &Listed, control: &Control) -> Option<&Scene> {
        let key = control.key();
        self.all
            .iter()
            .filter(|scene| scene.key == key)
            .find(|scene| match scene.expect {
                Expect::Sends(request) => listed.names(request),
                _ => true,
            })
            .or_else(|| self.all.iter().find(|scene| scene.key == key))
    }

    pub fn has(&self, key: &str) -> bool {
        self.all.iter().any(|scene| scene.key == key)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.all.iter().map(|scene| scene.key)
    }
}
