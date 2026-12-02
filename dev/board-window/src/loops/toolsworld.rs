use super::builders::Builder;
use super::lanequeue::LaneQueue;
use super::pass::{HasPass, Pass};
use super::pick::Pick;
use super::plan::Ask;
use super::starts::LaneStart;
use super::tools::ToolsWorld;
use crate::cmds::devhome::DevHome;
use crate::cmds::groom;
use crate::control::builder::LaneBuilder;
use crate::queue::joined::Joined;
use crate::reader::Kept;
use crate::session::End;
use crate::ship::macwait::{Hold, MacWait};
use crate::ship::queueby::QueueBy;
use crate::ship::world::Real as Ship;
use crate::toolsland::world::Real as Land;
use crate::toolsland::{LandWorld, ToolsLand};
use std::fs;
use std::path::Path;

const LANE: &str = "tools";

pub struct Real {
    land: Land,
    pass: Pass,
    builder: Builder,
}

impl Real {
    pub fn at(tools: &Path) -> Real {
        let land = Land::at(tools);
        let claims = (
            land.ship.state(&format!("builders-{LANE}.json")),
            land.ship.lane.builder.to_string(),
        );
        let builder = Builder::new(Some(claims), Self::count(&land.ship));
        Real {
            land,
            pass: Pass::at(tools),
            builder,
        }
    }

    fn count(ship: &Ship) -> u32 {
        LaneBuilder::builders_of(
            &fs::read_to_string(ship.state("sessions.json")).unwrap_or_default(),
            LANE,
        )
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
        Joined::drop(&DevHome::of(&self.ship().q.tools).join("state"), item);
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
        let mut kept = Kept::default();
        let queue = LaneQueue(self.ship());
        let mut free = queue.buildable(&mut kept);
        free.retain(|item| !self.builder.taken_by_other(&item.title));
        queue.ordered(&mut kept, &free).into_iter().next()
    }

    fn first_lifted(&mut self) -> Option<Pick> {
        LaneQueue(self.ship()).first_lifted(&|pick| self.builder.taken_by_other(&pick.title))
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

    fn plan_path(&mut self, slug: &str) -> String {
        LaneStart(self.ship()).plan_path(slug)
    }

    fn write(&mut self, path: &str, text: &str) {
        LaneStart(self.ship()).write(path, text);
    }

    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>> {
        LaneStart(self.ship()).touched(from, to, paths)
    }

    fn ready(&mut self) -> bool {
        self.pass.ready()
    }

    fn hold_while(&mut self) {
        MacWait::hold_while(&mut self.land.ship, &mut Hold::default());
    }

    fn claim(&mut self, item: &str) -> bool {
        self.builder.claim(item)
    }

    fn over(&mut self) -> Option<u32> {
        let count = Self::count(self.ship());
        (self.ship().lane.builder > count).then_some(count)
    }

    fn leave(&mut self) {
        self.builder.leave();
    }
}
