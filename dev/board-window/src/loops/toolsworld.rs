use super::lanequeue::LaneQueue;
use super::pass::{HasPass, Pass};
use super::pick::Pick;
use super::plan::Ask;
use super::shipbeside::How;
use super::starts::LaneStart;
use super::tools::ToolsWorld;
use super::toolstree::{ToolsTree, Unfinished};
use super::workers::{Claimed, Worker};
use crate::cmds::devhome::DevHome;
use crate::cmds::groom;
use crate::control::worker::LaneWorker;
use crate::queue::joined::Joined;
use crate::queue::partfiles::PartFiles;
use crate::reader::Kept;
use crate::session::waits::LOOK;
use crate::session::End;
use crate::ship::macwait::{Hold, MacWait};
use crate::ship::queueby::QueueBy;
use crate::ship::world::Real as Ship;
use std::cell::Ref;
use std::fs;
use std::path::{Path, PathBuf};

const LANE: &str = "tools";

pub struct Real {
    pub tree: ToolsTree,
    pass: Pass,
    worker: Worker,
    pub how: How,
}

impl Real {
    pub fn at(tools: &Path) -> Real {
        let tree = ToolsTree::at(tools);
        let ship = tree.ship.borrow();
        let claims = (
            ship.state(&format!("workers-{LANE}.json")),
            ship.lane.worker.to_string(),
        );
        let worker = Worker::new(Some(claims), Self::count(&ship));
        let how = How::own(&ship);
        drop(ship);
        Real {
            tree,
            pass: Pass::at(tools),
            worker,
            how,
        }
    }

    pub fn claim_once(&mut self, item: &str) -> Claimed {
        self.worker.try_claim(item, |line| self.pass.say(line))
    }

    fn count(ship: &Ship) -> u32 {
        LaneWorker::workers_of(
            &fs::read_to_string(ship.state("sessions.json")).unwrap_or_default(),
            LANE,
        )
    }

    fn ship(&self) -> Ref<'_, Ship> {
        self.tree.ship.borrow()
    }

    fn tools(&self) -> PathBuf {
        self.tree.ship.borrow().q.tools.clone()
    }
}

impl HasPass for Real {
    fn with_pass<R>(&mut self, f: impl FnOnce(&mut Pass) -> R) -> R {
        f(&mut self.pass)
    }
}

impl ToolsWorld for Real {
    fn t(&self) -> String {
        self.tree.t()
    }

    fn wt(&self) -> String {
        self.tree.wt()
    }

    fn flight(&mut self, args: &[&str]) {
        self.tree.flight(args);
    }

    fn session(&mut self, task: &str, label: &str, size: &str, item: &str, ask: &Ask) -> End {
        LaneStart(&self.ship()).session(&self.tree.in_tree(), task, label, size, item, ask)
    }

    fn read(&mut self, path: &str) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn head(&mut self, dir: &str) -> String {
        self.tree.head(dir)
    }

    fn part_path(&mut self, item: &str, n: u32) -> String {
        let path = PartFiles::new(&self.tools(), LANE, item).path(n);
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        path.display().to_string()
    }

    fn drop_part(&mut self, item: &str, n: u32) {
        PartFiles::new(&self.tools(), LANE, item).drop(n);
    }

    fn leave_build(&mut self, branch: &str, how: Unfinished) {
        self.tree.leave_build(branch, how);
    }

    fn built_before(&mut self, item: &str, branch: &str) -> bool {
        self.tree.built_before(item, branch)
    }

    fn unready(&mut self, branch: &str) -> Option<String> {
        self.tree.unready(branch)
    }

    fn name_part(&mut self, item: &str) {
        self.tree.name_part(item);
    }

    fn ship_beside(&mut self, sha: &str, title: &str, lifted: bool) -> String {
        self.how
            .ship_beside(&|line| self.tree.say(line), sha, title, lifted)
    }

    fn park_unpushed(&mut self, sha: &str, title: &str) -> bool {
        self.tree.park_unpushed(sha, title)
    }

    fn finish_land(&mut self, branch: &str, shipped: bool) {
        self.tree.finish_land(branch, shipped);
    }

    fn park_item(&mut self, item: &str, branch: &str, why: &str) {
        self.tree.park_item(item, branch, why);
    }

