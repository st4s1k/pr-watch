// The tools loop's world (tools.rs), read and written for real (it was runner/ts/toolsworld.mjs): the landing's world
// (toolsland/world.rs: git in the pr-watch repo, the item's worktree, the queue folder, tools-flight, the check, the push) and a
// pass's (pass.rs: the usage gate, the lock on origin, the waits; the lane's queue with its VIP marks is lanequeue.rs). On
// top of them: the groom, the plan files. The landing, the groom and the flight run in this
// process.
use super::lanequeue::LaneQueue;
use super::pass::{HasPass, Pass};
use super::pick::Pick;
use super::plan::Ask;
use super::starts::LaneStart;
use super::tools::ToolsWorld;
use crate::cmds::groom;
use crate::session::End;
use crate::ship::macwait::{Hold, MacWait};
use crate::ship::queueby::QueueBy;
use crate::ship::world::Real as Ship;
use crate::toolsland::world::Real as Land;
use crate::toolsland::{LandWorld, ToolsLand};
use std::fs;
use std::path::Path;

const LANE: &str = "tools"; // the lane's id, its queue folder and its state name

/// The real world of the tools loop: one landing's world for every landing, and a pass's
pub struct Real {
    land: Land,
    pass: Pass,
}

impl Real {
    /// The world of this tools folder; LANE says the runner (cmd.rs sets tools)
    pub fn at(tools: &Path) -> Real {
        Real {
            land: Land::at(tools),
            pass: Pass::at(tools),
        }
    }

    fn ship(&self) -> &Ship {
        &self.land.ship
    }

    fn tools(&self) -> &Path {
        &self.land.ship.q.tools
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
    fn session(&mut self, task: &str, label: &str, size: &str, item: &str, ask: &Ask) -> End {
        LaneStart(self.ship()).session(&self.land.in_tree(), task, label, size, item, ask)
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
        ToolsLand::land(&mut self.land, item, branch);
    }

    fn park_item(&mut self, item: &str, branch: &str, why: &str) {
        ToolsLand::park_item(&mut self.land, item, branch, why);
    }

    fn settle_live(&mut self) {
        ToolsLand::settle_live(&mut self.land);
    }

    fn off_subscription(&mut self) -> bool {
        LaneStart(self.ship()).off_subscription()
    }

    fn groom(&mut self, added: &[String]) {
        let words = if added.is_empty() {
            vec![LANE.to_string()]
        } else {
            [&[LANE.to_string(), LANE.to_string()], added].concat()
        };
        groom::main(self.tools(), &words);
    }

    fn turn(&mut self, item: &str) {
        let folder = self.ship().q.pairs.root.join(LANE).display().to_string();
        let words = [
            "turn".to_string(),
            folder,
            "queue".to_string(),
            item.to_string(),
        ];
        let errors = QueueBy::as_runner(|| groom::run_on(&self.ship().q, &words)).err;
        self.land.errors(&errors);
    }

    fn first_item(&mut self) -> Option<Pick> {
        LaneQueue(self.ship()).first_item()
    }

    fn vip_item(&mut self) -> Option<Pick> {
        LaneQueue(self.ship()).vip_item(&|_| false) // one builder, no ship beside: no item is passed over
    }

    fn vip_done(&mut self, name: &str) {
        LaneQueue(self.ship()).vip_done(name);
    }

    fn picture_ready(&mut self, pick: &Pick) -> bool {
        LaneQueue(self.ship()).picture_ready(pick)
    }

    fn unread_line(&mut self) -> String {
        LaneQueue(self.ship()).unread_line()
    }

    fn new_items(&mut self) -> Vec<String> {
        QueueBy::as_runner(|| LaneQueue(self.ship()).new_items())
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
        LaneStart(self.ship()).plan_prompt()
    }

    fn review_prompt(&mut self) -> String {
        LaneStart(self.ship()).review_prompt()
    }

    fn review_on(&mut self, size: &str) -> String {
        LaneStart(self.ship()).review_on(size)
    }

    fn plan_file(&mut self, slug: &str) -> String {
        LaneStart(self.ship()).plan_file(slug)
    }

    fn ready(&mut self) -> bool {
        self.pass.ready()
    }

    fn hold_while(&mut self) {
        MacWait::hold_while(&mut self.land.ship, &mut Hold::default());
    }
}
