// What both loops' real worlds start alike (toolsworld.rs and buildworld.rs): whether the lane runs on Antigravity, the plan
// session's prompt and a new plan file, and one session. The lane is the ship world's (`ship.lane`).
use super::plan::Ask;
use crate::session::pool::Pool;
use crate::session::settingsline::SettingsLine;
use crate::session::cmd::SessionCmd;
use crate::session::{End, Opts};
use crate::ship::world::Real as Ship;
use std::fs;
use std::path::Path;

/// What a lane's runner starts: the ship world it reads
pub struct LaneStart<'a>(pub &'a Ship);

impl LaneStart<'_> {
    /// The lane runs on Antigravity (its pick, the switch on, no refusal wait ahead): no usage gate
    pub fn agy_on(&self) -> bool {
        let ship = self.0;
        SettingsLine::at(&ship.q.tools, &[ship.lane.env.clone(), "--source".to_string()], Pool::Claude) == "antigravity"
    }

    /// runner/prompt-plan.md
    pub fn plan_prompt(&self) -> String {
        fs::read_to_string(self.0.q.tools.join("runner/prompt-plan.md")).unwrap_or_default()
    }

    /// runner/prompt-review.md
    pub fn review_prompt(&self) -> String {
        fs::read_to_string(self.0.q.tools.join("runner/prompt-review.md")).unwrap_or_default()
    }

    /// The Review row for an item of that size, "<model> <effort> <workflows>"
    pub fn review_on(&self, size: &str) -> String {
        let ship = self.0;
        let args = [ship.lane.env.clone(), "--stage".to_string(), "review".to_string(), "--size".to_string(), size.to_string()];
        SettingsLine::at(&ship.q.tools, &args, Pool::Claude)
    }

    /// A new plan file, state/plans/<lane>-<slug>.md (its folder made): an earlier plan of the item is not read as this one
    pub fn plan_file(&self, slug: &str) -> String {
        let ship = self.0;
        let plans = ship.state("plans");
        let _ = fs::create_dir_all(&plans);
        let file = plans.join(format!("{}-{slug}.md", ship.lane.folder));
        let _ = fs::remove_file(&file);
        file.display().to_string()
    }

    /// One Claude session in `dir`, for an item of that size; the lane's stop ends its wait to start
    pub fn session(&self, dir: &Path, task: &str, label: &str, size: &str, ask: &Ask) -> End {
        let ship = self.0;
        let opts = Opts { size: size.to_string(), retry: ask.retry, plans: ask.plans.clone(), before: ask.before.clone(), ends: ship.lane.folder.clone(), ..Opts::default() };
        SessionCmd::start(&ship.q.tools, dir, task, label, opts)
    }
}
