use crate::clonekit::{commit, write, CloneKit};
use crate::queueworld;
use prw_dev::loops::tools::Tree;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::{End, Opts};
use prw_dev::ship::cargo::Cargo;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use prw_dev::toolsland::rebase::LandRebase as _;
use prw_dev::toolsland::run::LandRun as _;
use prw_dev::toolsland::unfinished::Unfinished;
use prw_dev::toolsland::world::Real;
use prw_dev::toolsland::ToolsLand;
use queueworld::{git, git_env, json_of, log, on_origin, put, queue_of, ready, world};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fmt::Write as _;
use std::fs;
use std::ops::Deref;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const ITEM: &str = "First item.";
const BRANCH: &str = "tools/first-item";

const CHECK: &str = "#!/bin/bash\necho \"$*\" >> \"RAN_FILE\"\n[ -f FLAKY ] && { rm FLAKY; echo \"FAILED: tests\"; exit 1; }\n[ -f BROKEN ] && { echo \"FAILED: tests\"; exit 1; }\necho \"ALL BOARD CHECKS PASSED (fake)\"\n";

fn made_up(dir: &Path) -> Command {
    Command::new(dir.join("made-up-check"))
}

struct Made {
    kit: CloneKit,
    real: Real,
    tree: PathBuf,
    checks: PathBuf,
}

impl Deref for Made {
    type Target = CloneKit;
    fn deref(&self) -> &CloneKit {
        &self.kit
    }
}

fn ended(result: &str) -> End {
    End {
        result: result.into(),
        answer: String::new(),
        limited: false,
        offline: false,
        cutoff: prw_dev::session::end::Cutoff::default(),
        limit_wait: LimitWait {
            seconds: 0,
            again: String::new(),
        },
        model: String::new(),
        stopped: false,
        ..End::default()
    }
}

fn failing_session(_tools: &Path, _dir: &Path, _task: &str, _label: &str, _opts: Opts) -> End {
    ended("FAILED rebase · x")
}

fn settling_session(_tools: &Path, clone: &Path, _task: &str, _label: &str, _opts: Opts) -> End {
    let dir = &clone.parent().unwrap().join("work/tools/dev");
    write(&dir.join("app.ts"), "both\n");
    git(dir, &["add", "app.ts"]);
    git_env(dir, &["rebase", "--continue"], &[("GIT_EDITOR", "true")]);
    ended(&format!(
        "READY {} rebase",
        git(dir, &["rev-parse", "HEAD"])
    ))
}

fn made(name: &str, files: &[(&str, &str)]) -> Made {
    let w = ready(name);
    let checks = w.tmp.join("checks");
    let script = w.clone.join("dev/made-up-check");
    write(
        &script,
        &CHECK.replace("RAN_FILE", checks.to_str().unwrap()),
    );
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let kit = CloneKit::on(w, files);
    let w = &kit.w;
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("tools", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    let tree = ship.work.join("tools");
    Made {
        real: Real {
            ship: RefCell::new(ship),
            cargo_lock: w.tmp.join("cargo.lock"),
            check: made_up,
            start: failing_session,
            train: false,
        },
        kit,
        tree,
        checks,
    }
}

impl Made {
    fn built(&mut self, files: &[(&str, &str)]) {
        put(
            &self.w.q,
            "queued",
            "tools",
            "first-item",
            ITEM,
            json!({}),
            true,
        );
        fs::create_dir_all(self.tree.parent().unwrap()).unwrap();
        git(
            &self.w.clone,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                BRANCH,
                self.tree.to_str().unwrap(),
                "origin/main",
            ],
        );
        commit(&self.tree, files, "The item");
        self.real.flight(&[
            "build", "--item", ITEM, "--branch", BRANCH, "--by", "runner",
        ]);
    }

    fn flight(&self) -> Value {
        fs::read_to_string(self.state("standing-tools.json"))
            .map_or(Value::Null, |text| serde_json::from_str(&text).unwrap())
    }
}

