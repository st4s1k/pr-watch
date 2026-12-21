use super::batch::BatchItem;
use super::build::cloud::BuildCloud;
use super::build::git::Git;
use super::build::queue::BuildQueue;
use super::build::sessions::Sessions;
use super::build::ship::{BuildShip, ParkedBuilds};
use super::lanequeue::LaneQueue;
use super::pass::Pass;
use super::passworld::PassWorld;
use super::pick::Pick;
use super::plan::Ask;
use super::prompts::On;
use super::shipbeside::How;
use super::starts::LaneStart;
use super::workers::Worker;
use crate::cmds::devhome::DevHome;
use crate::cmds::lanemark::LaneMark;
use crate::cmds::targetsweep::TargetSweep;
use crate::cmds::{files, groom, queuedir};
use crate::control::worker::{LaneWorker, BUILD_LANES};
use crate::queue::joined::Joined;
use crate::queue::pairs::Pairs;
use crate::queue::partfiles::PartFiles;
use crate::queue::ran::Ran;
use crate::queue::text::slug_of;
use crate::reader::cloudcompare::Compare;
use crate::reader::doctors::LANES;
use crate::reader::hang;
use crate::reader::items::same_title;
use crate::reader::lanes::tagged;
use crate::reader::log::PastLog;
use crate::reader::parts::Parts;
use crate::reader::settings::{LaneSet, RunsWhere};
use crate::reader::Kept;
use crate::session::End;
use crate::ship::cargo::Cargo;
use crate::ship::flight::Flight;
use crate::ship::git::Git as _;
use crate::ship::lane::Lane;
use crate::ship::park::Park;
use crate::ship::queueby::QueueBy;
use crate::ship::release::ShipRelease as _;
use crate::ship::world::Real as Ship;
use crate::ship::{ShipWorld, MAIN};
use jiff::Zoned;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Real {
    pub pass: RefCell<Pass>,
    pub ship: RefCell<Ship>,
    how: How,
    worker: RefCell<Worker>,
}

pub struct PassRef<'a>(pub &'a RefCell<Pass>);

impl PassWorld for PassRef<'_> {
    fn say(&mut self, line: &str) {
        self.0.borrow_mut().say(line);
    }
    fn sleep(&mut self, seconds: u64) {
        self.0.borrow_mut().sleep(seconds);
    }
    fn came(&mut self) -> bool {
        self.0.borrow_mut().came()
    }
    fn restart_held(&mut self) -> bool {
        self.0.borrow_mut().restart_held()
    }
    fn unstop(&mut self) {
        self.0.borrow_mut().unstop();
    }
    fn gate(&mut self) -> bool {
        self.0.borrow_mut().gate()
    }
    fn week_full(&mut self) -> bool {
        self.0.borrow_mut().week_full()
    }
    fn room(&mut self) -> String {
        self.0.borrow_mut().room()
    }
    fn now(&mut self) -> Zoned {
        self.0.borrow_mut().now()
    }
    fn gate_file(&mut self) -> String {
        self.0.borrow_mut().gate_file()
    }
    fn lock(&mut self) -> String {
        self.0.borrow_mut().lock()
    }
    fn idle(&mut self) -> bool {
        self.0.borrow_mut().idle()
    }
    fn set_idle(&mut self, on: bool) {
        self.0.borrow_mut().set_idle(on);
    }
    fn pause_mark(&mut self) -> String {
        self.0.borrow_mut().pause_mark()
    }
    fn wait_now(&mut self) -> String {
        self.0.borrow_mut().wait_now()
    }
    fn waiting(&mut self, why: &str) {
        self.0.borrow_mut().waiting(why);
    }
    fn code(&mut self) -> String {
        self.0.borrow_mut().code()
    }
    fn restart_me(&mut self) {
        self.0.borrow_mut().restart_me();
    }
    fn standing_init(&mut self) {
        self.0.borrow_mut().standing_init();
    }
    fn standing_stage(&mut self, stage: crate::standing::Stage, item: &str) {
        self.0.borrow_mut().standing_stage(stage, item);
    }
    fn standing_wait(&mut self, why: Option<crate::standing::WaitWhy>, until: Option<i64>) {
        self.0.borrow_mut().standing_wait(why, until);
    }
    fn standing_stop(&mut self, stop: crate::standing::Stop) {
        self.0.borrow_mut().standing_stop(stop);
    }
}

