// The tools landing on a real git (src/toolsland/world.rs and notes.rs): a made-up clone with a bare origin in a temp folder,
// the item's worktree beside it, a made-up check, `dev/made-up-check`, the cargo lock in the temp folder. An item lands (pushed, its
// file in done/tools, the clone on main) or parks (its file in parked/tools, its branch kept); a rebase whose only clash is the
// board's version settles itself; the clone's own memory and notes go to main first; its other edits make it wait. Ported from
// runner/ts/tests/toolsreal.test.mjs, versionclash.test.mjs and notesworld.test.mjs. No test changes a runner file (the real
// restart would ask this Mac's tmux), starts a session, or tells the dev chat. The steps on a made-up world: toolsland.rs.
#[path = "common/queueworld.rs"]
mod queueworld;
use prw_dev::session::limitwait::LimitWait;
use prw_dev::session::{End, Opts};
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use prw_dev::toolsland::notes::Notes;
use prw_dev::toolsland::taken::Taken;
use prw_dev::toolsland::versionclash::VersionClash;
use prw_dev::toolsland::world::Real;
use prw_dev::toolsland::{LandWorld, ToolsLand};
use queueworld::{git, json_of, log, on_origin, put, queue_of, ready, second, World};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const ITEM: &str = "First item.";
const BRANCH: &str = "tools/first-item";

// The runner runs it twice: all but the window, then the window. It fails while a file BROKEN is there, and once for a file FLAKY
const CHECK: &str = "#!/bin/bash\necho \"$*\" >> \"RAN_FILE\"\n[ -f FLAKY ] && { rm FLAKY; echo \"FAILED: tests\"; exit 1; }\n[ -f BROKEN ] && { echo \"FAILED: tests\"; exit 1; }\necho \"ALL BOARD CHECKS PASSED (fake)\"\n";

/// The made-up check of a tools folder, in place of the tree's own program built by cargo
fn made_up(dir: &Path) -> Command {
    Command::new(dir.join("made-up-check"))
}

struct Made {
    w: World,
    real: Real,
    other: PathBuf,  // another Mac's clone: main moves from there
    tree: PathBuf,   // the item's worktree
    checks: PathBuf, // each run of the made-up check: its words
}

/// A made-up short session: no end of its own, the rebase not settled
fn ended(result: &str) -> End {
    End {
        result: result.into(),
        answer: String::new(),
        limited: false,
        fable_limit: false,
        offline: false,
        login: false,
        credit: false,
        limit_wait: LimitWait {
            seconds: 0,
            again: String::new(),
        },
        model: String::new(),
        stopped: false,
    }
}

fn failing_session(_tools: &Path, _dir: &Path, _task: &str, _label: &str, _opts: Opts) -> End {
    ended("FAILED rebase · x")
}

/// A made-up short session that settles `app.ts` as both sides and goes on with the rebase, in the worktree the prompt names from
/// the clone (it starts in the clone, as the other lanes': the worktree is work/tools beside it)
fn settling_session(_tools: &Path, clone: &Path, _task: &str, _label: &str, _opts: Opts) -> End {
    let dir = &clone.parent().unwrap().join("work/tools/dev");
    write(&dir.join("app.ts"), "both\n");
    git(dir, &["add", "app.ts"]);
    git(dir, &["-c", "core.editor=true", "rebase", "--continue"]);
    ended(&format!(
        "READY {} rebase",
        git(dir, &["rev-parse", "HEAD"])
    ))
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn board(version: &str, about: &str) -> String {
    format!("{{\n  \"name\": \"devboard\",\n  \"version\": \"{version}\",\n  \"description\": \"{about}\"\n}}\n")
}

/// The files (their paths from dev/) committed in that clone with that subject
fn commit(repo: &Path, files: &[(&str, &str)], subject: &str) {
    files
        .iter()
        .for_each(|(path, text)| write(&repo.join("dev").join(path), text));
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", subject]);
}

/// A clone whose main has the made-up check and those tools files, its queue made, and the landing's real world on it
fn made(name: &str, files: &[(&str, &str)]) -> Made {
    let w = ready(name);
    let checks = w.tmp.join("checks");
    let script = w.clone.join("dev/made-up-check");
    write(
        &script,
        &CHECK.replace("RAN_FILE", checks.to_str().unwrap()),
    );
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    commit(&w.clone, files, "the tools");
    git(&w.clone, &["push", "-q", "origin", "main"]);
    let other = second(&w).branch.repo;
    let mut ship = Ship::on(queue_of(&w.clone), Lane::of("tools", "", "", ""));
    ship.work = w.tmp.join("work");
    ship.loud = false;
    let tree = ship.work.join("tools");
    Made {
        real: Real {
            ship,
            cargo_lock: w.tmp.join("cargo.lock"),
            check: made_up,
            start: failing_session,
        },
        w,
        other,
        tree,
        checks,
    }
}

impl Made {
    /// The item queued, and built: its worktree on its branch from main, those files in one commit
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
        ]); // as the loop says it
    }

    /// Main moves on, from the other Mac; the clone has fetched it
    fn ahead(&self, files: &[(&str, &str)], subject: &str) {
        git(&self.other, &["pull", "-q", "--ff-only", "origin", "main"]);
        commit(&self.other, files, subject);
        git(&self.other, &["push", "-q", "origin", "HEAD:main"]);
        git(&self.w.clone, &["fetch", "-q", "origin"]);
    }

    fn origin(&self, args: &[&str]) -> String {
        git(&self.w.origin, args)
    }

    fn clone(&self, args: &[&str]) -> String {
        git(&self.w.clone, args)
    }

    fn state(&self, name: &str) -> PathBuf {
        self.w.clone.join("dev/state").join(name)
    }

    fn flight(&self) -> Value {
        fs::read_to_string(self.state("tools-flight.json"))
            .map_or(Value::Null, |text| serde_json::from_str(&text).unwrap())
    }

    fn in_clone(&self, path: &str) -> String {
        fs::read_to_string(self.w.clone.join(path)).unwrap_or_default()
    }
}

