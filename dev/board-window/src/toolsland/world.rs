// The tools landing's world, read and written for real (it was the landing's half of runner/ts/toolsworld.mjs, with
// clashworld.mjs): git in the pr-watch repo, whose dev/ the tools are (the live folder: the clone the runners run from), and in
// the item's worktree of it (../pr-watch-work/tools); main as GitHub has it (origin/main), pushed to under the ship lock; the
// item's file in the queue folder (cmds/queuedir.rs); tools-flight; the tree's own `prw-dev run check`; the land lock; a Claude
// session in the worktree; the restart; why the clone waits (livewait.rs). Every git path it hands the pure parts is the tools' own, from
// the tools root (git's --relative): files outside dev/ are pr-watch's, never the tools'. The tools loop's world
// (loops/toolsworld.rs) holds one of these for every landing, and makes each item's worktree with `fresh_tree`.
use super::checkparts::CheckParts;
use super::livewait::LiveWait;
use super::notes::Notes;
use super::taken::Taken;
use super::LandWorld;
use crate::cmds::devhome::DevHome;
use crate::cmds::{queuedir, toolsflight};
use crate::control;
use crate::program::Program;
use crate::queue::pairs::Pairs;
use crate::queue::ran::Ran;
use crate::queue::text::slug_of;
use crate::session::cmd::SessionCmd;
use crate::session::{End, Opts};
use crate::ship::clash::Clash;
use crate::ship::covered::Covered;
use crate::ship::process::Process;
use crate::ship::queueby::QueueBy;
use crate::ship::rebase::Rebase;
use crate::ship::world::{Real as Ship, LOCK as SHIP_LOCK};
use crate::ship::{World as _, MAIN};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const TREE: &str = "tools"; // the tools runner's item, a work folder (Stop keeps it: control/stop.rs)
const NOTES_TREE: &str = "tools-notes"; // where the clone's own notes are committed
const LAND_LOCK: &str = ".tools-land.lock"; // held from the push to the clone taking it: Stop now lets it finish
const FIRST_RUN: [&str; 5] = ["tests", "types", "plugin", "readers", "strings"]; // all but the window

/// The real world of a landing: the shipping's (its queue, git, the ship lock, the work folders) and the two cargo slots
pub struct Real {
    pub ship: Ship,
    pub cargo_lock: PathBuf,
    pub check: fn(&Path) -> Command, // the check's command for a tools folder, its words still to add
    pub start: fn(&Path, &Path, &str, &str, Opts) -> End, // a Claude session: tools, folder, task, label (session/cmd.rs's start; a test's made-up one)
}

impl Real {
    /// git status --porcelain's paths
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

    /// The world of this tools folder; LANE says the runner (`ToolsLand::main` sets tools)
    pub fn at(tools: &Path) -> Real {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        Real {
            ship: Ship::at(tools, ""),
            cargo_lock: home.join(".cargo/prw-test.lock"),
            check: Program::cargo_run,
            start: SessionCmd::start,
        }
    }

    pub(crate) fn tree(&self) -> PathBuf {
        self.ship.work.join(TREE)
    }

    /// The tools' folder in the repo: dev
    fn own(&self) -> String {
        let q = &self.ship.q;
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

    /// The tools in the worktree: its paths as here
    pub(crate) fn in_tree(&self) -> PathBuf {
        self.tree().join(self.own())
    }

    pub(crate) fn git(&self, dir: &Path, args: &[&str]) -> Ran {
        self.ship.q.branch.run(dir, args, "")
    }

    pub(crate) fn ok(&self, dir: &Path, args: &[&str]) -> bool {
        self.git(dir, args).ok()
    }

    fn out(&self, dir: &Path, args: &[&str]) -> String {
        self.git(dir, args).stdout.trim().to_string()
    }

    /// What a command said went wrong, into queue.log as it said it
    pub(crate) fn errors(&self, said: &str) {
        if !said.is_empty() {
            let log = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.ship.state("queue.log"));
            let _ = log.map(|mut log| log.write_all(said.as_bytes()));
        }
    }

    /// That git, its errors in queue.log
    pub(crate) fn logged(&self, dir: &Path, args: &[&str]) -> bool {
        let ran = self.git(dir, args);
        self.errors(&ran.stderr);
        ran.ok()
    }

    pub fn branch_exists(&self, branch: &str) -> bool {
        self.ok(
            &self.ship.q.branch.repo,
            &[
                "rev-parse",
                "-q",
                "--verify",
                &format!("refs/heads/{branch}"),
            ],
        )
    }

