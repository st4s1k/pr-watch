use super::batch::BatchItem;
use super::build::BuildWorld;
use super::lanequeue::LaneQueue;
use super::pass::{HasPass, Pass};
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
use crate::reader::cloudcompare::Compare;
use crate::reader::doctors::LANES;
use crate::reader::hang;
use crate::reader::items::same_title;
use crate::reader::lanes::tagged;
use crate::reader::log::PastLog;
use crate::reader::parts::Parts;
use crate::reader::series;
use crate::reader::settings::{LaneSet, RunsWhere};
use crate::reader::Kept;
use crate::session::End;
use crate::ship::cargo::Cargo;
use crate::ship::flight::Flight;
use crate::ship::lane::Lane;
use crate::ship::park::Park;
use crate::ship::queueby::QueueBy;
use crate::ship::world::Real as Ship;
use crate::ship::{ShipWorld, World as _, MAIN};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Real {
    pass: Pass,
    pub ship: Ship,
    how: How,
    worker: Worker,
}

impl HasPass for Real {
    fn pass(&mut self) -> &mut Pass {
        &mut self.pass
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
            pass,
            worker: Worker::new(claims, count),
            ship,
            how,
        }
    }

    fn folder(&self) -> String {
        self.ship.lane.folder.clone()
    }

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

    fn out(&self, args: &[&str]) -> String {
        self.git(&self.ship.q.branch.repo, args)
            .stdout
            .trim()
            .to_string()
    }

    fn refused<T, E: std::fmt::Display>(&mut self, went: Result<T, E>) {
        if let Err(why) = went {
            self.ship.say(&format!("  {why}"));
        }
    }

    fn part_files(&self, item: &str) -> PartFiles {
        PartFiles::new(&self.ship.q.tools, &self.folder(), item)
    }

    fn has_parts_left(&self, title: &str, text: &str) -> bool {
        Parts::left_by(&self.part_files(title).text(Parts::hand(text)), text)
    }
}

impl BuildWorld for Real {
    fn is_commit(&mut self, sha: &str) -> bool {
        ShipWorld::is_commit(&mut self.ship, sha)
    }

    fn off_subscription(&mut self) -> bool {
        LaneStart(&self.ship).off_subscription()
    }

    fn lane(&self) -> String {
        self.ship.lane.env.clone()
    }

    fn dev(&self) -> String {
        self.dev_dir().display().to_string()
    }

    fn on_main(&mut self, sha: &str) -> bool {
        self.git(
            &self.ship.q.branch.repo,
            &["merge-base", "--is-ancestor", sha, MAIN],
        )
        .ok()
    }

    fn dev_tree(&mut self) {
        if !self.dev_dir().is_dir() {
            self.git(
                &self.ship.q.branch.repo,
                &["worktree", "add", "-q", "--detach", &self.dev(), MAIN],
            );
        }
    }

    fn fetch(&mut self) {
        self.ship.fetch();
    }

    fn main_head(&mut self) -> String {
        self.ship.main_head()
    }

    fn new_items(&mut self) -> Vec<String> {
        QueueBy::as_runner(|| LaneQueue(&self.ship).new_items())
    }

    fn groom(&mut self, added: &[String]) {
        let (scope, list) = ("queues".to_string(), self.list().to_string());
        if self.ship.lane.env != "testfix" {
            groom::main(
                &self.ship.q.tools,
                &if added.is_empty() {
                    vec![scope]
                } else {
                    [&[scope, list], added].concat()
                },
            );
        }
    }

    fn turn(&mut self, item: &str) {
        Joined::drop(&DevHome::of(&self.ship.q.tools).join("state"), item);
        let words = [
            "turn".to_string(),
            self.ship
                .q
                .pairs
                .root
                .join(self.folder())
                .display()
                .to_string(),
            self.list().to_lowercase(),
            item.to_string(),
        ];
        let errors = QueueBy::as_runner(|| groom::run_on(&self.ship.q, &words)).err;
        if !errors.trim().is_empty() {
            files::say(&self.ship.q.tools, errors.trim_end());
        }
    }

