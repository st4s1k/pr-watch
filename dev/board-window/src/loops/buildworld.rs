// The build loop's world (build.rs), read and written for real (it was runner/ts/buildworld.mjs): git in the clone and the
// lane's build folder; the queue folder with the groom and the park, all in this process; the ship beside
// the next build (shipbeside.rs); the replay onto a fixed item (ship/world.rs). A pass's own world and the lane's queue are
// lane.rs, its sessions starts.rs; what this builder holds (its build, its ship) is builders.rs.
use super::batch::failing_of;
use super::build::BuildWorld;
use super::builders::Builder;
use super::lane::{self, HasPass, Pass};
use super::plan::Ask;
use super::prompts::{name_of, tests_section};
use super::shipbeside::{self, How};
use super::starts;
use super::tools::Pick;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::{files, groom, queuedir};
use crate::control::builder::{builders_of, BUILD_LANES};
use crate::control::stopworld::keep_work;
use crate::queue::ran::Ran;
use crate::queue::pairs::Pairs;
use crate::queue::text::slug_of;
use crate::reader::doctors::LANES;
use crate::reader::items::same_title;
use crate::reader::Kept;
use crate::session::End;
use crate::ship::cargo::Cargo;
use crate::ship::queueby::QueueBy;
use crate::ship::world::Real as Ship;
use crate::ship::flight::Flight;
use crate::ship::lane::Lane;
use crate::ship::park::Park;
use crate::ship::{ShipWorld, World as _, MAIN};
use std::fs;
use std::path::{Path, PathBuf};

/// The real world of the build loop: a pass's world, the shipping's (git, the queue, the lane), how a ship beside runs, and
/// what this builder holds
pub struct Real {
    pass: Pass,
    pub ship: Ship,
    how: How,
    builder: Builder,
}

/// The lanes table's row of a build lane's ship, none for the tools runner
fn build_lane(ship: &Ship) -> Option<&'static (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str)> {
    LANES.iter().find(|l| l.1 == Lane::state_of(&ship.lane.env)).filter(|l| BUILD_LANES.contains(&l.0))
}

impl HasPass for Real {
    fn pass(&mut self) -> &mut Pass {
        &mut self.pass
    }
}

impl Real {
    /// The world of this tools folder; LANE (and BUILDER) say the runner
    pub fn at(tools: &Path) -> Real {
        let ship = Ship::at(tools, "");
        let how = How::own(&ship);
        Real::on(ship, how)
    }

    /// The world of that shipping's world (its lane, its work folders), its ships run as `how` says
    pub fn on(ship: Ship, how: How) -> Real {
        let mut pass = Pass::at(&ship.q.tools);
        (pass.waits.ship.lane, pass.waits.ship.work, pass.waits.ship.loud) = (ship.lane.clone(), ship.work.clone(), ship.loud);
        let lane = build_lane(&ship);
        let claims = lane.map(|l| (ship.state(&format!("builders-{}.json", l.1)), ship.lane.builder.to_string()));
        let count = lane.map_or(1, |l| builders_of(&fs::read_to_string(ship.state("sessions.json")).unwrap_or_default(), l.0));
        Real { pass, builder: Builder::new(claims, count), ship, how }
    }

    fn folder(&self) -> String {
        self.ship.lane.folder.clone()
    }

    /// The lane's list, as the groom and the turn name it
    fn list(&self) -> &'static str {
        match self.ship.lane.env.as_str() {
            "bugs" => "Bugs",
            "refactor" => "Refactor",
            _ => "Queue",
        }
    }

    fn dev_dir(&self) -> PathBuf {
        self.ship.work.join(&self.ship.lane.dev)
    }

    fn git(&self, dir: &Path, args: &[&str]) -> Ran {
        self.ship.q.branch.run(dir, args, "")
    }

    /// What that git printed in the clone, trimmed
    fn out(&self, args: &[&str]) -> String {
        self.git(&self.ship.q.branch.repo, args).stdout.trim().to_string()
    }

    /// What a command of the queue refused, as a queue.log line
    fn refused<T, E: std::fmt::Display>(&mut self, went: Result<T, E>) {
        if let Err(why) = went {
            self.ship.say(&format!("  {why}"));
        }
    }
}

impl BuildWorld for Real {
    fn agy_on(&mut self) -> bool {
        starts::agy_on(&self.ship)
    }

    fn lane(&self) -> String {
        self.ship.lane.env.clone()
    }

    fn dev(&self) -> String {
        self.dev_dir().display().to_string()
    }

    fn on_main(&mut self, sha: &str) -> bool {
        self.git(&self.ship.q.branch.repo, &["merge-base", "--is-ancestor", sha, MAIN]).ok()
    }

