use crate::queueworld;
use prw_dev::cmds::devmove::DevMove;
use prw_dev::cmds::queueadd;
use prw_dev::cmds::strings::Strings;
use prw_dev::control::Tmux;
use prw_dev::queue::Queue;
use queueworld::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn old_world(name: &str) -> (World, PathBuf, DevMove) {
    let w = ready(name);
    let tools = w.clone.join("dev");
    fs::create_dir_all(tools.join("board-window")).unwrap();
    fs::write(tools.join("board-window/Cargo.toml"), "").unwrap();
    for (rel, text) in [
        ("sessions/a.pid", "1"),
        ("topics/t.md", "# t"),
        ("shots/s.png", "p"),
        ("mockups/m.png", "p"),
        ("pictures/neutral-words.local.txt", "a = b"),
        ("usage/u.json", "{}"),
        ("usage/readme.txt", "stays"),
        ("state/gate.json", "{}"),
    ] {
        fs::create_dir_all(tools.join(rel).parent().unwrap()).unwrap();
        fs::write(tools.join(rel), text).unwrap();
    }
    let home = w.tmp.join("home");
    let mv = DevMove {
        tools: tools.clone(),
        repo: w.clone.clone(),
        home: home.clone(),
    };
    (w, home, mv)
}

#[test]
fn every_old_folder_lands_in_the_new_home_once() {
    let (w, home, mv) = old_world("devmove-all");
    let said = mv.run().unwrap();
    assert_ne!(said, Vec::<String>::new());
    for rel in [
        "sessions/a.pid",
        "topics/t.md",
        "shots/s.png",
        "mockups/m.png",
        "neutral-words.local.txt",
        "usage/u.json",
        "state/gate.json",
        "queue/.git",
    ] {
        assert!(home.join(rel).exists(), "{rel}");
    }
    let tools = w.clone.join("dev");
    for rel in [
        "sessions",
        "topics",
        "shots",
        "mockups/m.png",
        "queue",
        "state",
        "usage/u.json",
        "pictures/neutral-words.local.txt",
    ] {
        assert!(!tools.join(rel).exists(), "{rel} is still in dev/");
    }
    assert!(tools.join("usage/readme.txt").is_file());
    assert_eq!(
        mv.run().unwrap(),
        Vec::<String>::new(),
        "a second run moves nothing"
    );
}

#[test]
fn a_folder_already_there_stops_the_move_and_is_named() {
    let (w, home, mv) = old_world("devmove-clash");
    fs::create_dir_all(home.join("state")).unwrap();
    let why = mv.run().unwrap_err().to_string();
    assert!(why.contains("state"), "{why}");
    let tools = w.clone.join("dev");
    assert!(
        tools.join("sessions/a.pid").is_file()
            && tools.join("state/gate.json").is_file()
            && tools.join("queue/.git").exists()
    );
    assert!(!home.join("sessions").exists() && !home.join("topics").exists());
}

#[test]
fn the_queue_worktree_moves_and_queue_add_commits_there() {
    let (w, home, mv) = old_world("devmove-queue");
    std::env::set_var("PR_WATCH_DEV_HOME", &home);
    mv.run().unwrap();
    assert!(git(&w.clone, &["worktree", "list"]).contains(&format!("{}/queue", home.display())));
    let tools = w.clone.join("dev");
    let q = Queue::new(
        &tools,
        w.clone.clone(),
        PathBuf::from("/usr/bin/git"),
        Duration::from_secs(60),
    );
    assert_eq!(q.pairs.root, home.join("queue"));
    let file = w.tmp.join("item.txt");
    fs::write(
        &file,
        "**Moved one.** *(S · bug)* Words of it. Touches dev/work.md.\n",
    )
    .unwrap();
    let said = queueadd::add_with(
        &q,
        &[
            file.display().to_string(),
            "--lane".to_string(),
            "tools".to_string(),
        ],
        &Strings::at(Path::new("/no/such/words")),
    );
    assert_eq!(said.code, 0, "{}{}", said.out, said.err);
    assert!(on_origin(&w).iter().any(|f| f.contains("moved-one")));
}