impl Real {
    fn build_lane(
        ship: &Ship,
    ) -> Option<&'static (
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
    )> {
        LANES
            .iter()
            .find(|l| l.1 == Lane::state_of(&ship.lane.env))
            .filter(|l| BUILD_LANES.contains(&l.0))
    }

    pub fn at(tools: &Path) -> Real {
        let ship = Ship::at(tools, "");
        let how = How::own(&ship);
        Real::on(ship, how)
    }

    pub fn on(ship: Ship, how: How) -> Real {
        let mut pass = Pass::at(&ship.q.tools);
        (
            pass.waits.ship.lane,
            pass.waits.ship.work,
            pass.waits.ship.loud,
        ) = (ship.lane.clone(), ship.work.clone(), ship.loud);
        let lane = Self::build_lane(&ship);
        let claims = lane.map(|l| {
            (
                ship.state(&format!("workers-{}.json", l.1)),
                ship.lane.worker.to_string(),
            )
        });
        let count = lane.map_or(1, |l| {
            LaneWorker::workers_of(
                &fs::read_to_string(ship.state("sessions.json")).unwrap_or_default(),
                l.0,
            )
        });
        Real {
            pass: RefCell::new(pass),
            worker: RefCell::new(Worker::new(claims, count)),
            ship: RefCell::new(ship),
            how,
        }
    }

    fn folder(&self) -> String {
        self.ship.borrow().lane.folder.clone()
    }

    fn list(&self) -> &'static str {
        match self.ship.borrow().lane.env.as_str() {
            "bugs" => "Bugs",
            "refactor" => "Refactor",
            _ => "Queue",
        }
    }

    fn dev_dir(&self) -> PathBuf {
        let ship = self.ship.borrow();
        ship.work.join(&ship.lane.dev)
    }

    fn git(&self, dir: &Path, args: &[&str]) -> Ran {
        self.ship.borrow().q.branch.run(dir, args, "")
    }

    fn out(&self, args: &[&str]) -> String {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.git(&repo, args).stdout.trim().to_string()
    }

    fn refused<T, E: std::fmt::Display>(&self, went: Result<T, E>) {
        if let Err(why) = went {
            self.ship.borrow_mut().say(&format!("  {why}"));
        }
    }

    fn queue_move(&self, word: &str, title: &str, why: &str) {
        let words = [
            word.to_string(),
            self.folder(),
            title.to_string(),
            why.to_string(),
        ];
        let went = QueueBy::as_runner(|| queuedir::run_on(&self.ship.borrow().q, &words));
        self.refused(went);
    }

    fn part_files(&self, item: &str) -> PartFiles {
        PartFiles::new(&self.ship.borrow().q.tools, &self.folder(), item)
    }

    fn has_parts_left(&self, title: &str, text: &str) -> bool {
        Parts::left_by(&self.part_files(title).text(Parts::hand(text)), text)
    }

    fn may_leave(&self) -> bool {
        let dev = self.dev();
        let name = On::name_of(&dev);
        let kept = self.ship.borrow().q.branch.keep_work(
            Path::new(&dev),
            name,
            "Left by an earlier build",
        );
        match &kept {
            Ok(Some(branch)) => self.ship.borrow_mut().say(&format!(
                "kept what {name} had uncommitted: branch {branch}"
            )),
            Ok(None) => {}
            Err(why) => self.ship.borrow_mut().say(&format!(
                "could not keep what {name} had uncommitted ({why}): the folder stays where it is"
            )),
        }
        kept.is_ok()
    }
}

