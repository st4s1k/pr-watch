use super::partsubject::PartSubject;
use crate::cmds::{queuedir, toolsflight};
use crate::control::worker::standing_tools;
use crate::queue::branch::Branch;
use crate::queue::pairs::Pairs;
use crate::queue::partfiles::PartFiles;
use crate::queue::ran::Ran;
use crate::queue::text::free_name;
use crate::reader::parts::Parts;
use crate::ship::clash::Clash;
use crate::ship::git::Git as _;
use crate::ship::lane::tree_of;
use crate::ship::liveclone::LiveClone;
use crate::ship::park::Park;
use crate::ship::queueby::QueueBy;
use crate::ship::release::ShipRelease as _;
use crate::ship::short;
use crate::ship::taken::Taken;
use crate::ship::world::Real as Ship;
use crate::ship::{ShipQueue as _, MAIN};
use crate::Error;
use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const NAME: &str = "tools";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unfinished {
    Stopped,
    CutOff,
    WrongPlan,
}

impl Unfinished {
    pub fn wrote(self) -> &'static str {
        match self {
            Unfinished::Stopped => "what the build wrote before it was stopped",
            Unfinished::CutOff => "what the build wrote before it was cut off",
            Unfinished::WrongPlan => "what the first try of a wrong plan wrote",
        }
    }
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("could not keep what the session left uncommitted ({why}): its folder stays: {folder}")]
pub struct Unkept {
    pub why: String,
    pub folder: String,
}

pub struct LeftWork<'a> {
    land: &'a ToolsTree,
    tree: PathBuf,
}

impl LeftWork<'_> {
    pub fn of(land: &ToolsTree) -> LeftWork<'_> {
        LeftWork {
            land,
            tree: land.tree(),
        }
    }

    pub fn keep(&self) -> Result<(), Unkept> {
        if !self.tree.is_dir() {
            return Ok(());
        }
        self.land.git(&self.tree, &["rebase", "--abort"]);
        self.save().map_err(|why| Unkept {
            why: why.to_string(),
            folder: self.set_aside().display().to_string(),
        })
    }

    fn save(&self) -> Result<(), Error> {
        if let Err(refused) = self.commit() {
            self.branch_off(&refused)?;
        }
        self.hold_tip()
    }

    fn branch_off(&self, refused: &Error) -> Result<(), Error> {
        let kept = self
            .land
            .ship
            .borrow()
            .q
            .branch
            .keep_work(&self.tree, NAME, "Parked")
            .map_err(|why| Error::Failed(format!("{why}; not on the item's branch: {refused}")))?;
        if let Some(branch) = kept {
            self.land.say(&format!(
                "  kept what the session left uncommitted: branch {branch} (not on the item's branch: {refused})"
            ));
        }
        Ok(())
    }

    fn hold_tip(&self) -> Result<(), Error> {
        let holders = self.land.git(
            &self.tree,
            &[
                "for-each-ref",
                "--count=1",
                "--contains",
                "HEAD",
                "refs/heads",
                "refs/remotes",
            ],
        );
        if !holders.ok() {
            return Err(holders.error("for-each-ref"));
        }
        if !holders.stdout.trim().is_empty() {
            return Ok(());
        }
        let branch = Branch::stopped_name(NAME);
        let made = self.land.git(&self.tree, &["branch", &branch, "HEAD"]);
        if !made.ok() {
            return Err(made.error("branch"));
        }
        self.land.say(&format!(
            "  kept what the session left on no branch: branch {branch}"
        ));
        Ok(())
    }

    fn commit(&self) -> Result<(), Error> {
        let status = self.land.git(&self.tree, &["status", "--porcelain"]);
        if !status.ok() {
            return Err(status.error("status"));
        }
        if status.stdout.is_empty() {
            return Ok(());
        }
        let added = self.land.git(&self.tree, &["add", "-A"]);
        if !added.ok() {
            return Err(added.error("add"));
        }
        let made = self.land.git(
            &self.tree,
            &[
                "commit",
                "-q",
                "-m",
                "Parked: what the session left uncommitted",
            ],
        );
        self.land.errors(&made.stderr);
        if made.ok() {
            Ok(())
        } else {
            Err(Error::Failed(made.refusal()))
        }
    }

    fn set_aside(&self) -> PathBuf {
        let repo = self.land.ship.borrow().q.branch.repo.clone();
        let from = self.tree.display().to_string();
        let to = free_name(&format!("{from}-kept"), &mut |path| {
            fs::symlink_metadata(path).is_ok()
        });
        if !self.land.logged(&repo, &["worktree", "move", &from, &to])
            && fs::rename(&from, &to).is_ok()
        {
            self.land.logged(&repo, &["worktree", "repair", &to]);
        }
        if self.tree.is_dir() {
            self.tree.clone()
        } else {
            PathBuf::from(to)
        }
    }
}