    fn stopped_parked(&mut self, item: &str, branch: &str) {
        self.tree.stopped_parked(item, branch);
    }

    fn settle_live(&mut self) {
        self.tree.settle_live();
    }

    fn off_subscription(&mut self) -> bool {
        LaneStart(&self.ship()).off_subscription()
    }

    fn off_subscription_for(&mut self, size: &str) -> bool {
        LaneStart(&self.ship()).off_subscription_for(size)
    }

    fn groom(&mut self, added: &[String]) {
        let words = if added.is_empty() {
            vec![LANE.to_string()]
        } else {
            [&[LANE.to_string(), LANE.to_string()], added].concat()
        };
        groom::main(&self.tools(), &words);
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
        self.tree.errors(&errors);
    }

    fn first_item(&mut self) -> Option<Pick> {
        let mut kept = Kept::default();
        let ship = self.ship();
        let queue = LaneQueue(&ship);
        let mut free = queue.buildable(&mut kept);
        free.retain(|item| !self.worker.taken_by_other(&item.title));
        queue.ordered(&mut kept, &free).into_iter().next()
    }

    fn first_lifted(&mut self) -> Option<Pick> {
        LaneQueue(&self.ship()).first_lifted(&|pick| self.worker.taken_by_other(&pick.title))
    }

    fn picture_ready(&mut self, pick: &Pick) -> bool {
        LaneQueue(&self.ship()).picture_ready(pick)
    }

    fn unread_line(&mut self) -> String {
        LaneQueue(&self.ship()).unread_line()
    }

    fn new_items(&mut self) -> Vec<String> {
        QueueBy::as_runner(|| LaneQueue(&self.ship()).new_items())
    }

    fn branch_exists(&mut self, branch: &str) -> bool {
        self.tree.branch_exists(branch)
    }

    fn fresh_tree(&mut self, branch: &str) -> bool {
        self.tree.fresh_tree(branch)
    }

    fn prompt(&mut self) -> String {
        fs::read_to_string(self.tools().join("runner/prompt-tools.md")).unwrap_or_default()
    }

    fn plan_prompt(&mut self) -> String {
        LaneStart(&self.ship()).plan_prompt()
    }

    fn review_prompt(&mut self) -> String {
        LaneStart(&self.ship()).review_prompt()
    }

    fn review_on(&mut self, size: &str) -> String {
        LaneStart(&self.ship()).review_on(size)
    }

    fn plan_file(&mut self, slug: &str) -> String {
        LaneStart(&self.ship()).plan_file(slug)
    }

    fn plan_path(&mut self, slug: &str) -> String {
        LaneStart(&self.ship()).plan_path(slug)
    }

    fn write(&mut self, path: &str, text: &str) {
        LaneStart(&self.ship()).write(path, text);
    }

    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>> {
        LaneStart(&self.ship()).touched(from, to, paths)
    }

    fn ready(&mut self) -> crate::session::waits::Ready {
        self.pass.ready()
    }

    fn hold_while(&mut self) {
        let ship = self.tree.ship.borrow();
        MacWait::hold_while(&*ship, &*ship, &mut Hold::default());
    }

    fn claim(&mut self, item: &str) -> bool {
        match self.claim_once(item) {
            Claimed::Mine => true,
            Claimed::Other => false,
            Claimed::Unsaved { sleep } => {
                if sleep {
                    self.pass.sleep(LOOK);
                }
                false
            }
        }
    }

    fn over(&mut self) -> Option<u32> {
        let count = Self::count(&self.ship());
        (self.ship().lane.worker > count).then_some(count)
    }

    fn leave(&mut self) {
        self.worker.leave();
    }

    fn parked_build(&mut self, item: &str) -> Option<String> {
        self.tree.parked_build(item)
    }

    fn on_main(&mut self, sha: &str) -> bool {
        self.tree.commit_on_main(sha)
    }

    fn drop_parked(&mut self, item: &str) {
        self.tree.ship.borrow().drop_parked_ref(item);
    }

    fn rebase_parked(&mut self, branch: &str, sha: &str) -> bool {
        self.tree.rebase_parked(branch, sha)
    }
}