    fn subjects(&mut self, from: &str, to: &str) -> Vec<String> {
        self.out(&["log", "--reverse", "--format=%s", &format!("{from}..{to}")])
            .lines()
            .map(String::from)
            .collect()
    }

    fn work_at(&mut self, sha: &str) -> Vec<Pick> {
        let in_flight: Vec<String> = if sha == self.out(&["rev-parse", MAIN]) {
            vec![]
        } else {
            self.subjects(MAIN, sha)
        };
        let shipping = self.worker.ship_title();
        let mut kept = Kept::default();
        let mut free = LaneQueue(&self.ship).buildable(&mut kept);
        let ships = |title: &str| {
            in_flight.iter().any(|subject| same_title(title, subject))
                || (!shipping.is_empty() && same_title(&shipping, title))
        };
        free.retain(|item| {
            if self.worker.taken_by_other(&item.title) {
                return false;
            }
            !ships(&item.title)
                || self.has_parts_left(&item.title, &LaneQueue(&self.ship).pick_of(item).text)
        });
        LaneQueue(&self.ship).ordered(&mut kept, &free)
    }

    fn pull(&mut self) {
        self.git(&self.ship.q.branch.repo, &["pull", "-q", "--ff-only"]);
    }

    fn prompt(&mut self) -> String {
        self.read(
            &self
                .ship
                .q
                .tools
                .join("runner/prompt.md")
                .display()
                .to_string(),
        )
    }

    fn plan_prompt(&mut self) -> String {
        LaneStart(&self.ship).plan_prompt()
    }

    fn test_rules(&mut self, base: &str) -> String {
        let repo = self.ship.q.branch.repo.clone();
        On::tests_rules(&mut |file| {
            Some(self.git(&repo, &["show", &format!("{base}:{file}")]))
                .filter(Ran::ok)
                .map(|shown| shown.stdout)
        })
    }

    fn ship(&mut self, sha: &str, title: &str, past: bool) {
        let title = if title.is_empty() {
            self.ship.subject(sha)
        } else {
            title.to_string()
        };
        let ship = self.how.start(&self.ship, sha, &title, past);
        self.worker.ship(title, ship);
    }

    fn resumable(&mut self) -> Option<(String, String)> {
        let folder = self.folder();
        let record = Flight::resumable(&mut self.ship, &folder)?;
        Some((record.sha, record.titles.into_iter().next()?))
    }

    fn item_text(&mut self, title: &str) -> String {
        self.ship.item_text(title).unwrap_or_default()
    }

    fn first_item(&mut self, sha: &str) -> String {
        let folder = self.folder();
        let record = self.ship.flight(&folder).filter(|record| record.sha == sha);
        record
            .and_then(|record| record.titles.into_iter().next())
            .unwrap_or_default()
    }

    fn held_behind(&mut self) -> bool {
        let folder = self.folder();
        Flight::held_behind(&mut self.ship, &folder)
    }

    fn follow(&mut self, sha: &str, from: &str, title: &str) -> String {
        let folder = self.folder();
        let Some(record) = self.ship.flight(&folder).filter(|record| !record.pushed) else {
            return sha.to_string();
        };
        let kept = if self.ship.is_ancestor(&record.sha, sha) {
            sha.to_string()
        } else {
            self.replay(sha, &record.sha, from)
        };
        if !kept.is_empty() {
            Flight::follow(&mut self.ship, &folder, &kept, title);
        }
        kept
    }

    fn shipped(&mut self) -> String {
        self.worker.shipped()
    }