#[test]
fn lands_for_real() {
    let mut m = made("lands", &[]);
    m.built(&[("devboard/x.ts", "built\n")]);
    ToolsLand::land(&mut m.real, ITEM, BRANCH);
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
    let done_at = m.origin(&["log", "-1", "--format=%H", "--grep=^done: ", "queue"]); // its done file is in its done commit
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
            flight["note"].as_str(),
            flight["item"].as_str()
        ),
        (
            Some("done"),
            Some("the board reloads by itself"),
            Some(ITEM)
        )
    );
    for line in [
        "[tools]   check passed (ALL BOARD CHECKS PASSED (fake))".to_string(),
        format!("[tools]   pushed {built} to main"),
    ] {
        assert!(log(&m.w.q).contains(&line), "{line}: {}", log(&m.w.q));
    }
    assert_eq!(
        fs::read_to_string(&m.checks).unwrap(),
        "check --no-update tests types plugin readers strings\ncheck --no-update window\n"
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
    ToolsLand::park_item(&mut m.real, ITEM, BRANCH, "the build session says: not now");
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
    assert_eq!(m.flight(), Value::Null, "nothing in flight");
    assert!(log(&m.w.q).contains(&format!(
        "[tools]   parked \"{ITEM}\": the build session says: not now (its branch: {BRANCH})"
    )));
}

#[test]
fn only_the_version_clashes() {
    let mut m = made(
        "version",
        &[(VersionClash::PLUGIN, &board("1.40.1", "The board."))],
    );
    m.built(&[
        (VersionClash::PLUGIN, &board("1.41.0", "The board.")),
        ("devboard/x.ts", "built\n"),
    ]);
    m.ahead(
        &[(VersionClash::PLUGIN, &board("1.42.0", "The board."))],
        "Main moved",
    );
    ToolsLand::land(&mut m.real, ITEM, BRANCH);
    assert_eq!(
        m.origin(&["log", "-2", "--format=%s", "main"]),
        "The item\nMain moved",
        "{}",
        log(&m.w.q)
    );
    assert_eq!(
        m.origin(&["show", &format!("main:dev/{}", VersionClash::PLUGIN)]) + "\n",
        board("1.43.0", "The board.")
    );
    assert!(log(&m.w.q).contains("[tools]   only the board's version clashed with main: 1.42.0 bumped to 1.43.0, as the item bumped its own"));
    assert!(log(&m.w.q).contains("[tools]   rebased on main: "));
    assert_eq!(
        m.in_clone(&format!("dev/{}", VersionClash::PLUGIN)),
        board("1.43.0", "The board."),
        "the clone took it"
    );
}