    /// A new worktree of the repo on the new `branch`, at main as GitHub has it now; false when git cannot make it (why: in
    /// queue.log).
    pub fn fresh_tree(&mut self, branch: &str) -> bool {
        let (repo, tree) = (self.ship.q.branch.repo.clone(), self.tree());
        self.ship.fetch();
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

    /// The files in conflict, from the tools root; pr-watch's own files as ../<path>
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

    /// One queuedir verb on the item's file, by the runner (the queue's own line says so); false when it has no file or the
    /// queue folder refused (said)
    fn in_queue(&mut self, item: &str, words: &dyn Fn(&str) -> Vec<String>) -> bool {
        let Some(name) = self.ship.q.exact("tools", item).into_iter().next() else {
            self.say(&format!("  no file for \"{item}\" in the queue folder"));
            return false;
        };
        let went = QueueBy::as_runner(|| queuedir::run_on(&self.ship.q, &words(&name)));
        match went {
            Ok(_) => true,
            Err(refused) => {
                self.say(&format!("  {refused}"));
                false
            }
        }
    }

    /// The parts that failed, then passed alone: one line each in flaky.log
    fn flaky(&mut self, parts: &mut Vec<String>) {
        if parts.is_empty() {
            return;
        }
        let (at, sha) = (
            crate::queue::Queue::now(),
            self.out(&self.tree(), &["rev-parse", "--short=7", "HEAD"]),
        );
        if let Ok(mut log) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.ship.state("flaky.log"))
        {
            parts
                .iter()
                .for_each(|part| drop(writeln!(log, "{at} {sha} check-part:{part}")));
        }
        self.say(&format!(
            "  check part(s) {} failed, then passed alone: named in flaky.log",
            parts.join(" ")
        ));
        parts.clear();
    }
}

impl LandWorld for Real {
    fn t(&self) -> String {
        self.ship.q.tools.display().to_string()
    }

    fn wt(&self) -> String {
        self.tree().display().to_string()
    }

    fn say(&mut self, line: &str) {
        self.ship.say(line);
    }

    fn sleep(&mut self, seconds: u64) {
        self.ship.sleep(seconds);
    }

    fn flight(&mut self, args: &[&str]) {
        toolsflight::main(
            &self.ship.q.tools,
            &args.iter().map(|word| word.to_string()).collect::<Vec<_>>(),
        );
    }

    fn session(&mut self, task: &str, label: &str, item: &str, retry: bool) -> End {
        let opts = Opts {
            retry,
            ends: control::id_of("tools"),
            item: item.to_string(),
            ..Opts::default()
        };
        (self.start)(&self.ship.q.tools, &self.in_tree(), task, label, opts)
    }

    fn read(&mut self, path: &str) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    fn head(&mut self, dir: &str) -> String {
        self.out(Path::new(dir), &["rev-parse", "HEAD"])
    }

    fn fetch(&mut self) {
        self.ship.fetch();
    }

    fn branch_now(&mut self) -> String {
        self.out(&self.tree(), &["symbolic-ref", "-q", "--short", "HEAD"])
    }

    fn checkout_branch(&mut self, branch: &str) {
        self.logged(&self.tree(), &["checkout", "-q", "-B", branch]);
    }

    fn dirty(&mut self) -> Vec<String> {
        Self::paths(&self.git(&self.tree(), &["status", "--porcelain"]).stdout)
    }

    fn ahead(&mut self, branch: &str) -> u64 {
        self.out(
            &self.ship.q.branch.repo,
            &["rev-list", "--count", &format!("{MAIN}..{branch}")],
        )
        .parse()
        .unwrap_or(0)
    }

    fn page_tests(&mut self) -> Vec<String> {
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

    fn on_main(&mut self) -> bool {
        self.ok(&self.tree(), &["merge-base", "--is-ancestor", MAIN, "HEAD"])
    }

    /// Two runs, one log: all but the window; then the window's cargo tests, both under a cargo slot
    fn check(&mut self, log: &str) -> bool {
        let (log, dir, make) = (Path::new(log), self.in_tree(), self.check);
        self.flight(&[
            "check",
            "--if",
            "check",
            "--note",
            "waits for the cargo lock",
        ]); // the board says the wait
        let _slot = self.ship.take_slot(
            &self.cargo_lock,
            "devboard check",
            "runs the devboard check",
            None,
        );
        self.flight(&["check", "--if", "check", "--note", "the runner's own check"]);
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
            let mut check = make(&dir); // the tree's own check, built first: a build that fails says so in the log
            check
                .args(["check", "--no-update"])
                .args(parts)
                .current_dir(&dir)
                .stdin(Stdio::null())
                .stdout(out)
                .stderr(err);
            Process::own_env(&mut check);
            check.env("PR_WATCH_TOOLS", &dir); // the tree's program checks the tree, wherever cargo puts its target folder
            check
                .status()
                .ok()
                .and_then(|status| status.code())
                .unwrap_or(-1)
        };
        let mut flakes: Vec<String> = vec![];
        let first = CheckParts::run(&mut run, &FIRST_RUN, log, false, &mut |parts| {
            flakes.extend_from_slice(parts)
        });
        self.flaky(&mut flakes);
        let window = CheckParts::run(&mut run, &["window"], log, true, &mut |parts| {
            flakes.extend_from_slice(parts)
        });
        self.flaky(&mut flakes);
        window && first
    }