pub struct ToolsTree {
    pub ship: RefCell<Ship>,
}

impl ToolsTree {
    pub fn at(tools: &Path) -> ToolsTree {
        ToolsTree {
            ship: RefCell::new(Ship::at(tools, "")),
        }
    }

    pub fn on(ship: Ship) -> ToolsTree {
        ToolsTree {
            ship: RefCell::new(ship),
        }
    }

    pub fn t(&self) -> String {
        self.ship.borrow().q.tools.display().to_string()
    }

    fn tree_name(&self) -> String {
        match self.ship.borrow().lane.worker {
            n if n >= 2 => tree_of(&format!("tools{n}")),
            _ => tree_of("tools"),
        }
    }

    pub fn tree(&self) -> PathBuf {
        self.ship.borrow().work.join(self.tree_name())
    }

    pub fn in_tree(&self) -> PathBuf {
        self.tree()
            .join(self.ship.borrow().q.branch.tools_in_repo())
    }

    pub fn wt(&self) -> String {
        self.tree().display().to_string()
    }

    pub fn git(&self, dir: &Path, args: &[&str]) -> Ran {
        self.ship.borrow().q.branch.run(dir, args, "")
    }

    pub fn ok(&self, dir: &Path, args: &[&str]) -> bool {
        self.git(dir, args).ok()
    }

    pub fn out(&self, dir: &Path, args: &[&str]) -> String {
        self.git(dir, args).stdout.trim().to_string()
    }

