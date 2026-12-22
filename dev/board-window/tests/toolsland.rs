use prw_dev::session::end::Cutoff;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::End;
use prw_dev::ship::devchecks::CheckParts;
use prw_dev::ship::taken::Taken;
use prw_dev::ship::train::TrainResult;
use prw_dev::toolsland::checkfailed::CheckFailed;
use prw_dev::toolsland::clock::Clock;
use prw_dev::toolsland::git::Git;
use prw_dev::toolsland::queue::{LandQueue, PartWords};
use prw_dev::toolsland::rebase::LandRebase;
use prw_dev::toolsland::run::LandRun;
use prw_dev::toolsland::unkept::Unkept;
use prw_dev::toolsland::{ToolsLand, CUT_WAIT};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

const T: &str = "/c/pr-watch/dev";
const WT: &str = "/c/pr-watch-work/tools";
const ITEM: &str = "First item.";
const BRANCH: &str = "tools/first-item";
const LOG: &str = "/c/pr-watch/dev/sessions/tools-check-first-item.log";
const WHY: &str = "the check failed (tests types)";

struct QueueState {
    parked: bool,
    saves: bool,
}

struct Kit {
    steps: Vec<String>,
    said: Vec<String>,
    flights: Vec<String>,
    tasks: Vec<String>,
    items: Vec<String>,
    retries: Vec<bool>,
    slept: Vec<u64>,
    sleep_waits: Vec<Option<prw_dev::standing::WaitWhy>>,
    ship_held_in_sleep: Vec<bool>,
    part: String,
    queue: QueueState,
    text: String,
    item_file: String,
    sessions: Vec<End>,
    checks: Vec<bool>,
    failed_log: String,
    passed: bool,
    branch: String,
    dirty_files: Vec<String>,
    ahead_count: Option<u64>,
    counts: Vec<Option<u64>>,
    kept: Vec<String>,
    on_main_now: bool,
    clash: Option<Vec<String>>,
    clash_settles: Vec<Result<(), End>>,
    mains: Vec<bool>,
    pushes: Vec<bool>,
    takes: Vec<Taken>,
    page_test_files: Vec<String>,
    since: Vec<Option<Vec<String>>>,
    message: String,
    joined: Option<String>,
    train: Vec<TrainResult>,
    unkept: Option<Unkept>,
}

fn kit() -> Kit {
    Kit {
        steps: vec![],
        said: vec![],
        flights: vec![],
        tasks: vec![],
        items: vec![],
        retries: vec![],
        slept: vec![],
        sleep_waits: vec![],
        ship_held_in_sleep: vec![],
        part: String::new(),
        queue: QueueState {
            parked: false,
            saves: true,
        },
        text: String::new(),
        item_file: String::new(),
        sessions: vec![],
        checks: vec![],
        failed_log: "FAIL  tests\nFAILED: tests types\n".into(),
        passed: true,
        branch: String::new(),
        dirty_files: vec![],
        ahead_count: Some(1),
        counts: vec![],
        kept: vec![],
        on_main_now: true,
        clash: None,
        clash_settles: vec![],
        mains: vec![],
        pushes: vec![],
        takes: vec![],
        page_test_files: vec![],
        since: vec![Some(vec!["runner/x.ts".into()])],
        message: String::new(),
        joined: None,
        train: vec![],
        unkept: None,
    }
}

fn ended(result: &str, model: &str) -> End {
    let none = LimitWait {
        seconds: 1800,
        again: "again in 30 min".into(),
    };
    End {
        result: result.into(),
        answer: "/t/sessions/a.txt".into(),
        limited: false,
        offline: false,
        cutoff: Cutoff::default(),
        limit_wait: none,
        model: model.into(),
        stopped: false,
        ..End::default()
    }
}

fn next<T>(looks: &mut Vec<T>) -> Option<T> {
    (!looks.is_empty()).then(|| looks.remove(0))
}