    fn last_shipped(&mut self) -> String {
        let state = DevHome::of(&self.ship.q.tools).join("state");
        let marks = files::object(&state.join(LaneMark::file_name(&state, &self.ship.lane.marks)));
        marks
            .get("shipped")
            .and_then(|sha| sha.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    }

    fn replay(&mut self, sha: &str, onto: &str, from: &str) -> String {
        self.ship
            .replay_in(&self.dev_dir(), sha, onto, from, false)
            .sha()
    }

    fn park(&mut self, sha: &str, why: &str, title: &str) -> bool {
        QueueBy::as_runner(|| Park::run(&mut self.ship, sha, why, title))
    }

    fn retry_alone(&mut self, title: &str, why: &str) -> bool {
        QueueBy::as_runner(|| Park::retry_alone(&mut self.ship, title, why))
    }

    fn part_path(&mut self, item: &str, n: u32) -> String {
        let _ = fs::create_dir_all(self.ship.state("items"));
        self.part_files(item).path(n).display().to_string()
    }

    fn drop_part(&mut self, item: &str, n: u32) {
        self.part_files(item).drop(n);
    }

    fn set_aside(&mut self, base: &str) {
        let dev = self.dev_dir();
        self.git(&dev, &["stash", "-q", "-u"]);
        self.git(&dev, &["checkout", "-q", "--detach", base]);
    }

    fn keep(&mut self) {
        let dev = self.dev();
        let name = On::name_of(&dev);
        match self
            .ship
            .q
            .branch
            .keep_work(Path::new(&dev), name, "Left by an earlier build")
        {
            Some((branch, true)) => self.ship.say(&format!(
                "kept what {name} had uncommitted: branch {branch}"
            )),
            Some(_) => self.ship.say(&format!(
                "could not keep what {name} had uncommitted (git -C {dev} status)"
            )),
            None => {}
        }
    }

    fn parts(&mut self, item: &str) -> usize {
        let (q, folder) = (&self.ship.q, self.folder());
        let read = q
            .find(&folder, item, "queued", false)
            .and_then(|name| q.pairs.read(&Pairs::rel_of("queued", &folder, &name)).ok());
        read.map_or(0, |item| item.content.len())
    }

    fn claim(&mut self, item: &str) -> bool {
        self.worker.claim(item)
    }

    fn first_lifted(&mut self) -> Option<Pick> {
        let shipping = self.worker.ship_title();
        LaneQueue(&self.ship).first_lifted(&|pick| {
            self.worker.taken_by_other(&pick.title)
                || (!shipping.is_empty()
                    && same_title(&shipping, &pick.title)
                    && !self.has_parts_left(&pick.title, &pick.text))
        })
    }

    fn picture_ready(&mut self, pick: &Pick) -> bool {
        LaneQueue(&self.ship).picture_ready(pick)
    }

    fn sweep(&mut self, verb: &str) {
        let swept = TargetSweep::run(&self.ship.q.tools, &[verb.to_string(), self.dev()])
            .map_err(|why| format!("target-sweep: {why}"));
        self.refused(swept);
    }

    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>> {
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
        let log = DevHome::of(&self.ship.q.tools)
            .join("sessions")
            .join(format!("recheck-{}.log", crate::ship::short(sha)));
        let _ = fs::create_dir_all(DevHome::of(&self.ship.q.tools).join("sessions"));
        let _slot = self.ship.take_slot(
            &Cargo::slots_in(&Cargo::home())[0],
            "recheck of the item's tests",
            "runs the recheck",
            Some(&log),
        );
        let passed = Cargo::alone(&dev, &log, tests);
        BatchItem::failing_of(tests, &fs::read_to_string(&log).unwrap_or_default(), passed)
    }

    fn drop_item(&mut self, title: &str, why: &str) {
        let words = [
            "drop".to_string(),
            self.folder(),
            title.to_string(),
            why.to_string(),
        ];
        let dropped = QueueBy::as_runner(|| queuedir::run_on(&self.ship.q, &words));
        self.refused(dropped);
    }

    fn later_item(&mut self, title: &str, why: &str) {
        let words = [
            "later".to_string(),
            self.folder(),
            title.to_string(),
            why.to_string(),
        ];
        let moved = QueueBy::as_runner(|| queuedir::run_on(&self.ship.q, &words));
        self.refused(moved);
    }

    fn bugs_queued(&mut self) -> usize {
        if self.ship.lane.env.is_empty() {
            ShipWorld::bugs_queued(&mut self.ship)
        } else {
            0
        }
    }

    fn mark_bugs(&mut self, n: usize) {
        let mark = self.ship.state(".queue-bugs-wait");
        let _ = if n > 0 {
            fs::write(mark, format!("{n}\n"))
        } else {
            fs::remove_file(mark)
        };
    }

    fn read(&mut self, path: &str) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn review_prompt(&mut self) -> String {
        LaneStart(&self.ship).review_prompt()
    }

    fn review_on(&mut self, size: &str) -> String {
        LaneStart(&self.ship).review_on(size)
    }

    fn runs_on(&mut self) -> RunsWhere {
        LaneSet::in_file(&self.ship.state("sessions.json"), &self.ship.lane.env)
            .runs_on
            .unwrap_or_default()
    }

    fn cloud_tries(&mut self, prefix: &str) -> usize {
        let repo = self.ship.q.branch.repo.clone();
        let pattern = format!("refs/heads/{prefix}-*");
        self.git(&repo, &["ls-remote", "origin", &pattern])
            .stdout
            .lines()
            .count()
    }

    fn commit_here(&mut self, sha: &str) -> bool {
        let repo = self.ship.q.branch.repo.clone();
        self.git(&repo, &["cat-file", "-e", &format!("{sha}^{{commit}}")])
            .ok()
    }

    fn on_origin(&mut self, sha: &str) -> bool {
        let repo = self.ship.q.branch.repo.clone();
        !self
            .git(&repo, &["branch", "-r", "--contains", sha])
            .stdout
            .lines()
            .all(|line| !line.trim().starts_with("origin/"))
    }

    fn local_branches(&mut self, sha: &str) -> Vec<String> {
        let repo = self.ship.q.branch.repo.clone();
        let args = ["branch", "--contains", sha, "--format=%(refname:short)"];
        self.git(&repo, &args)
            .stdout
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect()
    }

    fn push_branch(&mut self, branch: &str) -> bool {
        let repo = self.ship.q.branch.repo.clone();
        self.git(&repo, &["push", "origin", branch]).ok()
    }

    fn cloud_prompt(&mut self) -> String {
        LaneStart(&self.ship).cloud_prompt()
    }

    fn cloud_compare(&mut self) -> Option<String> {
        if self.runs_on() != RunsWhere::Cloud {
            return None;
        }
        let state = self.ship.state("");
        let today = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
        let log = PastLog {
            path: &state.join("queue.log"),
        }
        .lines(&mut Kept::default(), &today);
        let week = fs::read_to_string(state.join(".progress-series"))
            .ok()
            .and_then(|text| series::parse(&text).ok());
        Compare::line(&log, &self.ship.lane.tag, week.as_ref())
    }

    fn cloud_wait(&mut self) -> f64 {
        let log = fs::read_to_string(self.ship.state("queue.log")).unwrap_or_default();
        let all: Vec<String> = log.lines().map(String::from).collect();
        let mine = tagged(&all, &self.ship.lane.tag);
        hang::stuck_after(hang::usuals(&mine, &all).build)
    }

    fn plan_file(&mut self, slug: &str) -> String {
        LaneStart(&self.ship).plan_file(slug)
    }

    fn plan_path(&mut self, slug: &str) -> String {
        LaneStart(&self.ship).plan_path(slug)
    }

    fn write(&mut self, path: &str, text: &str) {
        LaneStart(&self.ship).write(path, text);
    }

    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>> {
        LaneStart(&self.ship).touched(from, to, paths)
    }

    fn session(&mut self, task: &str, label: &str, size: &str, item: &str, ask: &Ask) -> End {
        LaneStart(&self.ship).session(&self.ship.q.branch.repo, task, label, size, item, ask)
    }

    fn ready(&mut self) -> bool {
        self.pass.ready()
    }

    fn over(&mut self) -> Option<u32> {
        let lane = Self::build_lane(&self.ship)?;
        let count = LaneWorker::workers_of(
            &fs::read_to_string(self.ship.state("sessions.json")).unwrap_or_default(),
            lane.0,
        );
        (self.ship.lane.worker > count).then_some(count)
    }

    fn leave(&mut self) {
        self.worker.leave();
    }
}