#[test]
fn lands_for_real() {
    let mut m = made("lands", &[]);
    m.built(&[("devboard/x.ts", "built\n")]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).land(ITEM, BRANCH);
    let built = m.origin(&["rev-parse", "--short=7", "main"]);
    assert_eq!(
        m.origin(&["log", "-1", "--format=%s", "main"]),
        "The item",
        "{}",
        log(&m.w.q)
    );
    assert_eq!(
        m.clone(&["rev-parse", "main"]),
        m.origin(&["rev-parse", "main"]),
        "the clone took it"
    );
    assert_eq!(m.in_clone("dev/devboard/x.ts"), "built\n");
    let done_at = m.origin(&["log", "-1", "--format=%H", "--grep=^done: ", "queue"]);
    let done: Value = serde_json::from_str(
        &m.origin(&["show", &format!("{done_at}:done/tools/first-item.json")]),
    )
    .unwrap();
    assert_eq!(done["done"]["sha"], built);
    assert!(
        !on_origin(&m.w).contains(&"tools/first-item.json".to_string()),
        "it left the queue"
    );
    assert!(!m.tree.exists(), "the worktree is gone");
    assert_eq!(
        m.clone(&["branch", "--list", "tools/*"]),
        "",
        "and its branch"
    );
    let flight = m.flight();
    assert_eq!(
        (
            flight["stage"].as_str(),
            flight["tools"]["note"].as_str(),
            flight["item"].as_str()
        ),
        (Some("idle"), Some("live in the clone"), Some(ITEM))
    );
    for line in [
        "[tools]   check passed (ALL BOARD CHECKS PASSED (fake))".to_string(),
        format!("[tools]   pushed {built} to main"),
    ] {
        assert!(log(&m.w.q).contains(&line), "{line}: {}", log(&m.w.q));
    }
    assert_eq!(
        fs::read_to_string(&m.checks).unwrap(),
        "check --no-update strings\ncheck --no-update window\n"
    );
    for lock in [
        m.state(".tools-land.lock"),
        m.state(".ship.lock"),
        m.w.tmp.join("cargo.lock"),
    ] {
        assert!(!lock.exists(), "{} is let go", lock.display());
    }
    assert_eq!(m.origin(&["tag"]), "", "a tools change: no release");
}

