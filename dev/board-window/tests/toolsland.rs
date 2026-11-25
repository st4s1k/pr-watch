// A tools item from built to landed or parked (src/toolsland/) on a made-up world that records each step: the check passed,
// the item pushed to main under the land lock and the ship lock, the clone taking main; runner files restart the runners; a
// clone that cannot take main yet; one fix session for a failed check, one more on Opus, then the park; a clash goes to a short session, parked when it fails;
// a main that moved before the push, with no new check when it gained only words; a push that waits for GitHub; the queue
// folder after the push; the version bump and the check's rerun. Ported from runner/ts/tests/toolsland.test.mjs,
// versionclash.test.mjs and checkparts.test.mjs. The real git: toolslandreal.rs.
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::End;
use prw_dev::toolsland::checkfailed::CheckFailed;
use prw_dev::toolsland::checkparts::CheckParts;
use prw_dev::toolsland::taken::Taken;
use prw_dev::toolsland::versionclash::VersionClash;
use prw_dev::toolsland::{LandWorld, ToolsLand, CUT_WAIT};
use std::fs;
use std::path::{Path, PathBuf};

const T: &str = "/c/pr-watch/dev";
const WT: &str = "/c/pr-watch-work/tools";
const ITEM: &str = "First item.";
const BRANCH: &str = "tools/first-item";
const LOG: &str = "/c/pr-watch/dev/sessions/tools-check-first-item.log";
const WHY: &str = "the check failed (tests types)";

/// The made-up world: what it answers comes from its fields, which a test changes before the call. Everything goes well unless
/// a test says otherwise
struct Kit {
    steps: Vec<String>,
    said: Vec<String>,
    flights: Vec<String>,
    tasks: Vec<String>,
    items: Vec<String>,
    parked: bool, // the item sits in parked/
    retries: Vec<bool>,
    slept: Vec<u64>,
    part: String,       // the new text a build left in its part file ("" none)
    queue_saves: bool,  // the queue folder takes a change
    text: String,       // the item's text in the queue folder
    item_file: String,  // the item's file in the queue folder, "" when it is not there
    sessions: Vec<End>, // each session's end; none left: no result line, on Opus
    checks: Vec<bool>,  // each check; none left: passed
    passed: bool,       // the last check's
    branch: String,
    dirty_files: Vec<String>,
    ahead_count: u64,
    on_main_now: bool,
    clash: Option<Vec<String>>, // the files a rebase on main stops at
    stages_now: [String; 3],    // a file in conflict: before the item, on main, in the item
    clash_after: Option<Vec<String>>, // the files in conflict once a clash was settled
    clash_settles: Vec<Result<(), End>>, // each short session for a clash: settled, or its end; none left: a bare end
    settled: String,
    mains: Vec<bool>, // main under the worktree's HEAD at each look; none left: on_main_now
    pushes: Vec<bool>, // each push; none left: it went
    landed: bool,
    clone_row: Option<(String, u64, bool)>, // state/live-wait.json: why, behind, told
    told: Vec<String>,
    tell_works: bool,
    takes: Vec<Taken>, // the clone taking main at each look; none left: after a push it moved, the files in `changed`
    page_test_files: Vec<String>,
    changed: Vec<String>,            // the tools' files the clone took
    since: Vec<Option<Vec<String>>>, // the files changed since its check passed at each look (none: git failed); the last stays
    restart_marks: bool,
    restart_said: String,
    message: String, // the worktree's last commit message
}

fn kit() -> Kit {
    Kit {
        steps: vec![],
        said: vec![],
        flights: vec![],
        tasks: vec![],
        items: vec![],
        parked: false,
        retries: vec![],
        slept: vec![],
        part: String::new(),
        queue_saves: true,
        text: String::new(),
        item_file: String::new(),
        sessions: vec![],
        checks: vec![],
        passed: true,
        branch: String::new(),
        dirty_files: vec![],
        ahead_count: 1,
        on_main_now: true,
        clash: None,
        stages_now: Default::default(),
        clash_after: None,
        clash_settles: vec![],
        settled: String::new(),
        mains: vec![],
        pushes: vec![],
        landed: false,
        clone_row: None,
        told: vec![],
        tell_works: true,
        takes: vec![],
        page_test_files: vec![],
        changed: vec!["devboard/x.ts".into()],
        since: vec![Some(vec!["runner/x.ts".into()])],
        restart_marks: false,
        restart_said: String::new(),
        message: String::new(),
    }
}

/// A session that ended with that last line on that model
fn ended(result: &str, model: &str) -> End {
    let none = LimitWait {
        seconds: 1800,
        again: "again in 30 min".into(),
    };
    End {
        result: result.into(),
        answer: "/t/sessions/a.txt".into(),
        limited: false,
        fable_limit: false,
        offline: false,
        login: false,
        credit: false,
        limit_wait: none,
        model: model.into(),
        stopped: false,
    }
}

fn next<T>(looks: &mut Vec<T>) -> Option<T> {
    (!looks.is_empty()).then(|| looks.remove(0))
}

fn names(files: &[&str]) -> Vec<String> {
    files.iter().map(|file| file.to_string()).collect()
}

impl Kit {
    fn step(&mut self, step: String) {
        self.steps.push(step);
        assert!(
            self.steps.len() < 5000,
            "a step taken over and over: {:?}",
            &self.steps[self.steps.len() - 6..]
        );
    }

    fn count(&self, step: &str) -> usize {
        self.steps.iter().filter(|s| *s == step).count()
    }

    fn has(&self, step: &str) -> bool {
        self.count(step) > 0
    }

    fn landed(&self) -> bool {
        self.has("push") && self.has(&format!("drop tree {BRANCH}"))
    }

