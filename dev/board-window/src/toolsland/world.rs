use super::checkparts::CheckParts;
use super::clock::Clock;
use super::git::Git;
use super::notes::Notes;
use super::partsubject::PartSubject;
use super::queue::{LandQueue, PartWords};
use super::rebase::LandRebase;
use super::run::LandRun;
use super::taken::Taken;
use crate::cmds::{queuedir, toolsflight};
use crate::control;
use crate::control::worker::standing_tools;
use crate::program::Program;
use crate::queue::pairs::Pairs;
use crate::queue::ran::Ran;
use crate::queue::text::slug_of;
use crate::reader::parts::Parts;
use crate::session::cmd::SessionCmd;
use crate::session::{End, Opts};
use crate::ship::cargo::{Cargo, Checks};
use crate::ship::cicheck::{CiCheck, CiOutcome};
use crate::ship::clash::Clash;
use crate::ship::clock::Clock as _;
use crate::ship::covered::Covered;
use crate::ship::git::{CloudChecks as _, Git as _};
use crate::ship::held::LandingTurn as _;
use crate::ship::lane::tree_of;
use crate::ship::process::Process;
use crate::ship::queueby::QueueBy;
use crate::ship::rebase::Rebase;
use crate::ship::release::ShipRelease as _;
use crate::ship::train::{MergeTrain, TrainCar, TrainResult};
use crate::ship::trainworld::TrainReal;
use crate::ship::world::CLEAN_IGNORED;
use crate::ship::world::{Real as Ship, RefusedPart, LOCK as SHIP_LOCK};
use crate::ship::{ShipJoins as _, MAIN};
use crate::Error;
use std::cell::RefCell;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NOTES_TREE: &str = "tools-notes";
const LAND_LOCK: &str = ".tools-land.lock";
const FIRST_RUN: [&str; 5] = ["tests", "types", "plugin", "readers", "strings"];

pub struct Real {
    pub ship: RefCell<Ship>,
    pub cargo_lock: PathBuf,
    pub check: fn(&Path) -> Command,
    pub start: fn(&Path, &Path, &str, &str, Opts) -> End,
    pub train: bool,
}

impl Real {
    fn hold_notes(&self) {
        let ship = self.ship.borrow();
        ship.enter("push of memory notes", "pushes memory notes");
        ship.hold("push of memory notes", "pushes memory notes");
    }

    fn paths(porcelain: &str) -> Vec<String> {
        porcelain
            .lines()
            .filter_map(|line| line.get(3..))
            .filter(|path| !path.is_empty())
            .map(String::from)
            .collect()
    }

    fn lines(text: &str) -> Vec<String> {
        text.trim().lines().map(String::from).collect()
    }

    pub fn at(tools: &Path) -> Real {
        Real {
            ship: RefCell::new(Ship::at(tools, "")),
            cargo_lock: Cargo::slots_in(&Cargo::home())[0].clone(),
            check: Program::cargo_run,
            start: SessionCmd::start,
            train: true,
        }
    }

    fn tree_name(&self) -> String {
        match self.ship.borrow().lane.worker {
            n if n >= 2 => tree_of(&format!("tools{n}")),
            _ => tree_of("tools"),
        }
    }

    pub(crate) fn tree(&self) -> PathBuf {
        self.ship.borrow().work.join(self.tree_name())
    }

    fn own(&self) -> String {
        let ship = self.ship.borrow();
        let q = &ship.q;
        let sub = q
            .tools
            .strip_prefix(&q.branch.repo)
            .map(|sub| sub.display().to_string())
            .unwrap_or_default();
        if sub.is_empty() {
            ".".to_string()
        } else {
            sub
        }
    }

    pub(crate) fn in_tree(&self) -> PathBuf {
        self.tree().join(self.own())
    }

    pub(crate) fn git(&self, dir: &Path, args: &[&str]) -> Ran {
        self.ship.borrow().q.branch.run(dir, args, "")
    }

    fn driven(&self, dir: &Path, args: &[&str], env: &[(&str, &str)]) -> bool {
        let ship = self.ship.borrow();
        let drivers = Clash::drivers(&ship.q.tools);
        let words: Vec<&str> = drivers
            .iter()
            .map(String::as_str)
            .chain(args.iter().copied())
            .collect();
        ship.q.branch.run_env(dir, &words, "", env).ok()
    }