#[test]
fn parks_for_real() {
    let mut m = made("parks", &[]);
    m.built(&[("devboard/y.ts", "built\n")]);
    write(&m.tree.join("dev/half.ts"), "left uncommitted\n");
    let main = m.origin(&["rev-parse", "main"]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(
        ITEM,
        BRANCH,
        "the build session says: not now",
    );
    assert_eq!(
        m.origin(&["log", "-1", "--format=%s", "queue"]),
        format!("parked: {ITEM}"),
        "{}",
        log(&m.w.q)
    );
    assert_eq!(
        json_of(&m.w.q, "parked/tools/first-item.json")["parked"]["why"],
        format!("the build session says: not now; its branch: {BRANCH}")
    );
    assert_eq!(m.origin(&["rev-parse", "main"]), main, "main did not move");
    assert_eq!(
        m.clone(&["log", "--format=%s", "-2", BRANCH]),
        "Parked: what the session left uncommitted\nThe item",
        "the branch is kept for a look"
    );
    assert!(!m.tree.exists());
    let f = m.flight();
    assert_eq!(
        (&f["stage"], &f["item"], &f["tools"]),
        (&json!("idle"), &json!(""), &Value::Null),
        "nothing in flight"
    );
    assert!(log(&m.w.q).contains(&format!(
        "[tools]   parked \"{ITEM}\": the build session says: not now (its branch: {BRANCH})"
    )));
}

#[test]
fn parks_with_no_count_for_real() {
    let mut m = made("parksnocount", &[]);
    m.built(&[("devboard/y.ts", "built\n")]);
    m.clone(&["update-ref", "-d", "refs/remotes/origin/main"]);
    let built = git(&m.tree, &["rev-parse", "HEAD"]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(
        ITEM,
        BRANCH,
        "the build session says: not now",
    );
    assert!(!m.tree.exists());
    assert_eq!(
        m.clone(&["branch", "--list", "--format=%(objectname)", BRANCH]),
        built,
        "the branch is kept: {}",
        log(&m.w.q)
    );
    assert_eq!(m.clone(&["rev-parse", "--verify", BRANCH]), built);
    assert!(log(&m.w.q).contains(&format!(
        "[tools]   parked \"{ITEM}\": the build session says: not now (its branch: {BRANCH}; git could not count its commits)"
    )));
}

fn left_with_hook(name: &str, hook: &str) -> Made {
    let mut m = made(name, &[]);
    m.built(&[("devboard/y.ts", "built\n")]);
    let hooks = PathBuf::from(git(&m.tree, &["rev-parse", "--git-common-dir"])).join("hooks");
    let path = hooks.join("pre-commit");
    write(&path, hook);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &m.tree,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    write(&m.tree.join("dev/half.ts"), "left uncommitted\n");
    write(&m.tree.join("dev/devboard/y.ts"), "changed after\n");
    m
}

const REFUSES: &str = "#!/bin/sh\n[ \"$(git symbolic-ref -q HEAD)\" = refs/heads/queue ] && exit 0\necho 'dev/half.ts:1: a hit'\necho 'Commit refused: made up.' >&2\nexit 1\n";

#[test]
fn what_the_commit_hook_refuses_goes_on_a_stopped_branch_and_never_on_the_items() {
    let m = left_with_hook("parks-refused", REFUSES);
    let built = m.clone(&["rev-parse", BRANCH]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(
        ITEM,
        BRANCH,
        "the build session says: not now",
    );
    let log = log(&m.w.q);
    assert_eq!(m.clone(&["rev-parse", BRANCH]), built, "{log}");
    let kept = m.clone(&["branch", "--list", "stopped/*", "--format=%(refname:short)"]);
    assert!(kept.starts_with("stopped/tools-"), "{kept:?}: {log}");
    assert_eq!(kept.lines().count(), 1, "{kept}");
    assert_eq!(m.clone(&["rev-parse", &format!("{kept}~1")]), built);
    for (path, text) in [
        ("dev/half.ts", "left uncommitted"),
        ("dev/devboard/y.ts", "changed after"),
    ] {
        assert_eq!(m.clone(&["show", &format!("{kept}:{path}")]), text);
    }
    assert!(
        log.lines()
            .any(|line| line.contains(&kept) && line.contains("Commit refused: made up.")),
        "{log}"
    );
    assert_eq!(m.origin(&["branch", "--list", "stopped/*"]), "");
    assert!(!m.tree.exists());
}

#[test]
fn what_the_commit_hook_accepts_goes_on_the_items_branch() {
    let m = left_with_hook("parks-accepted", "#!/bin/sh\necho 'the hook ran' >&2\n");
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(
        ITEM,
        BRANCH,
        "the build session says: not now",
    );
    let log = log(&m.w.q);
    assert_eq!(
        m.clone(&["log", "--format=%s", "-2", BRANCH]),
        "Parked: what the session left uncommitted\nThe item",
        "{log}"
    );
    for (path, text) in [
        ("dev/half.ts", "left uncommitted"),
        ("dev/devboard/y.ts", "changed after"),
    ] {
        assert_eq!(m.clone(&["show", &format!("{BRANCH}:{path}")]), text);
    }
    assert_eq!(m.clone(&["branch", "--list", "stopped/*"]), "");
    assert!(log.contains("the hook ran"), "{log}");
    assert!(!m.tree.exists());
}

#[test]
fn a_park_says_when_refused_work_could_not_be_kept() {
    let m = left_with_hook("parks-unkept", REFUSES);
    m.clone(&["branch", "stopped"]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(
        ITEM,
        BRANCH,
        "the build session says: not now",
    );
    let log = log(&m.w.q);
    assert!(
        log.lines().any(|line| {
            line.contains("could not keep what the session left uncommitted")
                && line.contains("Commit refused: made up.")
        }),
        "{log}"
    );
    let kept = m.tree.with_file_name("tools-kept");
    assert_eq!(
        fs::read_to_string(kept.join("dev/half.ts")).unwrap(),
        "left uncommitted\n"
    );
}

fn left_under_a_lock(m: &Made, text: &str) {
    write(&m.tree.join("dev/half.ts"), text);
    let lock = git(
        &m.tree,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "index.lock",
        ],
    );
    write(Path::new(&lock), "");
}

#[test]
fn work_a_git_lock_kept_uncommitted_stays_in_its_folder_through_the_next_items() {
    let mut m = made("parks-locked", &[]);
    m.built(&[("devboard/y.ts", "built\n")]);
    left_under_a_lock(&m, "the first session's\n");
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(ITEM, BRANCH, "not now");
    let kept = m.tree.with_file_name("tools-kept");
    let half = |folder: &Path| fs::read_to_string(folder.join("dev/half.ts")).unwrap_or_default();
    assert_eq!(half(&kept), "the first session's\n", "{}", log(&m.w.q));
    assert!(!m.tree.exists(), "the runner's own folder is free");
    assert_eq!(
        json_of(&m.w.q, "parked/tools/first-item.json")["parked"]["why"],
        format!(
            "not now; its branch: {BRANCH}; its folder: {}",
            kept.display()
        )
    );
    assert!(
        log(&m.w.q).lines().any(|line| {
            line.contains("could not keep what the session left uncommitted (")
                && line.contains("index.lock")
                && line.ends_with(&format!("): its folder stays: {}", kept.display()))
        }),
        "{}",
        log(&m.w.q)
    );
    assert_eq!(
        git(&kept, &["symbolic-ref", "--short", "HEAD"]),
        BRANCH,
        "git still knows the folder"
    );

    assert!(m.real.fresh_tree("tools/next"), "{}", log(&m.w.q));
    left_under_a_lock(&m, "the second session's\n");
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(
        ITEM,
        "tools/next",
        "not now",
    );
    assert_eq!(half(&kept), "the first session's\n");
    assert_eq!(
        half(&m.tree.with_file_name("tools-kept-2")),
        "the second session's\n"
    );
}

fn a_park_keeps_what_is_on_no_branch(name: &str, leave: fn(&Made)) {
    let mut m = made(name, &[]);
    m.built(&[("devboard/y.ts", "built\n")]);
    let built = m.clone(&["rev-parse", BRANCH]);
    git(&m.tree, &["checkout", "-q", "--detach"]);
    leave(&m);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(ITEM, BRANCH, "not now");
    let log = log(&m.w.q);
    assert!(!m.tree.exists(), "{log}");
    assert_eq!(m.clone(&["rev-parse", BRANCH]), built, "{log}");
    let kept = m.clone(&["branch", "--list", "stopped/*", "--format=%(refname:short)"]);
    assert!(kept.starts_with("stopped/tools-"), "{kept:?}: {log}");
    assert_eq!(kept.lines().count(), 1, "{kept}");
    assert_eq!(
        m.clone(&["show", &format!("{kept}:dev/half.ts")]),
        "on no branch"
    );
    assert!(
        log.contains(&format!(
            "  kept what the session left on no branch: branch {kept}"
        )),
        "{log}"
    );
}

#[test]
fn a_file_left_on_a_detached_head_goes_on_a_stopped_branch() {
    a_park_keeps_what_is_on_no_branch("parks-detached-file", |m| {
        write(&m.tree.join("dev/half.ts"), "on no branch\n");
    });
}

#[test]
fn a_commit_made_on_a_detached_head_goes_on_a_stopped_branch() {
    a_park_keeps_what_is_on_no_branch("parks-detached-commit", |m| {
        commit(&m.tree, &[("half.ts", "on no branch\n")], "A try");
    });
}

#[test]
fn a_folder_whose_status_git_cannot_read_is_not_taken_for_a_clean_one() {
    let mut m = made("parks-unread", &[]);
    m.built(&[("devboard/y.ts", "built\n")]);
    left_under_a_lock(&m, "left uncommitted\n");
    let index = git(
        &m.tree,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    );
    fs::write(index, "not an index").unwrap();
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(ITEM, BRANCH, "not now");
    assert_eq!(
        fs::read_to_string(m.tree.with_file_name("tools-kept").join("dev/half.ts")).unwrap(),
        "left uncommitted\n",
        "{}",
        log(&m.w.q)
    );
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "needs a user that is not root")]
fn a_kept_folder_that_cannot_be_renamed_is_not_wiped_by_the_next_item() {
    let mut m = made("parks-unmoved", &[]);
    m.built(&[("devboard/y.ts", "built\n")]);
    left_under_a_lock(&m, "left uncommitted\n");
    let work = m.tree.parent().unwrap();
    fs::set_permissions(work, fs::Permissions::from_mode(0o555)).unwrap();
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(ITEM, BRANCH, "not now");
    let started = m.real.fresh_tree("tools/next");
    let resumed = m.real.rebase_parked("tools/next", "origin/main");
    fs::set_permissions(work, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!started && !resumed, "{}", log(&m.w.q));
    assert_eq!(
        fs::read_to_string(m.tree.join("dev/half.ts")).unwrap(),
        "left uncommitted\n"
    );
    assert!(
        log(&m.w.q).contains(&format!("its folder stays: {}", m.tree.display())),
        "{}",
        log(&m.w.q)
    );
}

fn left_build(m: &Made, how: Unfinished) -> String {
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).leave_build(BRANCH, how);
    log(&m.w.q)
}

fn the_next_build_starts(m: &Made) -> String {
    let next = Tree::free_branch(ITEM, &mut |branch| m.real.branch_exists(branch));
    assert!(m.real.fresh_tree(&next), "{}", log(&m.w.q));
    assert_eq!(
        git(&m.tree, &["rev-parse", "HEAD"]),
        m.origin(&["rev-parse", "main"])
    );
    next
}

#[test]
fn an_unfinished_build_keeps_its_commit_and_its_files_on_its_branch() {
    for (name, how, line) in [
        (
            "leaves-cut-off",
            Unfinished::CutOff,
            "  kept what the build wrote before it was cut off: branch tools/first-item",
        ),
        (
            "leaves-stopped",
            Unfinished::Stopped,
            "  kept what the build wrote before it was stopped: branch tools/first-item",
        ),
        (
            "leaves-wrong-plan",
            Unfinished::WrongPlan,
            "  kept what the first try of a wrong plan wrote: branch tools/first-item",
        ),
    ] {
        let mut m = made(name, &[]);
        m.built(&[("devboard/y.ts", "built\n"), ("devboard/z.ts", "built\n")]);
        write(&m.tree.join("dev/devboard/y.ts"), "changed after\n");
        write(&m.tree.join("dev/half.ts"), "left uncommitted\n");
        let log = left_build(&m, how);
        for (path, text) in [
            ("dev/devboard/z.ts", "built"),
            ("dev/devboard/y.ts", "changed after"),
            ("dev/half.ts", "left uncommitted"),
        ] {
            assert_eq!(m.clone(&["show", &format!("{BRANCH}:{path}")]), text);
        }
        assert!(!m.tree.exists(), "{log}");
        assert_eq!(
            log.lines().filter(|said| said.ends_with(line)).count(),
            1,
            "{log}"
        );
        assert_eq!(the_next_build_starts(&m), "tools/first-item-2");
    }
}

#[test]
fn a_cut_off_build_that_wrote_nothing_leaves_no_branch_and_no_line() {
    let m = made("leaves-nothing", &[]);
    assert!(m.real.fresh_tree(BRANCH));
    let log = left_build(&m, Unfinished::CutOff);
    assert!(!m.real.branch_exists(BRANCH) && !m.tree.exists(), "{log}");
    assert_eq!(m.clone(&["branch", "--list", "stopped/*"]), "");
    assert!(!log.contains("kept what"), "{log}");
    assert_eq!(the_next_build_starts(&m), BRANCH);
}

#[test]
fn a_cut_off_build_that_cannot_be_saved_stands_aside_and_the_next_one_starts() {
    let m = made("leaves-locked", &[]);
    assert!(m.real.fresh_tree(BRANCH));
    left_under_a_lock(&m, "left uncommitted\n");
    let log = left_build(&m, Unfinished::CutOff);
    let aside = m.tree.with_file_name("tools-kept");
    assert!(
        log.contains(&format!("its folder stays: {}", aside.display())),
        "{log}"
    );
    assert_eq!(the_next_build_starts(&m), "tools/first-item-2");
    assert_eq!(
        fs::read_to_string(aside.join("dev/half.ts")).unwrap(),
        "left uncommitted\n"
    );
}

#[test]
fn a_wrong_plan_build_that_cannot_be_saved_keeps_its_branch() {
    let m = made("leaves-wrong-plan-locked", &[]);
    assert!(m.real.fresh_tree(BRANCH));
    left_under_a_lock(&m, "left uncommitted\n");
    let log = left_build(&m, Unfinished::WrongPlan);
    assert!(m.real.branch_exists(BRANCH), "{log}");
}

#[test]
fn a_clash_the_session_cannot_settle_parks_and_names_each_file() {
    let mut m = made("parks-clash", &[("a.ts", "start\n"), ("b.ts", "start\n")]);
    m.built(&[("a.ts", "item\n"), ("b.ts", "item\n")]);
    m.ahead(&[("a.ts", "main\n"), ("b.ts", "main\n")], "Main moved");
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).land(ITEM, BRANCH);
    assert_eq!(
        m.origin(&["log", "-1", "--format=%s", "main"]),
        "Main moved",
        "nothing landed: {}",
        log(&m.w.q)
    );
    let why = json_of(&m.w.q, "parked/tools/first-item.json")["parked"]["why"]
        .as_str()
        .unwrap()
        .to_string();
    let files = why.strip_prefix("it clashes with main (").and_then(|rest| {
        rest.strip_suffix(&format!(
            ") and the short session did not settle it: rebase · x; its branch: {BRANCH}"
        ))
    });
    let mut files: Vec<&str> = files
        .unwrap_or_else(|| panic!("{why}"))
        .split(' ')
        .collect();
    files.sort_unstable();
    assert_eq!(files, ["a.ts", "b.ts"]);
    assert_eq!(
        m.clone(&["log", "-1", "--format=%s", BRANCH]),
        "The item",
        "the item is back on its own commit"
    );
    assert!(
        !fs::read_to_string(m.checks).is_ok_and(|ran| !ran.is_empty()),
        "no check ran"
    );
}