    fn says(&self, line: &str) -> bool {
        self.said.iter().any(|said| said == line)
    }
}

impl LandWorld for Kit {
    fn t(&self) -> String {
        T.into()
    }
    fn wt(&self) -> String {
        WT.into()
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.into());
    }
    fn sleep(&mut self, seconds: u64) {
        self.slept.push(seconds);
    }
    fn flight(&mut self, args: &[&str]) {
        self.flights.push(args.join(" "));
    }
    fn session(&mut self, task: &str, label: &str, item: &str, retry: bool) -> End {
        self.step(format!("session {label}"));
        self.tasks.push(task.into());
        self.items.push(item.into());
        self.retries.push(retry);
        next(&mut self.sessions).unwrap_or_else(|| ended("", "opus")) // opus: no retry unless a test says another model
    }
    fn read(&mut self, path: &str) -> String {
        if path.ends_with(".item") {
            return self.part.clone();
        }
        if self.passed {
            "ok    tests\nALL BOARD CHECKS PASSED (fake)\n".into()
        } else {
            "FAIL  tests\nFAILED: tests types\n".into()
        }
    }
    fn head(&mut self, dir: &str) -> String {
        if dir == WT {
            "wthead0000".into()
        } else {
            "main000000".into()
        }
    }
    fn fetch(&mut self) {}
    fn branch_now(&mut self) -> String {
        self.branch.clone()
    }
    fn checkout_branch(&mut self, branch: &str) {
        self.step(format!("checkout {branch}"));
        self.branch = branch.into();
    }
    fn dirty(&mut self) -> Vec<String> {
        self.dirty_files.clone()
    }
    fn ahead(&mut self, _branch: &str) -> u64 {
        self.ahead_count
    }
    fn page_tests(&mut self) -> Vec<String> {
        self.page_test_files.clone()
    }
    fn on_main(&mut self) -> bool {
        next(&mut self.mains).unwrap_or(self.on_main_now)
    }
    fn check(&mut self, _log: &str) -> bool {
        self.step("check".into());
        self.passed = next(&mut self.checks).unwrap_or(true);
        self.passed
    }
    fn hold(&mut self) {
        self.step("hold".into());
    }
    fn let_go(&mut self) {
        self.step("let go".into());
    }
    fn hold_ship(&mut self) {
        self.step("hold ship".into());
    }
    fn let_go_ship(&mut self) {
        self.step("let go ship".into());
    }
    fn message(&mut self) -> String {
        self.message.clone()
    }
    fn reword(&mut self, message: &str) {
        self.step(format!("reword {}", message.replace('\n', "|")));
        self.message = message.into();
    }
    fn push(&mut self) -> bool {
        let went = next(&mut self.pushes).unwrap_or(true);
        self.step(if went { "push" } else { "push failed" }.into());
        self.landed = self.landed || went;
        went
    }
    fn item_path(&mut self, _item: &str) -> String {
        self.item_file.clone()
    }
    fn part_path(&mut self, _item: &str) -> String {
        "/t/state/items/tools-x.item".into()
    }
    fn drop_part(&mut self, _item: &str) {
        self.part.clear();
    }
    fn item_text(&mut self, _item: &str) -> String {
        self.text.clone()
    }
    fn queue_done(&mut self, item: &str, sha: &str) -> bool {
        self.step(format!("queue done {item} {sha}"));
        self.queue_saves
    }
    fn queue_part(&mut self, item: &str, file: &str, sha: &str) -> bool {
        self.step(format!("queue part {item} {file} {sha}"));
        self.queue_saves
    }
    fn item_parked(&mut self, _item: &str) -> bool {
        self.parked
    }
    fn queue_parked(&mut self, item: &str, why: &str) -> bool {
        self.step(format!("queue parked {item} · {why}"));
        self.queue_saves
    }
    fn changed_since(&mut self, _sha: &str) -> Option<Vec<String>> {
        if self.since.len() > 1 {
            self.since.remove(0)
        } else {
            self.since[0].clone()
        }
    }
    fn drop_tree(&mut self, branch: &str) {
        self.step(if branch.is_empty() {
            "drop tree".into()
        } else {
            format!("drop tree {branch}")
        });
    }
    fn clean_tree(&mut self) {
        self.step("clean tree".into());
    }
    fn keep_left(&mut self) {
        self.step("keep left".into());
    }
    fn delete_branch(&mut self, branch: &str) {
        self.step(format!("delete {branch}"));
    }
    fn take_main(&mut self) -> Taken {
        let moved = if self.landed {
            self.changed.clone()
        } else {
            vec![]
        };
        let take = next(&mut self.takes).unwrap_or(Taken {
            waits: String::new(),
            moved,
            behind: 0,
        });
        if take.waits.is_empty() {
            self.landed = false;
        }
        self.step(if take.waits.is_empty() {
            "take main".into()
        } else {
            format!("take main waits: {}", take.waits)
        });
        take
    }
    fn clone_waits(&mut self, why: &str, behind: u64) -> (String, bool) {
        let told = self
            .clone_row
            .as_ref()
            .is_some_and(|row| row.0 == why && row.2);
        self.clone_row = Some((why.into(), behind, told));
        ("14:23".into(), told)
    }
    fn clone_told(&mut self) {
        if let Some(row) = self.clone_row.as_mut() {
            row.2 = true;
        }
    }
    fn clone_free(&mut self) {
        self.clone_row = None;
    }
    fn tell_dev(&mut self, line: &str) -> bool {
        self.told.push(line.into());
        self.tell_works
    }
    fn restart(&mut self) -> String {
        self.step("restart".into());
        self.restart_said.clone()
    }
    fn restarting(&mut self) -> bool {
        self.restart_marks
    }
    fn rebase_on_main(&mut self) -> Option<Vec<String>> {
        self.step("rebase".into()); // rebased: main is under it now; a clash: stopped there
        if self.clash.is_none() {
            self.on_main_now = true;
        }
        self.clash.clone()
    }
    fn stages(&mut self, _path: &str) -> [String; 3] {
        self.stages_now.clone()
    }
    /// A whole file's change, as git's when only one side made it
    fn merge(&mut self, base: &str, main: &str, item: &str) -> Option<String> {
        if main == base || main == item {
            Some(item.into())
        } else if item == base {
            Some(main.into())
        } else {
            None
        }
    }
    fn settle(&mut self, path: &str, text: &str) -> Option<Vec<String>> {
        self.step(format!("settle {path}"));
        self.settled = text.into();
        if self.clash_after.is_none() {
            self.on_main_now = true;
        }
        self.clash_after.clone()
    }
    fn give_up(&mut self) {
        self.step("give up".into());
    }
    fn settle_clash(&mut self, _branch: &str) -> Result<(), End> {
        self.step("clash session".into());
        let settled = next(&mut self.clash_settles).unwrap_or_else(|| Err(ended("", "sonnet")));
        if settled.is_ok() {
            self.clash = None;
            self.on_main_now = true;
        }
        settled
    }
}

