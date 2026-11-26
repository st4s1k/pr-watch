use super::plan::Ask;
use crate::session::cmd::SessionCmd;
use crate::session::settingsline::SettingsLine;
use crate::session::{End, Opts};
use crate::ship::world::Real as Ship;
use std::fs;
use std::path::Path;

pub struct LaneStart<'a>(pub &'a Ship);

impl LaneStart<'_> {
    pub fn off_subscription(&self) -> bool {
        let ship = self.0;
        SettingsLine::lane_off_subscription(&ship.q.tools, &ship.lane.env)
    }

    pub fn plan_prompt(&self) -> String {
        fs::read_to_string(self.0.q.tools.join("runner/prompt-plan.md")).unwrap_or_default()
    }

    pub fn review_prompt(&self) -> String {
        fs::read_to_string(self.0.q.tools.join("runner/prompt-review.md")).unwrap_or_default()
    }

    pub fn review_on(&self, size: &str) -> String {
        let ship = self.0;
        let args = [
            ship.lane.env.clone(),
            "--stage".to_string(),
            "review".to_string(),
            "--size".to_string(),
            size.to_string(),
        ];
        SettingsLine::at(&ship.q.tools, &args)
    }

    pub fn plan_file(&self, slug: &str) -> String {
        let ship = self.0;
        let plans = ship.state("plans");
        let _ = fs::create_dir_all(&plans);
        let file = plans.join(format!("{}-{slug}.md", ship.lane.folder));
        let _ = fs::remove_file(&file);
        file.display().to_string()
    }

    pub fn session(
        &self,
        dir: &Path,
        task: &str,
        label: &str,
        size: &str,
        item: &str,
        ask: &Ask,
    ) -> End {
        let ship = self.0;
        let opts = Opts {
            size: size.to_string(),
            retry: ask.retry,
            plans: ask.plans.clone(),
            before: ask.before.clone(),
            ends: ship.lane.folder.clone(),
            item: item.to_string(),
            ..Opts::default()
        };
        SessionCmd::start(&ship.q.tools, dir, task, label, opts)
    }
}