#[test]
fn a_clash_the_session_settles_lands() {
    let mut m = made("settles", &[("app.ts", "start\n")]);
    m.real.start = settling_session;
    m.built(&[("app.ts", "item\n")]);
    m.ahead(&[("app.ts", "main\n")], "Main moved");
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).land(ITEM, BRANCH);
    assert_eq!(
        m.origin(&["log", "-2", "--format=%s", "main"]),
        "The item\nMain moved",
        "{}",
        log(&m.w.q)
    );
    assert_eq!(m.origin(&["show", "main:dev/app.ts"]), "both");
    assert!(
        fs::read_to_string(&m.checks).is_ok_and(|ran| !ran.is_empty()),
        "the check ran"
    );
    assert!(
        log(&m.w.q).contains("clashes with main (dev/app.ts): a short session settles it"),
        "{}",
        log(&m.w.q)
    );
    let done_at = m.origin(&["log", "-1", "--format=%H", "--grep=^done: ", "queue"]);
    assert!(
        m.origin(&["show", &format!("{done_at}:done/tools/first-item.json")])
            .contains("done"),
        "its file is in done/tools"
    );
}

#[test]
fn check_reruns_a_failed_part() {
    let mut m = made("flaky", &[]);
    m.built(&[("settle-mod/x.ts", "built\n")]);
    write(&m.tree.join("dev/FLAKY"), "x\n");
    let out = m.w.clone.join("dev/sessions/check.log");
    assert!(
        m.real.check(out.to_str().unwrap()),
        "a part that failed, then passed alone: the check passes"
    );
    assert_eq!(fs::read_to_string(&m.checks).unwrap(), "check --no-update tests types plugin strings\ncheck --no-update tests\ncheck --no-update window\n");
    let (flaky, sha) = (
        fs::read_to_string(m.state("flaky.log")).unwrap(),
        git(&m.tree, &["rev-parse", "--short=7", "HEAD"]),
    );
    assert!(
        flaky.ends_with(&format!(" {sha} check-part:tests\n")) && flaky.lines().count() == 1,
        "{flaky}"
    );
    assert!(log(&m.w.q)
        .contains("[tools]   check part(s) tests failed, then passed alone: named in flaky.log"));
    assert!(fs::read_to_string(&out)
        .unwrap()
        .ends_with("ALL BOARD CHECKS PASSED (fake)\n"));

    write(&m.tree.join("dev/BROKEN"), "x\n");
    assert!(!m.real.check(out.to_str().unwrap()));
    assert!(fs::read_to_string(&out).unwrap().contains("FAILED: tests"));
    assert_eq!(fs::read_to_string(m.state("flaky.log")).unwrap(), flaky);
    assert!(
        !m.w.tmp.join("cargo.lock").exists(),
        "the cargo lock is let go"
    );
}