/// The board's plugin.json
fn board(version: &str, about: &str) -> String {
    format!("{{\n  \"name\": \"devboard\",\n  \"version\": \"{version}\",\n  \"description\": \"{about}\"\n}}\n")
}

#[test]
fn passes_and_lands() {
    let mut w = kit();
    ToolsLand::land(&mut w, ITEM, BRANCH);
    let steps = [
        &format!("checkout {BRANCH}"),
        "check",
        "hold",
        "hold ship",
        "push",
        "let go ship",
        &format!("queue done {ITEM} wthead0"),
        &format!("drop tree {BRANCH}"),
        "take main",
        "let go",
    ];
    assert_eq!(w.steps, steps);
    assert_eq!(
        w.flights,
        [
            "check --note the runner's own check",
            "merge --note onto main, pushed",
            "done --note the board reloads by itself"
        ]
    );
    assert_eq!(
        w.said,
        [
            "  check passed (ALL BOARD CHECKS PASSED (fake))",
            "  pushed wthead0 to main"
        ]
    );
}

#[test]
fn runner_files_restart() {
    let mut w = kit();
    w.changed = names(&["runner/x.sh", "devboard/y.ts"]);
    w.restart_said =
        "restarts after its item: pr-watch-queue · stays stopped: pr-watch-bugs".into();
    w.restart_marks = true; // the feature runner marked
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert!(w.has("restart"));
    assert_eq!(w.flights.last().unwrap(), "live --note waits for the runners' restart, each after its item; the board reloads by itself");
    assert!(w.says("  restart on the new files (restarts after its item: pr-watch-queue · stays stopped: pr-watch-bugs)"));
    ToolsLand::settle_live(&mut w);
    assert_eq!(w.flights.len(), 3, "it still waits for the restart");
    w.restart_marks = false;
    ToolsLand::settle_live(&mut w);
    assert_eq!(
        w.flights.last().unwrap(),
        "done --if live --note the runners restarted on it"
    );

    let mut none = kit(); // every runner that runs was stopped by you: none restarts, so the item is done at once
    none.changed = names(&["runner/x.sh"]);
    none.restart_said = "stays stopped: pr-watch-bugs pr-watch-tools-runner".into();
    ToolsLand::land(&mut none, ITEM, BRANCH);
    assert!(none
        .says("  restart on the new files (stays stopped: pr-watch-bugs pr-watch-tools-runner)"));
    assert_eq!(
        none.flights.last().unwrap(),
        "done --note no runner to restart: each starts on the new files"
    );

    for (file, restarts) in [
        ("runner/prompt.md", true),
        ("run-queue.sh", false),
        ("devboard/hooks/register.tsx", false),
        ("devboard/hooks/reader/queue.ts", false),
        ("board-window/src/x.rs", false),
    ] {
        let mut board = kit(); // the runner's own files restart the runners; the plugin folder, where the TypeScript reader was, and the program's code do not
        board.changed = names(&[file]);
        ToolsLand::land(&mut board, ITEM, BRANCH);
        assert_eq!(board.has("restart"), restarts, "{file}");
    }

    let mut other = kit(); // tools files from another Mac come in at a pass: runner files among them restart the runners
    other.takes = vec![Taken {
        waits: String::new(),
        moved: names(&["runner/prompt.md"]),
        behind: 0,
    }];
    ToolsLand::settle_live(&mut other);
    assert!(other.has("restart"));
    assert_eq!(
        other.flights.last().unwrap(),
        "done --if live --note no runner to restart: each starts on the new files"
    );
    let mut quiet = kit();
    ToolsLand::settle_live(&mut quiet);
    assert_eq!(
        (quiet.steps, quiet.flights),
        (
            names(&["take main"]),
            names(&["done --if live --note the runners restarted on it"])
        )
    );
}