    fn dev_tree(&mut self) {
        if !self.dev_dir().is_dir() {
            self.git(&self.ship.q.branch.repo, &["worktree", "add", "-q", "--detach", &self.dev(), MAIN]);
        }
    }

    fn fetch(&mut self) {
        self.ship.fetch();
    }

    fn main_head(&mut self) -> String {
        self.ship.main_head()
    }

    /// The titles of the items added since the last look (queuedir sync first)
    fn new_items(&mut self) -> Vec<String> {
        QueueBy::as_runner(|| lane::new_items(&self.ship))
    }

    /// The tests runner has no groom: its items are the tests job's
    fn groom(&mut self, added: &[String]) {
        let (scope, list) = ("queues".to_string(), self.list().to_string());
        if self.ship.lane.env != "testfix" {
            groom::main(&self.ship.q.tools, &if added.is_empty() { vec![scope] } else { [&[scope, list], added].concat() });
        }
    }

    fn turn(&mut self, item: &str) {
        let words = ["turn".to_string(), self.ship.q.pairs.root.join(self.folder()).display().to_string(), self.list().to_lowercase(), item.to_string()];
        let (_, _, errors) = QueueBy::as_runner(|| groom::run_on(&self.ship.q, &words));
        if !errors.trim().is_empty() {
            files::say(&self.ship.q.tools, errors.trim_end());
        }
    }

    fn subjects(&mut self, from: &str, to: &str) -> Vec<String> {
        self.out(&["log", "--reverse", "--format=%s", &format!("{from}..{to}")]).lines().map(String::from).collect()
    }

    fn work_at(&mut self, sha: &str) -> Vec<Pick> {
        let in_flight: Vec<String> = if sha == self.out(&["rev-parse", MAIN]) { vec![] } else { self.subjects(MAIN, sha) };
        let shipping = self.builder.ship_title();
        let mut kept = Kept::default();
        let mut free = lane::buildable(&self.ship, &mut kept);
        free.retain(|item| !in_flight.iter().any(|subject| same_title(&item.title, subject)) && !self.builder.taken(&shipping, &item.title));
        lane::ordered(&self.ship, &mut kept, &free)
    }

    fn pull(&mut self) {
        self.git(&self.ship.q.branch.repo, &["pull", "-q", "--ff-only"]);
    }

    fn prompt(&mut self) -> String {
        self.read(&self.ship.q.tools.join("runner/prompt.md").display().to_string())
    }

    fn plan_prompt(&mut self) -> String {
        starts::plan_prompt(&self.ship)
    }

    fn test_rules(&mut self, base: &str) -> String {
        tests_section(&self.git(&self.ship.q.branch.repo, &["show", &format!("{base}:WORK.md")]).stdout)
    }

    fn ship(&mut self, sha: &str, title: &str, past: bool) {
        let title = if title.is_empty() { self.ship.subject(sha) } else { title.to_string() }; // the first one has no title given: its subject
        let ship = shipbeside::start(&self.ship, &self.how, sha, &title, past);
        self.builder.ship(title, ship);
    }

    fn resumable(&mut self) -> Option<(String, String)> {
        let folder = self.folder();
        let record = Flight::resumable(&mut self.ship, &folder)?;
        Some((record.sha, record.titles.into_iter().next()?))
    }

    fn held_behind(&mut self) -> bool {
        let folder = self.folder();
        Flight::held_behind(&mut self.ship, &folder)
    }

    fn follow(&mut self, sha: &str, from: &str, title: &str) -> String {
        let folder = self.folder();
        let Some(record) = self.ship.flight(&folder).filter(|record| !record.pushed) else { return sha.to_string() };
        let kept = if self.ship.is_ancestor(&record.sha, sha) { sha.to_string() } else { self.replay(sha, &record.sha, from) };
        if !kept.is_empty() {
            Flight::follow(&mut self.ship, &folder, &kept, title);
        }
        kept
    }

    fn shipped(&mut self) -> String {
        self.builder.shipped()
    }

    fn last_shipped(&mut self) -> String {
        let state = self.ship.q.tools.join("state");
        let marks = files::object(&state.join(LaneMark::file_name(&state, &self.ship.lane.marks)));
        marks.get("shipped").and_then(|sha| sha.as_str()).unwrap_or("").trim().to_string()
    }

    fn replay(&mut self, sha: &str, onto: &str, from: &str) -> String {
        self.ship.replay_in(&self.dev_dir(), sha, onto, from, false)
    }

    fn park(&mut self, sha: &str, why: &str, title: &str) -> bool {
        QueueBy::as_runner(|| Park::run(&mut self.ship, sha, why, title))
    }