struct Running(Vec<&'static str>);

impl Tmux for Running {
    fn has(&self, name: &str) -> bool {
        self.0.contains(&name)
    }
    fn start(&self, _: &str, _: &str) {}
    fn kill(&self, _: &str) {}
    fn list(&self) -> Vec<String> {
        self.0
            .iter()
            .map(std::string::ToString::to_string)
            .collect()
    }
}

struct Unread;

impl Tmux for Unread {
    fn has(&self, _: &str) -> bool {
        false
    }
    fn start(&self, _: &str, _: &str) {}
    fn kill(&self, _: &str) {}
    fn list(&self) -> Vec<String> {
        Vec::new()
    }
    fn listed(&self) -> Result<Vec<String>, prw_dev::Error> {
        Err(prw_dev::Error::Failed("ps: exit 1".into()))
    }
}

#[test]
fn a_session_list_that_could_not_be_read_keeps_the_files_in_dev() {
    let (w, _, _) = old_world("devmove-unread");
    let tools = w.clone.join("dev");
    fs::write(tools.join("state/queue.log"), "x").unwrap();
    fs::write(
        tools.join("state/STOPPED"),
        "2026-11-24T10:00:00 after\nended 2026-11-24T10:01:00\n",
    )
    .unwrap();
    assert!(DevMove::may_run(&tools, &Running(vec![])));
    assert!(
        !DevMove::may_run(&tools, &Unread),
        "nobody knows whether a session still runs"
    );
}

#[test]
fn a_running_runner_keeps_the_files_in_dev() {
    let (w, _, _) = old_world("devmove-running");
    let tools = w.clone.join("dev");
    fs::write(tools.join("state/queue.log"), "x").unwrap();
    fs::write(
        tools.join("state/STOPPED"),
        "2026-11-24T10:00:00 after\nending\n",
    )
    .unwrap();
    assert!(
        !DevMove::may_run(&tools, &Running(vec![])),
        "a Stop that has not ended"
    );
    fs::write(
        tools.join("state/STOPPED"),
        "2026-11-24T10:00:00 after\nended 2026-11-24T10:01:00\n",
    )
    .unwrap();
    assert!(DevMove::may_run(&tools, &Running(vec![])));
    assert!(
        !DevMove::may_run(&tools, &Running(vec!["pr-watch-queue"])),
        "a builder session still runs"
    );
}

#[test]
fn pending_is_true_when_any_local_folder_remains_without_state() {
    let (w, home, mv) = old_world("devmove-pending");
    fs::remove_dir_all(w.clone.join("dev/state")).unwrap();
    assert!(mv.pending());
    mv.run().unwrap();
    assert!(home.join("topics/t.md").is_file());
    assert!(!mv.pending());
}

#[test]
fn a_folder_made_early_in_the_home_merges_and_only_a_file_clash_stops() {
    let (w, home, mv) = old_world("devmove-merge");
    let tools = w.clone.join("dev");
    fs::create_dir_all(home.join("topics")).unwrap();
    fs::write(home.join("topics/early.md"), "e").unwrap();
    fs::create_dir_all(home.join("mockups/m2")).unwrap();
    fs::create_dir_all(tools.join("mockups/m2")).unwrap();
    fs::write(tools.join("mockups/m2/a.png"), "a").unwrap();
    fs::write(home.join("mockups/m2/b.png"), "b").unwrap();
    mv.run().unwrap();
    for rel in [
        "topics/early.md",
        "topics/t.md",
        "mockups/m2/a.png",
        "mockups/m2/b.png",
        "state/gate.json",
    ] {
        assert!(home.join(rel).is_file(), "{rel}");
    }
    assert!(!tools.join("topics").exists() && !tools.join("mockups/m2").exists());
    let (w, home, mv) = old_world("devmove-fileclash");
    fs::create_dir_all(home.join("topics")).unwrap();
    fs::write(home.join("topics/t.md"), "other").unwrap();
    let why = mv.run().unwrap_err().to_string();
    assert!(why.contains("t.md"), "{why}");
    assert!(
        w.clone.join("dev/topics/t.md").is_file() && w.clone.join("dev/state/gate.json").is_file()
    );
}

#[test]
fn a_failed_step_puts_the_moved_ones_back() {
    let (w, home, mv) = old_world("devmove-undo");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("mockups"), "a file in the way").unwrap();
    let why = mv.run().unwrap_err().to_string();
    assert_ne!(why, "");
    let tools = w.clone.join("dev");
    for rel in [
        "sessions/a.pid",
        "topics/t.md",
        "shots/s.png",
        "mockups/m.png",
        "state/gate.json",
        "queue/.git",
    ] {
        assert!(tools.join(rel).exists(), "{rel} is not back in dev/");
    }
    for rel in ["sessions", "topics", "shots", "state", "queue"] {
        assert!(!home.join(rel).exists(), "{rel} is still in the home");
    }
}