#[test]
fn the_command_settles_and_refuses_a_wrong_call() {
    let m = made("command", &[]);
    let run = |words: &[&str]| {
        let mut program = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
        program
            .args(["run", "tools-land"])
            .args(words)
            .env("PR_WATCH_TOOLS", m.w.clone.join("dev"))
            .env("PR_WATCH_REPO", &m.w.clone)
            .env("PR_WATCH_WORK", m.w.tmp.join("work"));
        let out = program.env_remove("LANE").output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    };
    assert_eq!(
        run(&["settle"]).0,
        Some(0),
        "a clone that has main: nothing to take"
    );
    let (code, said) = run(&["land", ITEM]);
    assert_eq!((code, said.trim()), (Some(2), "usage: prw-dev run tools-land land <item> <branch> | park <item> <branch> <why> | settle"));
}

#[test]
fn the_real_check_is_the_trees_program_built_by_cargo() {
    let check = (Real::at(&std::env::temp_dir().join("no-tools-here")).check)(Path::new("/t/dev"));
    assert!(
        check
            .get_program()
            .to_string_lossy()
            .ends_with(".cargo/bin/cargo"),
        "{check:?}"
    );
    let words: Vec<String> = check
        .get_args()
        .map(|word| word.to_string_lossy().to_string())
        .collect();
    assert_eq!(
        words.join(" "),
        "run -q --release --manifest-path /t/dev/board-window/Cargo.toml --bin prw-dev -- run"
    );
}

