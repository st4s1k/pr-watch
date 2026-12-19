use super::handholds::HandHolds;
use super::lanequeue::LaneQueue;
use super::pick::Pick;
use super::plan::{Ask, PlanBuild, Plans};
use super::planfit::PlanFit;
use super::prompts::On;
use super::starts::LaneStart;
use crate::cmds::devhome::DevHome;
use crate::cmds::files;
use crate::queue::joined::Joined;
use crate::queue::text::slug_of;
use crate::queue::Queue;
use crate::reader::doctors::LANES;
use crate::reader::items::{self, Item};
use crate::reader::Kept;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::{End, Opts};
use crate::ship::lane::Lane;
use crate::ship::world::Real as Ship;
use crate::warmseed::{RealSeed, SeedWorld, WarmSeed};
use std::fs;
use std::path::{Path, PathBuf};

const USAGE: &str = "plan: usage: prw-dev run plan <id> <folder> [--wrong \"<why>\"]";
const FOLDERS: [&str; 5] = ["app", "bugs", "tests", "tools", "refactor"];

pub trait HandWorld {
    fn say(&mut self, line: &str);
    fn session(&mut self, task: &str, label: &str, opts: Opts) -> End;
    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>>;
    fn seed(&mut self) {}
}

struct RealHand<'a> {
    ship: &'a Ship,
    folder: &'a Path,
}

impl HandWorld for RealHand<'_> {
    fn say(&mut self, line: &str) {
        let tag = &self.ship.lane.tag;
        files::say(&self.ship.q.tools, &format!("{tag}hand: {}", line.trim()));
    }

    fn session(&mut self, task: &str, label: &str, opts: Opts) -> End {
        let flags = Flags {
            lane: Some(self.ship.lane.env.clone()),
            pauses: Some(String::new()),
            ..Flags::default()
        };
        SessionCmd::start_as(&self.ship.q.tools, self.folder, task, label, opts, flags)
    }

    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>> {
        LaneStart(self.ship).touched(from, to, paths)
    }

    fn seed(&mut self) {
        let say = |line: &str| files::say(&self.ship.q.tools, line);
        HandItem::seed_folder(&self.ship.q.tools, self.folder, &RealSeed::with_say(&say));
    }
}

pub struct HandItem<'a> {
    ship: &'a Ship,
    folder: &'a str,
    pick: Pick,
    w: &'a mut dyn HandWorld,
    said: String,
}

impl Plans for HandItem<'_> {
    fn say(&mut self, line: &str) {
        self.w.say(line);
    }

    fn read(&mut self, path: &str) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn write(&mut self, path: &str, text: &str) {
        LaneStart(self.ship).write(path, text);
    }

    fn plan_file(&mut self) -> String {
        LaneStart(self.ship).plan_path(&slug_of(&self.pick.title))
    }

    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End {
        let opts = Opts {
            size: size.to_string(),
            plans: ask.plans.clone(),
            before: ask.before.clone(),
            ends: self.ship.lane.folder.clone(),
            item: self.pick.title.clone(),
            ..Opts::default()
        };
        let end = self.w.session(task, label, opts);
        self.said.clone_from(&end.result);
        end
    }

    fn size(&self) -> String {
        self.pick.size.clone()
    }

    fn plan_task(&mut self, file: &str, wrong: &str) -> String {
        let base = self.base();
        let task = On {
            base: &base,
            dev: self.folder,
            lane: &self.ship.lane.env,
        }
        .plan_prompt(
            &LaneStart(self.ship).plan_prompt(),
            file,
            wrong,
            &self.pick.spec(),
        );
        format!(
            "{task}\n\nRUNNER NOTE, overrides the checkout above: you plan for a build by hand. Read in {}, the folder you run in; check out nothing there, edit and commit nothing there.",
            self.folder
        )
    }

    fn stage(&mut self, _note: &str) {}

    fn pick(&self) -> Pick {
        self.pick.clone()
    }

    fn base(&mut self) -> String {
        let branch = &self.ship.q.branch;
        let ran = branch.run(Path::new(self.folder), &["rev-parse", "HEAD"], "");
        ran.stdout.trim().to_string()
    }

    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>> {
        self.w.touched(from, to, paths)
    }
}