#[test]
fn clone_waits_then_goes_live() {
    let waits = |why: &str, behind: u64| Taken {
        waits: why.into(),
        moved: vec![],
        behind,
    };
    let mut w = kit();
    w.takes = vec![waits("your edits to dev/devboard/x.ts in the clone", 1)];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert!(w.says("  the clone takes it later: your edits to dev/devboard/x.ts in the clone"));
    assert_eq!(
        w.flights.last().unwrap(),
        "live --note waits: your edits to dev/devboard/x.ts in the clone"
    );
    assert!(w.has("let go"), "the land lock goes: the item is on main");
    ToolsLand::settle_live(&mut w);
    assert_eq!(
        w.flights.last().unwrap(),
        "done --if live --note the board reloads by itself"
    );

    let mut c = kit(); // the wait is written with its why and how far behind, told to pr-watch-dev once, removed once it has main
    c.takes = vec![
        waits("the clone is not on main", 7),
        waits("the clone is not on main", 8),
        waits("your edits to dev/README.md in the clone", 9),
        Taken::default(),
    ];
    ToolsLand::settle_live(&mut c);
    assert_eq!(
        c.clone_row,
        Some(("the clone is not on main".into(), 7, true))
    );
    assert_eq!(
        c.told,
        ["Clone waits: the clone is not on main · 7 behind · since 14:23"]
    );
    ToolsLand::settle_live(&mut c); // the same why: nothing more told
    assert_eq!(c.told.len(), 1);
    ToolsLand::settle_live(&mut c); // a new why: told
    assert_eq!(
        c.told.last().unwrap(),
        "Clone waits: your edits to dev/README.md in the clone · 9 behind · since 14:23"
    );
    ToolsLand::settle_live(&mut c);
    assert_eq!(c.clone_row, None);

    let mut deaf = kit(); // a tell that did not go is tried again at the next pass
    deaf.tell_works = false;
    deaf.takes = vec![waits("x", 1), waits("x", 1)];
    ToolsLand::settle_live(&mut deaf);
    ToolsLand::settle_live(&mut deaf);
    assert_eq!(deaf.told.len(), 2);
}

#[test]
fn failed_check_one_fix_then_lands() {
    let mut w = kit();
    w.checks = vec![false, true];
    w.sessions = vec![ended("READY abc fix", "opus")];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert!(w.says("  check failed: (tests types)"));
    assert_eq!(
        w.tasks,
        [ToolsLand::fix_prompt(T, WT, ITEM, BRANCH, WHY, LOG)]
    );
    assert_eq!(w.retries, [false]);
    assert!(w.flights.contains(&format!(
        "check --note a fix session: {WHY} --failed tests, type check"
    )));
    assert!(w.landed());
    assert_eq!(
        CheckFailed::checks("x\nFAILED: tests types\ny\nFAILED: window\n"),
        "tests types window"
    ); // both runs
    assert_eq!(CheckFailed::what("the fix said no"), "check");

    let mut dirty = kit(); // what the fix session is told: files left uncommitted, five named at most
    dirty.dirty_files = names(&["a", "b", "c", "d", "e", "f"]);
    dirty.sessions = vec![ended("PARKED cannot", "opus")];
    ToolsLand::land(&mut dirty, ITEM, BRANCH);
    assert!(dirty.tasks[0].contains(
        "check failed there: uncommitted changes in the worktree: a b c d e (its output"
    ));
    assert!(!dirty.has("check"));

    let mut none = kit(); // or nothing committed: its branch has nothing to look at
    none.item_file = "/t/queue/tools/first-item.json".into();
    none.ahead_count = 0;
    none.sessions = vec![ended("FAILED fix · no idea", "opus")];
    ToolsLand::land(&mut none, ITEM, BRANCH);
    assert!(
        none.tasks[0].contains("check failed there: nothing was committed on tools/first-item (")
    );
    assert!(none.has(&format!("delete {BRANCH}")));
    assert_eq!(
        none.said.last().unwrap(),
        &format!("  parked \"{ITEM}\": the fix session says: fix · no idea")
    );

    let mut page = kit(); // a page test in the commit goes to the fix session as the check failure, and no check runs
    page.page_test_files = names(&["crates/prw/tests/testsuite/x.rs"]);
    page.sessions = vec![ended("PARKED cannot", "opus")];
    ToolsLand::land(&mut page, ITEM, BRANCH);
    assert!(page.tasks[0].contains("check failed there: a page test in a bug or tools commit: crates/prw/tests/testsuite/x.rs (its output"));
    assert!(!page.has("check"));
}

#[test]
fn still_failing_parks_with_log() {
    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.checks = vec![false, false];
    w.sessions = vec![ended("READY abc fix", "opus")];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    let why = format!("{WHY} after a fix session (log: {LOG})");
    assert_eq!(
        w.steps[w.steps.len() - 4..],
        [
            "keep left".to_string(),
            "drop tree".into(),
            format!("queue parked {ITEM} · {why}; its branch: {BRANCH}"),
            "drop tree".into()
        ]
    );
    assert!(w.says(&format!(
        "  parked \"{ITEM}\": {why} (its branch: {BRANCH})"
    )));
    assert_eq!(w.flights.last().unwrap(), "clear");
    assert!(
        !w.has("hold") && !w.has("push") && !w.has("take main"),
        "nothing is pushed: {:?}",
        w.steps
    );
    assert!(!w.has(&format!("delete {BRANCH}")), "the branch is kept");
}

#[test]
fn clash_goes_to_a_short_session_then_the_check() {
    let mut w = kit();
    w.on_main_now = false;
    w.clash = Some(names(&["a.ts"]));
    w.clash_settles = vec![Ok(())];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    let at = |step: &str| w.steps.iter().position(|s| s == step).unwrap();
    assert!(at("give up") < at("clash session") && at("clash session") < at("check"));
    assert!(w.landed());
    assert!(w.tasks.is_empty(), "no fix session");
    assert!(w.says("  rebased on main: wthead0"));
}