    pub(crate) fn ok(&self, dir: &Path, args: &[&str]) -> bool {
        self.git(dir, args).ok()
    }

    fn out(&self, dir: &Path, args: &[&str]) -> String {
        self.git(dir, args).stdout.trim().to_string()
    }

    pub(crate) fn errors(&self, said: &str) {
        if !said.is_empty() {
            let log = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.ship.borrow().state("queue.log"));
            let _ = log.map(|mut log| log.write_all(said.as_bytes()));
        }
    }

    pub(crate) fn logged(&self, dir: &Path, args: &[&str]) -> bool {
        let ran = self.git(dir, args);
        self.errors(&ran.stderr);
        ran.ok()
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

    pub fn fresh_tree(&self, branch: &str) -> bool {
        let (repo, tree) = (self.ship.borrow().q.branch.repo.clone(), self.tree());
        self.ship.borrow_mut().fetch();
        self.drop_tree("");
        let _ = tree.parent().map(fs::create_dir_all);
        if !self.logged(
            &repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                &tree.display().to_string(),
                MAIN,
            ],
        ) {
            return false;
        }
        true
    }

    pub fn parked_build(&self, item: &str) -> Option<String> {
        self.ship.borrow().parked_build(item)
    }

    pub fn commit_on_main(&self, sha: &str) -> bool {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.ok(&repo, &["merge-base", "--is-ancestor", sha, MAIN])
    }

    pub fn rebase_parked(&self, branch: &str, sha: &str) -> bool {
        let (repo, tree) = (self.ship.borrow().q.branch.repo.clone(), self.tree());
        self.ship.borrow_mut().fetch();
        self.drop_tree("");
        let _ = tree.parent().map(fs::create_dir_all);
        if !self.logged(
            &repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                branch,
                &tree.display().to_string(),
                sha,
            ],
        ) {
            return false;
        }
        if self.driven(
            &tree,
            &[
                "rebase",
                "-q",
                "-f",
                "--exec",
                "git commit --amend --no-edit --reset-author --no-verify",
                MAIN,
            ],
            &[],
        ) {
            return true;
        }
        self.git(&tree, &["rebase", "--abort"]);
        self.drop_tree(branch);
        false
    }

    fn conflicts(&self) -> Vec<String> {
        let mut files: Vec<String> = vec![];
        for line in Self::lines(
            &self
                .git(&self.in_tree(), &["ls-files", "-u", "--", ":/"])
                .stdout,
        ) {
            let path = line
                .split_once('\t')
                .map_or(line.as_str(), |(_, path)| path)
                .to_string();
            if !files.contains(&path) {
                files.push(path);
            }
        }
        files
    }

    fn queued_name(&self, item: &str) -> Option<String> {
        let name = self.ship.borrow().q.exact("tools", item).into_iter().next();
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
        let words = [how, "tools", &name, note].map(String::from);
        let went = QueueBy::as_runner(|| queuedir::run_on(&ship.q, &words));
        ship.left_queue("tools", item, &went)
    }

    fn flaky(&self, parts: &mut Vec<String>) {
        if parts.is_empty() {
            return;
        }
        let (at, sha) = (
            crate::queue::Queue::now(),
            self.out(&self.tree(), &["rev-parse", "--short=7", "HEAD"]),
        );
        let path = self.ship.borrow().state("flaky.log");
        if let Ok(mut log) = fs::OpenOptions::new().create(true).append(true).open(path) {
            for part in parts.iter() {
                drop(writeln!(log, "{at} {sha} check-part:{part}"));
            }
        }
        self.say(&format!(
            "  check part(s) {} failed, then passed alone: named in flaky.log",
            parts.join(" ")
        ));
        parts.clear();
    }
}

impl Clock for Real {
    fn sleep(&self, seconds: u64) {
        self.ship.borrow_mut().sleep(seconds);
    }
}

impl Git for Real {
    fn wt(&self) -> String {
        self.tree().display().to_string()
    }

    fn head(&self, dir: &str) -> String {
        self.out(Path::new(dir), &["rev-parse", "HEAD"])
    }

    fn fetch(&self) {
        self.ship.borrow_mut().fetch();
    }

    fn branch_now(&self) -> String {
        self.out(&self.tree(), &["symbolic-ref", "-q", "--short", "HEAD"])
    }

    fn checkout_branch(&self, branch: &str) {
        self.logged(&self.tree(), &["checkout", "-q", "-B", branch]);
    }