fn names(files: &[&str]) -> Vec<String> {
    files.iter().map(std::string::ToString::to_string).collect()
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

struct Roles(RefCell<Kit>);

impl std::ops::Deref for Roles {
    type Target = RefCell<Kit>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

fn with_land<R>(w: &mut Kit, f: impl FnOnce(&Roles, ToolsLand<'_>) -> R) -> R {
    let cell = Roles(RefCell::new(std::mem::replace(w, kit())));
    let out = f(&cell, ToolsLand::new(&cell, &cell, &cell, &cell, &cell));
    *w = cell.0.into_inner();
    out
}

fn land(w: &mut Kit, item: &str, branch: &str) {
    with_land(w, |_, t| t.land(item, branch));
}

fn settle_live(w: &mut Kit) {
    with_land(w, |_, t| t.settle_live());
}

impl Clock for Roles {
    fn sleep(&self, seconds: u64) {
        let wait = prw_dev::standing::current_path()
            .and_then(|p| prw_dev::standing::Standing::read(&p))
            .and_then(|s| s.waits.map(|w| w.why));
        let mut w = self.borrow_mut();
        w.slept.push(seconds);
        w.sleep_waits.push(wait);
        let held = w.count("hold ship") != w.count("let go ship");
        w.ship_held_in_sleep.push(held);
    }
}

impl Git for Roles {
    fn wt(&self) -> String {
        WT.into()
    }
    fn head(&self, dir: &str) -> String {
        if dir == WT {
            "wthead0000".into()
        } else {
            "main000000".into()
        }
    }
    fn fetch(&self) {}
    fn branch_now(&self) -> String {
        self.borrow().branch.clone()
    }
    fn checkout_branch(&self, branch: &str) {
        let mut w = self.borrow_mut();
        w.step(format!("checkout {branch}"));
        w.branch = branch.into();
    }
    fn dirty(&self) -> Vec<String> {
        self.borrow().dirty_files.clone()
    }
    fn ahead(&self, _branch: &str) -> Option<u64> {
        let mut w = self.borrow_mut();
        let ahead_count = w.ahead_count;
        next(&mut w.counts).unwrap_or(ahead_count)
    }
    fn on_main(&self) -> bool {
        let mut w = self.borrow_mut();
        let on_main_now = w.on_main_now;
        next(&mut w.mains).unwrap_or(on_main_now)
    }
    fn message(&self) -> String {
        self.borrow().message.clone()
    }
    fn reword(&self, message: &str) {
        let mut w = self.borrow_mut();
        w.step(format!("reword {}", message.replace('\n', "|")));
        w.message = message.into();
    }
    fn push(&self) -> bool {
        let mut w = self.borrow_mut();
        let went = next(&mut w.pushes).unwrap_or(true);
        w.step(if went { "push" } else { "push failed" }.into());
        went
    }
    fn changed_since(&self, _sha: &str) -> Option<Vec<String>> {
        let mut w = self.borrow_mut();
        if w.since.len() > 1 {
            w.since.remove(0)
        } else {
            w.since[0].clone()
        }
    }
    fn drop_tree(&self, branch: &str) {
        self.borrow_mut().step(if branch.is_empty() {
            "drop tree".into()
        } else {
            format!("drop tree {branch}")
        });
    }
    fn clean_tree(&self) {
        self.borrow_mut().step("clean tree".into());
    }
    fn delete_branch(&self, branch: &str) {
        self.borrow_mut().step(format!("delete {branch}"));
    }
}

impl LandQueue for Roles {
    fn item_path(&self, _item: &str) -> String {
        self.borrow().item_file.clone()
    }
    fn part_path(&self, _item: &str) -> String {
        "/t/state/items/tools-x.item".into()
    }
    fn item_parked(&self, _item: &str) -> bool {
        self.borrow().queue.parked
    }
    fn drop_part(&self, _item: &str) {
        self.borrow_mut().part.clear();
    }
    fn joined(&self, _item: &str) -> Option<String> {
        self.borrow().joined.clone()
    }
    fn drop_joined(&self, _item: &str) {
        self.borrow_mut().joined = None;
    }
    fn close_joins(&self, _item: &str) -> Option<String> {
        let mut w = self.borrow_mut();
        if w.joined.is_none() {
            w.step("close joins".into());
        }
        w.joined.clone()
    }
    fn open_joins(&self, _item: &str) {
        self.borrow_mut().step("open joins".into());
    }
    fn item_text(&self, _item: &str) -> String {
        self.borrow().text.clone()
    }
    fn queue_done(&self, item: &str, sha: &str) -> bool {
        let mut w = self.borrow_mut();
        w.step(format!("queue done {item} {sha}"));
        w.queue.saves
    }
    fn queue_part(&self, item: &str, file: &str, sha: &str) -> PartWords {
        let mut w = self.borrow_mut();
        w.step(format!("queue part {item} {file} {sha}"));
        if w.queue.saves {
            PartWords::In
        } else {
            PartWords::NotTaken
        }
    }
    fn queue_parked(&self, item: &str, why: &str) -> bool {
        let mut w = self.borrow_mut();
        w.step(format!("queue parked {item} · {why}"));
        w.queue.saves
    }
    fn keep_parked(&self, item: &str, branch: &str) {
        self.borrow_mut().kept.push(format!("{item} {branch}"));
    }
}

impl LandRun for Roles {
    fn t(&self) -> String {
        T.into()
    }
    fn say(&self, line: &str) {
        self.borrow_mut().said.push(line.into());
    }
    fn disk_free(&self) -> f64 {
        if self.borrow().slept.is_empty() {
            3.0
        } else {
            40.0
        }
    }
    fn flight(&self, args: &[&str]) {
        self.borrow_mut().flights.push(args.join(" "));
    }
    fn session(&self, task: &str, label: &str, item: &str, retry: bool) -> End {
        let mut w = self.borrow_mut();
        w.step(format!("session {label}"));
        w.tasks.push(task.into());
        w.items.push(item.into());
        w.retries.push(retry);
        next(&mut w.sessions).unwrap_or_else(|| ended("", "opus"))
    }
    fn read(&self, path: &str) -> String {
        let w = self.borrow();
        if std::path::Path::new(path)
            .extension()
            .is_some_and(|e| e == "item")
        {
            return w.part.clone();
        }
        if w.passed {
            "ok    tests\nALL BOARD CHECKS PASSED (fake)\n".into()
        } else {
            w.failed_log.clone()
        }
    }
    fn page_tests(&self) -> Vec<String> {
        self.borrow().page_test_files.clone()
    }
    fn drop_ignored(&self) {
        self.borrow_mut().step("drop ignored".into());
    }
    fn check(&self, _log: &str) -> bool {
        let mut w = self.borrow_mut();
        w.step("check".into());
        w.passed = next(&mut w.checks).unwrap_or(true);
        w.passed
    }
    fn hold(&self) {
        self.borrow_mut().step("hold".into());
    }
    fn let_go(&self) {
        self.borrow_mut().step("let go".into());
    }
    fn hold_ship(&self) {
        self.borrow_mut().step("hold ship".into());
    }
    fn let_go_ship(&self) {
        self.borrow_mut().step("let go ship".into());
    }
    fn keep_left(&self) -> Result<(), Unkept> {
        let mut w = self.borrow_mut();
        w.step("keep left".into());
        w.unkept.take().map_or(Ok(()), Err)
    }
    fn train_land(&self, _item: &str, _branch: &str, sha: &str) -> Option<TrainResult> {
        let mut w = self.borrow_mut();
        let res = next(&mut w.train)?;
        w.step(format!("train land {sha}"));
        Some(res)
    }
}

impl LandRebase for Roles {
    fn take_main(&self) -> Taken {
        let mut w = self.borrow_mut();
        let take = next(&mut w.takes).unwrap_or_default();
        w.step(match &take {
            Taken::Live => "take main".into(),
            Taken::Busy => "take main busy".into(),
            Taken::Waits { why, .. } => format!("take main waits: {why}"),
        });
        take
    }
    fn rebase_on_main(&self) -> Option<Vec<String>> {
        let mut w = self.borrow_mut();
        w.step("rebase".into());
        if w.clash.is_none() {
            w.on_main_now = true;
        }
        w.clash.clone()
    }
    fn give_up(&self) {
        self.borrow_mut().step("give up".into());
    }
    fn settle_clash(&self, _branch: &str) -> Result<(), End> {
        let mut w = self.borrow_mut();
        w.step("clash session".into());
        let settled = next(&mut w.clash_settles).unwrap_or_else(|| Err(ended("", "sonnet")));
        if settled.is_ok() {
            w.clash = None;
            w.on_main_now = true;
        }
        settled
    }
}

#[test]
fn passes_and_lands() {
    let mut w = kit();
    land(&mut w, ITEM, BRANCH);
    let steps = [
        &format!("checkout {BRANCH}"),
        "drop ignored",
        "check",
        "hold",
        "close joins",
        "hold ship",
        "push",
        "let go ship",
        &format!("queue done {ITEM} wthead0"),
        "open joins",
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
            "done --note live in the clone"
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
fn a_settle_with_no_landing_ends_only_a_row_that_waits_for_the_clone() {
    let mut quiet = kit();
    settle_live(&mut quiet);
    assert_eq!(
        (quiet.steps, quiet.flights),
        (
            names(&["take main"]),
            names(&["done --if live --note live in the clone"])
        )
    );
}

#[test]
fn clone_waits_then_goes_live() {
    let mut w = kit();
    w.takes = vec![Taken::Waits {
        why: "your edits to dev/devboard/x.ts in the clone".into(),
        behind: 1,
    }];
    land(&mut w, ITEM, BRANCH);
    assert!(w.says("  the clone takes it later: your edits to dev/devboard/x.ts in the clone"));
    assert_eq!(
        w.flights.last().unwrap(),
        "live --note waits: your edits to dev/devboard/x.ts in the clone"
    );
    assert!(w.has("let go"), "the land lock goes: the item is on main");
    settle_live(&mut w);
    assert_eq!(
        w.flights.last().unwrap(),
        "done --if live --note live in the clone"
    );
}

#[test]
fn a_clone_another_lane_updates_keeps_the_landed_row_live_until_a_settle_sees_main_there() {
    let mut w = kit();
    w.takes = vec![Taken::Busy, Taken::Busy];
    land(&mut w, ITEM, BRANCH);
    let waits = "live --note waits: another lane brings main into it now";
    assert_eq!(w.flights.last().unwrap(), waits);
    settle_live(&mut w);
    assert_eq!(w.flights.last().unwrap(), waits, "still not there");
    settle_live(&mut w);
    assert_eq!(
        w.flights.last().unwrap(),
        "done --if live --note live in the clone"
    );
}

#[test]
fn a_check_on_a_full_disk_waits_for_room_with_no_fix_session() {
    let mut w = kit();
    w.checks = vec![false, true];
    w.failed_log = "ld: write() failed, errno=28 (No space left on device)\n".into();
    land(&mut w, ITEM, BRANCH);
    assert!(w.says("  disk full, main disk 3 GB free: checked again when there is room"));
    assert!(w.tasks.is_empty(), "{:?}", w.tasks);
    assert_eq!(w.slept, [120]);
    assert!(w.landed());
}

#[test]
fn a_new_part_after_a_passed_check_gets_a_session_then_the_check_again() {
    let mut w = kit();
    w.joined = Some("Pass a repeat too.".into());
    w.sessions = vec![ended("READY abc join", "sonnet")];
    land(&mut w, ITEM, BRANCH);
    let [task] = w.tasks.as_slice() else {
        panic!("one session: {:?}", w.tasks)
    };
    assert!(
        task.contains("a new part joined: Pass a repeat too.; build it"),
        "{task}"
    );
    assert!(w.says("  new part joins First item. in its check: a build session on its branch, then the check again"));
    assert_eq!(w.count("check"), 2);
    assert_eq!(w.count(&format!("queue done {ITEM} wthead0")), 1);
    assert!(w.joined.is_none() && w.landed());
}

#[test]
fn no_new_yes_is_taken_from_before_the_push_until_the_queue_move() {
    let mut w = kit();
    land(&mut w, ITEM, BRANCH);
    let at = |start: &str| {
        w.steps
            .iter()
            .position(|s| s.starts_with(start))
            .unwrap_or_else(|| panic!("no step {start}: {:?}", w.steps))
    };
    assert!(
        at("hold") < at("close joins")
            && at("close joins") < at("push")
            && at("queue done") < at("open joins"),
        "{:?}",
        w.steps
    );
}

#[test]
fn failed_check_one_fix_then_lands() {
    let mut w = kit();
    w.checks = vec![false, true];
    w.sessions = vec![ended("READY abc fix", "opus")];
    land(&mut w, ITEM, BRANCH);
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
    );
    assert_eq!(CheckFailed::what("the fix said no"), "check");

    let mut dirty = kit();
    dirty.dirty_files = names(&["a", "b", "c", "d", "e", "f"]);
    dirty.sessions = vec![ended("PARKED cannot", "opus")];
    land(&mut dirty, ITEM, BRANCH);
    assert!(dirty.tasks[0].contains(
        "check failed there: uncommitted changes in the worktree: a b c d e (its output"
    ));
    assert!(!dirty.has("check"));

    let mut none = kit();
    none.item_file = "/t/queue/tools/first-item.json".into();
    none.ahead_count = Some(0);
    none.sessions = vec![ended("FAILED fix · no idea", "opus")];
    land(&mut none, ITEM, BRANCH);
    assert!(
        none.tasks[0].contains("check failed there: nothing was committed on tools/first-item (")
    );
    assert!(none.has(&format!("delete {BRANCH}")));
    assert_eq!(
        none.said.last().unwrap(),
        &format!("  parked \"{ITEM}\": the fix session says: fix · no idea")
    );

    let mut page = kit();
    page.page_test_files = names(&["crates/prw/tests/testsuite/x.rs"]);
    page.sessions = vec![ended("PARKED cannot", "opus")];
    land(&mut page, ITEM, BRANCH);
    assert!(page.tasks[0].contains("check failed there: a page test in a bug or tools commit: crates/prw/tests/testsuite/x.rs (its output"));
    assert!(!page.has("check"));
}

#[test]
fn still_failing_parks_with_log() {
    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.checks = vec![false, false];
    w.sessions = vec![ended("READY abc fix", "opus")];
    land(&mut w, ITEM, BRANCH);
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
fn a_clash_in_any_one_file_goes_to_a_short_session_then_the_check() {
    for file in ["a.ts", "devboard/.claude-plugin/plugin.json"] {
        let mut w = kit();
        w.on_main_now = false;
        w.clash = Some(names(&[file]));
        w.clash_settles = vec![Ok(())];
        land(&mut w, ITEM, BRANCH);
        let clash = w.steps.iter().position(|s| s == "rebase").unwrap();
        assert_eq!(
            w.steps[clash..clash + 3],
            ["rebase", "give up", "clash session"],
            "{file}"
        );
        assert_eq!(w.count("check"), 1, "{file}");
        assert!(w.landed(), "{file}");
        assert!(w.tasks.is_empty(), "no fix session: {file}");
        assert!(w.says("  rebased on main: wthead0"), "{file}");
    }
}

#[test]
fn clash_the_session_cannot_settle_parks() {
    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.on_main_now = false;
    w.clash = Some(names(&["a.ts", "b.ts"]));
    land(&mut w, ITEM, BRANCH);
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
    land(&mut w, ITEM, BRANCH);
    assert_eq!(w.slept, [1800]);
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
    land(&mut w, ITEM, BRANCH);
    assert!(w.has(&format!("queue parked {ITEM} · it clashes with main (a.ts) and the short session did not settle it: its result is not on main; its branch: {BRANCH}")));
}

#[test]
fn settled_clash_checks_again_after_words_only() {
    let mut w = kit();
    w.mains = vec![true, false, false];
    w.clash = Some(names(&["specs/x.md"]));
    w.since = vec![Some(names(&["specs/x.md"]))];
    w.clash_settles = vec![Ok(())];
    land(&mut w, ITEM, BRANCH);
    assert_eq!((w.count("clash session"), w.count("check")), (1, 2));
    assert!(
        !w.says("  no new check: since it passed, main gained only words or pr-watch's own files")
    );
    assert!(w.landed());
}

#[test]
fn a_moved_main_with_no_clash_needs_no_session() {
    let mut w = kit();
    w.on_main_now = false;
    land(&mut w, ITEM, BRANCH);
    assert_eq!(w.said[0], "  rebased on main: wthead0");
    assert!(!w.has("give up") && !w.has("clash session"));
    assert!(w.landed());
}

#[test]
fn main_moved_before_push_checks_again() {
    let mut w = kit();
    w.mains = vec![true, false, false];
    land(&mut w, ITEM, BRANCH);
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
    assert_eq!((w.count("hold ship"), w.count("let go ship")), (2, 2));
    assert!(w.landed());

    let mut blind = kit();
    blind.mains = vec![true, false];
    blind.since = vec![None];
    land(&mut blind, ITEM, BRANCH);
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
    land(&mut w, ITEM, BRANCH);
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

    let mut first = kit();
    first.on_main_now = false;
    first.since = vec![Some(names(&["work.md"]))];
    land(&mut first, ITEM, BRANCH);
    assert_eq!(first.count("check"), 1);

    let mut fixed = kit();
    fixed.checks = vec![true, false, true];
    fixed.mains = vec![true, false];
    fixed.sessions = vec![ended("READY abc fix", "opus")];
    fixed.since = vec![Some(names(&["runner/x.ts"])), Some(vec![])];
    land(&mut fixed, ITEM, BRANCH);
    assert_eq!((fixed.count("check"), fixed.tasks.len()), (3, 1));
}

#[test]
fn push_waits_for_github() {
    let mut w = kit();
    w.pushes = vec![false, false, true];
    land(&mut w, ITEM, BRANCH);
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
fn push_takes_the_ship_for_each_try() {
    let mut w = kit();
    w.pushes = vec![false, false, true];
    land(&mut w, ITEM, BRANCH);
    assert_eq!((w.count("hold ship"), w.count("let go ship")), (3, 3));
    assert_eq!(w.slept, [60, 120]);
    let around = |s: &&String| s.contains("ship") || s.starts_with("push");
    assert_eq!(
        w.steps.iter().filter(around).collect::<Vec<_>>(),
        [
            "hold ship",
            "push failed",
            "let go ship",
            "hold ship",
            "push failed",
            "let go ship",
            "hold ship",
            "push",
            "let go ship"
        ]
    );
    assert!(w.landed());
}

#[test]
fn push_holds_nothing_while_it_sleeps() {
    let mut w = kit();
    w.pushes = vec![false, false, true];
    land(&mut w, ITEM, BRANCH);
    assert_eq!(w.slept, [60, 120]);
    assert_eq!(w.ship_held_in_sleep, [false, false], "{:?}", w.steps);
}

#[test]
fn push_off_main_lets_go_of_the_ship() {
    let mut w = kit();
    w.on_main_now = false;
    assert!(!with_land(&mut w, |_, t| t.push_tools()));
    assert_eq!((w.count("hold ship"), w.count("let go ship")), (1, 1));
    assert!(!w.has("push") && !w.has("push failed"));
}

#[test]
fn opus_fix_then_no_third() {
    for first in [
        ended("READY abc fix", "sonnet"),
        ended("PARKED not sure", "sonnet"),
        ended("", "sonnet"),
    ] {
        let mut w = kit();
        let said = first.result.clone();
        w.checks = if said.starts_with("READY") {
            vec![false, false, true]
        } else {
            vec![false, true]
        };
        w.sessions = vec![first, ended("READY abd fix", "opus")];
        land(&mut w, ITEM, BRANCH);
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

    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.checks = vec![false, false, false];
    w.sessions = vec![
        ended("READY abc fix", "sonnet"),
        ended("READY abd fix", "opus"),
    ];
    land(&mut w, ITEM, BRANCH);
    assert_eq!(w.retries.len(), 2);
    assert!(w.steps.iter().any(|s| s.starts_with("queue parked")) && !w.has("push"));

    let mut opus = kit();
    opus.checks = vec![false, false];
    opus.sessions = vec![ended("READY abc fix", "opus")];
    land(&mut opus, ITEM, BRANCH);
    assert_eq!(opus.retries, [false]);

    let mut silent = kit();
    silent.item_file = "/t/queue/tools/first-item.json".into();
    silent.checks = vec![false];
    land(&mut silent, ITEM, BRANCH);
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
        land(&mut w, ITEM, BRANCH);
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
    let credit = cut(|end| end.cutoff.credit = true);
    assert!(credit.says("  the API credit ran out in the fix session: the check again in 30 min"));
    assert_eq!(credit.slept, [1800]);
    let login = cut(|end| end.cutoff.login = true);
    assert!(login.says("  the fix session was cut off (the login): the check again once it works"));
    assert!(login.slept.is_empty(), "the login wait holds its start");
}

#[test]
fn queue_done_or_part() {
    let mut done = kit();
    land(&mut done, ITEM, BRANCH);
    assert!(done.has(&format!("queue done {ITEM} wthead0")));

    let mut part = kit();
    part.part = format!("**{ITEM}** *(S · bug)* Part 1 built.");
    land(&mut part, ITEM, BRANCH);
    assert!(part.has(&format!(
        "queue part {ITEM} /t/state/items/tools-x.item wthead0"
    )));
    assert!(!part.steps.iter().any(|s| s.starts_with("queue done")));
    assert_eq!(part.part, "", "the part file is gone once used");

    let mut full = kit();
    full.part =
        "**New name** *(S · bug)* Built in 2 parts.\nPart 1 built: a.\nPart 2 built: b.\n".into();
    land(&mut full, ITEM, BRANCH);
    let at = |s: String| full.steps.iter().position(|x| *x == s);
    let replaced = at(format!(
        "queue part {ITEM} /t/state/items/tools-x.item wthead0"
    ));
    let done = at("queue done New name wthead0".into());
    assert!(replaced.is_some() && replaced < done, "{:?}", full.steps);

    let mut open = kit();
    open.part = format!("**{ITEM}** *(S · bug)* Built in 2 parts.\nPart 1 built: a.\n");
    land(&mut open, ITEM, BRANCH);
    assert!(open.has(&format!(
        "queue part {ITEM} /t/state/items/tools-x.item wthead0"
    )));
    assert!(!open.steps.iter().any(|s| s.starts_with("queue done")));

    let mut stay = kit();
    stay.text = "**X** *(S · bug)* Built in 3 parts.\nPart 1 built 2026-11-03: a.\n".into();
    land(&mut stay, ITEM, BRANCH);
    assert!(!stay.steps.iter().any(|s| s.starts_with("queue ")));
    assert!(stay.says(&format!(
        "  \"{ITEM}\" has parts left and its build wrote no part text: it stays queued"
    )));
    assert!(stay.has("take main"));

    let mut closes = kit();
    closes.text =
        "**X** *(S · bug)* Built in 3 parts.\nPart 1 built 2026-11-03: a.\nPart 2 built: b.\n"
            .into();
    land(&mut closes, ITEM, BRANCH);
    assert!(closes.has(&format!("queue done {ITEM} wthead0")));
    assert!(!closes.said.iter().any(|line| line.contains("stays queued")));

    let mut last = kit();
    last.text = "**X** *(S · bug)* Built in 2 parts.\nPart 1 built: a.\nPart 2 built: b.\n".into();
    land(&mut last, ITEM, BRANCH);
    assert!(last.has(&format!("queue done {ITEM} wthead0")));

    let mut on_main = kit();
    on_main.ahead_count = Some(0);
    on_main.text = "**X** *(M · bug)* Built in 2 parts.\n".into();
    on_main.part =
        format!("**{ITEM}** *(M · bug)* Built in 2 parts.\nPart 1 built: a.\nPart 2 built: b.\n");
    land(&mut on_main, ITEM, BRANCH);
    assert_eq!(
        on_main.steps,
        [
            "hold".to_string(),
            format!("queue part {ITEM} /t/state/items/tools-x.item wthead0"),
            format!("queue done {ITEM} wthead0"),
            format!("drop tree {BRANCH}"),
            "let go".to_string(),
        ]
    );
    assert!(on_main.says(&format!(
        "  \"{ITEM}\": every part is already on main: it leaves the queue"
    )));
    assert!(on_main.tasks.is_empty(), "no fix session");

    let mut half = kit();
    half.ahead_count = Some(0);
    half.part = format!("**{ITEM}** *(M · bug)* Built in 2 parts.\nPart 1 built: a.\n");
    half.sessions = vec![ended("FAILED fix · no idea", "opus")];
    land(&mut half, ITEM, BRANCH);
    assert!(half.tasks[0].contains("nothing was committed on tools/first-item ("));

    let mut refused = kit();
    refused.queue.saves = false;
    land(&mut refused, ITEM, BRANCH);
    assert!(refused.says(&format!(
        "  the queue folder did not take \"{ITEM}\" (see queue.log): it stays queued"
    )));
    assert!(refused.has("take main") && refused.has("let go"));
}

#[test]
fn a_part_commit_gets_its_subject_and_body() {
    let text = "**First item: more** *(S · bug)* Built in 4 parts.\nPart 1 built 2026-11-03: a.\nPart 2 built 2026-11-04: the second thing. Then more.\n";
    let mut part = kit();
    part.message = "First item: more\n\nChanged it.".into();
    part.part = text.into();
    land(&mut part, ITEM, BRANCH);
    let said = "reword First item, part 2: the second thing||Part 2 of 4.||Changed it.";
    assert!(part.has(said), "{:?}", part.steps);
    let at = |s: &str| part.steps.iter().position(|x| x == s).unwrap();
    assert!(at(said) < at("push"), "the subject is set before the push");

    let mut again = kit();
    again.message = "First item, part 2: the second thing\n\nPart 2 of 4.\n\nChanged it.".into();
    again.part = text.into();
    land(&mut again, ITEM, BRANCH);
    assert!(!again.steps.iter().any(|s| s.starts_with("reword")));

    let mut none = kit();
    none.message = "First item\n\nChanged it.".into();
    none.part = "**First item** *(S · bug)* Done.".into();
    land(&mut none, ITEM, BRANCH);
    let mut bare = kit();
    bare.message = "First item: more\n\nChanged it.".into();
    bare.part = "**First item: more** *(S · bug)* Built in 4 parts.\nPart 1 built.\n".into();
    land(&mut bare, ITEM, BRANCH);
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
        land(&mut w, ITEM, BRANCH);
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
        w.queue.saves = false;
    });
    assert!(refused.says(&format!(
        "  the queue folder did not park \"{ITEM}\" (see queue.log): it stays queued"
    )));

    let without = parked(|_| {});
    assert!(without.says(&format!("  park: no item \"{ITEM}\" in the queue folder")));
    assert!(!without.steps.iter().any(|s| s.starts_with("queue parked")));
}

#[test]
fn a_park_with_no_count_keeps_the_branch() {
    let mut w = kit();
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.ahead_count = None;
    with_land(&mut w, |_, t| t.park_item(ITEM, BRANCH, "not now"));
    assert_eq!(
        w.steps,
        [
            "keep left".to_string(),
            "drop tree".into(),
            format!("queue parked {ITEM} · not now; its branch: {BRANCH}"),
            "drop tree".into()
        ]
    );
    assert_eq!(w.kept, [format!("{ITEM} {BRANCH}")]);
    assert_eq!(
        w.said,
        [format!(
            "  parked \"{ITEM}\": not now (its branch: {BRANCH}; git could not count its commits)"
        )]
    );
}

const KEPT_FOLDER: &str = "/c/pr-watch-work/tools-kept";
const KEPT_LINE: &str = "  could not keep what the session left uncommitted (the disk is full): its folder stays: /c/pr-watch-work/tools-kept";

fn disk_full() -> Unkept {
    Unkept {
        why: "the disk is full".into(),
        folder: KEPT_FOLDER.into(),
    }
}

#[test]
fn a_park_that_could_not_keep_the_work_leaves_its_folder_and_names_it() {
    for (count, branch) in [(1, format!("; its branch: {BRANCH}")), (0, String::new())] {
        let mut w = kit();
        w.item_file = "/t/queue/tools/first-item.json".into();
        w.ahead_count = Some(count);
        w.unkept = Some(disk_full());
        with_land(&mut w, |_, t| t.park_item(ITEM, BRANCH, "not now"));
        assert!(!w.has("drop tree"), "{:?}", w.steps);
        assert!(w.says(KEPT_LINE), "{:?}", w.said);
        assert!(
            w.has(&format!(
                "queue parked {ITEM} · not now{branch}; its folder: {KEPT_FOLDER}"
            )),
            "{:?}",
            w.steps
        );
    }
}

#[test]
fn a_stop_that_could_not_keep_the_work_leaves_its_folder_and_names_it() {
    let mut w = kit();
    w.queue.parked = true;
    w.checks = vec![false];
    w.sessions = vec![End::stopped("/t/sessions/a.txt".into())];
    w.unkept = Some(disk_full());
    land(&mut w, ITEM, BRANCH);
    assert!(w.has("keep left"), "{:?}", w.steps);
    assert!(!w.has("drop tree"), "{:?}", w.steps);
    assert!(w.says(KEPT_LINE), "{:?}", w.said);
    assert!(w.says(&format!("  \"{ITEM}\" session stopped: not landed")));
}

#[test]
fn a_stop_deletes_the_branch_of_a_parked_item_only_when_it_holds_no_commit() {
    let kept = format!("  kept what the build wrote before it was stopped: branch {BRANCH}");
    let uncounted = format!("{kept}; git could not count its commits");
    for (count, line) in [
        (None, Some(uncounted)),
        (Some(0), None),
        (Some(1), Some(kept)),
    ] {
        let mut w = kit();
        w.queue.parked = true;
        w.ahead_count = count;
        w.checks = vec![false];
        w.sessions = vec![End::stopped("/t/sessions/a.txt".into())];
        land(&mut w, ITEM, BRANCH);
        assert!(w.says(&format!("  \"{ITEM}\" session stopped: not landed")));
        assert_eq!(
            w.has(&format!("delete {BRANCH}")),
            line.is_none(),
            "{count:?}: {:?}",
            w.steps
        );
        let said: Vec<&String> = w
            .said
            .iter()
            .filter(|said| said.starts_with("  kept what"))
            .collect();
        assert_eq!(said, line.iter().collect::<Vec<_>>());
    }
}

#[test]
fn an_item_whose_parts_are_all_built_stays_queued_while_its_commits_are_not_counted() {
    let mut w = kit();
    w.ahead_count = None;
    w.part =
        format!("**{ITEM}** *(M · bug)* Built in 2 parts.\nPart 1 built: a.\nPart 2 built: b.\n");
    w.checks = vec![false];
    w.sessions = vec![ended("PARKED not now", "opus")];
    land(&mut w, ITEM, BRANCH);
    assert!(
        !w.said.iter().any(|line| line.contains("leaves the queue")),
        "{:?}",
        w.said
    );
    assert!(
        !w.steps.iter().any(|s| s.starts_with("queue done")),
        "{:?}",
        w.steps
    );
}

#[test]
fn a_land_with_no_count_goes_on_to_the_check_and_never_says_nothing_was_committed() {
    let mut w = kit();
    w.ahead_count = None;
    land(&mut w, ITEM, BRANCH);
    assert!(w.tasks.is_empty(), "no fix session: {:?}", w.tasks);
    assert!(w.has("check") && w.landed(), "{:?}", w.steps);
}

#[test]
fn a_land_with_no_count_takes_no_train() {
    let mut w = kit();
    w.branch = BRANCH.into();
    w.ahead_count = None;
    w.train = vec![TrainResult::Shipped {
        sha: "abc1234".into(),
    }];
    w.checks = vec![false];
    w.sessions = vec![ended("PARKED not now", "opus")];
    land(&mut w, ITEM, BRANCH);
    assert!(
        !w.steps.iter().any(|s| s.starts_with("train land")),
        "{:?}",
        w.steps
    );
    assert!(!w.has(&format!("drop tree {BRANCH}")), "{:?}", w.steps);
}

#[test]
fn an_empty_branch_counted_only_after_the_fetch_is_not_marked_done() {
    let mut w = kit();
    w.counts = vec![None, None];
    w.ahead_count = Some(0);
    w.sessions = vec![ended("PARKED not now", "opus")];
    land(&mut w, ITEM, BRANCH);
    assert!(w.tasks[0].contains("check failed there: nothing was committed on tools/first-item ("));
    assert!(
        !w.steps.iter().any(|s| s.starts_with("queue done")),
        "{:?}",
        w.steps
    );
}

#[test]
fn the_changed_files_say_which_dev_checks_run() {
    let mod_parts = ["tests", "types", "plugin", "strings"];
    for (file, parts) in [
        ("docs/a.md", &["strings"][..]),
        ("crates/x/src/a.rs", &["strings"]),
        ("dev/board-window/src/a.rs", &["strings"]),
        ("dev/settle-mod/hooks/register.ts", &mod_parts),
        (
            "dev/ticketboard/ticketboard/hooks/tool.ts",
            &["types", "strings"],
        ),
        (
            "dev/ticketboard/crates/ticketboard/src/real.rs",
            &["strings"],
        ),
        ("dev/runner/x.py", &["readers", "strings"]),
        ("docs/x.py", &["strings"]),
    ] {
        assert_eq!(
            CheckParts::asked_by(Some(&[file.to_string()])),
            parts,
            "{file}"
        );
    }
    assert_eq!(
        CheckParts::asked_by(None),
        ["tests", "types", "plugin", "readers", "strings"]
    );
}

struct Runs {
    log: PathBuf,
    results: Vec<i32>,
    failing: &'static str,
    ran: Vec<String>,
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
            ran: vec![],
            flakes: vec![],
        }
    }

    fn go(&mut self, parts: &[&str]) -> bool {
        let (log, failing) = (self.log.clone(), self.failing);
        let (results, runs, flakes) = (&mut self.results, &mut self.ran, &mut self.flakes);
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
            flakes.push(parts.join(" "));
        })
    }
}

#[test]
fn rerun_passes_alone_is_flaky() {
    let mut once = Runs::of("once", &[0], "tests strings");
    assert!(once.go(&["tests", "strings"]));
    assert_eq!(once.ran, ["tests strings"]);
    assert_eq!(once.flakes, Vec::<String>::new());

    let mut w = Runs::of("flaky", &[1, 0], "tests strings");
    assert!(w.go(&["tests", "types", "strings"]));
    assert_eq!(w.ran, ["tests types strings", "tests strings"]);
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

    let mut window = Runs::of("window", &[1, 0], "nothing it names");
    assert!(!window.go(&["window"]));
    assert_eq!(window.ran, ["window"]);
    assert_eq!(window.flakes, Vec::<String>::new());
    assert!(!Path::new(&format!("{}.rerun", window.log.display())).exists());
}

#[test]
fn rerun_fails_twice_fails() {
    let mut w = Runs::of("twice", &[1, 1], "tests strings");
    assert!(!w.go(&["tests", "strings"]));
    assert_eq!(w.flakes, Vec::<String>::new());
    assert!(
        fs::read_to_string(&w.log)
            .unwrap()
            .contains("FAILED: tests strings"),
        "the first log keeps it"
    );

    let mut left = Runs::of("left", &[1], "tests-left-behind");
    assert!(!left.go(&["tests", "strings"]));
    assert_eq!(left.ran.len(), 1);
    assert_eq!(
        CheckParts::failed("FAILED: tests-left-behind"),
        Vec::<String>::new()
    );
    assert_eq!(
        CheckParts::failed("FAILED: tests\nok\nFAILED: types window\n"),
        ["types", "window"]
    );
}

#[test]
fn a_stopped_fix_session_does_not_retry_or_park_again() {
    let mut w = kit();
    w.queue.parked = true;
    w.item_file = "/t/queue/tools/first-item.json".into();
    w.checks = vec![false];
    w.sessions = vec![End::stopped("/t/sessions/a.txt".into())];
    land(&mut w, ITEM, BRANCH);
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
    land(&mut w, ITEM, BRANCH);
    assert!(w.steps.iter().any(|s| s.starts_with("queue parked") && s.ends_with(&format!("its branch: {BRANCH}"))), "{:?}", w.steps);
    assert!(
        !w.has(&format!("delete {BRANCH}")) && !w.has("push"),
        "{:?}",
        w.steps
    );
}

#[test]
fn window_quick_steps_all_run_and_slow_steps_wait() {
    use prw_dev::cmds::check::window::{Step, WindowTests};
    use std::cell::RefCell;
    let called = RefCell::new(Vec::<&str>::new());
    let step = |name: &'static str, ok: bool| -> Step {
        let called = &called;
        Box::new(move || {
            called.borrow_mut().push(name);
            (ok, format!("{name}\n"))
        })
    };
    let (passed, said) = WindowTests::quick_then_slow(
        &mut [step("clippy", false), step("shape", false)],
        &mut [step("nextest", true)],
    );
    assert!(!passed);
    assert_eq!(said, "clippy\nshape\n");
    assert_eq!(*called.borrow(), ["clippy", "shape"]);
    called.borrow_mut().clear();
    let long: Step = Box::new(|| (true, "doc test line\n".repeat(40)));
    let (_, said) = WindowTests::quick_then_slow(&mut [step("shape", false), long], &mut []);
    assert_eq!(said, "shape\n");
    called.borrow_mut().clear();
    let (passed, _) = WindowTests::quick_then_slow(
        &mut [step("clippy", true), step("shape", true)],
        &mut [step("nextest", true)],
    );
    assert!(passed);
    assert_eq!(*called.borrow(), ["clippy", "shape", "nextest"]);
}