#[test]
fn the_tests_job_session_keeps_the_files_in_dev_too() {
    let (w, _, _) = old_world("devmove-testsjob");
    let tools = w.clone.join("dev");
    for name in [
        "pr-watch-tests",
        "pr-watch-health",
        "pr-watch-errors",
        "pr-watch-watchdog",
    ] {
        assert!(!DevMove::may_run(&tools, &Running(vec![name])), "{name}");
    }
}

#[test]
fn the_same_file_in_both_places_does_not_stop_the_move() {
    let (w, home, mv) = old_world("devmove-same");
    let tools = w.clone.join("dev");
    for place in [&home, &tools] {
        fs::create_dir_all(place.join("mockups/x")).unwrap();
        fs::write(place.join("mockups/x/a.png"), "same").unwrap();
    }
    fs::write(tools.join("mockups/x/b.png"), "b").unwrap();
    mv.run().unwrap();
    assert!(home.join("mockups/x/a.png").is_file() && home.join("mockups/x/b.png").is_file());
    assert!(!tools.join("mockups/x").exists(), "no copy left in dev/");
    let (w, home, mv) = old_world("devmove-other");
    let tools = w.clone.join("dev");
    for (place, text) in [(&home, "home"), (&tools, "dev")] {
        fs::create_dir_all(place.join("mockups/x")).unwrap();
        fs::write(place.join("mockups/x/a.png"), text).unwrap();
    }
    let why = mv.run().unwrap_err().to_string();
    assert!(why.contains("a.png"), "{why}");
    assert!(
        tools.join("mockups/x/a.png").is_file()
            && tools.join("state/gate.json").is_file()
            && tools.join("queue/.git").exists()
    );
    assert!(!home.join("topics").exists(), "nothing moved");
}

#[test]
fn a_link_to_the_same_file_is_not_a_second_copy() {
    let (w, home, mv) = old_world("devmove-link");
    let tools = w.clone.join("dev");
    fs::create_dir_all(home.join("topics")).unwrap();
    fs::write(home.join("topics/t.md"), "# t").unwrap();
    fs::remove_dir_all(tools.join("topics")).unwrap();
    std::os::unix::fs::symlink(home.join("topics"), tools.join("topics")).unwrap();
    let why = mv.run().unwrap_err().to_string();
    assert!(why.contains("t.md"), "{why}");
    assert!(home.join("topics/t.md").is_file(), "the only copy is kept");
    assert!(tools.join("state/gate.json").is_file(), "nothing moved");
}

#[test]
fn only_same_files_left_is_still_pending_and_the_move_removes_them() {
    let w = ready("devmove-only-same");
    let tools = w.clone.join("dev");
    let home = w.clone.join("home/.pr-watch-dev");
    fs::create_dir_all(tools.join("board-window")).unwrap();
    fs::write(tools.join("board-window/Cargo.toml"), "").unwrap();
    for place in [&home, &tools] {
        fs::create_dir_all(place.join("mockups/x")).unwrap();
        fs::write(place.join("mockups/x/a.png"), "same").unwrap();
    }
    let mv = DevMove {
        tools: tools.clone(),
        repo: w.clone.clone(),
        home: home.clone(),
    };
    assert!(mv.pending(), "a copy is left in dev/");
    mv.run().unwrap();
    assert!(!tools.join("mockups/x").exists());
    assert!(!mv.pending());
}

#[test]
fn two_unreadable_files_are_not_the_same() {
    use std::os::unix::fs::PermissionsExt;
    let (w, home, mv) = old_world("devmove-unreadable");
    let tools = w.clone.join("dev");
    for (place, text) in [(&home, "home"), (&tools, "dev")] {
        fs::create_dir_all(place.join("mockups/x")).unwrap();
        fs::write(place.join("mockups/x/a.png"), text).unwrap();
        fs::set_permissions(
            place.join("mockups/x/a.png"),
            fs::Permissions::from_mode(0o000),
        )
        .unwrap();
    }
    let why = mv.run().unwrap_err().to_string();
    assert!(
        why.contains("a.png") && tools.join("mockups/x/a.png").exists(),
        "{why}"
    );
    for place in [&home, &tools] {
        fs::set_permissions(
            place.join("mockups/x/a.png"),
            fs::Permissions::from_mode(0o644),
        )
        .unwrap();
    }
}