    fn dirty(&self) -> Vec<String> {
        Self::paths(&self.git(&self.tree(), &["status", "--porcelain"]).stdout)
    }

    fn ahead(&self, branch: &str) -> Option<u64> {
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

    fn on_main(&self) -> bool {
        self.ok(&self.tree(), &["merge-base", "--is-ancestor", MAIN, "HEAD"])
    }

    fn message(&self) -> String {
        self.out(&self.tree(), &["log", "-1", "--format=%B"])
    }

    fn reword(&self, message: &str) {
        self.logged(&self.tree(), &["commit", "--amend", "-q", "-m", message]);
    }

    fn push(&self) -> bool {
        let ship = self.ship.borrow();
        ship.q.branch.quiet(
            &self.tree(),
            &["push", "-q", "origin", "HEAD:main"],
            ship.loud,
        )
    }

    fn changed_since(&self, sha: &str) -> Option<Vec<String>> {
        let diff = self.git(
            &self.tree(),
            &[
                "diff",
                "--name-only",
                "--no-renames",
                &format!("--relative={}", self.own()),
                sha,
                "HEAD",
            ],
        );
        diff.ok().then(|| Self::lines(&diff.stdout))
    }

    fn drop_tree(&self, branch: &str) {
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

    fn clean_tree(&self) {
        let tree = self.tree();
        if tree.is_dir() {
            self.git(&tree, &["rebase", "--abort"]);
            self.git(&tree, &["reset", "-q", "--hard"]);
            self.git(&tree, &["clean", "-fdq"]);
        }
    }

    fn delete_branch(&self, branch: &str) {
        let repo = self.ship.borrow().q.branch.repo.clone();
        self.git(&repo, &["branch", "-q", "-D", branch]);
    }
}

impl LandQueue for Real {
    fn item_path(&self, item: &str) -> String {
        let ship = self.ship.borrow();
        let q = &ship.q;
        q.exact("tools", item)
            .first()
            .map_or(String::new(), |name| {
                q.pairs
                    .root
                    .join(Pairs::rel_of("queued", "tools", name))
                    .display()
                    .to_string()
            })
    }

    fn part_path(&self, item: &str) -> String {
        let items = self.ship.borrow().state("items");
        let _ = fs::create_dir_all(&items);
        items
            .join(format!("tools-{}.item", slug_of(item)))
            .display()
            .to_string()
    }

    fn drop_part(&self, item: &str) {
        let _ = fs::remove_file(self.part_path(item));
    }

    fn item_text(&self, item: &str) -> String {
        let ship = self.ship.borrow_mut();
        let name = ship.q.exact("tools", item).into_iter().next();
        name.and_then(|name| ship.words("tools", &name))
            .unwrap_or_default()
    }

    fn queue_done(&self, item: &str, sha: &str) -> bool {
        self.leaves_queue("done", item, sha)
    }

    fn queue_part(&self, item: &str, file: &str, sha: &str) -> PartWords {
        let Some(name) = self.queued_name(item) else {
            return PartWords::NotTaken;
        };
        let n = Parts::hand(&self.item_text(item));
        let ship = self.ship.borrow();
        let words = ["replace", "tools", &name, file, sha].map(String::from);
        QueueBy::as_runner(|| {
            let Err(refused) = queuedir::run_on(&ship.q, &words) else {
                return PartWords::In;
            };
            ship.say(&format!("  {refused}"));
            let Error::Refused(why) = &refused else {
                return PartWords::In;
            };
            let parked = ship.park_refused_part(&RefusedPart {
                folder: "tools",
                name: &name,
                title: item,
                file: Path::new(file),
                n,
                why,
                sha,
            });
            if parked {
                PartWords::Parked
            } else {
                PartWords::NotTaken
            }
        })
    }

    fn joined(&self, item: &str) -> Option<String> {
        self.ship.borrow_mut().joined(item)
    }

    fn drop_joined(&self, item: &str) {
        self.ship.borrow_mut().drop_joined(item);
    }

    fn close_joins(&self, item: &str) -> Option<String> {
        self.ship.borrow_mut().close_joins(item)
    }

    fn open_joins(&self, item: &str) {
        self.ship.borrow_mut().open_joins(item);
    }

    fn item_parked(&self, item: &str) -> bool {
        self.ship
            .borrow()
            .q
            .find("tools", item, "parked", true)
            .is_some()
    }

    fn queue_parked(&self, item: &str, why: &str) -> bool {
        self.leaves_queue("park", item, why)
    }

    fn keep_parked(&self, item: &str, branch: &str) {
        self.ship.borrow().keep_parked_ref(item, branch);
    }

    fn drop_parked(&self, item: &str) {
        self.ship.borrow().drop_parked_ref(item);
    }
}

impl LandRun for Real {
    fn t(&self) -> String {
        self.ship.borrow().q.tools.display().to_string()
    }

    fn say(&self, line: &str) {
        self.ship.borrow_mut().say(line);
    }

    fn flight(&self, args: &[&str]) {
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

    fn session(&self, task: &str, label: &str, item: &str, retry: bool) -> End {
        let tools = self.ship.borrow().q.tools.clone();
        let opts = Opts {
            retry,
            ends: control::id_of("tools"),
            item: item.to_string(),
            ..Opts::default()
        };
        (self.start)(&tools, &self.in_tree(), task, label, opts)
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn page_tests(&self) -> Vec<String> {
        let tree = self.tree();
        let files = Self::lines(
            &self
                .git(
                    &tree,
                    &[
                        "diff",
                        "--name-only",
                        "--no-renames",
                        "--diff-filter=AM",
                        &format!("{MAIN}...HEAD"),
                    ],
                )
                .stdout,
        );
        Covered::page_tests(&files, &mut |path| {
            fs::read_to_string(tree.join(path))
                .ok()
                .filter(|text| !text.is_empty())
        })
    }

    fn drop_ignored(&self) {
        self.git(&self.tree(), &CLEAN_IGNORED);
    }

    fn check(&self, log: &str) -> bool {
        let (log, dir, make) = (Path::new(log), self.in_tree(), self.check);
        let head = self.head(&self.wt());
        let files = Self::lines(
            &self
                .git(
                    &self.tree(),
                    &["diff", "--name-only", &format!("{MAIN}...HEAD")],
                )
                .stdout,
        );
        let checks = Checks::of(&files);
        let ci = if checks.is_empty() {
            None
        } else {
            let ship = self.ship.borrow();
            if ship.cloud_checked(&head) {
                Some(CiOutcome::Green {
                    tree: String::new(),
                })
            } else {
                match CiCheck::settled(ship.ci_check(&head, &|| false)) {
                    CiOutcome::Unavailable(_) => None,
                    other => Some(other),
                }
            }
        };
        if let Some(CiOutcome::Red { bad, log: ci_log }) = ci {
            let _ = log.parent().map(fs::create_dir_all);
            let _ = fs::write(
                log,
                format!(
                    "FAIL  window\nFAILED: window\n{} ({ci_log})\n",
                    bad.join("; ")
                ),
            );
            return false;
        }
        let skip_window = matches!(ci, Some(CiOutcome::Green { .. }));
        let _slot = if skip_window {
            None
        } else {
            self.flight(&[
                "check",
                "--if",
                "check",
                "--note",
                "waits for the cargo lock",
            ]);
            Some(self.ship.borrow().take_slot(
                &self.cargo_lock,
                "devboard check",
                "runs the devboard check",
                None,
            ))
        };
        self.flight(&["check", "--if", "check", "--note", "the runner's own check"]);
        let live_tools = self.ship.borrow().q.tools.clone();
        let mut run = |parts: &[String], to: &Path, append: bool| {
            let _ = to.parent().map(fs::create_dir_all);
            let out = if append {
                fs::OpenOptions::new().create(true).append(true).open(to)
            } else {
                fs::File::create(to)
            };
            let Ok((out, err)) = out.and_then(|out| Ok((out.try_clone()?, out))) else {
                return -1;
            };
            let mut check = if skip_window {
                Program::part(&live_tools)
            } else {
                make(&dir)
            };
            check
                .args(["check", "--no-update"])
                .args(parts)
                .current_dir(&dir)
                .stdin(Stdio::null())
                .stdout(out)
                .stderr(err);
            Process::own_env(&mut check);
            check.env("PR_WATCH_TOOLS", &dir);
            check
                .status()
                .ok()
                .and_then(|status| status.code())
                .unwrap_or(-1)
        };
        let mut flakes: Vec<String> = vec![];
        let first = CheckParts::run(&mut run, &FIRST_RUN, log, false, &mut |parts| {
            flakes.extend_from_slice(parts);
        });
        self.flaky(&mut flakes);
        if skip_window {
            return first;
        }
        let window = CheckParts::run(&mut run, &["window"], log, true, &mut |parts| {
            flakes.extend_from_slice(parts);
        });
        self.flaky(&mut flakes);
        window && first
    }

    fn hold(&self) {
        let ship = self.ship.borrow();
        ship.take_lock(
            &ship.state(LAND_LOCK),
            "tools item onto main",
            "puts its item on main",
            None,
        );
    }

    fn let_go(&self) {
        let path = self.ship.borrow().state(LAND_LOCK);
        let _ = fs::remove_dir_all(path);
    }

    fn hold_ship(&self) {
        let ship = self.ship.borrow();
        ship.enter("landing of a tools change", "lands a tools change");
        ship.hold("push of a tools change", "pushes a tools change");
    }

    fn let_go_ship(&self) {
        let ship = self.ship.borrow();
        ship.let_go();
        ship.leave();
    }

    fn keep_left(&self) {
        let tree = self.tree();
        if !tree.is_dir() {
            return;
        }
        self.git(&tree, &["rebase", "--abort"]);
        if self
            .git(&tree, &["status", "--porcelain"])
            .stdout
            .is_empty()
            || !self.ok(&tree, &["add", "-A"])
        {
            return;
        }
        let made = self.git(
            &tree,
            &[
                "commit",
                "-q",
                "-m",
                "Parked: what the session left uncommitted",
            ],
        );
        self.errors(&made.stderr);
        if made.ok() {
            return;
        }
        let refused = made
            .stderr
            .trim()
            .lines()
            .last()
            .unwrap_or("git commit gave no reason");
        let kept = self
            .ship
            .borrow()
            .q
            .branch
            .keep_work(&tree, "tools", "Parked");
        match kept {
            Ok(Some(branch)) => self.say(&format!(
                "  kept what the session left uncommitted: branch {branch} (not on the item's branch: {refused})"
            )),
            Ok(None) => {}
            Err(why) => self.say(&format!(
                "  could not keep what the session left uncommitted ({why}; not on the item's branch: {refused})"
            )),
        }
    }

    fn train_land(&self, item: &str, branch: &str, sha: &str) -> Option<TrainResult> {
        if !self.train {
            return None;
        }
        let part = self.part_path(item);
        let md = self.read(&part);
        if let Some(message) = PartSubject::part_message(&self.message(), &md) {
            self.reword(&message);
        }
        let head = self.head(&self.wt());
        let head = if head.is_empty() {
            sha.to_string()
        } else {
            head
        };
        let ship = self.ship.borrow();
        let car = TrainCar {
            id: format!("tools-{}-{}", std::process::id(), crate::ship::short(&head)),
            lane: "tools".to_string(),
            folder: "tools".to_string(),
            sha: head,
            title: item.to_string(),
            titles: vec![item.to_string()],
            branch: branch.to_string(),
            queued_at: ship.seconds(),
            pid: std::process::id(),
            marks: String::new(),
            base: String::new(),
        };
        Some(MergeTrain::join(&TrainReal::of(&ship), &car))
    }
}

impl LandRebase for Real {
    fn take_main(&self) -> Taken {
        let (repo, work, lock_exists) = {
            let ship = self.ship.borrow();
            (
                ship.q.branch.repo.clone(),
                ship.work.clone(),
                ship.state(SHIP_LOCK).exists(),
            )
        };
        let behind = self
            .out(&repo, &["rev-list", "--count", &format!("HEAD..{MAIN}")])
            .parse()
            .unwrap_or(0);
        let waits = |why: String| Taken {
            waits: why,
            moved: vec![],
            behind,
        };
        if self.out(&repo, &["symbolic-ref", "-q", "--short", "HEAD"]) != "main" {
            return waits("the clone is not on main".to_string());
        }
        if self.ok(&repo, &["merge-base", "--is-ancestor", MAIN, "HEAD"]) {
            return Taken::default();
        }
        if !self.ok(&repo, &["merge-base", "--is-ancestor", "HEAD", MAIN]) {
            return waits("the clone has commits of its own not on GitHub".to_string());
        }
        let before = self.out(&repo, &["rev-parse", "HEAD"]);
        if !lock_exists {
            let own = self.own();
            let ship = self.ship.borrow();
            let notes = Notes {
                q: &ship.q,
                dirs: &[format!("{own}/memory")],
                main: MAIN,
                tree: &work.join(NOTES_TREE),
            };
            if notes.has_edits() {
                self.hold_notes();
                let why = notes.to_main();
                self.let_go_ship();
                if !why.is_empty() {
                    return waits(why);
                }
            }
        }
        let coming = Self::lines(
            &self
                .git(&repo, &["diff", "--name-only", "HEAD", MAIN])
                .stdout,
        );
        let mine: Vec<String> =
            Self::paths(&self.git(&repo, &["status", "--porcelain", "-uall"]).stdout)
                .into_iter()
                .filter(|path| coming.contains(path))
                .take(5)
                .collect();
        if !mine.is_empty() {
            return waits(format!("your edits to {} in the clone", mine.join(" ")));
        }
        let merged = self.git(&repo, &["merge", "-q", "--ff-only", MAIN]);
        if !merged.ok() {
            let said = format!("{}{}", merged.stdout, merged.stderr);
            return waits(
                said.lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("git could not fast-forward the clone")
                    .to_string(),
            );
        }
        Taken {
            waits: String::new(),
            moved: Self::lines(
                &self
                    .git(
                        &repo,
                        &[
                            "diff",
                            "--name-only",
                            "--no-renames",
                            &format!("--relative={}", self.own()),
                            &before,
                            "HEAD",
                        ],
                    )
                    .stdout,
            ),
            behind: 0,
        }
    }

    fn rebase_on_main(&self) -> Option<Vec<String>> {
        (!self.driven(
            &self.tree(),
            &[
                "rebase",
                "-q",
                "-f",
                "--exec",
                "git commit --amend --no-edit --reset-author --no-verify",
                MAIN,
            ],
            &[],
        ))
        .then(|| self.conflicts())
    }

    fn stages(&self, path: &str) -> [String; 3] {
        [1, 2, 3].map(|stage| {
            self.git(&self.in_tree(), &["show", &format!(":{stage}:./{path}")])
                .stdout
        })
    }

    fn merge(&self, base: &str, main: &str, item: &str) -> Option<String> {
        let dir = Process::temp_dir("pr-watch-clash");
        let files: Vec<String> = [main, base, item]
            .iter()
            .enumerate()
            .map(|(n, text)| {
                let file = dir.join(n.to_string());
                let _ = fs::write(&file, text);
                file.display().to_string()
            })
            .collect();
        let ran = self.git(
            &self.tree(),
            &["merge-file", "-p", &files[0], &files[1], &files[2]],
        );
        let _ = fs::remove_dir_all(&dir);
        ran.ok().then_some(ran.stdout)
    }

    fn settle(&self, path: &str, text: &str) -> Option<Vec<String>> {
        let tools = self.in_tree();
        let _ = fs::write(tools.join(path), text);
        let on = self.ok(&tools, &["add", "--", path])
            && self.driven(
                &self.tree(),
                &["rebase", "--continue"],
                &[("GIT_EDITOR", "true")],
            );
        (!on).then(|| self.conflicts())
    }

    fn give_up(&self) {
        self.git(&self.tree(), &["rebase", "--abort"]);
    }

    fn settle_clash(&self, branch: &str) -> Result<(), End> {
        let tree = self.tree();
        let (start, tools, repo) = {
            let ship = self.ship.borrow();
            (self.start, ship.q.tools.clone(), ship.q.branch.repo.clone())
        };
        let sha = self.head(&tree.display().to_string());
        let fork = self.out(&tree, &["merge-base", MAIN, "HEAD"]);
        let name = self.tree_name();
        let own = std::mem::replace(&mut self.ship.borrow_mut().lane.fix, name);
        let mut last = End::default();
        let mut session = |task: &str, label: &str| {
            last = start(
                &tools,
                &repo,
                task,
                label,
                Opts {
                    ends: control::id_of("tools"),
                    ..Opts::default()
                },
            );
            last.clone()
        };
        let mut ship = self.ship.borrow_mut();
        let moved = Rebase::fix(
            &mut Clash {
                w: &mut ship,
                session: &mut session,
            },
            &sha,
            MAIN,
            &fork,
        );
        ship.lane.fix = own;
        drop(ship);
        if !moved.is_empty() && self.logged(&tree, &["checkout", "-q", "-B", branch, &moved]) {
            return Ok(());
        }
        self.logged(&tree, &["checkout", "-q", branch]);
        Err(last)
    }
}