#[test]
fn window_tests_run_devpanes_when_board_ui_or_window_changes() {
    use prw_dev::cmds::check::window::WindowTests;

    assert!(WindowTests::runs_devpanes(&[
        "dev/board-window/src/sources.rs".into()
    ]));
    assert!(WindowTests::runs_devpanes(&[
        "crates/ui/src/theme.rs".into()
    ]));
    assert!(WindowTests::runs_devpanes(&[
        "crates/window/src/app.rs".into()
    ]));
    assert!(!WindowTests::runs_devpanes(&[
        "dev/specs/devboard.md".into(),
        "dev/board-window/tests/toolsland.rs".into(),
    ]));
    assert_eq!(
        WindowTests::devpanes_args(),
        [
            "-p",
            "prw-window",
            "--features",
            "dev",
            "--test",
            "all",
            "-E",
            "test(/^devpanes::/)",
        ]
    );
}

#[test]
fn train_land_closes_joins_before_train_and_holds_lock_for_goes_live() {
    let at = |steps: &[String], step: &str| {
        steps
            .iter()
            .position(|s| s == step)
            .unwrap_or_else(|| panic!("no step {step}: {steps:?}"))
    };

    let mut w = kit();
    w.branch = BRANCH.into();
    w.train = vec![TrainResult::Shipped {
        sha: "pushed999".into(),
    }];
    land(&mut w, ITEM, BRANCH);
    assert!(
        at(&w.steps, "close joins") < at(&w.steps, "train land wthead0000")
            && at(&w.steps, "train land wthead0000") < at(&w.steps, "open joins")
            && at(&w.steps, "hold") < at(&w.steps, &format!("drop tree {BRANCH}"))
            && at(&w.steps, &format!("drop tree {BRANCH}")) < at(&w.steps, "take main")
            && at(&w.steps, "take main") < at(&w.steps, "let go"),
        "{:?}",
        w.steps
    );

    let mut stop = kit();
    stop.branch = BRANCH.into();
    stop.train = vec![TrainResult::Stopping];
    land(&mut stop, ITEM, BRANCH);
    assert!(
        at(&stop.steps, "close joins") < at(&stop.steps, "train land wthead0000")
            && at(&stop.steps, "train land wthead0000") < at(&stop.steps, "open joins"),
        "{:?}",
        stop.steps
    );
    assert!(
        !stop.has(&format!("drop tree {BRANCH}")),
        "{:?}",
        stop.steps
    );

    let mut joined = kit();
    joined.branch = BRANCH.into();
    joined.joined = Some("Pass a repeat too.".into());
    joined.sessions = vec![ended("READY abc join", "sonnet")];
    joined.train = vec![TrainResult::Shipped {
        sha: "pushed999".into(),
    }];
    land(&mut joined, ITEM, BRANCH);
    assert!(
        at(&joined.steps, "session fix") < at(&joined.steps, "close joins")
            && at(&joined.steps, "close joins") < at(&joined.steps, "train land wthead0000")
            && at(&joined.steps, "hold") < at(&joined.steps, "take main")
            && at(&joined.steps, "take main") < at(&joined.steps, "let go"),
        "{:?}",
        joined.steps
    );
    assert!(joined.joined.is_none());
}