fn recording_stopped_session(
    tools: &Path,
    _dir: &Path,
    _task: &str,
    label: &str,
    opts: Opts,
) -> End {
    let Opts {
        item, ends, retry, ..
    } = opts;
    let file = tools.join("state/fix-opts.txt");
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    let _ = writeln!(text, "{label}|{item}|{ends}|{retry}");
    fs::write(&file, text).unwrap();
    End::stopped(String::new())
}

#[test]
fn fix_session_passes_item_and_stopped_does_not_park_again() {
    let mut m = made("fix-stopped", &[]);
    m.real.start = recording_stopped_session;
    m.built(&[("BROKEN", "x\n")]);
    m.w.q
        .park("tools", "first-item", "the maintainer parked it")
        .unwrap();
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).land(ITEM, BRANCH);
    assert_eq!(
        fs::read_to_string(m.state("fix-opts.txt")).unwrap(),
        format!("fix|{ITEM}|tools|false\n")
    );
    assert_eq!(
        json_of(&m.w.q, "parked/tools/first-item.json")["parked"]["why"],
        "the maintainer parked it",
        "not parked a second time"
    );
    let f = m.flight();
    assert_eq!(
        (&f["stage"], &f["item"], &f["tools"]),
        (&json!("idle"), &json!(""), &Value::Null)
    );
    assert!(!m.tree.exists());
}