#[test]
fn clash_the_session_cannot_settle_parks() {
    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.on_main_now = false;
    w.clash = Some(names(&["a.ts", "b.ts"]));
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert!(w.has(&format!("queue parked {ITEM} · it clashes with main (a.ts b.ts) and the short session did not settle it: no result line; its branch: {BRANCH}")));
    assert!(w.has("clash session") && !w.has("check"));
    assert!(w.tasks.is_empty(), "no fix session");
}

#[test]
fn clash_session_failure_names_why_and_a_cut_waits() {
    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.on_main_now = false;
    w.clash = Some(names(&["a.ts"]));
    let mut cut = ended("", "sonnet");
    cut.limited = true;
    w.clash_settles = vec![
        Err(cut),
        Err(ended("FAILED rebase · both sides moved a.ts", "sonnet")),
    ];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert_eq!(w.slept, [1800]); // the cut waited, then the session ran again
    assert_eq!(w.count("clash session"), 2);
    assert!(w.has(&format!("queue parked {ITEM} · it clashes with main (a.ts) and the short session did not settle it: rebase · both sides moved a.ts; its branch: {BRANCH}")));
}

#[test]
fn clash_session_ready_but_not_on_main_says_so() {
    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.on_main_now = false;
    w.clash = Some(names(&["a.ts"]));
    w.clash_settles = vec![Err(ended("READY abc rebase", "sonnet"))];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert!(w.has(&format!("queue parked {ITEM} · it clashes with main (a.ts) and the short session did not settle it: its result is not on main; its branch: {BRANCH}")));
}

#[test]
fn settled_clash_checks_again_after_words_only() {
    let mut w = kit();
    w.mains = vec![true, false, false]; // first check on main; the push sees main moved; the next look rebases
    w.clash = Some(names(&["specs/x.md"]));
    w.since = vec![Some(names(&["specs/x.md"]))];
    w.clash_settles = vec![Ok(())];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert_eq!((w.count("clash session"), w.count("check")), (1, 2));
    assert!(
        !w.says("  no new check: since it passed, main gained only words or pr-watch's own files")
    );
    assert!(w.landed());
}

#[test]
fn clash_cases() {
    let mut moved = kit(); // main moved with no clash: rebased, said
    moved.on_main_now = false;
    ToolsLand::land(&mut moved, ITEM, BRANCH);
    assert_eq!(moved.said[0], "  rebased on main: wthead0");

    let mut version = kit(); // only the board's version clashes: main's bumped as the item bumped its own, checked, landed
    version.on_main_now = false;
    version.clash = Some(names(&[VersionClash::PLUGIN]));
    version.stages_now = [
        board("1.40.1", "The board."),
        board("1.42.0", "The board."),
        board("1.41.0", "The board."),
    ];
    ToolsLand::land(&mut version, ITEM, BRANCH);
    assert_eq!(version.settled, board("1.43.0", "The board."));
    assert!(version.landed());
    assert_eq!(version.said[..2], ["  only the board's version clashed with main: 1.42.0 bumped to 1.43.0, as the item bumped its own".to_string(), "  rebased on main: wthead0".into()]);
    let at = |step: &str| version.steps.iter().position(|s| s == step).unwrap();
    assert!(at(&format!("settle {}", VersionClash::PLUGIN)) < at("check"));
    assert!(!version.has("clash session"));

    let mut about = kit(); // the description clashes too: parked, the rebase given up
    about.item_file = "/t/queue/tools/first-item.json".into();
    about.on_main_now = false;
    about.clash = Some(names(&[VersionClash::PLUGIN]));
    about.stages_now = [
        board("1.40.1", "The board."),
        board("1.42.0", "Main."),
        board("1.41.0", "Item."),
    ];
    ToolsLand::land(&mut about, ITEM, BRANCH);
    assert!(about.has(&format!("queue parked {ITEM} · it clashes with main ({}) and the short session did not settle it: no result line; its branch: {BRANCH}", VersionClash::PLUGIN)));
    assert!(about.has("clash session") && !about.has(&format!("settle {}", VersionClash::PLUGIN)));
}

#[test]
fn main_moved_before_push_checks_again() {
    let mut w = kit();
    w.mains = vec![true, false, false]; // the check's look, then the push's: main moved; the next look too
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert_eq!((w.count("check"), w.count("push")), (2, 1));
    let at = |step: &str| w.steps.iter().position(|s| s == step).unwrap();
    assert!(at("rebase") > at("check"), "rebased between the two checks");
    assert_eq!(
        w.steps
            .iter()
            .filter(|s| *s == "hold" || *s == "let go")
            .count(),
        4,
        "the land lock is let go before the new check: {:?}",
        w.steps
    );
    assert!(w.landed());

    let mut blind = kit(); // git failed to say what changed since the check passed: checked again
    blind.mains = vec![true, false];
    blind.since = vec![None];
    ToolsLand::land(&mut blind, ITEM, BRANCH);
    assert_eq!(blind.count("check"), 2);
}

#[test]
fn words_only_no_new_check() {
    let words = names(&[
        "work.md",
        "specs/x.md",
        "mockups/z.html",
        "memory/a.md",
        "runner/charter.md",
    ]);
    let mut w = kit();
    w.mains = vec![true, false];
    w.since = vec![Some(words.clone())];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert_eq!(w.count("check"), 1);
    assert!(w.landed());
    assert!(
        w.says("  no new check: since it passed, main gained only words or pr-watch's own files")
    );

    assert!(ToolsLand::notes_only(&words) && ToolsLand::notes_only(&[]));
    for code in [
        "runner/x.ts",
        "devboard/work.md",
        "work.md.bak",
        "runner/charter.mdx",
        "specsheet.md",
        "README.md",
    ] {
        assert!(!ToolsLand::notes_only(&names(&["work.md", code])), "{code}");
    }

    let mut first = kit(); // the first check always runs, words only or not
    first.on_main_now = false;
    first.since = vec![Some(names(&["work.md"]))];
    ToolsLand::land(&mut first, ITEM, BRANCH);
    assert_eq!(first.count("check"), 1);

    let mut fixed = kit(); // passed; main gained code: failed; fixed: checked, words or not
    fixed.checks = vec![true, false, true];
    fixed.mains = vec![true, false];
    fixed.sessions = vec![ended("READY abc fix", "opus")];
    fixed.since = vec![Some(names(&["runner/x.ts"])), Some(vec![])];
    ToolsLand::land(&mut fixed, ITEM, BRANCH);
    assert_eq!((fixed.count("check"), fixed.tasks.len()), (3, 1));
}