#[test]
fn land_wraps_work_in_a_ship_span_for_tools_lane() {
    let mut w = kit();
    w.branch = BRANCH.into();
    w.train = vec![TrainResult::Shipped {
        sha: "pushed123".into(),
    }];
    let ((), lines) = crate::common::traced("toolsland-ship-span", || {
        land(&mut w, ITEM, BRANCH);
    });
    let ship = lines.iter().find(|line| line.name == "ship");
    assert!(ship.is_some(), "expected ship span in {lines:?}");
    let ship = ship.unwrap();
    assert_eq!(
        ship.fields.get("lane").and_then(|v| v.as_str()),
        Some("tools")
    );
    assert_eq!(ship.fields.get("item").and_then(|v| v.as_str()), Some(ITEM));
    assert_eq!(
        ship.fields.get("result").and_then(|v| v.as_str()),
        Some("shipped")
    );

    let mut stop = kit();
    stop.branch = BRANCH.into();
    stop.train = vec![TrainResult::Stopping];
    let ((), lines) = crate::common::traced("toolsland-ship-span-stop", || {
        land(&mut stop, ITEM, BRANCH);
    });
    let ship = lines.iter().find(|line| line.name == "ship").unwrap();
    assert_eq!(
        ship.fields.get("result").and_then(|v| v.as_str()),
        Some("stopping")
    );

    let mut park = kit();
    park.checks = vec![false, false];
    park.sessions = vec![ended("PARKED cannot fix", "sonnet")];
    let ((), lines) = crate::common::traced("toolsland-ship-span-park", || {
        land(&mut park, ITEM, BRANCH);
    });
    let ship = lines.iter().find(|line| line.name == "ship").unwrap();
    assert_eq!(
        ship.fields.get("result").and_then(|v| v.as_str()),
        Some("parked")
    );
}