impl HandItem<'_> {
    pub fn seed_folder(tools: &Path, folder: &Path, w: &dyn SeedWorld) {
        let folder_name = folder
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        for inside in ["", "dev/board-window"] {
            if !inside.is_empty() && !folder.join(inside).join("Cargo.toml").is_file() {
                continue;
            }
            let rel = if inside.is_empty() {
                PathBuf::from("target")
            } else {
                Path::new(inside).join("target")
            };
            let target = folder.join(&rel);
            let candidates = WarmSeed::hand_candidates(folder, tools, &rel);
            WarmSeed::seed(
                w,
                &target,
                &WarmSeed::label_of(folder_name, &rel),
                &candidates,
            );
        }
    }

    pub fn answer(&mut self, wrong: &str) -> (i32, String) {
        let q = &self.ship.q;
        let state = DevHome::of(&q.tools).join("state");
        let id = self.pick.name.trim_end_matches(".json").to_string();
        if !HandHolds::put(&state, &id, self.folder) {
            return (1, self.failed("its hold could not be written"));
        }
        let lane = &self.ship.lane.folder;
        let (code, told) = if q.is_building(lane, &self.pick.title) {
            (1, self.failed("a runner is building it now"))
        } else if q.is_held(lane, &self.pick.title) {
            (
                1,
                self.failed(&format!("the {lane} lane is shipping it now")),
            )
        } else {
            Joined::drop(&state, &self.pick.title);
            self.w.seed();
            self.planned(wrong)
        };
        if code != 0 {
            HandHolds::drop(&state, &id);
        }
        (code, told)
    }

    fn planned(&mut self, wrong: &str) -> (i32, String) {
        let lane = format!("lane {} {}", self.ship.lane.folder, self.ship.lane.env);
        let multi_part = PlanFit::of(&self.pick).total > 1;
        if !PlanBuild::planned(&self.pick.size, multi_part) {
            return (
                0,
                format!(
                    "READY none · an {} item builds without a plan\n{lane}",
                    self.pick.size
                ),
            );
        }
        match PlanBuild::plan_once(self, wrong) {
            Ok(plan) if !plan.is_empty() => {
                let file = self.plan_file();
                (0, format!("READY {file}\n{lane}\n\n{plan}"))
            }
            Ok(_)
                if ["WAITING", "FAILED"]
                    .iter()
                    .any(|w| self.said.starts_with(w)) =>
            {
                (1, self.said.clone())
            }
            Ok(_) => (1, self.failed("no plan came")),
            Err(end) if end.result.is_empty() => (1, self.failed("cut off")),
            Err(end) => (1, self.failed(&end.result)),
        }
    }

    fn failed(&self, why: &str) -> String {
        format!("FAILED {} · {why}", self.pick.title)
    }
}

fn queued(root: &Path, id: &str) -> Option<(&'static str, Item)> {
    let mut kept = Kept::default();
    FOLDERS.iter().find_map(|folder| {
        let rows = items::folder(&mut kept, root, folder).rows;
        let item = rows.into_iter().find(|(item, ..)| item.id == id)?.0;
        Some((*folder, item))
    })
}

fn parsed(args: &[String]) -> Option<(&str, &str, &str)> {
    match args {
        [id, folder] => Some((id, folder, "")),
        [id, folder, flag, why] if flag == "--wrong" => Some((id, folder, why)),
        _ => None,
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let Some((id, folder, wrong)) = parsed(args) else {
        eprintln!("{USAGE}");
        return 2;
    };
    let Ok(folder) = fs::canonicalize(folder) else {
        eprintln!("plan: no folder {folder}");
        return 2;
    };
    let q = Queue::at(tools);
    let found = queued(&q.pairs.root, id).and_then(|(lane, item)| {
        let env = LANES.iter().find(|l| l.0 == lane)?.1;
        Some((lane, env, item))
    });
    let Some((lane, env, item)) = found else {
        println!("FAILED {id} · not queued");
        return 1;
    };
    let ship = Ship::on(q, Lane::of(env, "1", "", lane));
    let pick = LaneQueue(&ship).pick_of(&item);
    let mut world = RealHand {
        ship: &ship,
        folder: &folder,
    };
    let (code, told) = HandItem {
        ship: &ship,
        folder: &folder.display().to_string(),
        pick,
        w: &mut world,
        said: String::new(),
    }
    .answer(wrong);
    println!("{told}");
    code
}

#[cfg(test)]
#[path = "tests/handplan.rs"]
mod tests;