#[test]
fn push_waits_for_github() {
    let mut w = kit();
    w.pushes = vec![false, false, true];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert_eq!(
        w.said
            .iter()
            .filter(|line| line.starts_with("  push failed"))
            .collect::<Vec<_>>(),
        ["  push failed (GitHub not reachable?): trying again every 1 min"]
    );
    assert_eq!(w.slept, [60, 120]);
    assert_eq!(w.count("hold ship"), w.count("let go ship"));
    assert!(w.landed());
}

#[test]
fn opus_fix_then_no_third() {
    for first in [
        ended("READY abc fix", "sonnet"),
        ended("PARKED not sure", "sonnet"),
        ended("", "sonnet"),
    ] {
        let mut w = kit(); // a fix on a cheaper model that leaves the check failing, or does not finish: one more on Opus, high
        let said = first.result.clone();
        w.checks = if said.starts_with("READY") {
            vec![false, false, true]
        } else {
            vec![false, true]
        };
        w.sessions = vec![first, ended("READY abd fix", "opus")];
        ToolsLand::land(&mut w, ITEM, BRANCH);
        assert_eq!(w.retries, [false, true], "{said}");
        assert!(w.has("push"), "{said}");
        assert!(
            w.flights.contains(&format!(
                "check --note one more fix session, on Opus: {WHY} --failed tests, type check"
            )),
            "{said}"
        );
        assert_eq!(
            w.count("clean tree"),
            1,
            "{said}: the Opus fix starts from the commit"
        );
    }

    let mut w = kit(); // the Opus fix leaves it failing too: parked, no third fix
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.checks = vec![false, false, false];
    w.sessions = vec![
        ended("READY abc fix", "sonnet"),
        ended("READY abd fix", "opus"),
    ];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert_eq!(w.retries.len(), 2);
    assert!(w.steps.iter().any(|s| s.starts_with("queue parked")) && !w.has("push"));

    let mut opus = kit(); // a fix that ran on Opus: parked after it
    opus.checks = vec![false, false];
    opus.sessions = vec![ended("READY abc fix", "opus")];
    ToolsLand::land(&mut opus, ITEM, BRANCH);
    assert_eq!(opus.retries, [false]);

    let mut silent = kit(); // a fix session on Opus that did not finish parks
    silent.item_file = "/t/queue/tools/first-item.json".into();
    silent.checks = vec![false];
    ToolsLand::land(&mut silent, ITEM, BRANCH);
    assert_eq!(silent.said.last().unwrap(), &format!("  parked \"{ITEM}\": the fix session did not finish (no result line) (its branch: {BRANCH})"));
}

#[test]
fn fix_cut_off_checks_again() {
    let cut = |change: fn(&mut End)| {
        let mut w = kit();
        let mut end = ended("", "sonnet");
        change(&mut end);
        w.checks = vec![false, false];
        w.sessions = vec![end, ended("READY abc fix", "opus")];
        ToolsLand::land(&mut w, ITEM, BRANCH);
        assert!(w.landed(), "the second session's fix passed: {:?}", w.steps);
        assert_eq!(w.retries, [false, false], "no Opus retry after a cut");
        assert!(
            !w.steps.iter().any(|s| s.starts_with("queue parked"))
                && !w.said.iter().any(|line| line.contains("parked")),
            "no park"
        );
        w
    };
    let limited = cut(|end| {
        end.limited = true;
        end.limit_wait = LimitWait {
            seconds: 1500,
            again: "again at 20:51 (the limit resets 20:50)".into(),
        };
    });
    assert!(limited.says("  the usage limit stopped the fix session: the check again at 20:51 (the limit resets 20:50)"));
    assert_eq!(limited.slept, [1500]);
    let offline = cut(|end| end.offline = true);
    assert!(offline.says("  the fix session was cut off (the network): the check again in 30 min"));
    assert_eq!((offline.slept, CUT_WAIT), (vec![1800], 1800));
    let credit = cut(|end| end.credit = true);
    assert!(credit.says("  the API credit ran out in the fix session: the check again in 30 min"));
    assert_eq!(credit.slept, [1800]);
    let login = cut(|end| end.login = true);
    assert!(login.says("  the fix session was cut off (the login): the check again once it works"));
    assert!(login.slept.is_empty(), "the login wait holds its start");
}