#[test]
fn parked_build_resumes_and_deletes_ref_when_shipped() {
    let mut m = made("park-resume", &[]);
    m.built(&[("a.txt", "built\n")]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(ITEM, BRANCH, "red main");
    let parked = m.clone(&["rev-parse", "--verify", "refs/parked/first-item"]);
    assert!(!parked.is_empty(), "park wrote refs/parked/<slug>");
    m.w.q.unpark("tools", "first-item", "fixed").unwrap();
    assert_eq!(m.real.parked_build(ITEM).as_deref(), Some(parked.as_str()));
    assert!(m.real.rebase_parked("tools/first-item-2", &parked));
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).land(ITEM, "tools/first-item-2");
    assert_eq!(
        m.real.parked_build(ITEM),
        None,
        "shipping deleted refs/parked/<slug>"
    );
}

#[test]
fn parked_build_ignored_when_words_changed_after_build() {
    let mut m = made("park-words", &[]);
    m.built(&[("a.txt", "built\n")]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(ITEM, BRANCH, "red main");
    m.w.q.unpark("tools", "first-item", "fixed").unwrap();
    let words = m.w.q.pairs.root.join("items/first-item.md");
    let future = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(&words)
        .unwrap()
        .set_modified(future)
        .unwrap();
    assert_eq!(m.real.parked_build(ITEM), None);
}

#[test]
fn parked_build_that_clashes_with_main_keeps_ref() {
    let mut m = made("park-clash", &[("a.txt", "base\n")]);
    m.built(&[("a.txt", "from branch\n")]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(ITEM, BRANCH, "red main");
    let parked = m.clone(&["rev-parse", "--verify", "refs/parked/first-item"]);
    m.w.q.unpark("tools", "first-item", "fixed").unwrap();
    fs::write(m.other.join("dev/a.txt"), "from main\n").unwrap();
    std::process::Command::new("git")
        .args([
            "-C",
            m.other.to_str().unwrap(),
            "commit",
            "-q",
            "-am",
            "main moved",
        ])
        .status()
        .unwrap();
    std::process::Command::new("git")
        .args([
            "-C",
            m.other.to_str().unwrap(),
            "push",
            "-q",
            "origin",
            "HEAD:main",
        ])
        .status()
        .unwrap();
    assert!(!m.real.rebase_parked("tools/first-item-2", &parked));
    assert_eq!(
        m.clone(&["rev-parse", "--verify", "refs/parked/first-item"]),
        parked,
        "parked ref stays when rebase fails"
    );
}

const UNRELEASED: &str = "## Unreleased\n\n";
const OLDER: &str = "### Older\n\n- **Fixed** Older.\n\n## 2026-12\n\n- one\n";
const MAIN_ENTRY: &str = "### Main's change\n\n- **Added** Main's line.\n\n";
const BRANCH_ENTRY: &str = "### Branch's change\n\n- **Added** The branch's line.\n\n";

fn changelog(entry: &str) -> String {
    format!("# Changelog\n\n{UNRELEASED}{entry}{OLDER}")
}

fn made_with_changelog(name: &str) -> Made {
    let m = made(name, &[("../CHANGELOG.md", &changelog(""))]);
    let tools = m.w.clone.join("dev");
    fs::create_dir_all(tools.join("runner")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../runner/changelog.attributes"),
        tools.join("runner/changelog.attributes"),
    )
    .unwrap();
    let program = tools.join("board-window/target/release/prw-dev");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_prw-dev"), &program).unwrap();
    m
}

fn holds_both_entries(m: &Made) {
    let merged = fs::read_to_string(m.tree.join("CHANGELOG.md")).unwrap();
    for text in [MAIN_ENTRY, BRANCH_ENTRY, OLDER] {
        assert!(merged.contains(text), "{merged}");
    }
    assert!(!merged.contains("<<<<<<<"), "{merged}");
}

#[test]
fn a_parked_build_keeps_its_changelog_entry_and_mains() {
    let mut m = made_with_changelog("park-changelog");
    m.built(&[("../CHANGELOG.md", &changelog(BRANCH_ENTRY))]);
    ToolsLand::new(&m.real, &m.real, &m.real, &m.real, &m.real).park_item(ITEM, BRANCH, "red main");
    let parked = m.clone(&["rev-parse", "--verify", "refs/parked/first-item"]);
    m.w.q.unpark("tools", "first-item", "fixed").unwrap();
    m.ahead(
        &[("../CHANGELOG.md", &changelog(MAIN_ENTRY))],
        "Main's change",
    );
    assert!(m.real.rebase_parked("tools/first-item-2", &parked));
    holds_both_entries(&m);
}

#[test]
fn a_landing_build_keeps_its_changelog_entry_and_mains() {
    let mut m = made_with_changelog("land-changelog");
    m.built(&[("../CHANGELOG.md", &changelog(BRANCH_ENTRY))]);
    m.ahead(
        &[("../CHANGELOG.md", &changelog(MAIN_ENTRY))],
        "Main's change",
    );
    assert_eq!(m.real.rebase_on_main(), None);
    holds_both_entries(&m);
}

fn forbidden_check(dir: &Path) -> Command {
    Command::new(dir.join("must-never-be-invoked-cargo-run"))
}

#[test]
fn ci_checked_tools_change_runs_fast_checks_with_live_binary_and_no_cargo_slot() {
    let mut m = made(
        "ci-fast-check",
        &[("board-window/src/lib.rs", "pub fn x() {}\n")],
    );
    m.built(&[("board-window/src/lib.rs", "pub fn x() -> i32 { 1 }\n")]);
    let head = git(&m.tree, &["rev-parse", "HEAD"]);
    let tree = git(&m.tree, &["rev-parse", "HEAD^{tree}"]);
    let tip = git(
        &m.w.clone,
        &[
            "commit-tree",
            &tree,
            "-p",
            &head,
            "-m",
            &format!("CHECKED {tree}\nREADY"),
        ],
    );
    git(
        &m.w.clone,
        &[
            "update-ref",
            &format!("refs/ci-checked/{}", &head[..7]),
            &tip,
        ],
    );
    let live_log = m.w.tmp.join("live-checks");
    let live_bin = prw_dev::program::Program::of(&m.w.clone.join("dev"));
    write(
        &live_bin,
        &CHECK.replace("RAN_FILE", live_log.to_str().unwrap()),
    );
    fs::set_permissions(&live_bin, fs::Permissions::from_mode(0o755)).unwrap();
    m.real.check = forbidden_check;
    let log_file = m.w.tmp.join("check.log");
    assert!(m.real.check(&log_file.display().to_string()));
    let ran = fs::read_to_string(&live_log).unwrap_or_default();
    assert!(
        ran.contains("run check --no-update strings\n"),
        "expected live prw-dev to run fast checks: {ran}"
    );
    assert!(!ran.contains("window"), "window must be skipped: {ran}");
    assert!(!m.real.cargo_lock.exists(), "must take 0 Mac cargo locks");
    assert!(
        !m.checks.exists(),
        "must not invoke cargo_run check callback"
    );
}

#[test]
fn fresh_tree_recovers_a_missing_locked_worktree() {
    let m = made("missing-locked-wt", &[]);
    assert!(m.real.fresh_tree("tools/old"));
    m.clone(&["worktree", "lock", m.tree.to_str().unwrap()]);
    fs::remove_dir_all(&m.tree).unwrap();
    assert!(
        m.real.fresh_tree(BRANCH),
        "fresh_tree must unlock and prune a missing locked worktree: {}",
        log(&m.w.q)
    );
    assert!(m.tree.is_dir(), "the worktree is back");
    let branches: Vec<String> = m
        .clone(&["branch", "--list", "tools/*"])
        .lines()
        .map(|l| l.trim().trim_start_matches(['*', '+', ' ']).to_string())
        .collect();
    assert_eq!(
        branches,
        vec![BRANCH.to_string(), "tools/old".to_string()],
        "no duplicate branches created"
    );
}

#[test]
fn the_tools_lane_takes_the_cargo_lock_every_other_check_takes() {
    let w = world("cargo-lock-home");
    let real = Real::at(&w.clone.join("dev"));
    assert_eq!(real.cargo_lock, Cargo::slots_in(&Cargo::home())[0]);
}
