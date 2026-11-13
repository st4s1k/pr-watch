// What both loops' real worlds start alike (toolsworld.rs and buildworld.rs): whether the lane runs on Antigravity, the plan
// session's prompt and a new plan file, one session, and the waits before one. The lane is the ship world's (`ship.lane`).
use super::lane::Pass;
use super::plan::Ask;
use crate::session::agy::Pool;
use crate::session::{cmd::start, settingsline, waits, End, Opts};
use crate::ship::world::Real as Ship;
use std::fs;
use std::path::Path;

/// The lane runs on Antigravity (its pick, the switch on, no refusal wait ahead): no usage gate
pub fn agy_on(ship: &Ship) -> bool {
    settingsline::at(&ship.q.tools, &[ship.lane.env.clone(), "--source".to_string()], Pool::Claude) == "antigravity"
}

/// runner/prompt-plan.md
pub fn plan_prompt(ship: &Ship) -> String {
    fs::read_to_string(ship.q.tools.join("runner/prompt-plan.md")).unwrap_or_default()
}

/// runner/prompt-review.md
pub fn review_prompt(ship: &Ship) -> String {
    fs::read_to_string(ship.q.tools.join("runner/prompt-review.md")).unwrap_or_default()
}

/// The Review row for an item of that size, "<model> <effort> <workflows>"
pub fn review_on(ship: &Ship, size: &str) -> String {
    let args = [ship.lane.env.clone(), "--stage".to_string(), "review".to_string(), "--size".to_string(), size.to_string()];
    settingsline::at(&ship.q.tools, &args, Pool::Claude)
}

/// A new plan file, state/plans/<lane>-<slug>.md (its folder made): an earlier plan of the item is not read as this one
pub fn plan_file(ship: &Ship, slug: &str) -> String {
    let plans = ship.state("plans");
    let _ = fs::create_dir_all(&plans);
    let file = plans.join(format!("{}-{slug}.md", ship.lane.folder));
    let _ = fs::remove_file(&file);
    file.display().to_string()
}

/// One Claude session in `dir`, for an item of that size; the lane's stop ends its wait to start
pub fn session(ship: &Ship, dir: &Path, task: &str, label: &str, size: &str, ask: &Ask) -> End {
    let opts = Opts { size: size.to_string(), retry: ask.retry, plans: ask.plans.clone(), before: ask.before.clone(), ends: ship.lane.folder.clone(), ..Opts::default() };
    start(&ship.q.tools, dir, task, label, opts)
}

/// Returns once a Claude session may start: true; false when the lane's stop came first
pub fn ready(pass: &mut Pass) -> bool {
    let lane = pass.waits.ship.lane.folder.clone();
    waits::ready(&mut pass.waits, &lane, "", false, &mut || false)
}