#[test]
fn queue_done_or_part() {
    let mut done = kit();
    ToolsLand::land(&mut done, ITEM, BRANCH);
    assert!(done.has(&format!("queue done {ITEM} wthead0")));

    let mut part = kit(); // a part built: the new text in its part file replaces the item, with the commit's sha
    part.part = format!("**{ITEM}** *(S · bug)* Part 1 built.");
    ToolsLand::land(&mut part, ITEM, BRANCH);
    assert!(part.has(&format!(
        "queue part {ITEM} /t/state/items/tools-x.item wthead0"
    )));
    assert!(!part.steps.iter().any(|s| s.starts_with("queue done")));
    assert_eq!(part.part, "", "the part file is gone once used");

    let mut stay = kit(); // two parts left and no part text: it stays queued, done is never called
    stay.text = "**X** *(S · bug)* Built in 3 parts.\nPart 1 built 2026-11-03: a.\n".into();
    ToolsLand::land(&mut stay, ITEM, BRANCH);
    assert!(!stay.steps.iter().any(|s| s.starts_with("queue ")));
    assert!(stay.says(&format!(
        "  \"{ITEM}\" has parts left and its build wrote no part text: it stays queued"
    )));
    assert!(stay.has("take main"));

    let mut closes = kit(); // one part left and no part text: this build was the last part, the item is done
    closes.text =
        "**X** *(S · bug)* Built in 3 parts.\nPart 1 built 2026-11-03: a.\nPart 2 built: b.\n"
            .into();
    ToolsLand::land(&mut closes, ITEM, BRANCH);
    assert!(closes.has(&format!("queue done {ITEM} wthead0")));
    assert!(!closes.said.iter().any(|line| line.contains("stays queued")));

    let mut last = kit(); // every part built: closed
    last.text = "**X** *(S · bug)* Built in 2 parts.\nPart 1 built: a.\nPart 2 built: b.\n".into();
    ToolsLand::land(&mut last, ITEM, BRANCH);
    assert!(last.has(&format!("queue done {ITEM} wthead0")));

    let mut refused = kit(); // a queue folder that does not take the change is said, the landing goes on
    refused.queue_saves = false;
    ToolsLand::land(&mut refused, ITEM, BRANCH);
    assert!(refused.says(&format!(
        "  the queue folder did not take \"{ITEM}\" (see queue.log): it stays queued"
    )));
    assert!(refused.has("take main") && refused.has("let go"));
}

#[test]
fn a_part_commit_gets_its_subject_and_body() {
    let text = "**First item: more** *(S · bug)* Built in 4 parts.\nPart 1 built 2026-11-03: a.\nPart 2 built 2026-11-04: the second thing. Then more.\n";
    let mut part = kit(); // the session wrote the whole title
    part.message = "First item: more\n\nChanged it.".into();
    part.part = text.into();
    ToolsLand::land(&mut part, ITEM, BRANCH);
    let said = "reword First item, part 2: the second thing||Part 2 of 4.||Changed it.";
    assert!(part.has(said), "{:?}", part.steps);
    let at = |s: &str| part.steps.iter().position(|x| x == s).unwrap();
    assert!(at(said) < at("push"), "the subject is set before the push");

    let mut again = kit(); // a rerun on the result changes nothing
    again.message = "First item, part 2: the second thing\n\nPart 2 of 4.\n\nChanged it.".into();
    again.part = text.into();
    ToolsLand::land(&mut again, ITEM, BRANCH);
    assert!(!again.steps.iter().any(|s| s.starts_with("reword")));

    let mut none = kit(); // an item with no parts, and a part with no "built" line, keep the session's message
    none.message = "First item\n\nChanged it.".into();
    none.part = "**First item** *(S · bug)* Done.".into();
    ToolsLand::land(&mut none, ITEM, BRANCH);
    let mut bare = kit();
    bare.message = "First item: more\n\nChanged it.".into();
    bare.part = "**First item: more** *(S · bug)* Built in 4 parts.\nPart 1 built.\n".into();
    ToolsLand::land(&mut bare, ITEM, BRANCH);
    assert!(![&none, &bare]
        .iter()
        .any(|k| k.steps.iter().any(|s| s.starts_with("reword"))));
}

#[test]
fn park_with_and_without_file() {
    let parked = |change: fn(&mut Kit)| {
        let mut w = kit();
        w.checks = vec![false];
        w.sessions = vec![ended("PARKED not now", "opus")];
        change(&mut w);
        ToolsLand::land(&mut w, ITEM, BRANCH);
        assert!(
            !w.has("push") && !w.has("hold"),
            "nothing pushed: {:?}",
            w.steps
        );
        w
    };
    let with = parked(|w| w.item_file = "/t/queue/tools/first-item.json".into());
    let parks: Vec<&String> = with
        .steps
        .iter()
        .filter(|s| s.starts_with("queue parked"))
        .collect();
    assert_eq!(
        parks,
        [&format!(
            "queue parked {ITEM} · the fix session says: not now; its branch: {BRANCH}"
        )]
    );
    assert_eq!(with.steps.last().unwrap(), "drop tree");

    let refused = parked(|w| {
        w.item_file = "/t/queue/tools/first-item.json".into();
        w.queue_saves = false;
    });
    assert!(refused.says(&format!(
        "  the queue folder did not park \"{ITEM}\" (see queue.log): it stays queued"
    )));

    let without = parked(|_| {});
    assert!(without.says(&format!("  park: no item \"{ITEM}\" in the queue folder")));
    assert!(!without.steps.iter().any(|s| s.starts_with("queue parked")));
}

#[test]
fn version_bump_table() {
    assert_eq!(VersionClash::bump_of("1.40.1", "1.41.0"), Some(1));
    assert_eq!(VersionClash::bump_of("1.40.1", "1.40.2"), Some(2));
    assert_eq!(VersionClash::bump_of("1.40.1", "2.0.0"), Some(0));
    for (from, to) in [
        ("1.41.0", "1.40.1"),
        ("1.40.1", "1.40.1"),
        ("", "1.0.0"),
        ("1.0", "1.1"),
    ] {
        assert_eq!(VersionClash::bump_of(from, to), None, "{from} to {to}");
    }
    assert_eq!(VersionClash::bumped("1.42.0", 1), "1.43.0");
    assert_eq!(VersionClash::bumped("1.42.0", 2), "1.42.1");
    assert_eq!(VersionClash::bumped("1.42.3", 0), "2.0.0");
}