impl Git for Real {
    fn is_commit(&self, sha: &str) -> bool {
        ShipWorld::is_commit(&*self.ship.borrow(), sha)
    }

    fn dev(&self) -> String {
        self.dev_dir().display().to_string()
    }

    fn on_main(&self, sha: &str) -> bool {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.git(&repo, &["merge-base", "--is-ancestor", sha, MAIN])
            .ok()
    }

    fn dev_tree(&self) {
        let dev = self.dev_dir();
        if !dev.is_dir() {
            self.ship.borrow().add_detached_tree(&dev, MAIN);
        }
    }

    fn fetch(&self) {
        self.ship.borrow_mut().fetch();
    }

    fn main_head(&self) -> String {
        self.ship.borrow_mut().main_head()
    }

    fn subjects(&self, from: &str, to: &str) -> Vec<String> {
        self.out(&["log", "--reverse", "--format=%s", &format!("{from}..{to}")])
            .lines()
            .map(String::from)
            .collect()
    }

    fn pull(&self) {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.git(&repo, &["pull", "-q", "--ff-only"]);
    }

    fn replay(&self, sha: &str, onto: &str, from: &str) -> crate::ship::Replayed {
        let dev = self.dev_dir();
        self.ship
            .borrow_mut()
            .replay_in(&dev, sha, onto, from, false)
    }

    fn set_aside(&self, base: &str) {
        let dev = self.dev_dir();
        if self.may_leave() {
            self.git(&dev, &["checkout", "-q", "--detach", base]);
        }
    }

    fn keep(&self) {
        self.may_leave();
    }

