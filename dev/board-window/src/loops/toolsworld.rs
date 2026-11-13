// The tools loop's world (tools.rs), read and written for real (it was runner/ts/toolsworld.mjs): the landing's world
// (toolsland/world.rs: git in the pr-watch repo, the item's worktree, the queue folder, tools-flight, the check, the push) and a
// pass's (lane.rs: the usage gate, the lock on origin, the waits, and the lane's queue by the queue rule with its VIP marks). On
// top of them: the groom, the old inbox, the plan files. The landing, the groom, the old inbox's add and the flight run in this
// process.
use super::lane::{self, HasPass, Pass};
use super::plan::Ask;
use super::starts;
use super::tools::{Pick, ToolsWorld};
use crate::cmds::{groom, queueadd};
use crate::queue::text::title_of_text;
use crate::queue::Queue;
use crate::session::End;
use crate::ship::macwait::{self, Hold};
use crate::ship::world::{as_runner, Real as Ship};
use crate::toolsland::world::Real as Land;
use crate::toolsland::{self, LandWorld};
use std::fs;
use std::path::Path;

const LANE: &str = "tools"; // the lane's id, its queue folder and its state name

/// The real world of the tools loop: one landing's world for every landing, and a pass's
pub struct Real {
    land: Land,
    pass: Pass,
}

/// The *.item files left in the old tools inbox (`dir`: inbox/tools/), by name: each with its title
pub fn old_inbox(dir: &Path) -> Vec<(String, String)> {
    let mut names: Vec<String> = fs::read_dir(dir).into_iter().flatten().filter_map(|entry| entry.ok()?.file_name().into_string().ok()).collect();
    names.retain(|name| name.ends_with(".item"));
    names.sort();
    let titled = |name: String| {
        let title = title_of_text(&fs::read_to_string(dir.join(&name)).unwrap_or_default());
        (name, title)
    };
    names.into_iter().map(titled).collect()
}

/// One of them through queue-add (no fold question: a runner's add asks none), then to done/ there, as <name>.failed when it
/// was refused. "" when queued, else the why: its last line of errors
pub fn take_old(q: &Queue, dir: &Path, name: &str) -> String {
    let stem = name.strip_suffix(".item").unwrap_or(name);
    let added = queueadd::add_on(q, &[stem.to_string(), dir.join(name).display().to_string(), "--lane".to_string(), LANE.to_string()]);
    let last = added.err.trim().lines().last().unwrap_or("").trim().to_string();
    let why = match (added.code, last.is_empty()) {
        (0, _) => String::new(),
        (_, true) => "queue-add failed".to_string(),
        (_, false) => last,
    };
    let _ = fs::create_dir_all(dir.join("done"));
    let _ = fs::rename(dir.join(name), dir.join("done").join(if why.is_empty() { name.to_string() } else { format!("{name}.failed") }));
    why
}

impl Real {
    /// The world of this tools folder; LANE says the runner (cmd.rs sets tools)
    pub fn at(tools: &Path) -> Real {
        Real { land: Land::at(tools), pass: Pass::at(tools) }
    }

    fn ship(&self) -> &Ship {
        &self.land.ship
    }

    fn tools(&self) -> &Path {
        &self.land.ship.q.tools
    }

    fn inbox(&self) -> std::path::PathBuf {
        self.tools().join("inbox").join(LANE)
    }
}

impl HasPass for Real {
    fn pass(&mut self) -> &mut Pass {
        &mut self.pass
    }
}

impl ToolsWorld for Real {
    fn t(&self) -> String {
        self.land.t()
    }

    fn wt(&self) -> String {
        self.land.wt()
    }

    fn flight(&mut self, args: &[&str]) {
        self.land.flight(args);
    }

    /// In the worktree's tools: its paths as here
    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End {
        starts::session(self.ship(), &self.land.in_tree(), task, label, size, ask)
    }

    fn read(&mut self, path: &str) -> String {
        self.land.read(path)
    }

    fn head(&mut self, dir: &str) -> String {
        self.land.head(dir)
    }

    fn part_path(&mut self, item: &str) -> String {
        self.land.part_path(item)
    }

    fn drop_part(&mut self, item: &str) {
        self.land.drop_part(item);
    }

    fn drop_tree(&mut self, branch: &str) {
        self.land.drop_tree(branch);
    }

    fn land(&mut self, item: &str, branch: &str) {
        toolsland::land(&mut self.land, item, branch);
    }

    fn park_item(&mut self, item: &str, branch: &str, why: &str) {
        toolsland::park_item(&mut self.land, item, branch, why);
    }

    fn settle_live(&mut self) {
        toolsland::settle_live(&mut self.land);
    }

    fn agy_on(&mut self) -> bool {
        starts::agy_on(self.ship())
    }

    fn groom(&mut self, added: &[String]) {
        let words = if added.is_empty() { vec![LANE.to_string()] } else { [&[LANE.to_string(), LANE.to_string()], added].concat() };
        groom::main(self.tools(), &words);
    }

    fn turn(&mut self, item: &str) {
        let folder = self.ship().q.root.join(LANE).display().to_string();
        let words = ["turn".to_string(), folder, "queue".to_string(), item.to_string()];
        let (_, _, errors) = as_runner(|| groom::run_on(&self.ship().q, &words));
        self.land.errors(&errors);
    }

    fn first_item(&mut self) -> Option<Pick> {
        lane::first_item(self.ship())
    }

    fn vip_item(&mut self) -> Option<Pick> {
        lane::vip_item(self.ship(), &|_| false) // one builder, no ship beside: no item is passed over
    }

    fn vip_done(&mut self, name: &str) {
        lane::vip_done(self.ship(), name);
    }

    fn unread_line(&mut self) -> String {
        lane::unread_line(self.ship())
    }

    fn new_items(&mut self) -> Vec<String> {
        as_runner(|| lane::new_items(self.ship()))
    }

    fn old_inbox(&mut self) -> Vec<(String, String)> {
        old_inbox(&self.inbox())
    }

    fn take_old(&mut self, name: &str) -> String {
        take_old(&self.ship().q, &self.inbox(), name)
    }

    fn branch_exists(&mut self, branch: &str) -> bool {
        self.land.branch_exists(branch)
    }

    fn fresh_tree(&mut self, branch: &str) -> bool {
        self.land.fresh_tree(branch)
    }

    fn prompt(&mut self) -> String {
        fs::read_to_string(self.tools().join("runner/prompt-tools.md")).unwrap_or_default()
    }

    fn plan_prompt(&mut self) -> String {
        starts::plan_prompt(self.ship())
    }

    fn review_prompt(&mut self) -> String {
        starts::review_prompt(self.ship())
    }

    fn review_on(&mut self, size: &str) -> String {
        starts::review_on(self.ship(), size)
    }

    fn plan_file(&mut self, slug: &str) -> String {
        starts::plan_file(self.ship(), slug)
    }

    fn ready(&mut self) -> bool {
        starts::ready(&mut self.pass)
    }

    fn hold_while(&mut self) {
        macwait::hold_while(&mut self.land.ship, &mut Hold::default());
    }
}