    fn hold(&mut self) {
        self.ship.take_lock(
            &self.ship.state(LAND_LOCK),
            "tools item onto main",
            "puts its item on main",
            None,
        ); // its holder: this process, so one that died lets go
    }

    fn let_go(&mut self) {
        let _ = fs::remove_dir_all(self.ship.state(LAND_LOCK));
    }

    fn hold_ship(&mut self) {
        self.ship
            .hold("push of a tools change", "pushes a tools change");
    }

    fn let_go_ship(&mut self) {
        self.ship.let_go();
    }

    fn message(&mut self) -> String {
        self.out(&self.tree(), &["log", "-1", "--format=%B"])
    }

    fn reword(&mut self, message: &str) {
        self.logged(&self.tree(), &["commit", "--amend", "-q", "-m", message]);
    }

    fn push(&mut self) -> bool {
        self.ship.q.branch.quiet(
            &self.tree(),
            &["push", "-q", "origin", "HEAD:main"],
            self.ship.loud,
        )
    }

    fn item_path(&mut self, item: &str) -> String {
        let q = &self.ship.q;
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

    fn part_path(&mut self, item: &str) -> String {
        let items = self.ship.state("items");
        let _ = fs::create_dir_all(&items);
        items
            .join(format!("tools-{}.item", slug_of(item)))
            .display()
            .to_string()
    }

    fn drop_part(&mut self, item: &str) {
        let _ = fs::remove_file(self.part_path(item));
    }

    fn item_text(&mut self, item: &str) -> String {
        let name = self.ship.q.exact("tools", item).into_iter().next();
        name.and_then(|name| self.ship.words("tools", &name))
            .unwrap_or_default()
    }

    fn queue_done(&mut self, item: &str, sha: &str) -> bool {
        self.in_queue(item, &|name| {
            ["done", "tools", name, sha].map(String::from).to_vec()
        })
    }

    fn queue_part(&mut self, item: &str, file: &str, sha: &str) -> bool {
        self.in_queue(item, &|name| {
            ["replace", "tools", name, file, sha]
                .map(String::from)
                .to_vec()
        })
    }

    fn item_parked(&mut self, item: &str) -> bool {
        self.ship.q.find("tools", item, "parked", true).is_some()
    }

    fn queue_parked(&mut self, item: &str, why: &str) -> bool {
        self.in_queue(item, &|name| {
            ["park", "tools", name, why].map(String::from).to_vec()
        })
    }

    fn changed_since(&mut self, sha: &str) -> Option<Vec<String>> {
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

    fn drop_tree(&mut self, branch: &str) {
        let (repo, tree) = (self.ship.q.branch.repo.clone(), self.tree());
        if tree.is_dir()
            && !self.ok(
                &repo,
                &["worktree", "remove", "--force", &tree.display().to_string()],
            )
        {
            let _ = fs::remove_dir_all(&tree);
        }
        self.git(&repo, &["worktree", "prune"]);
        if !branch.is_empty() {
            self.delete_branch(branch);
        }
    }

    fn clean_tree(&mut self) {
        let tree = self.tree();
        if tree.is_dir() {
            self.git(&tree, &["rebase", "--abort"]);
            self.git(&tree, &["reset", "-q", "--hard"]);
            self.git(&tree, &["clean", "-fdq"]);
        }
    }

    fn keep_left(&mut self) {
        let tree = self.tree();
        if !tree.is_dir() {
            return;
        }
        self.git(&tree, &["rebase", "--abort"]);
        if !self
            .git(&tree, &["status", "--porcelain"])
            .stdout
            .is_empty()
            && self.ok(&tree, &["add", "-A"])
        {
            self.logged(
                &tree,
                &[
                    "commit",
                    "-q",
                    "-m",
                    "Parked: what the session left uncommitted",
                ],
            );
        }
    }

    fn delete_branch(&mut self, branch: &str) {
        self.git(&self.ship.q.branch.repo, &["branch", "-q", "-D", branch]);
    }

    /// A fast-forward, never over its own commits or edits. Its own memory and notes it commits and pushes first (notes.rs),
    /// unless a runner holds the ship lock (the next pass does it)
    fn take_main(&mut self) -> Taken {
        let repo = self.ship.q.branch.repo.clone();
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
            return Taken::default(); // it has main
        }
        if !self.ok(&repo, &["merge-base", "--is-ancestor", "HEAD", MAIN]) {
            return waits("the clone has commits of its own not on GitHub".to_string());
        }
        let before = self.out(&repo, &["rev-parse", "HEAD"]);
        if !self.ship.state(SHIP_LOCK).exists() {
            let own = self.own();
            self.hold_ship();
            let why = Notes {
                q: &self.ship.q,
                dirs: &[format!("{own}/memory")],
                main: MAIN,
                tree: &self.ship.work.join(NOTES_TREE),
            }
            .to_main();
            self.let_go_ship();
            if !why.is_empty() {
                return waits(why);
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
            ); // never "": that reads as taken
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

    fn clone_waits(&mut self, why: &str, behind: u64) -> (String, bool) {
        LiveWait::waits(&self.ship.state(LiveWait::FILE), why, behind)
    }

    fn clone_told(&mut self) {
        LiveWait::told(&self.ship.state(LiveWait::FILE));
    }

    fn clone_free(&mut self) {
        LiveWait::free(&self.ship.state(LiveWait::FILE));
    }

    fn tell_dev(&mut self, line: &str) -> bool {
        self.ship.tell_dev(line).is_none()
    }

    fn restart(&mut self) -> String {
        let told = control::World::main(&self.ship.q.tools, &["restart".to_string()], false);
        self.errors(&told.err);
        told.out.trim().to_string()
    }

    fn restarting(&mut self) -> bool {
        let state = fs::read_dir(DevHome::of(&self.ship.q.tools).join("state"));
        state.is_ok_and(|names| {
            names
                .flatten()
                .any(|name| name.file_name().to_string_lossy().starts_with(".restart-"))
        })
    }

    fn rebase_on_main(&mut self) -> Option<Vec<String>> {
        (!self.ok(&self.tree(), &["rebase", "-q", MAIN])).then(|| self.conflicts())
    }

    fn stages(&mut self, path: &str) -> [String; 3] {
        [1, 2, 3].map(|stage| {
            self.git(&self.in_tree(), &["show", &format!(":{stage}:./{path}")])
                .stdout
        })
    }

    /// Three temp files: git before 2.43 has no merge-file --object-id
    fn merge(&mut self, base: &str, main: &str, item: &str) -> Option<String> {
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

    fn settle(&mut self, path: &str, text: &str) -> Option<Vec<String>> {
        let tools = self.in_tree();
        let _ = fs::write(tools.join(path), text);
        let on = self.ok(&tools, &["add", "--", path])
            && self
                .ship
                .q
                .branch
                .run_env(
                    &self.tree(),
                    &["rebase", "--continue"],
                    "",
                    &[("GIT_EDITOR", "true")],
                )
                .ok(); // the commit's own message
        (!on).then(|| self.conflicts())
    }

    fn give_up(&mut self) {
        self.git(&self.tree(), &["rebase", "--abort"]);
    }

    /// The other lanes' short session (ship/rebase.rs), started in the clone as theirs are (its prompt names the worktree from
    /// there); the ship's fix folder is swapped for the worktree while it runs (the tools lane's is the feature runner's).
    /// The branch moves to the result; else the worktree is back on the branch, and the session's end is the why
    fn settle_clash(&mut self, branch: &str) -> Result<(), End> {
        let tree = self.tree();
        let (start, tools, repo) = (
            self.start,
            self.ship.q.tools.clone(),
            self.ship.q.branch.repo.clone(),
        );
        let sha = self.head(&tree.display().to_string());
        let fork = self.out(&tree, &["merge-base", MAIN, "HEAD"]);
        let own = std::mem::replace(&mut self.ship.lane.fix, TREE.to_string());
        let mut last = End::default(); // the session's end: why it did not settle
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
        let moved = Rebase::fix(
            &mut Clash {
                w: &mut self.ship,
                session: &mut session,
            },
            &sha,
            MAIN,
            &fork,
        );
        self.ship.lane.fix = own;
        if !moved.is_empty() && self.logged(&tree, &["checkout", "-q", "-B", branch, &moved]) {
            return Ok(());
        }
        self.logged(&tree, &["checkout", "-q", branch]); // the item's commit, on its branch as before (Rebase::fix leaves it detached)
        Err(last)
    }
}