    fn touched(&self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>> {
        LaneStart(&self.ship.borrow()).touched(from, to, paths)
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn write(&self, path: &str, text: &str) {
        LaneStart(&self.ship.borrow()).write(path, text);
    }
}

impl BuildCloud for Real {
    fn runs_on(&self) -> RunsWhere {
        let ship = self.ship.borrow();
        LaneSet::in_file(&ship.state("sessions.json"), &ship.lane.env)
            .runs_on
            .unwrap_or_default()
    }

    fn cloud_tries(&self, prefix: &str) -> usize {
        let repo = self.ship.borrow().q.branch.repo.clone();
        let pattern = format!("refs/heads/{prefix}-*");
        self.git(&repo, &["ls-remote", "origin", &pattern])
            .stdout
            .lines()
            .count()
    }

    fn commit_here(&self, sha: &str) -> bool {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.git(&repo, &["cat-file", "-e", &format!("{sha}^{{commit}}")])
            .ok()
    }

    fn on_origin(&self, sha: &str) -> bool {
        let repo = self.ship.borrow().q.branch.repo.clone();
        !self
            .git(&repo, &["branch", "-r", "--contains", sha])
            .stdout
            .lines()
            .all(|line| !line.trim().starts_with("origin/"))
    }

    fn local_branches(&self, sha: &str) -> Vec<String> {
        let repo = self.ship.borrow().q.branch.repo.clone();
        let args = ["branch", "--contains", sha, "--format=%(refname:short)"];
        self.git(&repo, &args)
            .stdout
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    }

    fn push_branch(&self, branch: &str) -> bool {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.git(&repo, &["push", "origin", branch]).ok()
    }

    fn cloud_prompt(&self) -> String {
        LaneStart(&self.ship.borrow()).cloud_prompt()
    }

    fn cloud_wait(&self) -> f64 {
        let ship = self.ship.borrow();
        let log = fs::read_to_string(ship.state("queue.log")).unwrap_or_default();
        let all: Vec<String> = log.lines().map(String::from).collect();
        let mine = tagged(&all, &ship.lane.tag);
        hang::stuck_after(hang::usuals(&mine, &all).build)
    }

    fn cloud_compare(&self) -> Option<String> {
        if self.runs_on() != RunsWhere::Cloud {
            return None;
        }
        let ship = self.ship.borrow();
        let state = ship.state("");
        let log = PastLog::of_state(&state);
        Compare::line(&log, &ship.lane.tag)
    }
}

impl BuildQueue for Real {
    fn lane(&self) -> String {
        self.ship.borrow().lane.env.clone()
    }

    fn new_items(&self) -> Vec<String> {
        QueueBy::as_runner(|| LaneQueue(&self.ship.borrow()).new_items())
    }

    fn groom(&self, added: &[String]) {
        let (scope, list) = ("queues".to_string(), self.list().to_string());
        let ship = self.ship.borrow();
        if ship.lane.env != "testfix" {
            groom::main(
                &ship.q.tools,
                &if added.is_empty() {
                    vec![scope]
                } else {
                    [&[scope, list], added].concat()
                },
            );
        }
    }

    fn turn(&self, item: &str) {
        let ship = self.ship.borrow();
        Joined::drop(&DevHome::of(&ship.q.tools).join("state"), item);
        let words = [
            "turn".to_string(),
            ship.q.pairs.root.join(self.folder()).display().to_string(),
            self.list().to_lowercase(),
            item.to_string(),
        ];
        let errors = QueueBy::as_runner(|| groom::run_on(&ship.q, &words)).err;
        if !errors.trim().is_empty() {
            files::say(&ship.q.tools, errors.trim_end());
        }
    }

    fn work_at(&self, sha: &str) -> Vec<Pick> {
        let in_flight: Vec<String> = if sha == self.out(&["rev-parse", MAIN]) {
            vec![]
        } else {
            self.subjects(MAIN, sha)
        };
        let shipping = self.worker.borrow_mut().ship_title();
        let mut kept = Kept::default();
        let ship = self.ship.borrow();
        let mut free = LaneQueue(&ship).buildable(&mut kept);
        let ships = |title: &str| {
            in_flight.iter().any(|subject| same_title(title, subject))
                || (!shipping.is_empty() && same_title(&shipping, title))
        };
        free.retain(|item| {
            if self.worker.borrow().taken_by_other(&item.title) {
                return false;
            }
            !ships(&item.title)
                || self.has_parts_left(&item.title, &LaneQueue(&ship).pick_of(item).text)
        });
        LaneQueue(&ship).ordered(&mut kept, &free)
    }

    fn item_text(&self, title: &str) -> String {
        self.ship.borrow_mut().item_text(title).unwrap_or_default()
    }

    fn first_item(&self, sha: &str) -> String {
        let folder = self.folder();
        let ship = self.ship.borrow_mut();
        let record = ship.flight(&folder).filter(|record| record.sha == sha);
        record
            .and_then(|record| record.titles.into_iter().next())
            .unwrap_or_default()
    }

    fn part_path(&self, item: &str, n: u32) -> String {
        let _ = fs::create_dir_all(self.ship.borrow().state("items"));
        self.part_files(item).path(n).display().to_string()
    }

    fn drop_part(&self, item: &str, n: u32) {
        self.part_files(item).drop(n);
    }

    fn parts(&self, item: &str) -> usize {
        let ship = self.ship.borrow();
        let (q, folder) = (&ship.q, self.folder());
        let read = q
            .find(&folder, item, "queued", false)
            .and_then(|name| q.pairs.read(&Pairs::rel_of("queued", &folder, &name)).ok());
        read.and_then(|item| crate::reader::parts::total_of_item(&q.pairs.md(&item)))
            .and_then(|t| usize::try_from(t).ok())
            .unwrap_or(0)
    }

    fn claim(&self, item: &str) -> bool {
        self.worker.borrow_mut().claim(item)
    }

    fn first_lifted(&self) -> Option<Pick> {
        let shipping = self.worker.borrow_mut().ship_title();
        let ship = self.ship.borrow();
        LaneQueue(&ship).first_lifted(&|pick| {
            self.worker.borrow().taken_by_other(&pick.title)
                || (!shipping.is_empty()
                    && same_title(&shipping, &pick.title)
                    && !self.has_parts_left(&pick.title, &pick.text))
        })
    }

    fn picture_ready(&self, pick: &Pick) -> bool {
        LaneQueue(&self.ship.borrow()).picture_ready(pick)
    }

    fn drop_item(&self, title: &str, why: &str) {
        self.queue_move("drop", title, why);
    }

    fn later_item(&self, title: &str, why: &str) {
        self.queue_move("later", title, why);
    }
}

impl BuildShip for Real {
    fn test_rules(&self, base: &str) -> String {
        let repo = self.ship.borrow().q.branch.repo.clone();
        On::tests_rules(&mut |file| {
            Some(self.git(&repo, &["show", &format!("{base}:{file}")]))
                .filter(Ran::ok)
                .map(|shown| shown.stdout)
        })
    }

    fn ship(&self, sha: &str, title: &str, past: bool) {
        let title = if title.is_empty() {
            self.ship.borrow_mut().subject(sha)
        } else {
            title.to_string()
        };
        let ship = self.how.start(&self.ship.borrow(), sha, &title, past);
        self.worker.borrow_mut().ship(title, ship);
    }

    fn resumable(&self) -> Option<(String, String)> {
        let folder = self.folder();
        let ship = self.ship.borrow();
        let record = Flight::resumable(&*ship, &*ship, &*ship, &folder)?;
        Some((record.sha, record.titles.into_iter().next()?))
    }

    fn held_behind(&self) -> bool {
        let folder = self.folder();
        Flight::held_behind(&*self.ship.borrow(), &folder)
    }

    fn follow(&self, sha: &str, from: &str, title: &str) -> String {
        let folder = self.folder();
        let record = self
            .ship
            .borrow()
            .flight(&folder)
            .filter(|record| !record.pushed);
        let Some(record) = record else {
            return sha.to_string();
        };
        let is_ancestor = self.ship.borrow().is_ancestor(&record.sha, sha);
        let kept = if is_ancestor {
            sha.to_string()
        } else {
            self.replay(sha, &record.sha, from).sha()
        };
        if !kept.is_empty() {
            let ship = self.ship.borrow();
            Flight::follow(&*ship, &*ship, &*ship, &folder, &kept, title);
        }
        kept
    }

    fn shipped(&self) -> String {
        self.worker.borrow_mut().shipped()
    }

    fn last_shipped(&self) -> String {
        let ship = self.ship.borrow();
        let state = DevHome::of(&ship.q.tools).join("state");
        let marks = files::object(&state.join(LaneMark::file_name(&state, &ship.lane.marks)));
        marks
            .get("shipped")
            .and_then(|sha| sha.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    }

    fn park(&self, sha: &str, why: &str, title: &str) -> bool {
        let ship = self.ship.borrow();
        QueueBy::as_runner(|| Park::run(&*ship, &*ship, &*ship, sha, why, title))
    }

    fn retry_alone(&self, title: &str, why: &str) -> bool {
        let ship = self.ship.borrow();
        QueueBy::as_runner(|| Park::retry_alone(&ship, title, why))
    }

    fn sweep(&self, verb: &str) {
        let tools = self.ship.borrow().q.tools.clone();
        let swept = TargetSweep::run(&tools, &[verb.to_string(), self.dev()])
            .map_err(|why| format!("target-sweep: {why}"));
        self.refused(swept);
    }

    fn recheck(&self, sha: &str, tests: &[String]) -> Option<Vec<String>> {
        let dev = self.dev_dir();
        if !self
            .git(&dev, &["status", "--porcelain"])
            .stdout
            .trim()
            .is_empty()
            || !self.git(&dev, &["checkout", "-q", "--detach", sha]).ok()
        {
            return None;
        }
        let tools = self.ship.borrow().q.tools.clone();
        let log = DevHome::of(&tools)
            .join("sessions")
            .join(format!("recheck-{}.log", crate::ship::short(sha)));
        let _ = fs::create_dir_all(DevHome::of(&tools).join("sessions"));
        let _slot = self.ship.borrow().take_slot(
            &Cargo::slots_in(&Cargo::home())[0],
            "recheck of the item's tests",
            "runs the recheck",
            Some(&log),
        );
        let passed = Cargo::alone(&dev, &log, tests);
        BatchItem::failing_of(tests, &fs::read_to_string(&log).unwrap_or_default(), passed)
    }

    fn bugs_queued(&self) -> usize {
        let ship = self.ship.borrow();
        if ship.lane.env.is_empty() {
            ShipWorld::bugs_queued(&*ship)
        } else {
            0
        }
    }

    fn mark_bugs(&self, n: usize) {
        let mark = self.ship.borrow().state(".queue-bugs-wait");
        let _ = if n > 0 {
            files::put_unique(&mark, &format!("{n}\n")).is_ok()
        } else {
            fs::remove_file(mark).is_ok()
        };
    }
}

impl ParkedBuilds for Real {
    fn parked_build(&self, title: &str) -> Option<String> {
        self.ship.borrow().parked_build(title)
    }

    fn drop_parked(&self, title: &str) {
        let kept = self.out(&[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/parked/{}", slug_of(title)),
        ]);
        if !kept.is_empty() {
            self.out(&["update-ref", "-d", &format!("refs/parked-from/{kept}")]);
        }
        self.ship.borrow().drop_parked_ref(title);
    }

    fn keep_build(&self, title: &str, sha: &str, from: &str) {
        self.ship.borrow().keep_parked_ref(title, sha);
        if !from.is_empty() {
            self.out(&["update-ref", &format!("refs/parked-from/{sha}"), from]);
        }
    }

    fn parked_from(&self, sha: &str) -> String {
        self.out(&[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/parked-from/{sha}^{{commit}}"),
        ])
    }
}

impl Sessions for Real {
    fn off_subscription(&self) -> bool {
        LaneStart(&self.ship.borrow()).off_subscription()
    }

    fn off_subscription_for(&self, size: &str) -> bool {
        LaneStart(&self.ship.borrow()).off_subscription_for(size)
    }

    fn prompt(&self) -> String {
        let path = self
            .ship
            .borrow()
            .q
            .tools
            .join("runner/prompt.md")
            .display()
            .to_string();
        self.read(&path)
    }

    fn plan_prompt(&self) -> String {
        LaneStart(&self.ship.borrow()).plan_prompt()
    }

    fn review_prompt(&self) -> String {
        LaneStart(&self.ship.borrow()).review_prompt()
    }

    fn review_on(&self, size: &str) -> String {
        LaneStart(&self.ship.borrow()).review_on(size)
    }

    fn plan_file(&self, slug: &str) -> String {
        LaneStart(&self.ship.borrow()).plan_file(slug)
    }

    fn plan_path(&self, slug: &str) -> String {
        LaneStart(&self.ship.borrow()).plan_path(slug)
    }

    fn session(&self, task: &str, label: &str, size: &str, item: &str, ask: &Ask) -> End {
        let ship = self.ship.borrow();
        LaneStart(&ship).session(&ship.q.branch.repo, task, label, size, item, ask)
    }

    fn ready(&self) -> bool {
        self.pass.borrow_mut().ready()
    }

    fn over(&self) -> Option<u32> {
        let ship = self.ship.borrow();
        let lane = Self::build_lane(&ship)?;
        let count = LaneWorker::workers_of(
            &fs::read_to_string(ship.state("sessions.json")).unwrap_or_default(),
            lane.0,
        );
        (ship.lane.worker > count).then_some(count)
    }

    fn leave(&self) {
        self.worker.borrow_mut().leave();
    }
}