#[test]
fn version_settles_at_most_50() {
    let mut w = kit(); // a rebase that stops on the version over and over is given up
    w.clash = Some(names(&[VersionClash::PLUGIN]));
    w.clash_after = Some(names(&[VersionClash::PLUGIN]));
    w.stages_now = [
        board("1.40.1", "The board."),
        board("1.42.0", "The board."),
        board("1.41.0", "The board."),
    ];
    assert_eq!(
        VersionClash::rebase_settled(&mut w),
        Some(names(&[VersionClash::PLUGIN]))
    );
    assert_eq!(
        w.count(&format!("settle {}", VersionClash::PLUGIN)),
        VersionClash::SETTLES
    );
    assert_eq!(w.steps.last().unwrap(), "give up");
}

/// A made-up check in a temp folder: each run's exit status comes from `results`, and it prints what the check prints
struct Runs {
    log: PathBuf,
    results: Vec<i32>,
    failing: &'static str,
    runs: Vec<String>,
    flakes: Vec<String>,
}

impl Runs {
    fn of(name: &str, results: &[i32], failing: &'static str) -> Runs {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("checkparts-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Runs {
            log: dir.join("check.log"),
            results: results.to_vec(),
            failing,
            runs: vec![],
            flakes: vec![],
        }
    }

    fn go(&mut self, parts: &[&str]) -> bool {
        let (log, failing) = (self.log.clone(), self.failing);
        let (results, runs, flakes) = (&mut self.results, &mut self.runs, &mut self.flakes);
        let mut run = |parts: &[String], to: &Path, append: bool| {
            let status = next(results).unwrap_or(0);
            runs.push(parts.join(" "));
            let was = if append {
                fs::read_to_string(to).unwrap_or_default()
            } else {
                String::new()
            };
            fs::write(
                to,
                was + &if status == 0 {
                    "ALL BOARD CHECKS PASSED\n".to_string()
                } else {
                    format!("FAILED: {failing}\n")
                },
            )
            .unwrap();
            status
        };
        CheckParts::run(&mut run, parts, &log, false, &mut |parts| {
            flakes.push(parts.join(" "))
        })
    }
}

#[test]
fn rerun_passes_alone_is_flaky() {
    let mut once = Runs::of("once", &[0], "tests strings");
    assert!(once.go(&["tests", "strings"]));
    assert_eq!(once.runs, ["tests strings"]);
    assert!(once.flakes.is_empty());

    let mut w = Runs::of("flaky", &[1, 0], "tests strings"); // fails, then passes alone: the check passes and the parts are named
    assert!(w.go(&["tests", "types", "strings"]));
    assert_eq!(w.runs, ["tests types strings", "tests strings"]);
    assert_eq!(w.flakes, ["tests strings"]);
    let log = fs::read_to_string(&w.log).unwrap();
    assert_eq!(
        log,
        format!(
            "FAILED: tests strings\nrerunning tests strings alone (see {}.rerun)\n",
            w.log.display()
        )
    );
    assert_eq!(
        fs::read_to_string(format!("{}.rerun", w.log.display())).unwrap(),
        "ALL BOARD CHECKS PASSED\n"
    );

    let mut window = Runs::of("window", &[1, 0], "nothing it names"); // one part alone is rerun whatever the log names
    assert!(window.go(&["window"]));
    assert_eq!(window.flakes, ["window"]);
}

#[test]
fn rerun_fails_twice_fails() {
    let mut w = Runs::of("twice", &[1, 1], "tests strings");
    assert!(!w.go(&["tests", "strings"]));
    assert!(w.flakes.is_empty());
    assert!(
        fs::read_to_string(&w.log)
            .unwrap()
            .contains("FAILED: tests strings"),
        "the first log keeps it"
    );

    let mut left = Runs::of("left", &[1], "tests-left-behind"); // a failure that names no part is not rerun
    assert!(!left.go(&["tests", "strings"]));
    assert_eq!(left.runs.len(), 1);
    assert!(CheckParts::failed("FAILED: tests-left-behind").is_empty());
    assert_eq!(
        CheckParts::failed("FAILED: tests\nok\nFAILED: types window\n"),
        ["types", "window"]
    );
}

#[test]
fn a_stopped_fix_session_does_not_retry_or_park_again() {
    let mut w = kit();
    w.parked = true;
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.checks = vec![false];
    w.sessions = vec![End::stopped("/t/sessions/a.txt".into())];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert_eq!(w.items, [ITEM]);
    assert_eq!(w.retries, [false]);
    assert!(
        !w.steps.iter().any(|s| s.starts_with("queue parked")),
        "{:?}",
        w.steps
    );
    assert!(!w.has("push") && w.has("drop tree"), "{:?}", w.steps);
    assert_eq!(w.flights.last().unwrap(), "clear");
    assert!(
        !w.says("  the fix session did not finish: one more, on Opus, high"),
        "{:?}",
        w.said
    );
}

#[test]
fn a_stopped_fix_session_of_an_item_still_queued_parks_it_with_its_branch() {
    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.checks = vec![false];
    w.sessions = vec![End::stopped("/t/sessions/a.txt".into())];
    ToolsLand::land(&mut w, ITEM, BRANCH);
    assert!(w.steps.iter().any(|s| s.starts_with("queue parked") && s.ends_with(&format!("its branch: {BRANCH}"))), "{:?}", w.steps);
    assert!(
        !w.has(&format!("delete {BRANCH}")) && !w.has("push"),
        "{:?}",
        w.steps
    );
}