#[test]
fn another_line_clashes_gives_up() {
    let mut m = made(
        "about",
        &[
            (VersionClash::PLUGIN, &board("1.40.1", "The board.")),
            ("app.ts", "start\n"),
        ],
    );
    m.real.start = failing_session;
    m.built(&[
        (VersionClash::PLUGIN, &board("1.41.0", "The item says.")),
        ("app.ts", "item\n"),
    ]);
    m.ahead(
        &[
            (VersionClash::PLUGIN, &board("1.42.0", "Main says.")),
            ("app.ts", "main\n"),
        ],
        "Main moved",
    );
    ToolsLand::land(&mut m.real, ITEM, BRANCH);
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
    files.sort();
    assert_eq!(files, ["app.ts", VersionClash::PLUGIN]);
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
    ToolsLand::land(&mut m.real, ITEM, BRANCH);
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
fn notes_go_to_main() {
    let mut m = made(
        "notes",
        &[
            ("memory/a.md", "a\n"),
            ("memory/n.md", "top\nmiddle\nbottom\n"),
            ("README.md", "r\n"),
        ],
    );
    m.ahead(
        &[
            ("other.md", "o\n"),
            ("memory/n.md", "top main\nmiddle\nbottom\n"),
        ],
        "ahead",
    );
    write(&m.w.clone.join("dev/memory/a.md"), "a edited\n");
    write(&m.w.clone.join("dev/memory/new.md"), "new\n");
    write(
        &m.w.clone.join("dev/memory/n.md"),
        "top\nmiddle\nbottom mine\n",
    ); // both sides edited it, in different places
    write(&m.w.clone.join("dev/README.md"), "mine\n"); // an edit elsewhere is not committed
    let mut took = m.real.take_main();
    took.moved.sort();
    assert_eq!(
        took,
        Taken {
            waits: String::new(),
            moved: ["memory/a.md", "memory/n.md", "memory/new.md", "other.md"]
                .map(String::from)
                .to_vec(),
            behind: 0
        },
        "{}",
        log(&m.w.q)
    );
    let top = m.origin(&["show", "--stat", "--format=%s", "main"]);
    assert!(top.starts_with(Notes::COMMIT), "{top}");
    assert!(
        top.contains("a.md")
            && top.contains("new.md")
            && top.contains("n.md")
            && !top.contains("other.md")
            && !top.contains("README"),
        "{top}"
    );
    assert_eq!(
        m.origin(&["show", "main:dev/memory/n.md"]),
        "top main\nmiddle\nbottom mine"
    );
    assert_eq!(
        m.clone(&["rev-parse", "HEAD"]),
        m.origin(&["rev-parse", "main"]),
        "the clone took main"
    );
    assert_eq!(
        m.clone(&["status", "--porcelain", "--", "dev/memory", "dev/README.md"]),
        "M dev/README.md"
    );
    assert_eq!(
        (
            m.in_clone("dev/memory/a.md"),
            m.in_clone("dev/memory/new.md"),
            m.in_clone("dev/README.md")
        ),
        ("a edited\n".into(), "new\n".into(), "mine\n".into())
    );
    assert!(!m.w.tmp.join("work/tools-notes").exists() && !m.state(".ship.lock").exists());
}

#[test]
fn same_line_keeps_the_edit() {
    let mut m = made("sameline", &[("memory/n.md", "n\n")]);
    m.ahead(&[("memory/n.md", "main changed\n")], "ahead");
    write(&m.w.clone.join("dev/memory/n.md"), "my edit\n");
    write(&m.w.clone.join("dev/memory/b.md"), "b\n");
    let head = m.clone(&["rev-parse", "HEAD"]);
    assert_eq!(
        m.real.take_main(),
        Taken {
            waits: "your edits to dev/memory/n.md in the clone clash with main".into(),
            moved: vec![],
            behind: 1
        }
    );
    assert_eq!(
        (m.in_clone("dev/memory/n.md"), m.in_clone("dev/memory/b.md")),
        ("my edit\n".into(), "b\n".into())
    );
    assert_eq!(
        m.origin(&["log", "-1", "--format=%s", "main"]),
        "ahead",
        "nothing pushed"
    );
    assert_eq!(m.clone(&["rev-parse", "HEAD"]), head);
    assert!(!m.w.tmp.join("work/tools-notes").exists() && !m.state(".ship.lock").exists());
}

#[test]
fn checks_md_keeps_both_rows() {
    let mut m = made(
        "checksmd",
        &[("memory/a.md", "a\n"), ("memory/n.md", "n\n")],
    );
    m.ahead(
        &[("memory/checks.md", "| Rule | By |\n| main row | hook |\n")],
        "ahead",
    );
    write(
        &m.w.clone.join("dev/memory/checks.md"),
        "| Rule | By |\n| clone row | guard |\n",
    );
    assert_eq!(m.real.take_main().waits, "", "{}", log(&m.w.q));
    let merged = m.origin(&["show", "main:dev/memory/checks.md"]);
    assert!(
        merged.contains("main row") && merged.contains("clone row"),
        "{merged}"
    );
    assert_eq!(m.in_clone("dev/memory/checks.md"), merged + "\n");
}

#[test]
fn clone_waits_for_own_edits() {
    let mut m = made(
        "ownedits",
        &[("devboard/x.ts", "start\n"), ("devboard/z.ts", "start\n")],
    );
    m.ahead(
        &[("devboard/x.ts", "main\n"), ("devboard/z.ts", "main\n")],
        "ahead",
    );
    write(
        &m.w.clone.join("dev/devboard/x.ts"),
        "mine, not committed\n",
    );
    let head = m.clone(&["rev-parse", "HEAD"]);
    assert_eq!(
        m.real.take_main(),
        Taken {
            waits: "your edits to dev/devboard/x.ts in the clone".into(),
            moved: vec![],
            behind: 1
        }
    );
    assert_eq!(
        m.clone(&["rev-parse", "HEAD"]),
        head,
        "the clone is left as it is"
    );
    assert_eq!(m.in_clone("dev/devboard/z.ts"), "start\n");
    git(&m.w.clone, &["checkout", "-q", "--", "dev/devboard/x.ts"]); // the edit gone: taken at the next pass
    assert_eq!(
        m.real.take_main(),
        Taken {
            waits: String::new(),
            moved: ["devboard/x.ts", "devboard/z.ts"]
                .map(String::from)
                .to_vec(),
            behind: 0
        }
    );
    git(&m.w.clone, &["checkout", "-q", "-b", "side"]);
    assert_eq!(m.real.take_main().waits, "the clone is not on main");
}

#[test]
fn check_reruns_a_failed_part() {
    let mut m = made("flaky", &[]);
    m.built(&[("devboard/x.ts", "built\n")]);
    write(&m.tree.join("dev/FLAKY"), "x\n");
    let out = m.w.clone.join("dev/sessions/check.log");
    assert!(
        m.real.check(out.to_str().unwrap()),
        "a part that failed, then passed alone: the check passes"
    );
    assert_eq!(fs::read_to_string(&m.checks).unwrap(), "check --no-update tests types plugin readers strings\ncheck --no-update tests\ncheck --no-update window\n");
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

    write(&m.tree.join("dev/BROKEN"), "x\n"); // it fails alone too: failed, and nothing more is named flaky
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
    assert!(!m.state("live-wait.json").exists());
    let (code, said) = run(&["land", ITEM]);
    assert_eq!((code, said.trim()), (Some(2), "usage: prw-dev run tools-land land <item> <branch> | park <item> <branch> <why> | settle"));
}

#[test]
fn clone_wait_file_for_real() {
    let mut m = made("waitfile", &[]);
    let row = |m: &Made| -> Value {
        serde_json::from_str(&fs::read_to_string(m.state("live-wait.json")).unwrap()).unwrap()
    };
    let (since, told) = m.real.clone_waits("the clone is not on main", 3);
    assert!(
        !told && since.len() == 5 && since.as_bytes()[2] == b':',
        "{since}"
    );
    let first = row(&m);
    assert_eq!(
        (
            first["why"].as_str(),
            first["behind"].as_u64(),
            first["told"].as_str()
        ),
        (Some("the clone is not on main"), Some(3), Some(""))
    );
    assert!(
        first["since"].as_str().unwrap().ends_with('Z'),
        "a time as node wrote it: {first}"
    );
    m.real.clone_told();
    assert_eq!(row(&m)["told"], "the clone is not on main");
    assert_eq!(
        m.real.clone_waits("the clone is not on main", 4),
        (since.clone(), true),
        "the same why: heard already, its since kept"
    );
    assert_eq!(
        (row(&m)["behind"].as_u64(), &row(&m)["since"]),
        (Some(4), &first["since"])
    );
    assert_eq!(
        m.real.clone_waits("your edits to dev/x.md in the clone", 4),
        (since, false),
        "a new why is told again"
    );
    assert_eq!(row(&m)["told"], "");
    m.real.clone_free();
    assert!(!m.state("live-wait.json").exists());
    m.real.clone_told(); // no wait: nothing written
    assert!(!m.state("live-wait.json").exists());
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
    let file = tools.join("state/fix-opts.txt");
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    text.push_str(&format!(
        "{label}|{}|{}|{}\n",
        opts.item, opts.ends, opts.retry
    ));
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
        .unwrap(); // the park that ended the session
    ToolsLand::land(&mut m.real, ITEM, BRANCH);
    assert_eq!(
        fs::read_to_string(m.state("fix-opts.txt")).unwrap(),
        format!("fix|{ITEM}|tools|false\n")
    );
    assert_eq!(
        json_of(&m.w.q, "parked/tools/first-item.json")["parked"]["why"],
        "the maintainer parked it",
        "not parked a second time"
    );
    assert_eq!(m.flight(), Value::Null);
    assert!(!m.tree.exists());
}