#[test]
fn toolsland_wait_out_sets_and_clears_wait() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("toolsland-wait-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("standing-tools.json");
    let initial = prw_dev::standing::Standing::new(
        "tools",
        "tools",
        prw_dev::standing::Stage::Check,
        prw_dev::standing::now_seconds(),
    );
    initial.write(&path).unwrap();
    let _scope = prw_dev::standing::scope(path.clone(), true);

    let mut w = kit();
    w.checks = vec![false, true];
    let mut cut = ended("", "sonnet");
    cut.limited = true;
    cut.limit_wait.seconds = 900;
    cut.limit_wait.again = "again in 15 min".into();
    w.sessions = vec![cut, ended("READY sha0 fixed", "sonnet")];
    land(&mut w, ITEM, BRANCH);

    assert_eq!(w.sleep_waits, [Some(prw_dev::standing::WaitWhy::Room)]);
    assert_eq!(
        prw_dev::standing::Standing::read(&path).unwrap().waits,
        None
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn leave_build_keeps_zero_commit_branch_when_clear_tree_fails() {
    let mut w = kit();
    w.ahead_count = Some(0);
    w.unkept = Some(Unkept {
        why: "index.lock".into(),
        folder: "/c/pr-watch-work/tools-kept".into(),
    });
    with_land(&mut w, |_, t| {
        t.leave_build(
            BRANCH,
            prw_dev::toolsland::unfinished::Unfinished::WrongPlan,
        );
    });
    assert!(
        !w.steps.iter().any(|step| step.starts_with("delete ")),
        "{:?}",
        w.steps
    );
}