    fn retry_alone(&mut self, title: &str, why: &str) -> bool {
        QueueBy::as_runner(|| Park::retry_alone(&mut self.ship, title, why))
    }

    fn part_path(&mut self, item: &str) -> String {
        let items = self.ship.state("items");
        let _ = fs::create_dir_all(&items);
        let part = items.join(format!("{}-{}.item", self.folder(), slug_of(item)));
        part.display().to_string()
    }

    fn drop_part(&mut self, item: &str) {
        let _ = fs::remove_file(self.part_path(item));
    }

    fn set_aside(&mut self, base: &str) {
        let dev = self.dev_dir();
        self.git(&dev, &["stash", "-q", "-u"]);
        self.git(&dev, &["checkout", "-q", "--detach", base]);
    }

    fn keep(&mut self) {
        let dev = self.dev();
        let name = name_of(&dev);
        match keep_work(&self.ship.q, Path::new(&dev), name, "Left by an earlier build") {
            Some((branch, true)) => self.ship.say(&format!("kept what {name} had uncommitted: branch {branch}")),
            Some(_) => self.ship.say(&format!("could not keep what {name} had uncommitted (git -C {dev} status)")),
            None => {}
        }
    }

    fn parts(&mut self, item: &str) -> usize {
        let (q, folder) = (&self.ship.q, self.folder());
        let read = q.find(&folder, item, "queued", false).and_then(|name| q.pairs.read(&Pairs::rel_of("queued", &folder, &name)).ok());
        read.map_or(0, |item| item.content.len())
    }

    fn claim(&mut self, item: &str) -> bool {
        self.builder.claim(item)
    }

    fn vip_item(&mut self) -> Option<Pick> {
        let shipping = self.builder.ship_title();
        lane::vip_item(&self.ship, &|title| self.builder.taken(&shipping, title))
    }

    fn vip_done(&mut self, name: &str) {
        lane::vip_done(&self.ship, name);
    }

    fn sweep(&mut self, verb: &str) {
        let swept = TargetSweep::run(&self.ship.q.tools, &[verb.to_string(), self.dev()]).map_err(|why| format!("target-sweep: {why}"));
        self.refused(swept);
    }

    /// The item's tests alone (cargo nextest) in the build folder at `sha`; a folder with leftovers is not touched
    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>> {
        let dev = self.dev_dir();
        if !self.git(&dev, &["status", "--porcelain"]).stdout.trim().is_empty() || !self.git(&dev, &["checkout", "-q", "--detach", sha]).ok() {
            return None;
        }
        let log = self.ship.q.tools.join("sessions").join(format!("recheck-{}.log", crate::ship::short(sha)));
        let _ = fs::create_dir_all(self.ship.q.tools.join("sessions"));
        let passed = Cargo::alone(&dev, &log, tests);
        failing_of(tests, &fs::read_to_string(&log).unwrap_or_default(), passed)
    }

    fn drop_item(&mut self, title: &str, why: &str) {
        let words = ["drop".to_string(), self.folder(), title.to_string(), why.to_string()];
        let dropped = QueueBy::as_runner(|| queuedir::run_on(&self.ship.q, &words)); // the queue's own line says the runner did it
        self.refused(dropped);
    }

    fn bugs_queued(&mut self) -> usize {
        if self.ship.lane.env.is_empty() { ShipWorld::bugs_queued(&mut self.ship) } else { 0 }
    }

    fn mark_bugs(&mut self, n: usize) {
        let mark = self.ship.state(".queue-bugs-wait");
        let _ = if n > 0 { fs::write(mark, format!("{n}\n")) } else { fs::remove_file(mark) };
    }

    fn read(&mut self, path: &str) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn review_prompt(&mut self) -> String {
        starts::review_prompt(&self.ship)
    }

    fn review_on(&mut self, size: &str) -> String {
        starts::review_on(&self.ship, size)
    }

    fn plan_file(&mut self, slug: &str) -> String {
        starts::plan_file(&self.ship, slug)
    }

    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End {
        starts::session(&self.ship, &self.ship.q.branch.repo, task, label, size, ask)
    }

    fn ready(&mut self) -> bool {
        starts::ready(&mut self.pass)
    }

    fn over(&mut self) -> Option<u32> {
        let lane = build_lane(&self.ship)?;
        let count = builders_of(&fs::read_to_string(self.ship.state("sessions.json")).unwrap_or_default(), lane.0);
        (self.ship.lane.builder > count).then_some(count)
    }

    fn leave(&mut self) {
        self.builder.leave();
    }
}