    pub fn errors(&self, said: &str) {
        if !said.is_empty() {
            let log = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.ship.borrow().state("queue.log"));
            let _ = log.map(|mut log| log.write_all(said.as_bytes()));
        }
    }

    pub fn logged(&self, dir: &Path, args: &[&str]) -> bool {
        let ran = self.git(dir, args);
        self.errors(&ran.stderr);
        ran.ok()
    }

    pub fn say(&self, line: &str) {
        self.ship.borrow().say(line);
    }

    pub fn head(&self, dir: &str) -> String {
        self.out(Path::new(dir), &["rev-parse", "HEAD"])
    }

    pub fn branch_now(&self) -> String {
        self.out(&self.tree(), &["symbolic-ref", "-q", "--short", "HEAD"])
    }

    pub fn ahead(&self, branch: &str) -> Option<u64> {
        let repo = self.ship.borrow().q.branch.repo.clone();
        let count = self.git(
            &repo,
            &["rev-list", "--count", &format!("{MAIN}..{branch}")],
        );
        if !count.ok() {
            return None;
        }
        count.stdout.trim().parse().ok()
    }

    pub fn branch_exists(&self, branch: &str) -> bool {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.ok(
            &repo,
            &[
                "rev-parse",
                "-q",
                "--verify",
                &format!("refs/heads/{branch}"),
            ],
        )
    }

    fn make_room(&self) -> bool {
        if let Err(unkept) = self.keep_left() {
            self.say(&format!("  {unkept}"));
            if self.tree().is_dir() {
                return false;
            }
        }
        self.drop_tree("");
        true
    }

    fn tree_at(&self, branch: &str, start: &str) -> bool {
        let (repo, tree) = (self.ship.borrow().q.branch.repo.clone(), self.tree());
        self.ship.borrow_mut().fetch();
        if !self.make_room() {
            return false;
        }
        let _ = tree.parent().map(fs::create_dir_all);
        let place = tree.display().to_string();
        self.logged(
            &repo,
            &["worktree", "add", "-q", "-b", branch, &place, start],
        )
    }

    pub fn fresh_tree(&self, branch: &str) -> bool {
        self.tree_at(branch, MAIN)
    }

    pub fn parked_build(&self, item: &str) -> Option<String> {
        self.ship.borrow().parked_build(item)
    }

    pub fn commit_on_main(&self, sha: &str) -> bool {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.ok(&repo, &["merge-base", "--is-ancestor", sha, MAIN])
    }

    fn rebases_on_main(&self, tree: &Path) -> bool {
        let ship = self.ship.borrow();
        let drivers = Clash::drivers(&ship.q.tools);
        let words: Vec<&str> = drivers
            .iter()
            .map(String::as_str)
            .chain([
                "rebase",
                "-q",
                "-f",
                "--exec",
                "git commit --amend --no-edit --reset-author --no-verify",
                MAIN,
            ])
            .collect();
        ship.q.branch.run(tree, &words, "").ok()
    }

    pub fn rebase_parked(&self, branch: &str, sha: &str) -> bool {
        if !self.tree_at(branch, sha) {
            return false;
        }
        let tree = self.tree();
        if self.rebases_on_main(&tree) {
            return true;
        }
        self.git(&tree, &["rebase", "--abort"]);
        self.drop_tree(branch);
        false
    }

    pub fn drop_tree(&self, branch: &str) {
        let (repo, tree) = (self.ship.borrow().q.branch.repo.clone(), self.tree());
        let path = tree.display().to_string();
        self.git(&repo, &["worktree", "unlock", &path]);
        if tree.is_dir() && !self.ok(&repo, &["worktree", "remove", "--force", &path]) {
            let _ = fs::remove_dir_all(&tree);
        }
        self.git(&repo, &["worktree", "prune"]);
        if !branch.is_empty() {
            self.delete_branch(branch);
        }
    }

    pub fn delete_branch(&self, branch: &str) {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.git(&repo, &["branch", "-q", "-D", branch]);
    }

    pub fn flight(&self, args: &[&str]) {
        let (tools, file) = {
            let ship = self.ship.borrow();
            (
                ship.q.tools.clone(),
                ship.state(&standing_tools(ship.lane.worker))
                    .display()
                    .to_string(),
            )
        };
        let mut all: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
        all.extend(["--to".to_string(), file]);
        toolsflight::main(&tools, &all);
    }

    pub fn keep_left(&self) -> Result<(), Unkept> {
        LeftWork::of(self).keep()
    }

    fn clear_tree(&self) -> Result<(), Unkept> {
        self.keep_left()
            .inspect_err(|unkept| self.say(&format!("  {unkept}")))?;
        self.drop_tree("");
        Ok(())
    }

    fn settle_branch(&self, branch: &str) -> Option<String> {
        match self.ahead(branch) {
            Some(0) => {
                self.delete_branch(branch);
                None
            }
            Some(_) => Some(branch.to_string()),
            None => Some(format!("{branch}; git could not count its commits")),
        }
    }

    pub fn leave_build(&self, branch: &str, how: Unfinished) {
        if self.clear_tree().is_err() {
            return;
        }
        if let Some(kept) = self.settle_branch(branch) {
            self.say(&format!("  kept {}: branch {kept}", how.wrote()));
        }
    }

    fn item_text(&self, item: &str) -> String {
        let ship = self.ship.borrow();
        let name = ship.q.exact(NAME, item).into_iter().next();
        name.and_then(|name| ship.words(NAME, &name))
            .unwrap_or_default()
    }

    fn part_path(&self, item: &str) -> String {
        let n = Parts::hand(&self.item_text(item));
        let ship = self.ship.borrow();
        PartFiles::new(&ship.q.tools, NAME, item)
            .of(n)
            .map_or(String::new(), |path| path.display().to_string())
    }

    fn drop_part(&self, item: &str) {
        let n = Parts::hand(&self.item_text(item));
        let ship = self.ship.borrow();
        PartFiles::new(&ship.q.tools, NAME, item).remove(n);
    }

    fn item_path(&self, item: &str) -> String {
        let ship = self.ship.borrow();
        let q = &ship.q;
        q.exact(NAME, item).first().map_or(String::new(), |name| {
            q.pairs
                .root
                .join(Pairs::rel_of("queued", NAME, name))
                .display()
                .to_string()
        })
    }

    fn queued_name(&self, item: &str) -> Option<String> {
        let name = self.ship.borrow().q.exact(NAME, item).into_iter().next();
        if name.is_none() {
            self.say(&format!("  no file for \"{item}\" in the queue folder"));
        }
        name
    }

    fn leaves_queue(&self, how: &str, item: &str, note: &str) -> bool {
        let Some(name) = self.queued_name(item) else {
            return false;
        };
        let ship = self.ship.borrow();
        let words = [how, NAME, &name, note].map(String::from);
        let went = QueueBy::as_runner(|| queuedir::run_on(&ship.q, &words));
        ship.left_queue(NAME, item, &went)
    }

    pub fn park_item(&self, item: &str, branch: &str, why: &str) {
        let left = self.clear_tree();
        let kept = self.settle_branch(branch);
        if kept.is_some() {
            self.ship.borrow().keep_parked_ref(item, branch);
        }
        self.say(&format!(
            "  parked \"{item}\": {why}{}",
            kept.as_ref()
                .map_or_else(String::new, |kept| format!(" (its branch: {kept})"))
        ));
        self.flight(&["clear"]);
        if self.item_path(item).is_empty() {
            self.say(&format!("  park: no item \"{item}\" in the queue folder"));
        } else if !self.leaves_queue(
            "park",
            item,
            &format!(
                "{why}{}{}",
                if kept.is_some() {
                    format!("; its branch: {branch}")
                } else {
                    String::new()
                },
                left.as_ref().map_or_else(
                    |unkept| format!("; its folder: {}", unkept.folder),
                    |()| String::new()
                )
            ),
        ) {
            self.say(&format!(
                "  the queue folder did not park \"{item}\" (see queue.log): it stays queued"
            ));
        }
        self.drop_part(item);
        if left.is_ok() {
            self.drop_tree("");
        }
    }

    pub fn stopped_parked(&self, item: &str, branch: &str) {
        self.leave_build(branch, Unfinished::Stopped);
        self.drop_part(item);
        self.flight(&["clear"]);
        self.say(&format!("  \"{item}\" session stopped: not landed"));
    }

    fn after_live(&self, flight: &[&str]) {
        self.flight(&[flight, &["--note", "live in the clone"]].concat());
    }

    pub fn goes_live(&self) {
        let why = match LiveClone(&self.ship.borrow()).take_main() {
            Taken::Live => return self.after_live(&["done"]),
            Taken::Busy => "another lane brings main into it now".to_string(),
            Taken::Waits { why, .. } => why,
        };
        self.say(&Taken::later(&why));
        self.flight(&["live", "--note", &format!("waits: {why}")]);
    }

    pub fn settle_live(&self) {
        if LiveClone(&self.ship.borrow()).take_main() == Taken::Live {
            self.after_live(&["done", "--if", "live"]);
        }
    }

    pub fn built_before(&self, item: &str, branch: &str) -> bool {
        let path = self.part_path(item);
        if path.is_empty() {
            return false;
        }
        let md = fs::read_to_string(&path).unwrap_or_default();
        if self.ahead(branch) != Some(0) || !Parts::all_built(&md) {
            return false;
        }
        let wt = self.wt();
        let sha = short(&self.head(&wt));
        self.say(&format!(
            "  \"{item}\": every part is already on main: it leaves the queue"
        ));
        let err = self.ship.borrow().queue_done(NAME, item, &sha);
        if !err.is_empty() {
            self.say(&format!("  could not mark {item} done: {err}"));
        }
        self.ship.borrow().drop_parked_ref(item);
        self.drop_tree(branch);
        true
    }

    pub fn name_part(&self, item: &str) {
        let path = self.part_path(item);
        if path.is_empty() {
            return;
        }
        let md = fs::read_to_string(&path).unwrap_or_default();
        let msg = self.out(&self.tree(), &["log", "-1", "--format=%B"]);
        if let Some(message) = PartSubject::part_message(&msg, &md) {
            self.logged(&self.tree(), &["commit", "--amend", "-q", "-m", &message]);
        }
    }

    pub fn unready(&self, branch: &str) -> Option<String> {
        let status = self.git(&self.tree(), &["status", "--porcelain"]);
        if !status.ok() {
            return Some(format!("git could not read status of {}", self.wt()));
        }
        if !status.stdout.trim().is_empty() {
            return Some(format!("uncommitted changes left in {}", self.wt()));
        }
        match self.ahead(branch) {
            Some(0) => Some(format!("nothing was committed on {branch}")),
            None => Some(format!("git could not count commits on {branch}")),
            Some(_) => None,
        }
    }

    pub fn finish_land(&self, branch: &str, shipped: bool) {
        if shipped {
            self.drop_tree(branch);
            self.goes_live();
        } else {
            let repo = self.ship.borrow().q.branch.repo.clone();
            let before = self.out(&repo, &["rev-parse", branch]);
            if self.clear_tree().is_ok() {
                let after = self.out(&repo, &["rev-parse", branch]);
                if after == before {
                    self.delete_branch(branch);
                } else {
                    self.say(&format!(
                        "  kept what the session left uncommitted: branch {branch}"
                    ));
                }
            }
            self.flight(&["clear"]);
        }
    }

    pub fn park_unpushed(&self, sha: &str, title: &str) -> bool {
        let ship = self.ship.borrow();
        let parked = Park::run(
            &*ship,
            &*ship,
            &*ship,
            sha,
            "its push could not land (see queue.log)",
            title,
        );
        if parked {
            ship.set_flight(&ship.lane.folder, None);
        }
        parked
    }
}
